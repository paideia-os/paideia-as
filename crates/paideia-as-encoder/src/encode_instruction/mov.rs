//! Core MOV encoders: the width-parametric `encode_mov_sized`
//! (byte/word/dword generic path) and the address-form-directed
//! `encode_mov` (register/memory/immediate/RIP-relative, plus CR/DR
//! dispatch and 64-bit immediate short forms).
//!
//! Extracted from the former single-file `encode_instruction.rs`
//! (paideia-as#1400) without behavioural changes.

use super::*;

/// `Mnemonic::MovSized`: a move at an explicit width. Forms with a register
/// operand go through `sized_form` (which owns the byte-register REX rules);
/// `[mem], imm` forms through the per-width helpers.
pub(super) fn encode_mov_sized(
    inst: &Instruction,
    buf: &mut CodeBuffer,
    width: IntWidth,
) -> Result<EncodeOutput, EncodeError> {
    match inst.operands.as_slice() {
        operands if operands.iter().any(|op| matches!(op, Operand::Var { .. })) => {
            unreachable!("Operand::Var reached encoder — resolve_var_operands pass was skipped")
        }
        // `48 C7` imm32 or `48 B8` imm64, as the generic 64-bit move picks.
        [Operand::Reg(dst), Operand::Imm64(imm)] if width == IntWidth::W64 => {
            // Phase 15 m3-001: reject 64-bit destination in 32-bit mode
            if inst.mode == InstrMode::Mode32 {
                return Err(EncodeError::Unsupported("E0019: 64-bit destination in 32-bit mode"));
            }
            mov_reg64_imm64(buf, reg64_from(*dst)?, *imm as u64);
            Ok(EncodeOutput::new())
        }
        [Operand::Reg(_), _] | [_, Operand::Reg(_)] => encode_mov_sized_reg(inst, buf, width),
        // PA-R14-001 (#944): narrow-width store to memory [base + disp], imm
        [Operand::MemSib { base, index: None, disp, .. }, Operand::Imm64(imm)] => {
            let base_reg = reg64_from(*base)?;
            let disp32 = *disp;
            match width {
                IntWidth::W8 => mov_mem_base_disp_imm8(buf, base_reg, disp32, *imm as u8),
                IntWidth::W16 => mov_mem_base_disp_imm16(buf, base_reg, disp32, *imm as u16),
                IntWidth::W32 => mov_mem_base_disp_imm32(buf, base_reg, disp32, *imm as u32),
                IntWidth::W64 => {
                    if *imm < i32::MIN as i64 || *imm > i32::MAX as i64 {
                        return Err(EncodeError::Unsupported(
                            "mov_q [mem], imm64 requires imm ∈ i32 sign-ext range; use movabs r11, imm64 + mov [mem], r11",
                        ));
                    }
                    mov_mem_base_disp_imm32_sxt(buf, base_reg, disp32, *imm as i32);
                }
            }
            Ok(EncodeOutput::new())
        }
        // PA-R14-001 (#944): narrow-width store to memory [base + index*scale + disp], imm
        [Operand::MemSib { base, index: Some(idx), scale, disp }, Operand::Imm64(imm)] => {
            let base_reg = reg64_from(*base)?;
            let index_reg = reg64_from(*idx)?;
            let scale_bits = sib_scale_bits(*scale);
            let disp32 = *disp;
            match width {
                IntWidth::W8 => mov_mem_sib_disp_imm8(buf, base_reg, index_reg, scale_bits, disp32, *imm as u8),
                IntWidth::W16 => mov_mem_sib_disp_imm16(buf, base_reg, index_reg, scale_bits, disp32, *imm as u16),
                IntWidth::W32 => mov_mem_sib_disp_imm32(buf, base_reg, index_reg, scale_bits, disp32, *imm as u32),
                IntWidth::W64 => {
                    if *imm < i32::MIN as i64 || *imm > i32::MAX as i64 {
                        return Err(EncodeError::Unsupported(
                            "mov_q [mem], imm64 requires imm ∈ i32 sign-ext range; use movabs r11, imm64 + mov [mem], r11",
                        ));
                    }
                    mov_mem_sib_disp_imm32_sxt(buf, base_reg, index_reg, scale_bits, disp32, *imm as i32);
                }
            }
            Ok(EncodeOutput::new())
        }
        // PA-R16-007: mov [disp32], imm with width from MovSized mnemonic
        [Operand::MemDisp { disp }, Operand::Imm64(imm)] => {
            // For W64, the immediate must fit in i32 range (sign-extended)
            if width == IntWidth::W64 && (*imm < i32::MIN as i64 || *imm > i32::MAX as i64) {
                return Err(EncodeError::Unsupported(
                    "mov_q [disp32], imm64 requires imm ∈ i32 sign-ext range; use movabs r11, imm64 + mov [disp32], r11",
                ));
            }
            mov_mem_abs_disp32_imm(buf, width, *disp, *imm);
            Ok(EncodeOutput::new())
        }
        _ => Err(EncodeError::OperandShape {
            mnemonic: Mnemonic::MovSized { width },
        }),
    }
}

/// `MovSized` with a register operand: `B0+r`/`B8+r` imm, `88`/`89` store and
/// reg-reg, `8A`/`8B` load; memory is `[base + index*scale + disp]`, `[rip + …]` or `[disp32]`.
fn encode_mov_sized_reg(
    inst: &Instruction,
    buf: &mut CodeBuffer,
    width: IntWidth,
) -> Result<EncodeOutput, EncodeError> {
    let shape = || EncodeError::OperandShape { mnemonic: inst.mnemonic };
    let mem = |op: &Operand| match op {
        Operand::MemSib { .. } => rm_of(op, width),
        Operand::MemDisp { disp } => Ok(Rm::Abs(*disp)),
        _ => rip_of(op).ok_or_else(shape),
    };
    let byte = width == IntWidth::W8;
    let (store, load) = if byte { (0x88, 0x8A) } else { (0x89, 0x8B) };
    let mut out = Out::new(buf, width, inst.mode);
    match inst.operands.as_slice() {
        [Operand::Reg(dst), Operand::Imm64(imm)] => {
            let len = match width {
                IntWidth::W8 => 1,
                IntWidth::W16 => 2,
                IntWidth::W32 => 4,
                IntWidth::W64 => return Err(shape()),
            };
            let imm = (*imm as u64).to_le_bytes();
            out.emit_plus_r(if byte { 0xB0 } else { 0xB8 }, gpr(*dst, width)?, &imm[..len])?;
        }
        [Operand::Reg(dst), Operand::Reg(src)] => {
            out.emit(&[store], RegField::Reg(gpr(*src, width)?), &Rm::Reg(gpr(*dst, width)?), &[])?;
        }
        [Operand::Reg(dst), m] => out.emit(&[load], RegField::Reg(gpr(*dst, width)?), &mem(m)?, &[])?,
        [m, Operand::Reg(src)] => out.emit(&[store], RegField::Reg(gpr(*src, width)?), &mem(m)?, &[])?,
        _ => return Err(shape()),
    }
    Ok(out.output)
}


pub(super) fn encode_mov(inst: &Instruction, buf: &mut CodeBuffer) -> Result<EncodeOutput, EncodeError> {
    // Phase 6, m1-002 & m1-003: Classify MOV operands and dispatch to specialized encoders.
    let dispatch_kind = classify(inst);

    // Route CR moves through encode_mov_cr_dispatcher.
    match dispatch_kind {
        DispatchKind::MovToCr => {
            return encode_mov_cr_dispatcher(inst, buf, true);
        }
        DispatchKind::MovFromCr => {
            return encode_mov_cr_dispatcher(inst, buf, false);
        }
        // Phase 6, m1-003: Route DR moves through encode_mov_dr_dispatcher.
        DispatchKind::MovToDr => {
            return encode_mov_dr_dispatcher(inst, buf, true);
        }
        DispatchKind::MovFromDr => {
            return encode_mov_dr_dispatcher(inst, buf, false);
        }
        // All other dispatch kinds (MovGeneric, Generic) fall through to the rest of this function.
        _ => {}
    }

    // Phase 15 m5-002: Handle segment register MOV (mov sreg, r16).
    // Opcode: 8E /r (no REX prefix)
    if let [Operand::SegReg(sreg), Operand::Reg(src)] = inst.operands.as_slice() {
        let sreg_id = sreg.id();
        let src_reg = reg64_from(*src)?;
        mov_sreg_reg16(buf, sreg_id, src_reg);
        return Ok(EncodeOutput::new());
    }

    // Phase 15 m3-001: Mode32 dispatch for mov r32, imm32 and mov r32, r32
    if inst.mode == InstrMode::Mode32 {
        match inst.operands.as_slice() {
            [Operand::Reg(dst), Operand::Imm64(imm)] => {
                let imm_u = *imm as u64;
                let fits_u32 = imm_u <= u32::MAX as u64;
                let fits_i32 = *imm >= i32::MIN as i64 && *imm <= i32::MAX as i64;
                if !(fits_u32 || fits_i32) {
                    return Err(EncodeError::Unsupported(
                        "E0019: 64-bit immediate in 32-bit mode",
                    ));
                }
                mov_reg32_imm32(buf, reg64_from(*dst)?, imm_u as u32);
                return Ok(EncodeOutput::new());
            }
            [Operand::Reg(dst), Operand::Reg(src)] => {
                mov_reg32_reg32(buf, reg64_from(*dst)?, reg64_from(*src)?);
                return Ok(EncodeOutput::new());
            }
            // Phase 15 m3-002: mov r32, [abs32]
            [Operand::Reg(dst), Operand::SymbolRef { name, addend }] => {
                let byte_offset = mov_reg32_mem_abs32(buf, reg64_from(*dst)?);

                let mut output = EncodeOutput::new();
                output.add_reloc(RelocSite {
                    byte_offset,
                    symbol: name.clone(),
                    kind: RelocKind::Abs32,
                    addend: *addend,
                });
                return Ok(output);
            }
            // Phase 15 m3-002: mov [abs32], r32
            [Operand::SymbolRef { name, addend }, Operand::Reg(src)] => {
                let byte_offset = mov_mem_abs32_reg32(buf, reg64_from(*src)?);

                let mut output = EncodeOutput::new();
                output.add_reloc(RelocSite {
                    byte_offset,
                    symbol: name.clone(),
                    kind: RelocKind::Abs32,
                    addend: *addend,
                });
                return Ok(output);
            }
            // Phase 15 m3-003: mov [abs32], imm32
            [Operand::SymbolRef { name, addend }, Operand::Imm64(imm)] => {
                let imm_i = *imm;
                let fits_u32 = (*imm as u64) <= u32::MAX as u64;
                let fits_i32 = (i32::MIN as i64..=i32::MAX as i64).contains(&imm_i);
                if !(fits_u32 || fits_i32) {
                    return Err(EncodeError::Unsupported(
                        "E0019: mov [abs32], imm: immediate exceeds 32 bits",
                    ));
                }
                let byte_offset = mov_mem_abs32_imm32(buf, *imm as u32);
                let mut output = EncodeOutput::new();
                output.add_reloc(RelocSite {
                    byte_offset,
                    symbol: name.clone(),
                    kind: RelocKind::Abs32,
                    addend: *addend,
                });
                return Ok(output);
            }
            _ => {} // fall through
        }
    }

    // Phase 15 m3-003: Mode64 diagnostic for mov [abs], imm
    if inst.mode == InstrMode::Mode64
        && let [Operand::SymbolRef { .. }, Operand::Imm64(_)] = inst.operands.as_slice() {
            return Err(EncodeError::Unsupported(
                "mov [abs], imm not encodable in 64-bit mode without register base; \
                 use mov rax, sym; mov [rax], imm",
            ));
        }

    match inst.operands.as_slice() {
        [Operand::Reg(dest), Operand::Reg(src)] => {
            // mov r64, r64 → 48 89 <ModR/M>
            mov_reg64_reg64(buf, reg64_from(*dest)?, reg64_from(*src)?);
            Ok(EncodeOutput::new())
        }
        [Operand::Reg(dest), Operand::Imm64(imm)] => {
            // Emit 7-byte C7 imm32 form when value fits sign-extended i32.
            // The C7 /0 instruction (REX.W C7 C0+rd imm32) sign-extends imm32 into r64,
            // which is architecturally identical to B8+imm64 for in-range values.
            // This saves 3 bytes per mov on common hot paths (e.g. per-arg call marshalling,
            // small syscall args, enum discriminants). Value -1_i64 correctly encodes
            // as 48 C7 C0 FF FF FF FF (sign-extends to 0xFFFFFFFFFFFFFFFF).
            if *imm >= i32::MIN as i64 && *imm <= i32::MAX as i64 {
                mov_reg64_imm32(buf, reg64_from(*dest)?, *imm as i32);
            } else {
                mov_reg64_imm64(buf, reg64_from(*dest)?, *imm as u64);
            }
            Ok(EncodeOutput::new())
        }
        [
            Operand::Reg(dest),
            Operand::MemSib {
                base,
                index: Some(index),
                scale,
                disp: 0,
            },
        ] => {
            // mov r64, [base + index * scale] — delegate to general SIB handler
            // (emit_indexed_load was designed for mixed widths and confused scale with operand width)
            let scale_bits = match scale {
                Scale::X1 => 0,
                Scale::X2 => 1,
                Scale::X4 => 2,
                Scale::X8 => 3,
            };
            mov_reg64_mem_sib_disp(
                buf,
                reg64_from(*dest)?,
                reg64_from(*base)?,
                reg64_from(*index)?,
                scale_bits,
                0,
            );
            Ok(EncodeOutput::new())
        }
        [
            Operand::Reg(dest),
            Operand::MemSib {
                base,
                index: None,
                scale: Scale::X1,
                disp,
            },
        ] => {
            // mov r64, [base + disp] — Phase 8 m5-002: general memory operand form
            mov_reg64_mem_reg64_disp(buf, reg64_from(*dest)?, reg64_from(*base)?, *disp);
            Ok(EncodeOutput::new())
        }
        [
            Operand::MemSib {
                base,
                index: None,
                scale: Scale::X1,
                disp,
            },
            Operand::Reg(src),
        ] => {
            // mov [base + disp], r64 — Phase 8 m5-002: general memory operand form
            mov_mem_reg64_disp_reg64(buf, reg64_from(*base)?, *disp, reg64_from(*src)?);
            Ok(EncodeOutput::new())
        }
        [
            Operand::Reg(dest),
            Operand::MemSib {
                base,
                index: Some(index),
                scale,
                disp,
            },
        ] => {
            // mov r64, [base + index*scale + disp] — Phase 9 m1-003: SIB with displacement
            let scale_bits = match scale {
                Scale::X1 => 0,
                Scale::X2 => 1,
                Scale::X4 => 2,
                Scale::X8 => 3,
            };
            mov_reg64_mem_sib_disp(
                buf,
                reg64_from(*dest)?,
                reg64_from(*base)?,
                reg64_from(*index)?,
                scale_bits,
                *disp,
            );
            Ok(EncodeOutput::new())
        }
        [
            Operand::MemSib {
                base,
                index: Some(index),
                scale,
                disp,
            },
            Operand::Reg(src),
        ] => {
            // mov [base + index*scale + disp], r64 — Phase 9 m1-003: SIB with displacement
            let scale_bits = match scale {
                Scale::X1 => 0,
                Scale::X2 => 1,
                Scale::X4 => 2,
                Scale::X8 => 3,
            };
            mov_mem_sib_disp_reg64(
                buf,
                reg64_from(*base)?,
                reg64_from(*index)?,
                scale_bits,
                *disp,
                reg64_from(*src)?,
            );
            Ok(EncodeOutput::new())
        }
        // Fix #1240: mov [base + disp], imm64 (no index, just base + displacement).
        // #1526 (PAS-DEBT-B4-004): when imm exceeds i32 sign-ext range, lower to
        // `movabs r11, imm64; mov [base+disp], r11` (SDM Vol 2A: `MOV r64, imm64`
        // opcode `REX.W B8+rd io` — the only x86 form that carries a true imm64 —
        // followed by `MOV r/m64, r64` opcode `REX.W 89 /r`). R11 is the
        // caller-saved scratch documented across the emitter for this lowering
        // (see also emit_store_record.rs record-field stores).
        [
            Operand::MemSib {
                base,
                index: None,
                scale: Scale::X1,
                disp,
            },
            Operand::Imm64(imm),
        ] => {
            let base_reg = reg64_from(*base)?;
            let disp32 = *disp;
            if *imm >= i32::MIN as i64 && *imm <= i32::MAX as i64 {
                // Compact form: C7 /0 id (sign-extends to r/m64).
                mov_mem_base_disp_imm32_sxt(buf, base_reg, disp32, *imm as i32);
            } else {
                // Two-instruction lowering; total 10 + N bytes.
                // #1526 R11 clobber guard (mirrors imm64_expand.rs U1615): the
                // lowering writes imm into r11 BEFORE dereferencing base_reg,
                // so if the address itself is r11 we would read a corrupted
                // pointer. Reject so the elaborator can surface a diagnostic
                // rather than emitting a silent miscompile.
                if base_reg == Reg64::R11 {
                    return Err(EncodeError::Unsupported(
                        "mov [r11 + disp], imm64 (out-of-i32-range): scratch-reg r11 collision — pick a different base register",
                    ));
                }
                debug_assert!(crate::stages_imm_via_r11(inst));
                mov_reg64_imm64(buf, Reg64::R11, *imm as u64);
                mov_mem_reg64_disp_reg64(buf, base_reg, disp32, Reg64::R11);
            }
            Ok(EncodeOutput::new())
        }
        // Fix #1240: mov [base + index*scale + disp], imm64 (SIB with index + displacement).
        // #1526: mirror the true-imm64 lowering for the SIB-indexed form.
        [
            Operand::MemSib {
                base,
                index: Some(idx),
                scale,
                disp,
            },
            Operand::Imm64(imm),
        ] => {
            let base_reg = reg64_from(*base)?;
            let index_reg = reg64_from(*idx)?;
            let scale_bits = match scale {
                Scale::X1 => 0,
                Scale::X2 => 1,
                Scale::X4 => 2,
                Scale::X8 => 3,
            };
            let disp32 = *disp;
            if *imm >= i32::MIN as i64 && *imm <= i32::MAX as i64 {
                mov_mem_sib_disp_imm32_sxt(buf, base_reg, index_reg, scale_bits, disp32, *imm as i32);
            } else {
                // #1526 R11 clobber guard — see base-only arm above. Both
                // base and index feed the address computation, so either
                // being r11 is a silent-miscompile hazard.
                if base_reg == Reg64::R11 || index_reg == Reg64::R11 {
                    return Err(EncodeError::Unsupported(
                        "mov [r11 or ...+r11*s + disp], imm64 (out-of-i32-range): scratch-reg r11 collision — pick a different base/index register",
                    ));
                }
                debug_assert!(crate::stages_imm_via_r11(inst));
                mov_reg64_imm64(buf, Reg64::R11, *imm as u64);
                mov_mem_sib_disp_reg64(buf, base_reg, index_reg, scale_bits, disp32, Reg64::R11);
            }
            Ok(EncodeOutput::new())
        }
        // Fix #1240: mov [rip + sym], imm64 (RIP-relative memory with symbol)
        [Operand::MemRipRelSym { name, addend }, Operand::Imm64(imm)] => {
            // mov [rip + sym], imm — W64 form via RIP-relative addressing
            // Emits: 48 C7 05 <disp32_placeholder> <imm32>
            if *imm < i32::MIN as i64 || *imm > i32::MAX as i64 {
                return Err(EncodeError::Unsupported(
                    "mov_q [mem], imm64 requires imm ∈ i32 sign-ext range; use movabs r11, imm64 + mov [mem], r11",
                ));
            }
            // REX.W prefix (0x48), opcode (0xC7), ModR/M with rip-relative form (0x05)
            buf.bytes.push(0x48);
            buf.bytes.push(0xC7);
            buf.bytes.push(0x05);
            buf.bytes.extend(imm.to_le_bytes()[0..4].iter());
            buf.bytes.extend([0, 0, 0, 0]); // placeholder disp32

            let mut output = EncodeOutput::new();
            output.add_reloc(RelocSite {
                byte_offset: 3, // disp32 starts at byte +3 (instruction-local)
                symbol: name.clone(),
                kind: RelocKind::PcRel32,
                addend: addend.wrapping_add(PC32_FIELD_BIAS),
            });
            Ok(output)
        }
        // PA-R16-007: mov reg, [disp32] and related absolute-address forms
        [Operand::Reg(dest), Operand::MemDisp { disp }] => {
            // mov reg, [disp32] — delegate to absolute-form encoder
            // Width is determined by the register size (default W64 for r64)
            let dest_reg = reg64_from(*dest)?;
            let width = if let Mnemonic::MovSized { width } = inst.mnemonic {
                width
            } else {
                // Plain Mov defaults to W64
                IntWidth::W64
            };
            mov_reg_mem_abs_disp32(buf, width, dest_reg, *disp);
            Ok(EncodeOutput::new())
        }
        [Operand::MemDisp { disp }, Operand::Reg(src)] => {
            // mov [disp32], reg — delegate to absolute-form encoder
            // Width is determined by the register size (default W64 for r64)
            let src_reg = reg64_from(*src)?;
            let width = if let Mnemonic::MovSized { width } = inst.mnemonic {
                width
            } else {
                // Plain Mov defaults to W64
                IntWidth::W64
            };
            mov_mem_abs_disp32_reg(buf, width, *disp, src_reg);
            Ok(EncodeOutput::new())
        }
        [Operand::MemDisp { disp }, Operand::Imm64(imm)] => {
            // mov [disp32], imm — delegate to absolute-form encoder
            // Width must come from MovSized mnemonic; if plain Mov, default W64
            let width = if let Mnemonic::MovSized { width } = inst.mnemonic {
                width
            } else {
                // Plain Mov with immediate defaults to W64
                IntWidth::W64
            };
            mov_mem_abs_disp32_imm(buf, width, *disp, *imm);
            Ok(EncodeOutput::new())
        }
        [Operand::Reg(dest), Operand::SymbolRef { name, addend }] => {
            // mov r64, [symbol + addend] → 48 8B /r [rip-relative ModR/M] [disp32_placeholder]
            let dest_id = reg64_from(*dest)? as u8;
            let rex_byte = rex(true, (dest_id >> 3) != 0, false, false);

            buf.bytes.push(rex_byte);
            buf.bytes.push(0x8B); // mov r64, r/m64 opcode

            // RIP-relative addressing: mod=00, r/m=5
            buf.bytes.push(0x05 | ((dest_id & 7) << 3)); // ModR/M with rip-relative form

            buf.bytes.extend([0, 0, 0, 0]); // placeholder disp32

            let mut output = EncodeOutput::new();
            output.add_reloc(RelocSite {
                byte_offset: 3, // disp32 starts at byte +3 of the mov instruction (instruction-local); translator adds offset_before
                symbol: name.clone(),
                kind: RelocKind::PcRel32,
                addend: addend.wrapping_add(PC32_FIELD_BIAS),
            });
            Ok(output)
        }
        [Operand::SymbolRef { name, addend }, Operand::Reg(src)] => {
            // PA10-006w: mov [symbol + addend], r64 → 48 89 /r [rip-relative ModR/M] [disp32_placeholder]
            // Symmetric to the load form above; opcode 0x8B → 0x89 for store; REX.R still applies
            // to the register operand (now the source). ModR/M mod=00, rm=5 (rip-relative),
            // reg field = src<2:0>. Emits R_X86_64_PC32 with addend biased by -4 per SysV AMD64 ABI.
            let src_id = reg64_from(*src)? as u8;
            let rex_byte = rex(true, (src_id >> 3) != 0, false, false);

            buf.bytes.push(rex_byte);
            buf.bytes.push(0x89); // mov r/m64, r64 opcode
            buf.bytes.push(0x05 | ((src_id & 7) << 3)); // ModR/M with rip-relative form
            buf.bytes.extend([0, 0, 0, 0]); // placeholder disp32

            let mut output = EncodeOutput::new();
            output.add_reloc(RelocSite {
                byte_offset: 3,
                symbol: name.clone(),
                kind: RelocKind::PcRel32,
                addend: addend.wrapping_add(PC32_FIELD_BIAS),
            });
            Ok(output)
        }
        // PA-R13-003: Parallel MemRipRelSym form for mov r64, [rip + sym + addend]
        [Operand::Reg(dest), Operand::MemRipRelSym { name, addend }] => {
            // Identical encoding to SymbolRef form: 48 8B /r [rip-relative ModR/M] [disp32_placeholder]
            let dest_id = reg64_from(*dest)? as u8;
            let rex_byte = rex(true, (dest_id >> 3) != 0, false, false);

            buf.bytes.push(rex_byte);
            buf.bytes.push(0x8B); // mov r64, r/m64 opcode
            buf.bytes.push(0x05 | ((dest_id & 7) << 3)); // ModR/M with rip-relative form
            buf.bytes.extend([0, 0, 0, 0]); // placeholder disp32

            let mut output = EncodeOutput::new();
            output.add_reloc(RelocSite {
                byte_offset: 3,
                symbol: name.clone(),
                kind: RelocKind::PcRel32,
                addend: addend.wrapping_add(PC32_FIELD_BIAS),
            });
            Ok(output)
        }
        // PA-R13-003: Parallel MemRipRelSym form for mov [rip + sym + addend], r64
        [Operand::MemRipRelSym { name, addend }, Operand::Reg(src)] => {
            // Identical encoding to SymbolRef store form: 48 89 /r [rip-relative ModR/M] [disp32_placeholder]
            let src_id = reg64_from(*src)? as u8;
            let rex_byte = rex(true, (src_id >> 3) != 0, false, false);

            buf.bytes.push(rex_byte);
            buf.bytes.push(0x89); // mov r/m64, r64 opcode
            buf.bytes.push(0x05 | ((src_id & 7) << 3)); // ModR/M with rip-relative form
            buf.bytes.extend([0, 0, 0, 0]); // placeholder disp32

            let mut output = EncodeOutput::new();
            output.add_reloc(RelocSite {
                byte_offset: 3,
                symbol: name.clone(),
                kind: RelocKind::PcRel32,
                addend: addend.wrapping_add(PC32_FIELD_BIAS),
            });
            Ok(output)
        }
        operands if operands.iter().any(|op| matches!(op, Operand::Var { .. })) => {
            unreachable!("Operand::Var reached encoder — resolve_var_operands pass was skipped")
        }
        _ => Err(EncodeError::Unsupported(
            "unsupported mov operand shape; check operand types and addressing modes",
        )),
    }
}
