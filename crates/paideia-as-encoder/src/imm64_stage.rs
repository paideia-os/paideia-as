//! Shared imm64 auto-staging helper (paideia-as#1548 / PAS-DEBT-B4-005).
//!
//! Several arithmetic / bitwise mnemonics — `cmp`, `and`, `or`, `xor`,
//! `add`, `sub` — have no `r/m64, imm64` form on x86_64. The largest
//! immediate the ISA carries for these is imm32, and it is
//! sign-extended into the 64-bit destination. When a caller passes a
//! true imm64 that does not round-trip through i32, the encoder cannot
//! emit a single instruction; it must lower to a two-instruction
//! sequence via a scratch register:
//!
//! ```text
//! movabs r11, imm64        ; REX.W B8+rd io — the only x86 form
//! <op>   r/m64, r11        ; existing reg-reg encoder
//! ```
//!
//! This mirrors the `mov [mem], imm64` auto-staging introduced in
//! paideia-as#1526 (PAS-DEBT-B4-004) for the store shape. R11 is the
//! reserved caller-saved scratch register documented across the
//! emitter (see also `emit_store_record.rs`, `mov::encode_mov` MemSib
//! arms, and `imm64_expand.rs` U1615).
//!
//! Call `stage_imm64_r11` right before the reg-reg fallback: on
//! success it emits `movabs r11, imm64` and returns `Reg64::R11` for
//! the caller to feed into its reg-reg encoder. On R11 collision (the
//! operand register IS r11 — the movabs would clobber the very value
//! the following instruction reads) it returns
//! `EncodeError::Unsupported(collision_msg)` so the elaborator can
//! surface a diagnostic rather than a silent miscompile.
//!
//! The imm-fits-in-i32 short-form decision is left to each caller —
//! this helper fires only for the true-imm64 arm.

use crate::encode::{mov_reg64_imm64, CodeBuffer, Reg64};
use crate::encode_instruction::EncodeError;
use paideia_as_ir::{InstrMode, Instruction, IntWidth, Mnemonic, Operand, RegId, Scale};

/// Whether encoding `inst` writes r11 as hidden scratch (`movabs r11, imm64` before the op).
/// The single source of truth for the r11-liveness check in `paideia-as`; every
/// staging arm debug-asserts it, and `predicate_matches_encoder` cross-checks the bytes.
pub fn stages_imm_via_r11(inst: &Instruction) -> bool {
    const R11: RegId = RegId(11);
    let gpr = |r: &RegId| r.0 < 16 && *r != R11;
    let wide = |imm: i64| imm != i64::from(imm as i32);
    // The encoder emits a segment prefix, then encodes the inner operand.
    let ops: Vec<&Operand> = inst
        .operands
        .iter()
        .map(|op| if let Operand::MemSeg { inner, .. } = op { &**inner } else { op })
        .collect();
    match (&inst.mnemonic, ops.as_slice()) {
        (
            Mnemonic::Add | Mnemonic::Sub | Mnemonic::Cmp | Mnemonic::CmpSized { width: IntWidth::W64 } | Mnemonic::Xor,
            [Operand::Reg(d), Operand::Imm64(imm)],
        ) => gpr(d) && wide(*imm),
        // `and r, 0xFFFFFFFF` has a scratch-free form.
        (Mnemonic::And, [Operand::Reg(d), Operand::Imm64(imm)]) => gpr(d) && wide(*imm) && *imm != 0xFFFF_FFFF,
        (Mnemonic::Or, [Operand::Reg(d), Operand::Imm64(imm)]) => {
            inst.mode != InstrMode::Mode32 && gpr(d) && wide(*imm)
        }
        (Mnemonic::Mov, [Operand::MemSib { base, index: None, scale: Scale::X1, .. }, Operand::Imm64(imm)]) => {
            gpr(base) && wide(*imm)
        }
        (Mnemonic::Mov, [Operand::MemSib { base, index: Some(index), .. }, Operand::Imm64(imm)]) => {
            gpr(base) && gpr(index) && wide(*imm)
        }
        _ => false,
    }
}

/// Emit `movabs r11, imm64` and return R11 as the scratch source
/// register, unless the caller's operand register IS r11 (in which
/// case the movabs would clobber it before the following instruction
/// could consume it). On collision the returned error carries the
/// caller-supplied `collision_msg` so diagnostics stay mnemonic-specific.
///
/// Callers should follow a successful call with the reg-reg encoding
/// form for their mnemonic, passing the returned `Reg64::R11` as the
/// source operand:
///
/// ```ignore
/// let src = stage_imm64_r11(inst, buf, dst_reg, imm as u64,
///     "and r11, imm64: scratch-reg r11 collision — pick a different destination register")?;
/// and_reg64_reg64(buf, dst_reg, src);
/// ```
#[inline]
pub(crate) fn stage_imm64_r11(
    inst: &Instruction,
    buf: &mut CodeBuffer,
    operand_reg: Reg64,
    imm: u64,
    collision_msg: &'static str,
) -> Result<Reg64, EncodeError> {
    if operand_reg == Reg64::R11 {
        return Err(EncodeError::Unsupported(collision_msg));
    }
    debug_assert!(stages_imm_via_r11(inst), "stages_imm_via_r11 misses {inst:?}");
    mov_reg64_imm64(buf, Reg64::R11, imm);
    Ok(Reg64::R11)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode_instruction::{encode_instruction, EncodeStats};
    use paideia_as_ir::SegPrefix;

    fn inst(mnemonic: Mnemonic, operands: Vec<Operand>, mode: InstrMode) -> Instruction {
        Instruction {
            mnemonic,
            operands: operands.into_iter().collect(),
            encoding_hint: None,
            byte_offset_in_text: None,
            mode,
            emission_order: 0,
        }
    }

    fn dummy() -> Instruction {
        inst(Mnemonic::Add, vec![Operand::Reg(RegId(0)), Operand::Imm64(0x1122_3344_5566_7788)], InstrMode::Mode64)
    }

    /// The predicate is true exactly when the encoded bytes open with `movabs r11, imm64`.
    #[test]
    fn predicate_matches_encoder() {
        let mem = Operand::MemSib { base: RegId(0), index: None, scale: Scale::X1, disp: 8 };
        let dests = [
            Operand::Reg(RegId(1)),
            Operand::Reg(RegId(11)),
            mem.clone(),
            Operand::MemSib { base: RegId(0), index: Some(RegId(3)), scale: Scale::X8, disp: 8 },
            Operand::MemSib { base: RegId(11), index: None, scale: Scale::X1, disp: 0 },
            Operand::MemSeg { seg: SegPrefix::Gs, inner: Box::new(mem) },
        ];
        let imms = [0, 0x7F, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 1 << 32, -1, i64::MIN];
        let mnemonics = [
            Mnemonic::Add,
            Mnemonic::Sub,
            Mnemonic::Cmp,
            Mnemonic::CmpSized { width: IntWidth::W64 },
            Mnemonic::CmpSized { width: IntWidth::W32 },
            Mnemonic::And,
            Mnemonic::Or,
            Mnemonic::Xor,
            Mnemonic::Mov,
            Mnemonic::MovSized { width: IntWidth::W64 },
            Mnemonic::Test,
            Mnemonic::Imul,
            Mnemonic::AluSized { op: paideia_as_ir::AluOp::And, width: IntWidth::W32 },
            Mnemonic::AluSized { op: paideia_as_ir::AluOp::Add, width: IntWidth::W32 },
        ];
        let mut staged_seen = 0;
        for mnemonic in mnemonics {
            for dest in &dests {
                // `mov r11, imm64` is itself `49 BB`; it is a user def, not staging.
                if matches!(mnemonic, Mnemonic::Mov | Mnemonic::MovSized { .. }) && matches!(dest, Operand::Reg(_)) {
                    continue;
                }
                for imm in imms {
                    for mode in [InstrMode::Mode64, InstrMode::Mode32] {
                        let i = inst(mnemonic, vec![dest.clone(), Operand::Imm64(imm)], mode);
                        let mut buf = CodeBuffer::new();
                        let ok = encode_instruction(&i, &mut buf, &mut EncodeStats::new()).is_ok();
                        let body = buf.bytes.strip_prefix(&[0x65]).unwrap_or(&buf.bytes);
                        let staged = ok && body.starts_with(&[0x49, 0xBB]);
                        staged_seen += usize::from(staged);
                        assert_eq!(stages_imm_via_r11(&i), staged, "{i:?} -> {:02X?}", buf.bytes);
                    }
                }
            }
        }
        assert!(staged_seen > 0);
    }

    #[test]
    fn stage_imm64_r11_emits_movabs_and_returns_r11_for_non_r11_dst() {
        let mut buf = CodeBuffer::new();
        let scratch = stage_imm64_r11(&dummy(), &mut buf, Reg64::Rax, 0x1122_3344_5566_7788, "oops")
            .expect("non-r11 dst must succeed");
        assert_eq!(scratch, Reg64::R11);
        // movabs r11, 0x1122334455667788 → 49 BB 88 77 66 55 44 33 22 11
        assert_eq!(
            buf.bytes,
            vec![0x49, 0xBB, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
        );
    }

    #[test]
    fn stage_imm64_r11_rejects_r11_collision() {
        let mut buf = CodeBuffer::new();
        let err = stage_imm64_r11(&dummy(), &mut buf, Reg64::R11, 0xdead_beef_cafe_babe, "r11-collision");
        match err {
            Err(EncodeError::Unsupported(msg)) => assert_eq!(msg, "r11-collision"),
            other => panic!("expected Unsupported r11-collision, got {other:?}"),
        }
        // No bytes must have been written on the failure path.
        assert!(buf.bytes.is_empty());
    }
}
