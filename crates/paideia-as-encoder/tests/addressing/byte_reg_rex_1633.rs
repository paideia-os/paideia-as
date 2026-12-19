//! paideia-as#1633: at byte width, ids 4..=7 and 33..=36 are spl..dil (empty REX) and
//! `RegId::AH..BH` are ah..bh (never with a REX). Every byte form, every byte id,
//! checked by decoding with iced-x86; the GNU as differential is `byte_reg_gas_1633`.

use iced_x86::{Decoder, DecoderOptions, OpKind, Register as R};
use paideia_as_encoder::{CodeBuffer, EncodeError, EncodeStats};
use paideia_as_ir::InstrMode;
use paideia_as_ir::instruction::{
    AluOp, ByteReg, Cond, EncodingHint, Instruction, IntWidth, Mnemonic, Operand, RegId, Scale,
};

const LOW: [R; 16] = [
    R::AL, R::CL, R::DL, R::BL, R::SPL, R::BPL, R::SIL, R::DIL,
    R::R8L, R::R9L, R::R10L, R::R11L, R::R12L, R::R13L, R::R14L, R::R15L,
];
const HIGH: [R; 4] = [R::AH, R::CH, R::DH, R::BH];
const DL: RegId = RegId(2);

fn byte_ids() -> impl Iterator<Item = RegId> {
    (0..=15).chain(33..=36).chain(69..=72).map(RegId)
}

fn iced(r: RegId) -> R {
    match r.byte_reg().expect("byte id") {
        ByteReg::Low(n) => LOW[usize::from(n)],
        ByteReg::High(n) => HIGH[usize::from(n)],
    }
}

fn high(r: RegId) -> bool {
    matches!(r.byte_reg(), Some(ByteReg::High(_)))
}

fn mem(base: u8, index: Option<u8>) -> Operand {
    Operand::MemSib { base: RegId(base), index: index.map(RegId), scale: Scale::X2, disp: 8 }
}

fn inst(mnemonic: Mnemonic, ops: &[Operand], operand_size: Option<u8>) -> Instruction {
    Instruction {
        mnemonic,
        operands: ops.iter().cloned().collect(),
        encoding_hint: operand_size.map(|operand_size| EncodingHint { opcode: 0, operand_size }),
        byte_offset_in_text: None,
        mode: InstrMode::Mode64,
        emission_order: 0,
    }
}

fn encode(i: &Instruction) -> Result<Vec<u8>, EncodeError> {
    let mut buf = CodeBuffer::new();
    paideia_as_encoder::encode_instruction(i, &mut buf, &mut EncodeStats::new())?;
    Ok(buf.as_slice().to_vec())
}

/// Every form naming byte register `r` once, beside legacy-only operands.
fn forms(r: RegId) -> Vec<Instruction> {
    let mov = Mnemonic::MovSized { width: IntWidth::W8 };
    let cmp = Mnemonic::CmpSized { width: IntWidth::W8 };
    let add = Mnemonic::AluSized { op: AluOp::Add, width: IntWidth::W8 };
    let test = Mnemonic::AluSized { op: AluOp::Test, width: IntWidth::W8 };
    let reg = Operand::Reg(r);
    let m = mem(3, Some(1));
    let mut v = vec![
        inst(mov, &[reg.clone(), Operand::Imm64(0x5A)], None),
        inst(mov, &[reg.clone(), m.clone()], None),
        inst(mov, &[m.clone(), reg.clone()], None),
        inst(mov, &[reg.clone(), mem(5, None)], None),
        inst(mov, &[mem(4, None), reg.clone()], None),
        inst(mov, &[reg.clone(), Operand::MemRipRel { disp: -0x40 }], None),
        inst(mov, &[Operand::MemRipRel { disp: 0x40 }, reg.clone()], None),
        inst(mov, &[reg.clone(), Operand::MemDisp { disp: 0x1000 }], None),
        inst(mov, &[Operand::MemDisp { disp: 0x1000 }, reg.clone()], None),
        inst(mov, &[reg.clone(), Operand::Reg(DL)], None),
        inst(mov, &[Operand::Reg(DL), reg.clone()], None),
        inst(cmp, &[reg.clone(), Operand::Imm64(-1)], None),
        inst(cmp, &[reg.clone(), Operand::Reg(DL)], None),
        inst(cmp, &[reg.clone(), m.clone()], None),
        inst(cmp, &[mem(3, None), reg.clone()], None),
        inst(add, &[reg.clone(), Operand::Imm64(7)], None),
        inst(add, &[m.clone(), reg.clone()], None),
        inst(test, &[reg.clone(), Operand::Reg(DL)], None),
        inst(Mnemonic::Setcc(Cond::Eq), std::slice::from_ref(&reg), None),
    ];
    if !high(r) {
        v.push(inst(Mnemonic::Movzx, &[Operand::Reg(RegId(0)), reg.clone()], Some(1)));
        v.push(inst(Mnemonic::Movsx, &[Operand::Reg(RegId(9)), reg.clone()], Some(1)));
    }
    v
}

#[test]
fn every_byte_form_names_the_byte_register_it_was_given() {
    for r in byte_ids() {
        for i in forms(r) {
            let bytes = encode(&i).unwrap_or_else(|e| panic!("{:?} {:?}: {e:?}", i.mnemonic, i.operands));
            let d = Decoder::new(64, &bytes, DecoderOptions::NONE).decode();
            assert_eq!(d.len(), bytes.len(), "{:?} {:?}: one instruction in {bytes:02X?}", i.mnemonic, i.operands);
            let regs: Vec<R> = (0..d.op_count()).filter(|&k| d.op_kind(k) == OpKind::Register).map(|k| d.op_register(k)).collect();
            assert!(regs.contains(&iced(r)), "{:?} {:?}: {bytes:02X?} decodes to {regs:?}", i.mnemonic, i.operands);
        }
    }
}

#[test]
fn mov_b_rsi_load_is_sil() {
    let src = Operand::MemSib { base: RegId(2), index: None, scale: Scale::X1, disp: 0 };
    let i = inst(Mnemonic::MovSized { width: IntWidth::W8 }, &[Operand::Reg(RegId(6)), src], None);
    assert_eq!(encode(&i).expect("encodes"), [0x40, 0x8A, 0x32]);
}

#[test]
fn high_byte_with_a_rex_is_refused() {
    let mov = Mnemonic::MovSized { width: IntWidth::W8 };
    let cmp = Mnemonic::CmpSized { width: IntWidth::W8 };
    let cases = [
        inst(mov, &[Operand::Reg(RegId::AH), mem(8, None)], None),
        inst(mov, &[mem(3, Some(9)), Operand::Reg(RegId::BH)], None),
        inst(mov, &[Operand::Reg(RegId::CH), Operand::Reg(RegId(6))], None),
        inst(mov, &[Operand::Reg(RegId::DH), Operand::Reg(RegId(35))], None),
        inst(cmp, &[Operand::Reg(RegId::DH), Operand::Reg(RegId(10))], None),
        inst(Mnemonic::Movzx, &[Operand::Reg(RegId(0)), Operand::Reg(RegId::AH)], Some(1)),
        inst(Mnemonic::Movsx, &[Operand::Reg(RegId(0)), Operand::Reg(RegId::BH)], Some(1)),
    ];
    for i in cases {
        match encode(&i) {
            Err(EncodeError::InvalidOperand(msg)) => assert!(msg.contains("ah/ch/dh/bh"), "{msg}"),
            other => panic!("{:?} {:?}: want refusal, got {other:?}", i.mnemonic, i.operands),
        }
    }
}
