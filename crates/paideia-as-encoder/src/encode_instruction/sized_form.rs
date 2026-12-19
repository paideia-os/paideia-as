//! Operands of an explicitly sized instruction and the `[66] [REX] opcode ModR/M`
//! emitter that owns the prefix rules: REX.W, extension bits, and the byte
//! registers (spl..dil need a REX, ah..bh refuse one). Every form with a byte
//! register operand goes through here.

use super::*;
use paideia_as_ir::ByteReg;

pub(super) const HIGH8_WITH_REX: &str = "ah/ch/dh/bh cannot be encoded in an instruction that needs a REX prefix";

/// A general-purpose register as named at `width`.
#[derive(Clone, Copy)]
pub(super) struct Gpr {
    /// 0..=15, the ModR/M number before REX extension.
    pub(super) num: u8,
    /// spl/bpl/sil/dil: addressable only with a REX prefix.
    pub(super) needs_rex: bool,
    /// ah/ch/dh/bh: addressable only without one.
    pub(super) high8: bool,
}

pub(super) fn gpr(id: RegId, width: IntWidth) -> Result<Gpr, EncodeError> {
    match (width, id.byte_reg()) {
        (IntWidth::W8, Some(ByteReg::Low(n))) => Ok(Gpr { num: n, needs_rex: (4..=7).contains(&n), high8: false }),
        (IntWidth::W8, Some(ByteReg::High(n))) => Ok(Gpr { num: n + 4, needs_rex: false, high8: true }),
        (_, _) if id.0 <= 15 => Ok(Gpr { num: id.0, needs_rex: false, high8: false }),
        _ => Err(EncodeError::InvalidOperand("operand is not a general-purpose register at this width")),
    }
}

pub(super) enum Rm {
    Reg(Gpr),
    Mem { base: u8, index: Option<u8>, scale: u8, disp: i32 },
    /// `[rip + disp]`, or `[rip + sym + addend]` through a PC32 relocation.
    Rip { sym: Option<String>, disp: i32 },
    /// `[disp32]`, absolute through the no-base SIB form.
    Abs(i32),
}

pub(super) fn rip_of(op: &Operand) -> Option<Rm> {
    match op {
        Operand::MemRipRelSym { name, addend } => Some(Rm::Rip { sym: Some(name.clone()), disp: *addend }),
        Operand::MemRipRel { disp } => Some(Rm::Rip { sym: None, disp: *disp }),
        _ => None,
    }
}

pub(super) fn rm_of(op: &Operand, width: IntWidth) -> Result<Rm, EncodeError> {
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
pub(super) enum RegField {
    Reg(Gpr),
    Ext(u8),
}

/// Output sink for one instruction.
pub(super) struct Out<'a> {
    pub(super) buf: &'a mut CodeBuffer,
    width: IntWidth,
    mode: InstrMode,
    /// Where the instruction starts: reloc offsets are instruction-local.
    start: usize,
    pub(super) output: EncodeOutput,
}

impl<'a> Out<'a> {
    pub(super) fn new(buf: &'a mut CodeBuffer, width: IntWidth, mode: InstrMode) -> Self {
        let start = buf.bytes.len();
        Out { buf, width, mode, start, output: EncodeOutput::new() }
    }

    pub(super) fn prefix_66(&mut self) {
        if self.width == IntWidth::W16 {
            self.buf.bytes.push(0x66);
        }
    }

    /// `[66] [REX]`; REX.W only at 64 bits.
    fn prefixes(&mut self, r: bool, x: bool, b: bool, gprs: [Option<Gpr>; 2]) -> Result<(), EncodeError> {
        let w = self.width == IntWidth::W64;
        let need_rex = w || r || x || b || gprs.iter().flatten().any(|g| g.needs_rex);
        if need_rex && gprs.iter().flatten().any(|g| g.high8) {
            return Err(EncodeError::InvalidOperand(HIGH8_WITH_REX));
        }
        if need_rex && self.mode == InstrMode::Mode32 {
            return Err(EncodeError::InvalidOperand(
                "64-bit operands, r8-r15 and spl/bpl/sil/dil need REX, which 32-bit mode lacks",
            ));
        }
        self.prefix_66();
        if need_rex {
            self.buf.bytes.push(rex(w, r, x, b));
        }
        Ok(())
    }

    /// `[66] [REX] opcode+r imm`, the register in the opcode's low bits.
    pub(super) fn emit_plus_r(&mut self, opcode: u8, g: Gpr, imm: &[u8]) -> Result<(), EncodeError> {
        self.prefixes(false, false, g.num >= 8, [Some(g), None])?;
        self.buf.bytes.push(opcode + (g.num & 7));
        self.buf.bytes.extend_from_slice(imm);
        Ok(())
    }

    /// `[66] [REX] opcode ModR/M [SIB] [disp] [imm]`.
    pub(super) fn emit(&mut self, opcode: &[u8], reg: RegField, rm: &Rm, imm: &[u8]) -> Result<(), EncodeError> {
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
            Rm::Rip { .. } | Rm::Abs(_) => (false, false, None),
        };
        let r = reg_gpr.is_some() && reg_num >= 8;
        self.prefixes(r, x, b, [reg_gpr, rm_gpr])?;
        self.buf.bytes.extend_from_slice(opcode);
        match rm {
            Rm::Reg(g) => self.buf.bytes.push(0xC0 | ((reg_num & 7) << 3) | (g.num & 7)),
            Rm::Mem { base, index: None, disp, .. } => emit_mem_base_disp(self.buf, reg_num, *base, *disp),
            Rm::Mem { base, index: Some(i), scale, disp } => {
                emit_mem_sib_disp(self.buf, reg_num, *base, *i, *scale, *disp);
            }
            Rm::Abs(disp) => {
                // mod=00 r/m=100, SIB: no index, no base.
                self.buf.bytes.extend([0x04 | ((reg_num & 7) << 3), 0x25]);
                self.buf.bytes.extend_from_slice(&disp.to_le_bytes());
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
