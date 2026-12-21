//! Control-flow lowerers: `if`/`else`, `while`, and `loop`.
//!
//! Extracted from `emit_walker.rs` during the v0.17 refactor. Owns the
//! lowering of `IrKind::Branch` (`if`) and the visit paths for `IrKind::While`
//! and `IrKind::Loop`, including label generation, condition tests, and jump emission.

use paideia_as_ir::instruction::{Cond, Instruction, Mnemonic, Operand, RegId};
use paideia_as_ir::{IrArena, IrKind, IrNodeId, SmallVec, abi};
use paideia_as_diagnostics::{Category, DiagnosticCode, Severity};

use crate::emit_pass_state::LoopContext;
use crate::emit_store_record::{comparison_cond, is_operator_callee};
use crate::emit_walker::EmitWalker;

/// The function `id` calls, when it is a call rather than an operator.
fn called(id: IrNodeId, arena: &IrArena) -> Option<String> {
    if arena.get(id)?.kind != IrKind::App {
        return None;
    }
    let meta = arena.call_sites().get(id)?;
    (!is_operator_callee(&meta.callee_name)).then(|| meta.callee_name.clone())
}

fn t0540_code() -> DiagnosticCode {
    DiagnosticCode::new(Category::T, Severity::Error, 540).expect("T0540 is within valid T range")
}

/// The condition that holds exactly when `c` does not.
fn negated(c: Cond) -> Cond {
    match c {
        Cond::Eq => Cond::Ne,
        Cond::Ne => Cond::Eq,
        Cond::Lt => Cond::Ge,
        Cond::Ge => Cond::Lt,
        Cond::Le => Cond::Gt,
        Cond::Gt => Cond::Le,
        Cond::Below => Cond::AboveOrEqual,
        Cond::AboveOrEqual => Cond::Below,
        Cond::BelowOrEqual => Cond::Above,
        Cond::Above => Cond::BelowOrEqual,
        Cond::Zero => Cond::NonZero,
        Cond::NonZero => Cond::Zero,
        Cond::Sign => Cond::NotSign,
        Cond::NotSign => Cond::Sign,
        Cond::Overflow => Cond::NotOverflow,
        Cond::NotOverflow => Cond::Overflow,
        Cond::Parity => Cond::NotParity,
        Cond::NotParity => Cond::Parity,
    }
}

/// Helper to construct U1621 diagnostic code.
fn u1621_code() -> DiagnosticCode {
    DiagnosticCode::new(Category::U, Severity::Error, 1621)
        .expect("U1621 is within valid U range")
}

/// Helper to construct U1622 diagnostic code.
fn u1622_code() -> DiagnosticCode {
    DiagnosticCode::new(Category::U, Severity::Error, 1622)
        .expect("U1622 is within valid U range")
}

impl EmitWalker {
    /// `if cond { a } else { b }`: the taken arm's value lands in RAX (#1661). Its labels are
    /// anchored to instructions, so they follow the code when layout changes.
    pub(crate) fn emit_if(
        &mut self,
        branch: IrNodeId,
        arena: &IrArena,
        typer: Option<&paideia_as_types::TypeInterner>,
    ) {
        self.state.emitted_branch_ids.insert(branch.get());
        let children = arena.children(branch);
        let (Some(&cond), Some(&then_arm)) = (children.first(), children.get(1)) else {
            self.push_typed_diag(
                u1621_code(),
                format!("Branch node {} has {} children; expected at least 2", branch.get(), children.len()),
            );
            return;
        };
        let else_arm = children.get(2).copied();
        let else_label = format!("if_else_{}", branch.get());
        let end_label = format!("if_end_{}", branch.get());
        let when_false = if else_arm.is_some() { else_label.clone() } else { end_label.clone() };
        if !self.emit_jump_unless(cond, when_false, arena) {
            return;
        }
        self.emit_arm_value(then_arm, arena, typer);
        if let Some(else_arm) = else_arm {
            self.emit_jump(Mnemonic::Jmp, end_label.clone());
            self.anchor_label(else_label);
            self.emit_arm_value(else_arm, arena, typer);
        }
        self.anchor_label(end_label);
    }

    /// Jump to `target` when `cond` is false; false when the condition could not be lowered.
    fn emit_jump_unless(&mut self, cond: IrNodeId, target: String, arena: &IrArena) -> bool {
        let comparison = arena
            .call_sites()
            .get(cond)
            .and_then(|meta| comparison_cond(arena, cond, &meta.callee_name))
            .filter(|_| arena.children(cond).len() == 3);
        let fails = match comparison {
            Some(holds) => {
                let (lhs, rhs) = (arena.children(cond)[1], arena.children(cond)[2]);
                let Some((left, right)) = self.emit_compared(lhs, rhs, arena) else {
                    return false;
                };
                self.emit_op(Mnemonic::Cmp, &[Operand::Reg(left), Operand::Reg(right)]);
                negated(holds)
            }
            None => {
                if let Some(callee) = called(cond, arena) {
                    self.emit_call_expr(self.current_function_id(), cond, callee, arena);
                } else if !self.emit_var_assign_expr_to_rax(cond, arena) {
                    return false;
                }
                self.emit_op(Mnemonic::Test, &[Operand::Reg(abi::RAX), Operand::Reg(abi::RAX)]);
                Cond::Zero
            }
        };
        self.emit_jump(Mnemonic::Jcc(fails), target);
        true
    }

    /// Evaluate a comparison's operands and return the registers to `cmp` (#1664). A call
    /// operand runs first, since it clobbers every scratch; the other operand then goes to a
    /// scratch register.
    fn emit_compared(&mut self, lhs: IrNodeId, rhs: IrNodeId, arena: &IrArena) -> Option<(RegId, RegId)> {
        match (called(lhs, arena), called(rhs, arena)) {
            (None, None) => Some((abi::RAX, self.emit_binop_operands(lhs, rhs, arena, abi::RAX, 0)?)),
            (Some(callee), None) => {
                self.emit_call_expr(self.current_function_id(), lhs, callee, arena);
                Some((abi::RAX, self.emit_operand_to_scratch(rhs, arena)?))
            }
            (None, Some(callee)) => {
                self.emit_call_expr(self.current_function_id(), rhs, callee, arena);
                Some((self.emit_operand_to_scratch(lhs, arena)?, abi::RAX))
            }
            (Some(_), Some(_)) => {
                self.push_typed_diag(
                    t0540_code(),
                    "a condition compares at most one call; bind one result with `let` first".to_string(),
                );
                None
            }
        }
    }

    fn current_function_id(&self) -> IrNodeId {
        IrNodeId::new(self.state.current_function).expect("current_function set by walker")
    }

    /// Put the value of an `if` arm in RAX.
    fn emit_arm_value(&mut self, arm: IrNodeId, arena: &IrArena, typer: Option<&paideia_as_types::TypeInterner>) {
        match arena.get(arm).map(|n| n.kind) {
            Some(IrKind::Action) => self.emit_block_body_arm(arm, arena, typer),
            Some(IrKind::Branch) => self.emit_if(arm, arena, typer),
            _ => {
                let _ = self.emit_var_assign_expr_to_rax(arm, arena);
            }
        }
    }

    fn emit_op(&mut self, mnemonic: Mnemonic, operands: &[Operand]) {
        let id = self.alloc_synthetic_id();
        self.emit_inst(id, Instruction {
            mnemonic,
            operands: operands.iter().cloned().collect(),
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
    }

    fn emit_jump(&mut self, mnemonic: Mnemonic, label: String) {
        self.emit_op(mnemonic, &[Operand::LabelRef { name: label, addend: 0 }]);
    }

    /// Bind `label` to a NOP emitted here, as match labels are (#1120).
    pub(crate) fn anchor_label(&mut self, label: String) {
        let id = self.alloc_synthetic_id();
        self.emit_inst(id, Instruction {
            mnemonic: Mnemonic::Nop,
            operands: SmallVec::new(),
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
        self.state.insert_label(label, id);
    }

    /// Refuse each `if` no body, block or arm lowered, rather than emit it out of place.
    pub(crate) fn refuse_unlowered_branches(&mut self, arena: &IrArena) {
        for id in (1..=arena.len() as u32).filter_map(IrNodeId::new) {
            if arena.get(id).map(|n| n.kind) == Some(IrKind::Branch) && !self.state.emitted_branch_ids.contains(&id.get()) {
                self.push_typed_diag(
                    u1621_code(),
                    "this `if` is not lowered here: use it as a function body, a block statement or tail, \
                     or a match or `if` arm"
                        .to_string(),
                );
            }
        }
    }

    /// Phase 7 m1-002: Emit while-loop lowering.
    ///
    /// Lowers `while x < 10 { x = x + 1 }` to:
    /// - top_label: (at offset O)
    /// - test rdi, rdi (3 bytes, offset O -> O+3)
    /// - jnz exit_label (6 bytes, offset O+3 -> O+9)
    /// - [body emitted elsewhere]
    /// - jmp top_label (5 bytes)
    /// - exit_label: (at final offset)
    ///
    /// break jumps to exit_label; continue jumps to top_label.
    pub(crate) fn visit_while(&mut self, while_node_id: IrNodeId, arena: &IrArena) {
        let children = arena.children(while_node_id);
        // PA-R17-012c: While nodes inside unsafe blocks have zero children (child transfer skipped).
        // While nodes in normal function bodies have children [condition, body].
        if children.is_empty() {
            // Zero children: this is a While inside an unsafe block.
            // Do not emit any control flow instructions; the unsafe block will handle
            // the statements independently. This prevents label conflicts and ensures
            // the unsafe_walker processes the While's contents directly.
            return;
        }

        if children.len() < 2 {
            // Malformed While node (expected 2+ children for normal bodies).
            self.push_typed_diag(
                u1622_code(),
                format!(
                    "While node {} has {} children; expected 2 (condition + body)",
                    while_node_id.get(),
                    children.len()
                ),
            );
            return;
        }

        let _cond_id = if !children.is_empty() { Some(children[0]) } else { None };
        let _body_id = if children.len() >= 2 { Some(children[1]) } else { None };

        // Generate label names unique per while node.
        let top_label = format!("while_top_{}", while_node_id.get());
        let exit_label = format!("while_exit_{}", while_node_id.get());

        // Register top_label at current offset.
        self.state.register_label(top_label.clone());

        // Emit TEST instruction: test rdi, rdi (3 bytes: 48 85 FF)
        // Phase 7 m1-002 minimum: assume condition is in rdi (first argument).
        let test_id = self.derived_id(while_node_id, 4, 0);
        let mut test_operands: SmallVec<[Operand; 3]> = SmallVec::new();
        test_operands.push(Operand::Reg(abi::RDI)); // rdi
        test_operands.push(Operand::Reg(abi::RDI)); // rdi

        let test_inst = Instruction {
            mnemonic: Mnemonic::Test,
            operands: test_operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
                    emission_order: 0,
        };

        self.emit_inst(test_id, test_inst);

        // Emit conditional jump (jnz): Jump if NOT zero to exit_label.
        let jnz_id = self.derived_id(while_node_id, 4, 1);
        let mut jnz_operands: SmallVec<[Operand; 3]> = SmallVec::new();
        jnz_operands.push(Operand::LabelRef {
            name: exit_label.clone(),
            addend: 0,
        });

        let jnz_inst = Instruction {
            mnemonic: Mnemonic::Jcc(Cond::NonZero),
            operands: jnz_operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
                    emission_order: 0,
        };

        self.emit_inst(jnz_id, jnz_inst);

        // Placeholder: emit body instructions.
        // Phase 7: actual body emission deferred.
        // After body, emit unconditional jump back to top_label.

        // Emit unconditional jump (jmp) to top_label (5 bytes: E9 XX XX XX XX)
        let jmp_id = self.derived_id(while_node_id, 4, 2);
        let mut jmp_operands: SmallVec<[Operand; 3]> = SmallVec::new();
        jmp_operands.push(Operand::LabelRef {
            name: top_label,
            addend: 0,
        });

        let jmp_inst = Instruction {
            mnemonic: Mnemonic::Jmp,
            operands: jmp_operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
                    emission_order: 0,
        };

        self.emit_inst(jmp_id, jmp_inst);

        // Register exit_label at final offset.
        self.state.register_label(exit_label.clone());

        // Push While context for break validation.
        self.loop_contexts.push((LoopContext::While, exit_label));
        // (Pop happens after body processing, deferred in full elaboration)
    }

    /// Phase 7 m1-008 (PA7-008): Emit infinite loop lowering for loop { ... } expressions.
    ///
    /// Infinite loops produce values via break. Lowers `loop { body; break value }` to:
    /// - top_label: [body]
    /// - jmp top (5 bytes: E9 fixup top)
    /// - exit_label: (break value returns via RAX)
    ///
    /// Structure: Loop has single child [body]. Tracks loop context for break validation.
    /// - loop { hlt } emits top: F4 ; E9 fixup top
    /// - loop { if cond { break 42 } } emits top_label, body, break-via-jmp, exit_label
    ///
    /// Validation:
    /// - break outside loop → T0524 ("break outside loop body")
    /// - break value in while context → T0525 ("break value in unit-typed loop")
    pub(crate) fn visit_loop(&mut self, loop_node_id: IrNodeId, arena: &IrArena) {
        let children = arena.children(loop_node_id);
        // PA-R17-012c: Loop nodes inside unsafe blocks have zero children (child transfer skipped).
        // Loop nodes in normal function bodies have children [body].
        if children.is_empty() {
            // This could be a Loop inside an unsafe block (child transfer skipped).
            // Do not emit any control flow instructions; the unsafe block will handle
            // the statements independently.
            return;
        }

        let _body_id = children[0];

        // Generate label names unique per loop node.
        let top_label = format!("loop_top_{}", loop_node_id.get());
        let exit_label = format!("loop_exit_{}", loop_node_id.get());

        // Register top_label at current offset.
        self.state.register_label(top_label.clone());

        // Placeholder: emit body instructions.
        // Phase 7: actual body emission deferred.
        // After body, emit unconditional jump back to top_label.

        // Emit unconditional jump (jmp) to top_label (5 bytes: E9 XX XX XX XX)
        let jmp_id = self.derived_id(loop_node_id, 4, 0);
        let mut jmp_operands: SmallVec<[Operand; 3]> = SmallVec::new();
        jmp_operands.push(Operand::LabelRef {
            name: top_label,
            addend: 0,
        });

        let jmp_inst = Instruction {
            mnemonic: Mnemonic::Jmp,
            operands: jmp_operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
                    emission_order: 0,
        };

        self.emit_inst(jmp_id, jmp_inst);

        // Register exit_label at final offset.
        self.state.register_label(exit_label.clone());

        // Push Loop context for break validation.
        self.loop_contexts.push((LoopContext::Loop, exit_label));
        // (Pop happens after body processing, deferred in full elaboration)
    }
}
