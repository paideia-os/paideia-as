//! Scrutinee load + stack-form discriminant extraction.
//!
//! - `emit_scrutinee_load` (#1084): prepare RAX (+ the payload register for register-form,
//!   or RDI for stack-form) from a Var scrutinee before match dispatch or
//!   discriminant extraction.
//! - `visit_enum_discriminant` (PA-r17-008): extract the discriminant of
//!   an enum value; for register-form it is already in RAX, for stack-form
//!   we emit `mov rax, [rdi+0]`.
//!
//! Extracted verbatim from the pre-split `emit_enum_match.rs` (issue #1409).

use paideia_as_ir::instruction::{Instruction, IntWidth, Mnemonic, Operand, RegId};
use paideia_as_ir::{abi, EnumLayout, IrArena, IrKind, IrNodeId, SmallVec, SymbolKind};

use crate::emit_walker::EmitWalker;

use super::diagnostics::{t0556_code, u1648_code, u1649_code, u1658_code};

impl EmitWalker {
    /// #1084: Emit scrutinee load for match expressions.
    ///
    /// For Var scrutinees:
    /// - Module Object symbol: emit `mov rax, [rip+sym]` + optional
    ///   `mov <payload_reg>, [rip+sym+payload_offset]` for register-form enums.
    /// - Local binding: emit register-to-register moves.
    /// - Missing binding_names: silent no-op (#1133 compat for test-fixture Vars).
    /// - Non-Var: T0556 diagnostic.
    pub(super) fn emit_scrutinee_load(
        &mut self,
        _match_id: IrNodeId,
        scrutinee_id: IrNodeId,
        layout: &EnumLayout,
        arena: &IrArena,
        payload_reg: RegId,
    ) {
        debug_assert!(arena.int_match_scrutinee().get(_match_id).is_none(),
            "int match reached enum path");

        let scrutinee_node = match arena.get(scrutinee_id) {
            Some(n) => n,
            None => return,
        };

        // Only Var scrutinees are supported.
        if scrutinee_node.kind != IrKind::Var {
            self.push_typed_diag(
                t0556_code(),
                format!("unsupported scrutinee kind: {:?}", scrutinee_node.kind),
            );
            return;
        }

        // Get binding name from binding_names table.
        // Silent no-op if not found (#1133 compat: test-fixture Vars without binding_names).
        let name = match arena.binding_names().get(scrutinee_id) {
            Some(n) => n.to_string(),
            None => return,
        };

        // Issue #1212: Try local bindings first (defensive consumer reorder).
        if let Some((src_reg, pair_payload)) = self.state.local_bindings.get_pair(&name) {
            // Issue #1156 (Part 3): Skip self-move for discriminant register.
            // Emit mov rax, <src_reg> (skip if src_reg == RAX to avoid redundant mov rax, rax)
            if src_reg != abi::RAX {
                let mov_rax_id = self.alloc_synthetic_id();
                let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
                operands.push(Operand::Reg(abi::RAX));
                operands.push(Operand::Reg(src_reg));

                self.emit_inst(
                    mov_rax_id,
                    Instruction {
                        mnemonic: Mnemonic::Mov,
                        operands,
                        encoding_hint: None,
                        byte_offset_in_text: None,
                        mode: self.current_mode(),
                        emission_order: 0,
                    },
                );
            }

            // #1154: the payload register is loaded when layout.payload_size > 0; a missing one is U1658.
            if layout.payload_size > 0 {
                if let Some(p) = pair_payload {
                    if p != payload_reg {
                        let load_rdx_id = self.alloc_synthetic_id();
                        let mut rdx_operands: SmallVec<[Operand; 3]> = SmallVec::new();
                        rdx_operands.push(Operand::Reg(payload_reg));
                        rdx_operands.push(Operand::Reg(p));

                        self.emit_inst(
                            load_rdx_id,
                            Instruction {
                                mnemonic: Mnemonic::Mov,
                                operands: rdx_operands,
                                encoding_hint: None,
                                byte_offset_in_text: None,
                                mode: self.current_mode(),
                                emission_order: 0,
                            },
                        );
                    }
                } else {
                    self.push_typed_diag(u1658_code(), format!(
                        "register-form enum local binding '{}' has no payload register; RDX would be stale",
                        name
                    ));
                }
            }
            return;
        }

        // Fall back to module symbol.
        if let Some(symbol) = arena.symbols().lookup_by_name(&name)
            && matches!(symbol.kind, SymbolKind::Object) {
                // #1153: Stack-form enums (size > 16) — caller-pointer convention.
                // Consumers (visit_enum_discriminant, lower_pattern base_reg=RDI)
                // read `[rdi+offset]`; load the object's address into RDI.
                if layout.size > 16 {
                    let lea_rdi_id = self.alloc_synthetic_id();
                    let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
                    operands.push(Operand::Reg(abi::RDI));
                    operands.push(Operand::MemRipRelSym { name, addend: 0 });
                    self.emit_inst(lea_rdi_id, Instruction {
                        mnemonic: Mnemonic::Lea,
                        operands,
                        encoding_hint: None,
                        byte_offset_in_text: None,
                        mode: self.current_mode(),
                        emission_order: 0,
                    });
                    return;
                }

                // Emit mov rax, [rip+name+0]
                let load_rax_id = self.alloc_synthetic_id();
                let mut operands: SmallVec<[Operand; 3]> = SmallVec::new();
                operands.push(Operand::Reg(abi::RAX));
                operands.push(Operand::MemRipRelSym {
                    name: name.clone(),
                    addend: 0,
                });

                self.emit_inst(
                    load_rax_id,
                    Instruction {
                        mnemonic: Mnemonic::MovSized {
                            width: IntWidth::W64,
                        },
                        operands,
                        encoding_hint: None,
                        byte_offset_in_text: None,
                        mode: self.current_mode(),
                        emission_order: 0,
                    },
                );

                // If payload_size > 0, emit mov rdx, [rip+name+payload_offset]
                if layout.payload_size > 0 {
                    let load_rdx_id = self.alloc_synthetic_id();
                    let mut rdx_operands: SmallVec<[Operand; 3]> = SmallVec::new();
                    rdx_operands.push(Operand::Reg(payload_reg));
                    rdx_operands.push(Operand::MemRipRelSym {
                        name,
                        addend: 8,
                    });

                    self.emit_inst(
                        load_rdx_id,
                        Instruction {
                            mnemonic: Mnemonic::MovSized {
                                width: IntWidth::W64,
                            },
                            operands: rdx_operands,
                            encoding_hint: None,
                            byte_offset_in_text: None,
                            mode: self.current_mode(),
                            emission_order: 0,
                        },
                    );
                }
            }

        // Neither local nor module — silent no-op (compat).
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
