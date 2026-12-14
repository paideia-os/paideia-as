//! `Mnemonic::AluSized`: add/sub/and/or/xor, test, imul, inc/dec/not and shl/shr/sar
//! at 8/16/32 bits. Form selection follows GNU as so the differential test
//! (`crates/paideia-as/tests/narrow_alu_gas.rs`) can demand byte equality.

use super::*;
use paideia_as_ir::AluOp;

/// A general-purpose register as named at `width`.
#[derive(Clone, Copy)]
struct Gpr {
    /// 0..=15, the ModR/M number before REX extension.
    num: u8,
    /// spl/bpl/sil/dil: addressable only with a REX prefix.
    needs_rex: bool,
    /// ah/ch/dh/bh: addressable only without one.
    high8: bool,
}

fn gpr(id: RegId, width: IntWidth) -> Result<Gpr, EncodeError> {
    match (width, id.0) {
        (IntWidth::W8, 4..=7) => Ok(Gpr { num: id.0, needs_rex: false, high8: true }),
        (IntWidth::W8, 33..=36) => Ok(Gpr { num: id.0 - 29, needs_rex: true, high8: false }),
        (_, 0..=15) => Ok(Gpr { num: id.0, needs_rex: false, high8: false }),
        _ => Err(EncodeError::InvalidOperand("narrow ALU operand is not a general-purpose register")),
    }
}

enum Rm {
    Reg(Gpr),
    Mem { base: u8, index: Option<u8>, scale: u8, disp: i32 },
}

fn rm_of(op: &Operand, width: IntWidth) -> Result<Rm, EncodeError> {
    match op {
        Operand::Reg(r) => Ok(Rm::Reg(gpr(*r, width)?)),
        Operand::MemSib { base, index, scale, disp } => {
            if base.0 > 15 || index.is_some_and(|i| i.0 > 15) {
                return Err(EncodeError::InvalidOperand("memory operand needs 64-bit GPR base/index"));
            }
            if *index == Some(RegId(4)) {
                return Err(EncodeError::InvalidOperand("rsp cannot be a SIB index"));
            }
            Ok(Rm::Mem { base: base.0, index: index.map(|i| i.0), scale: sib_scale_bits(*scale), disp: *disp })
        }
        _ => Err(EncodeError::Unsupported("narrow ALU operand must be a register or [base + index*scale + disp]")),
    }
}

/// ModR/M.reg: a register operand or an opcode extension (`/digit`).
#[derive(Clone, Copy)]
enum RegField {
    Reg(Gpr),
    Ext(u8),
}

/// Output sink for one narrow instruction.
struct Out<'a> {
    buf: &'a mut CodeBuffer,
    width: IntWidth,
    mode: InstrMode,
}

impl Out<'_> {
    fn prefix_66(&mut self) {
        if self.width == IntWidth::W16 {
            self.buf.bytes.push(0x66);
        }
    }

    /// `[66] [REX] opcode ModR/M [SIB] [disp] [imm]`, never REX.W.
    fn emit(&mut self, opcode: &[u8], reg: RegField, rm: &Rm, imm: &[u8]) -> Result<(), EncodeError> {
        let (reg_num, reg_gpr) = match reg {
            RegField::Reg(g) => (g.num, Some(g)),
            RegField::Ext(d) => (d, None),
        };
        let (x, b, rm_gpr) = match rm {
            Rm::Reg(g) => (false, g.num >= 8, Some(*g)),
            Rm::Mem { base, index, .. } => (index.is_some_and(|i| i >= 8), *base >= 8, None),
        };
        let gprs = [reg_gpr, rm_gpr];
        let r = reg_gpr.is_some() && reg_num >= 8;
        let need_rex = r || x || b || gprs.iter().flatten().any(|g| g.needs_rex);
        if need_rex && gprs.iter().flatten().any(|g| g.high8) {
            return Err(EncodeError::InvalidOperand(
                "ah/ch/dh/bh cannot be encoded in an instruction that needs a REX prefix",
            ));
        }
        if need_rex && self.mode == InstrMode::Mode32 {
            return Err(EncodeError::InvalidOperand("r8-r15 and spl/bpl/sil/dil need REX, which 32-bit mode lacks"));
        }
        self.prefix_66();
        if need_rex {
            self.buf.bytes.push(rex(false, r, x, b));
        }
        self.buf.bytes.extend_from_slice(opcode);
        match rm {
            Rm::Reg(g) => self.buf.bytes.push(0xC0 | ((reg_num & 7) << 3) | (g.num & 7)),
            Rm::Mem { base, index: None, disp, .. } => emit_mem_base_disp(self.buf, reg_num, *base, *disp),
            Rm::Mem { base, index: Some(i), scale, disp } => {
                emit_mem_sib_disp(self.buf, reg_num, *base, *i, *scale, *disp);
            }
        }
        self.buf.bytes.extend_from_slice(imm);
        Ok(())
    }
}

/// The immediate as the CPU sees it at `width` (sign-extended), accepting
/// either the signed or the unsigned spelling of a `width`-bit value.
fn narrow_imm(imm: i64, width: IntWidth) -> Result<i64, EncodeError> {
    let (lo, hi, v) = match width {
        IntWidth::W8 => (i64::from(i8::MIN), i64::from(u8::MAX), i64::from(imm as i8)),
        IntWidth::W16 => (i64::from(i16::MIN), i64::from(u16::MAX), i64::from(imm as i16)),
        IntWidth::W32 => (i64::from(i32::MIN), i64::from(u32::MAX), i64::from(imm as i32)),
        IntWidth::W64 => return Ok(imm),
    };
    if (lo..=hi).contains(&imm) {
        Ok(v)
    } else {
        Err(EncodeError::InvalidOperand("immediate does not fit the operand width"))
    }
}

fn imm_bytes(v: i64, width: IntWidth) -> Vec<u8> {
    match width {
        IntWidth::W8 => vec![v as u8],
        IntWidth::W16 => (v as i16).to_le_bytes().to_vec(),
        _ => (v as i32).to_le_bytes().to_vec(),
    }
}

fn fits_i8(v: i64) -> bool {
    (-128..=127).contains(&v)
}

/// The `width`-sized form of an opcode whose byte form is `op8` and full form `op8 + 1`.
fn sized(op8: u8, width: IntWidth) -> u8 {
    if width == IntWidth::W8 { op8 } else { op8 + 1 }
}

/// The ModR/M `/digit` (and opcode row) of the classic ALU group.
fn group1_digit(op: AluOp) -> u8 {
    match op {
        AluOp::Add => 0,
        AluOp::Or => 1,
        AluOp::And => 4,
        AluOp::Sub => 5,
        AluOp::Xor => 6,
        _ => unreachable!("{op:?} is not a group-1 ALU op"),
    }
}

pub(super) fn encode_alu_sized(
    inst: &Instruction,
    buf: &mut CodeBuffer,
    stats: &mut EncodeStats,
    op: AluOp,
    width: IntWidth,
) -> Result<EncodeOutput, EncodeError> {
    if width == IntWidth::W64 {
        let plain = Instruction { mnemonic: op.mnemonic(), ..inst.clone() };
        return encode_instruction_impl(&plain, buf, stats);
    }
    let shape = || EncodeError::OperandShape { mnemonic: inst.mnemonic };
    let ops = inst.operands.as_slice();
    let mut out = Out { buf, width, mode: inst.mode };
    let byte = width == IntWidth::W8;
    match op {
        AluOp::Add | AluOp::Sub | AluOp::And | AluOp::Or | AluOp::Xor => {
            let n = group1_digit(op);
            match ops {
                [dst @ (Operand::Reg(_) | Operand::MemSib { .. }), Operand::Reg(src)] => {
                    let src = RegField::Reg(gpr(*src, width)?);
                    out.emit(&[sized(n << 3, width)], src, &rm_of(dst, width)?, &[])?;
                }
                [Operand::Reg(dst), src @ Operand::MemSib { .. }] => {
                    let dst = RegField::Reg(gpr(*dst, width)?);
                    out.emit(&[sized((n << 3) | 2, width)], dst, &rm_of(src, width)?, &[])?;
                }
                [Operand::Reg(dst), Operand::Imm64(imm)] => {
                    let v = narrow_imm(*imm, width)?;
                    let dst = gpr(*dst, width)?;
                    let accumulator = dst.num == 0 && !dst.needs_rex;
                    if !byte && fits_i8(v) {
                        out.emit(&[0x83], RegField::Ext(n), &Rm::Reg(dst), &[v as u8])?;
                    } else if accumulator {
                        out.prefix_66();
                        out.buf.bytes.push(sized((n << 3) | 4, width));
                        out.buf.bytes.extend(imm_bytes(v, width));
                    } else {
                        out.emit(&[sized(0x80, width)], RegField::Ext(n), &Rm::Reg(dst), &imm_bytes(v, width))?;
                    }
                }
                _ => return Err(shape()),
            }
        }
        AluOp::Test => match ops {
            [dst @ (Operand::Reg(_) | Operand::MemSib { .. }), Operand::Reg(src)] => {
                out.emit(&[sized(0x84, width)], RegField::Reg(gpr(*src, width)?), &rm_of(dst, width)?, &[])?;
            }
            // `test` commutes; GNU as puts the memory operand in r/m.
            [Operand::Reg(dst), src @ Operand::MemSib { .. }] => {
                out.emit(&[sized(0x84, width)], RegField::Reg(gpr(*dst, width)?), &rm_of(src, width)?, &[])?;
            }
            // No imm8 form: the immediate is always full width.
            [Operand::Reg(dst), Operand::Imm64(imm)] => {
                let v = imm_bytes(narrow_imm(*imm, width)?, width);
                let dst = gpr(*dst, width)?;
                if dst.num == 0 && !dst.needs_rex {
                    out.prefix_66();
                    out.buf.bytes.push(sized(0xA8, width));
                    out.buf.bytes.extend(v);
                } else {
                    out.emit(&[sized(0xF6, width)], RegField::Ext(0), &Rm::Reg(dst), &v)?;
                }
            }
            _ => return Err(shape()),
        },
        AluOp::Imul => {
            if byte {
                return Err(EncodeError::Unsupported("imul has no 8-bit two-operand form"));
            }
            let (dst, src, imm) = match ops {
                [Operand::Reg(d), s @ (Operand::Reg(_) | Operand::MemSib { .. })] => (d, s, None),
                [Operand::Reg(d), Operand::Imm64(i)] => (d, &ops[0], Some(*i)),
                [Operand::Reg(d), s @ (Operand::Reg(_) | Operand::MemSib { .. }), Operand::Imm64(i)] => {
                    (d, s, Some(*i))
                }
                _ => return Err(shape()),
            };
            let dst = RegField::Reg(gpr(*dst, width)?);
            let src = rm_of(src, width)?;
            match imm.map(|i| narrow_imm(i, width)).transpose()? {
                None => out.emit(&[0x0F, 0xAF], dst, &src, &[])?,
                Some(v) if fits_i8(v) => out.emit(&[0x6B], dst, &src, &[v as u8])?,
                Some(v) => out.emit(&[0x69], dst, &src, &imm_bytes(v, width))?,
            }
        }
        AluOp::Inc | AluOp::Dec | AluOp::Not => {
            let [Operand::Reg(dst)] = ops else { return Err(shape()) };
            let (op8, digit) = match op {
                AluOp::Inc => (0xFE, 0),
                AluOp::Dec => (0xFE, 1),
                _ => (0xF6, 2),
            };
            out.emit(&[sized(op8, width)], RegField::Ext(digit), &Rm::Reg(gpr(*dst, width)?), &[])?;
        }
        AluOp::Shl | AluOp::Shr | AluOp::Sar => {
            let digit = RegField::Ext(match op {
                AluOp::Shl => 4,
                AluOp::Shr => 5,
                _ => 7,
            });
            let [Operand::Reg(dst), count] = ops else { return Err(shape()) };
            let dst = Rm::Reg(gpr(*dst, width)?);
            match count {
                Operand::Imm64(1) => out.emit(&[sized(0xD0, width)], digit, &dst, &[])?,
                Operand::Imm64(c) => {
                    let c = u8::try_from(*c).map_err(|_| EncodeError::InvalidOperand("shift count must be 0..=255"))?;
                    out.emit(&[sized(0xC0, width)], digit, &dst, &[c])?;
                }
                Operand::Reg(RegId(1)) => out.emit(&[sized(0xD2, width)], digit, &dst, &[])?,
                Operand::Reg(_) => return Err(EncodeError::InvalidOperand("a register shift count must be cl")),
                _ => return Err(shape()),
            }
        }
    }
    Ok(EncodeOutput::new())
}
