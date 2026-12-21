//! Scrutinee load + stack-form discriminant extraction.
//!
//! - `emit_scrutinee_load` (#1084): prepare RAX (+ the payload register for register-form)
//!   from a Var scrutinee; for stack-form, return the register holding its address (#1665).
//! - `visit_enum_discriminant` (PA-r17-008): extract the discriminant of
//!   an enum value; for register-form it is already in RAX, for stack-form
//!   we emit `mov rax, [rdi+0]`.

use paideia_as_ir::instruction::{Instruction, IntWidth, Mnemonic, Operand, RegId};
use paideia_as_ir::{abi, EnumLayout, IrArena, IrKind, IrNodeId, SmallVec, SymbolKind};

use crate::emit_walker::EmitWalker;

use super::diagnostics::{T_SHAPE_NOT_LOWERED, t0556_code, u1648_code, u1649_code, u1658_code};

/// A stack-form scrutinee: the register holding its address, and the module object it was
/// loaded from (`None` for the caller-pointer convention of IR fixtures).
pub(super) struct StackScrutinee {
    pub(super) base: RegId,
    symbol: Option<String>,
}

impl EmitWalker {
    /// #1084: Emit scrutinee load for match expressions.
    ///
    /// Register form: discriminant in RAX, payload in `payload_reg`. Stack form: returns where
    /// the module object's address is held, a register no binding read from the match on
    /// holds (#1665). `None` for register form or after a diagnostic.
    pub(super) fn emit_scrutinee_load(
        &mut self,
        match_id: IrNodeId,
        scrutinee_id: IrNodeId,
        layout: &EnumLayout,
        arena: &IrArena,
        payload_reg: RegId,
    ) -> Option<StackScrutinee> {
        debug_assert!(arena.int_match_scrutinee().get(match_id).is_none(),
            "int match reached enum path");

        let scrutinee_node = arena.get(scrutinee_id)?;

        // Only Var scrutinees are supported.
        if scrutinee_node.kind != IrKind::Var {
            self.push_typed_diag(
                t0556_code(),
                format!("unsupported scrutinee kind: {:?}", scrutinee_node.kind),
            );
            return None;
        }

        let stack_form = layout.size > 16;
        // #1133 compat: a test-fixture Var without a name loads nothing; its address is in RDI.
        let Some(name) = arena.binding_names().get(scrutinee_id).map(str::to_string) else {
            return stack_form.then_some(StackScrutinee { base: abi::RDI, symbol: None });
        };

        // Issue #1212: Try local bindings first (defensive consumer reorder).
        if let Some((src_reg, pair_payload)) = self.state.local_bindings.get_pair(&name) {
            // A `let` holds such an enum as a register pair and a call passes its first word,
            // so no register holds its address.
            if stack_form {
                self.push_typed_diag_at(T_SHAPE_NOT_LOWERED, scrutinee_node.span, format!(
                    "`{name}` is a local enum larger than 16 bytes; only a module object that large is matched"
                ));
                return None;
            }
            // Issue #1156 (Part 3): Skip self-move for discriminant register.
            if src_reg != abi::RAX {
                let mov_rax_id = self.alloc_synthetic_id();
                self.emit_mov_reg(mov_rax_id, abi::RAX, src_reg);
            }

            // #1154: the payload register is loaded when layout.payload_size > 0; a missing one is U1658.
            if layout.payload_size > 0 {
                if let Some(p) = pair_payload {
                    if p != payload_reg {
                        let load_rdx_id = self.alloc_synthetic_id();
                        self.emit_mov_reg(load_rdx_id, payload_reg, p);
                    }
                } else {
                    self.push_typed_diag(u1658_code(), format!(
                        "register-form enum local binding '{}' has no payload register; RDX would be stale",
                        name
                    ));
                }
            }
            return None;
        }

        // Fall back to module symbol.
        let is_object = arena.symbols().lookup_by_name(&name).is_some_and(|s| matches!(s.kind, SymbolKind::Object));
        if !is_object {
            if stack_form {
                self.push_typed_diag_at(T_SHAPE_NOT_LOWERED, scrutinee_node.span, format!(
                    "`{name}` is neither a binding nor a module object, so the match has no address to read"
                ));
            }
            return None;
        }
        if stack_form {
            let Some(base) = self.scrutinee_base_reg(match_id, payload_reg, arena) else {
                self.push_typed_diag(u1658_code(), format!(
                    "no register is free to hold the address of `{name}`: every candidate holds a binding read in the match"
                ));
                return None;
            };
            let scrutinee = StackScrutinee { base, symbol: Some(name) };
            self.emit_lea_scrutinee(&scrutinee);
            return Some(scrutinee);
        }

        // mov rax, [rip+name]; mov <payload_reg>, [rip+name+8] when there is a payload.
        let load_rax_id = self.alloc_synthetic_id();
        self.emit_mov_rip_sym(load_rax_id, abi::RAX, name.clone(), 0);
        if layout.payload_size > 0 {
            let load_rdx_id = self.alloc_synthetic_id();
            self.emit_mov_rip_sym(load_rdx_id, payload_reg, name, 8);
        }
        None
    }

    fn emit_lea_scrutinee(&mut self, scrutinee: &StackScrutinee) {
        let Some(name) = scrutinee.symbol.clone() else { return };
        let lea_id = self.alloc_synthetic_id();
        let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
        operands.push(Operand::Reg(scrutinee.base));
        operands.push(Operand::MemRipRelSym { name, addend: 0 });
        self.emit_inst(lea_id, Instruction {
            mnemonic: Mnemonic::Lea,
            operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
    }

    /// Reload the address and discriminant of a module stack-form scrutinee at an arm a failed
    /// guard may jump to: the guard's lowering is free to clobber both registers.
    pub(super) fn reload_stack_scrutinee(&mut self, scrutinee: &StackScrutinee) {
        if scrutinee.symbol.is_none() {
            return;
        }
        self.emit_lea_scrutinee(scrutinee);
        let disc_id = self.alloc_synthetic_id();
        let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
        operands.push(Operand::Reg(abi::RAX));
        operands.push(Operand::MemSib {
            base: scrutinee.base,
            index: None,
            scale: paideia_as_ir::instruction::Scale::X1,
            disp: 0,
        });
        self.emit_inst(disc_id, Instruction {
            mnemonic: Mnemonic::Mov,
            operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
    }

    fn emit_mov_reg(&mut self, id: IrNodeId, dest: RegId, src: RegId) {
        let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
        operands.push(Operand::Reg(dest));
        operands.push(Operand::Reg(src));
        self.emit_inst(id, Instruction {
            mnemonic: Mnemonic::Mov,
            operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
    }

    fn emit_mov_rip_sym(&mut self, id: IrNodeId, dest: RegId, name: String, addend: i32) {
        let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
        operands.push(Operand::Reg(dest));
        operands.push(Operand::MemRipRelSym { name, addend });
        self.emit_inst(id, Instruction {
            mnemonic: Mnemonic::MovSized { width: IntWidth::W64 },
            operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        });
    }

    /// The register the match stages a register-form payload in; U1658 when none is free.
    pub(super) fn match_payload_reg(&mut self, match_id: IrNodeId, scrutinee_id: IrNodeId, arena: &IrArena) -> Option<RegId> {
        let own = arena
            .binding_names()
            .get(scrutinee_id)
            .and_then(|name| self.state.local_bindings.get_pair(name))
            .and_then(|(_, payload)| payload);
        let reg = self.payload_stage_reg(match_id, own, arena);
        if reg.is_none() {
            self.push_typed_diag(
                u1658_code(),
                "no register is free to hold the match payload: RDX and every spare hold bindings".to_string(),
            );
        }
        reg
    }

    /// PA-r17-008: Emit enum discriminant extraction.
    ///
    /// Extracts the discriminant from an enum value. Handling differs by layout form:
    /// - Register form (size ≤ 16): discriminant already in RAX, no load needed.
    /// - Stack form (size > 16): emit `mov rax, [rdi+0]` to load discriminant.
    pub(crate) fn visit_enum_discriminant(&mut self, enum_disc_id: IrNodeId, arena: &IrArena) {
        let type_id = match arena.enum_disc_info().get(enum_disc_id) {
            Some(tid) => *tid,
            None => {
                self.push_typed_diag(u1648_code(), format!(
                    "EnumDiscriminant node {} has no EnumTypeId registered",
                    enum_disc_id.get()
                ));
                return;
            }
        };

        let layout = match self.state.enum_layout(type_id) {
            Some(l) => l,
            None => {
                self.push_typed_diag(u1649_code(), format!(
                    "No enum layout found for type {}",
                    type_id.0
                ));
                return;
            }
        };

        // Register form: discriminant already in RAX, no load needed.
        if layout.size <= 16 {
            return;
        }

        // Stack form: emit mov rax, [rdi+0] (3 bytes: 48 8B 07)
        let disc_load_id = self.derived_id(enum_disc_id, 10, 0);
        let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
        operands.push(Operand::Reg(abi::RAX)); // RAX
        operands.push(Operand::MemSib {
            base: abi::RDI, // RDI
            index: None,
            scale: paideia_as_ir::instruction::Scale::X1,
            disp: 0,
        });

        self.emit_inst(disc_load_id, Instruction {
            mnemonic: Mnemonic::Mov,
            operands,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
        emission_order: 0,
        });
    }
}
