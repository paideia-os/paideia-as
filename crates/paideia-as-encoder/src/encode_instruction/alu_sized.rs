//! `Mnemonic::AluSized`: add/sub/and/or/xor, test, imul, inc/dec/not and shl/shr/sar
//! at 8/16/32 bits, plus the RIP-relative forms of add/sub/and/or/xor/cmp/test/imul
//! at every width. Form selection follows GNU as so the differential test
//! (`crates/paideia-as/tests/build_emit/narrow_alu_gas.rs`) can demand byte equality.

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
    /// `[rip + disp]`, or `[rip + sym + addend]` through a PC32 relocation.
    Rip { sym: Option<String>, disp: i32 },
}

fn rip_of(op: &Operand) -> Option<Rm> {
    match op {
        Operand::MemRipRelSym { name, addend } => Some(Rm::Rip { sym: Some(name.clone()), disp: *addend }),
        Operand::MemRipRel { disp } => Some(Rm::Rip { sym: None, disp: *disp }),
        _ => None,
    }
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

/// Output sink for one instruction.
struct Out<'a> {
    buf: &'a mut CodeBuffer,
    width: IntWidth,
    mode: InstrMode,
    /// Where the instruction starts: reloc offsets are instruction-local.
    start: usize,
    output: EncodeOutput,
}

impl<'a> Out<'a> {
    fn new(buf: &'a mut CodeBuffer, width: IntWidth, mode: InstrMode) -> Self {
        let start = buf.bytes.len();
        Out { buf, width, mode, start, output: EncodeOutput::new() }
    }

    fn prefix_66(&mut self) {
        if self.width == IntWidth::W16 {
            self.buf.bytes.push(0x66);
        }
    }

    /// `[66] [REX] opcode ModR/M [SIB] [disp] [imm]`; REX.W only at 64 bits.
    fn emit(&mut self, opcode: &[u8], reg: RegField, rm: &Rm, imm: &[u8]) -> Result<(), EncodeError> {
        let w = self.width == IntWidth::W64;
        let (reg_num, reg_gpr) = match reg {
            RegField::Reg(g) => (g.num, Some(g)),
            RegField::Ext(d) => (d, None),
        };
        let (x, b, rm_gpr) = match rm {
            Rm::Reg(g) => (false, g.num >= 8, Some(*g)),
            Rm::Mem { base, index, .. } => (index.is_some_and(|i| i >= 8), *base >= 8, None),
            Rm::Rip { .. } if self.mode == InstrMode::Mode32 => {
                return Err(EncodeError::InvalidOperand("RIP-relative addressing needs 64-bit mode"));
            }
            Rm::Rip { .. } => (false, false, None),
        };
        let gprs = [reg_gpr, rm_gpr];
        let r = reg_gpr.is_some() && reg_num >= 8;
        let need_rex = w || r || x || b || gprs.iter().flatten().any(|g| g.needs_rex);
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
            self.buf.bytes.push(rex(w, r, x, b));
        }
        self.buf.bytes.extend_from_slice(opcode);
        match rm {
            Rm::Reg(g) => self.buf.bytes.push(0xC0 | ((reg_num & 7) << 3) | (g.num & 7)),
            Rm::Mem { base, index: None, disp, .. } => emit_mem_base_disp(self.buf, reg_num, *base, *disp),
            Rm::Mem { base, index: Some(i), scale, disp } => {
                emit_mem_sib_disp(self.buf, reg_num, *base, *i, *scale, *disp);
            }
            Rm::Rip { sym, disp } => {
                self.buf.bytes.push(0x05 | ((reg_num & 7) << 3));
                let field = match sym {
                    None => *disp,
                    Some(name) => {
                        // S + A - P must land on the next instruction, which
                        // starts after disp32 and any immediate.
                        self.output.add_reloc(RelocSite {
                            byte_offset: (self.buf.bytes.len() - self.start) as u32,
                            symbol: name.clone(),
                            kind: RelocKind::PcRel32,
                            addend: disp.wrapping_add(PC32_FIELD_BIAS).wrapping_sub(imm.len() as i32),
                        });
                        0
                    }
                };
                self.buf.bytes.extend_from_slice(&field.to_le_bytes());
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
    let mut out = Out::new(buf, width, inst.mode);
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

/// What a RIP-relative ALU form computes.
#[derive(Clone, Copy)]
enum RipAlu {
    /// add/or/and/sub/xor/cmp: the group-1 `/digit`.
    Group1(u8),
    Test,
    Imul,
}

/// `cmp` shares the group-1 rows; it has no `AluOp`.
const CMP_DIGIT: u8 = 7;

/// The op and width of a mnemonic whose RIP-relative forms this module encodes.
fn rip_alu_op(mnemonic: &Mnemonic) -> Option<(RipAlu, IntWidth)> {
    let of = |op: AluOp| match op {
        AluOp::Add | AluOp::Or | AluOp::And | AluOp::Sub | AluOp::Xor => Some(RipAlu::Group1(group1_digit(op))),
        AluOp::Test => Some(RipAlu::Test),
        AluOp::Imul => Some(RipAlu::Imul),
        _ => None,
    };
    let (op, width) = match mnemonic {
        Mnemonic::Add => (of(AluOp::Add), IntWidth::W64),
        Mnemonic::Sub => (of(AluOp::Sub), IntWidth::W64),
        Mnemonic::And => (of(AluOp::And), IntWidth::W64),
        Mnemonic::Or => (of(AluOp::Or), IntWidth::W64),
        Mnemonic::Xor => (of(AluOp::Xor), IntWidth::W64),
        Mnemonic::Test => (of(AluOp::Test), IntWidth::W64),
        Mnemonic::Imul => (of(AluOp::Imul), IntWidth::W64),
        Mnemonic::Cmp => (Some(RipAlu::Group1(CMP_DIGIT)), IntWidth::W64),
        Mnemonic::CmpSized { width } => (Some(RipAlu::Group1(CMP_DIGIT)), *width),
        Mnemonic::AluSized { op, width } => (of(*op), *width),
        _ => return None,
    };
    op.map(|op| (op, width))
}

/// ALU forms with a `[rip + sym]` or `[rip + disp]` operand, at every width
/// (paideia-as#1628). The per-mnemonic encoders only take base/index memory;
/// `None` leaves the instruction to them.
pub(super) fn encode_alu_rip(inst: &Instruction, buf: &mut CodeBuffer) -> Option<Result<EncodeOutput, EncodeError>> {
    let ops = inst.operands.as_slice();
    if !ops.iter().any(|o| rip_of(o).is_some()) {
        return None;
    }
    let (op, width) = rip_alu_op(&inst.mnemonic)?;
    let shape = EncodeError::OperandShape { mnemonic: inst.mnemonic };
    let mut out = Out::new(buf, width, inst.mode);
    let reg = |r: &RegId| gpr(*r, width).map(RegField::Reg);
    let emitted = match (op, ops) {
        (RipAlu::Group1(n), [Operand::Reg(dst), src]) => {
            rip_of(src).ok_or(shape).and_then(|m| out.emit(&[sized((n << 3) | 2, width)], reg(dst)?, &m, &[]))
        }
        (RipAlu::Group1(n), [dst, Operand::Reg(src)]) => {
            rip_of(dst).ok_or(shape).and_then(|m| out.emit(&[sized(n << 3, width)], reg(src)?, &m, &[]))
        }
        // `test` commutes; GNU as puts the memory operand in r/m.
        (RipAlu::Test, [Operand::Reg(r), m] | [m, Operand::Reg(r)]) => {
            rip_of(m).ok_or(shape).and_then(|m| out.emit(&[sized(0x84, width)], reg(r)?, &m, &[]))
        }
        (RipAlu::Imul, [Operand::Reg(_), _] | [Operand::Reg(_), _, Operand::Imm64(_)]) if width == IntWidth::W8 => {
            Err(EncodeError::Unsupported("imul has no 8-bit two-operand form"))
        }
        (RipAlu::Imul, [Operand::Reg(dst), src]) => {
            rip_of(src).ok_or(shape).and_then(|m| out.emit(&[0x0F, 0xAF], reg(dst)?, &m, &[]))
        }
        (RipAlu::Imul, [Operand::Reg(dst), src, Operand::Imm64(imm)]) => rip_of(src).ok_or(shape).and_then(|m| {
            let v = narrow_imm(*imm, width)?;
            if !fits_i32(v) {
                return Err(EncodeError::InvalidOperand("imul immediate must fit in 32 bits"));
            }
            match fits_i8(v) {
                true => out.emit(&[0x6B], reg(dst)?, &m, &[v as u8]),
                false => out.emit(&[0x69], reg(dst)?, &m, &imm_bytes(v, width)),
            }
        }),
        _ => Err(shape),
    };
    Some(emitted.map(|()| out.output))
}

fn fits_i32(v: i64) -> bool {
    i32::try_from(v).is_ok()
}

/// Narrow `cmp` with a base/index memory operand on either side, beyond the
/// `[base + disp], reg` store form the dedicated cmp encoders cover (#1628).
pub(super) fn encode_cmp_narrow_mem(
    inst: &Instruction,
    buf: &mut CodeBuffer,
    width: IntWidth,
) -> Result<EncodeOutput, EncodeError> {
    let mut out = Out::new(buf, width, inst.mode);
    match inst.operands.as_slice() {
        [Operand::Reg(dst), src @ Operand::MemSib { .. }] => {
            let dst = RegField::Reg(gpr(*dst, width)?);
            out.emit(&[sized((CMP_DIGIT << 3) | 2, width)], dst, &rm_of(src, width)?, &[])?;
        }
        [dst @ Operand::MemSib { .. }, Operand::Reg(src)] => {
            let src = RegField::Reg(gpr(*src, width)?);
            out.emit(&[sized(CMP_DIGIT << 3, width)], src, &rm_of(dst, width)?, &[])?;
        }
        _ => return Err(EncodeError::OperandShape { mnemonic: inst.mnemonic }),
    }
    Ok(out.output)
}
