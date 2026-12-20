//! r11-liveness verifier for unsafe-bodied functions (U1617). The encoder and the
//! elaborator's imm64 bitwise expansion stage wide immediates through r11 without the
//! author writing it; this errors when that hidden write destroys a value read later.

use std::collections::{HashMap, HashSet, VecDeque};

use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity};
use paideia_as_encoder::stages_imm_via_r11;
use paideia_as_ir::instruction::{AluOp, ByteReg, InstrMode, Instruction, IntWidth, Mnemonic, Operand, RegId};
use paideia_as_ir::{IrArena, IrNodeId, abi, block_label};

use super::unsafe_cfg::{fn_streams, successors};

const R11: RegId = abi::R11;
const U_R11_LIVE_CLOBBER: u16 = 1617;

/// A staging write at `site` while r11 is live; `read` is the nearest later read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Finding {
    pub site: usize,
    pub read: usize,
}

#[derive(Clone, Copy)]
struct Fx {
    reads: bool,
    kills: bool,
}

const TRANSPARENT: Fx = Fx { reads: false, kills: false };

pub(super) fn verify(
    ir: &IrArena,
    lambda_ids: &HashSet<u32>,
    instr_to_lambda: &HashMap<IrNodeId, u32>,
    label_to_instr: &HashMap<String, IrNodeId>,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();
    for f in fn_streams(ir, lambda_ids, instr_to_lambda, label_to_instr) {
        let elab: Vec<bool> = f.ids.iter().map(|id| ir.is_r11_stage(*id)).collect();
        for Finding { site, read } in analyze(&f.instrs, &f.labels, &elab) {
            let staged = if elab[site] { source_form(&f.instrs, site) } else { render(f.instrs[site]) };
            let msg = format!(
                "`{staged}` in `{}` stages its immediate through r11 while r11 is live: `{}` reads it later",
                f.name,
                render(f.instrs[read]),
            );
            let code = DiagnosticCode::new(Category::U, Severity::Error, U_R11_LIVE_CLOBBER)
                .expect("U1617 is in the U range");
            let mut diag = Diagnostic::error(code).message(msg);
            if let Some(node) = ir.get(f.ids[site]) {
                diag = diag.with_span(node.span);
            }
            if let Some(node) = ir.get(f.ids[read]) {
                diag = diag.with_label(node.span, "r11 read here");
            }
            diags.push(diag.finish());
        }
    }
    diags
}

/// Backward liveness of r11 over one function. `elab[i]` marks the elaborator's
/// `mov r11, imm64; <op> dst, r11` pairs, which the author did not write.
pub(super) fn analyze(instrs: &[&Instruction], labels: &HashMap<&str, usize>, elab: &[bool]) -> Vec<Finding> {
    if instrs.is_empty() || instrs.iter().any(|i| i.mode != InstrMode::Mode64) {
        return Vec::new();
    }
    let n = instrs.len();
    let encoder_staged: Vec<bool> = instrs.iter().map(|i| stages_imm_via_r11(i)).collect();
    let fx: Vec<Fx> = (0..n)
        .map(|i| if elab[i] || encoder_staged[i] { TRANSPARENT } else { effect(instrs[i]) })
        .collect();
    let succ: Vec<Vec<usize>> = (0..n).map(|i| successors(i, instrs, labels)).collect();

    let mut live_in = vec![false; n];
    let mut changed = true;
    while changed {
        changed = false;
        for i in (0..n).rev() {
            let out = succ[i].iter().any(|&s| live_in[s]);
            let inn = fx[i].reads || (out && !fx[i].kills);
            if inn != live_in[i] {
                live_in[i] = inn;
                changed = true;
            }
        }
    }

    // Sites are transparent, so live-in equals live-out there.
    (0..n)
        .filter(|&i| encoder_staged[i] || (elab[i] && instrs[i].mnemonic == Mnemonic::Mov))
        .filter(|&i| live_in[i])
        .filter_map(|site| first_read(site, &succ, &fx).map(|read| Finding { site, read }))
        .collect()
}

/// Breadth-first search for the read that keeps r11 live past `site`.
fn first_read(site: usize, succ: &[Vec<usize>], fx: &[Fx]) -> Option<usize> {
    let mut seen = vec![false; fx.len()];
    let mut queue: VecDeque<usize> = succ[site].iter().copied().collect();
    while let Some(j) = queue.pop_front() {
        if std::mem::replace(&mut seen[j], true) {
            continue;
        }
        if fx[j].reads {
            return Some(j);
        }
        if !fx[j].kills {
            queue.extend(succ[j].iter().copied());
        }
    }
    None
}

fn effect(inst: &Instruction) -> Fx {
    let ops = inst.operands.as_slice();
    let any = |ops: &[Operand]| ops.iter().any(mentions_r11);
    match (&inst.mnemonic, ops) {
        // SysV: r11 is caller-saved, so nothing after a call can expect it.
        (Mnemonic::Call, _) => Fx { reads: any(ops), kills: true },
        (Mnemonic::Syscall, _) => Fx { reads: false, kills: true },
        // sysret loads RFLAGS from r11.
        (Mnemonic::Sysret, _) => Fx { reads: true, kills: false },
        (Mnemonic::Xor | Mnemonic::Sub, [Operand::Reg(R11), Operand::Reg(R11)]) => Fx { reads: false, kills: true },
        // A 32-bit write zero-extends, so `xor r11d, r11d` defines all of r11.
        (
            Mnemonic::AluSized { op: AluOp::Xor | AluOp::Sub, width: IntWidth::W32 },
            [Operand::Reg(R11), Operand::Reg(R11)],
        ) => Fx { reads: false, kills: true },
        (m, [Operand::Reg(R11), rest @ ..]) if writes_only_first(m, ops.len()) => {
            Fx { reads: any(rest), kills: true }
        }
        // Read-modify-write, read-only, partial writes (r11b/r11w keep the upper bits).
        _ => Fx { reads: any(ops), kills: false },
    }
}

/// Mnemonics whose first operand is a full-width write that does not read it.
fn writes_only_first(m: &Mnemonic, arity: usize) -> bool {
    use IntWidth::{W32, W64};
    matches!(
        m,
        Mnemonic::Mov
            | Mnemonic::MovSized { width: W32 | W64 }
            | Mnemonic::Lea
            | Mnemonic::Pop
            | Mnemonic::Movzx
            | Mnemonic::Movsx
            | Mnemonic::Popcnt { width: W32 | W64 }
            | Mnemonic::Tzcnt { width: W32 | W64 }
            | Mnemonic::MovCr { write: false }
            | Mnemonic::MovDr { write: false }
            | Mnemonic::Cvttsd2si
            | Mnemonic::Cvttss2si
            | Mnemonic::MovdBitcast { to_xmm: false }
            | Mnemonic::MovqBitcast { to_xmm: false }
            | Mnemonic::Vpmovmskb
    ) || (*m == Mnemonic::Imul && arity == 3)
}

fn mentions_r11(op: &Operand) -> bool {
    match op {
        Operand::Reg(r) => *r == R11,
        Operand::MemSib { base, index, .. } => *base == R11 || *index == Some(R11),
        Operand::MemSymIndexed { index, .. } | Operand::MemDispIndexed { index, .. } => *index == R11,
        Operand::MemSeg { inner, .. } => mentions_r11(inner),
        _ => false,
    }
}

/// The statement the author wrote for an elaborator pair: `<op> dst, imm64`.
fn source_form(instrs: &[&Instruction], head: usize) -> String {
    match (instrs[head].operands.get(1), instrs.get(head + 1)) {
        (Some(imm @ Operand::Imm64(_)), Some(op)) if op.operands.len() == 2 => {
            let mut original = (*op).clone();
            original.operands[1] = imm.clone();
            render(&original)
        }
        _ => render(instrs[head]),
    }
}

const GPR: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];

pub(super) fn gpr_name(r: RegId) -> String {
    GPR.get(usize::from(r.0)).map_or_else(|| format!("reg{}", r.0), |s| (*s).to_string())
}

fn mnemonic_name(m: &Mnemonic) -> String {
    let debug = format!("{m:?}");
    debug.chars().take_while(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()
}

/// Source spelling of a register at an explicit width.
fn sized_gpr_name(r: RegId, width: IntWidth) -> String {
    const W32: [&str; 8] = ["eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi"];
    const W16: [&str; 8] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"];
    const W8: [&str; 8] = ["al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil"];
    const HIGH: [&str; 4] = ["ah", "ch", "dh", "bh"];
    let i = usize::from(r.0);
    match (width, i, r.byte_reg()) {
        (IntWidth::W32, 0..=7, _) => W32[i].to_string(),
        (IntWidth::W32, 8..=15, _) => format!("r{i}d"),
        (IntWidth::W16, 0..=7, _) => W16[i].to_string(),
        (IntWidth::W16, 8..=15, _) => format!("r{i}w"),
        (IntWidth::W8, _, Some(ByteReg::Low(n @ 0..=7))) => W8[usize::from(n)].to_string(),
        (IntWidth::W8, _, Some(ByteReg::Low(n))) => format!("r{n}b"),
        (IntWidth::W8, _, Some(ByteReg::High(n))) => HIGH[usize::from(n)].to_string(),
        _ => gpr_name(r),
    }
}

pub(super) fn render(inst: &Instruction) -> String {
    let (name, width) = match &inst.mnemonic {
        Mnemonic::MovSized { width } => ("mov".to_string(), Some(*width)),
        Mnemonic::CmpSized { width } => ("cmp".to_string(), Some(*width)),
        Mnemonic::AluSized { op, width } => (mnemonic_name(&op.mnemonic()), Some(*width)),
        m => (mnemonic_name(m), None),
    };
    let ops: Vec<String> = inst
        .operands
        .iter()
        .map(|op| match (op, width) {
            (Operand::Reg(r), Some(w)) => sized_gpr_name(*r, w),
            _ => render_op(op),
        })
        .collect();
    if ops.is_empty() { name } else { format!("{name} {}", ops.join(", ")) }
}

fn render_op(op: &Operand) -> String {
    let reg = |r: &RegId| gpr_name(*r);
    match op {
        Operand::Reg(r) => reg(r),
        Operand::Imm64(v) if (-9..=9).contains(v) => v.to_string(),
        Operand::Imm64(v) => format!("{:#x}", *v as u64),
        Operand::MemSib { base, index, scale, disp } => {
            let mut s = format!("[{}", reg(base));
            if let Some(ix) = index {
                s += &format!(" + {}*{}", reg(ix), scale.factor());
            }
            if *disp != 0 {
                s += &format!(" {} {}", if *disp < 0 { '-' } else { '+' }, disp.unsigned_abs());
            }
            s + "]"
        }
        Operand::MemSeg { seg, inner } => format!("{}:{}", format!("{seg:?}").to_lowercase(), render_op(inner)),
        Operand::SymbolRef { name, .. } | Operand::LabelRef { name, .. } => block_label::written(name).to_string(),
        Operand::MemRipRelSym { name, .. } => format!("[rip + {}]", block_label::written(name)),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_ir::SmallVec;
    use paideia_as_ir::instruction::{Cond, Scale};

    const WIDE: i64 = 1 << 32;

    fn ins(mnemonic: Mnemonic, ops: &[Operand]) -> Instruction {
        Instruction {
            mnemonic,
            operands: ops.iter().cloned().collect::<SmallVec<_>>(),
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: InstrMode::Mode64,
            emission_order: 0,
        }
    }
    fn reg(r: RegId) -> Operand {
        Operand::Reg(r)
    }
    fn imm(v: i64) -> Operand {
        Operand::Imm64(v)
    }
    fn lbl(n: &str) -> Operand {
        Operand::LabelRef { name: n.into(), addend: 0 }
    }
    fn mov(d: RegId, s: Operand) -> Instruction {
        ins(Mnemonic::Mov, &[reg(d), s])
    }
    fn ret() -> Instruction {
        ins(Mnemonic::Ret, &[])
    }
    /// `elab` lists the indices of elaborator-synthesized instructions.
    fn run(prog: &[Instruction], labels: &[(&'static str, usize)], elab: &[usize]) -> Vec<Finding> {
        let refs: Vec<&Instruction> = prog.iter().collect();
        let marks: Vec<bool> = (0..prog.len()).map(|i| elab.contains(&i)).collect();
        analyze(&refs, &labels.iter().copied().collect(), &marks)
    }

    #[test]
    fn elaborator_pair_with_live_r11_is_flagged() {
        let p = [
            mov(R11, reg(abi::RDI)),
            mov(R11, imm(WIDE)),
            ins(Mnemonic::Or, &[reg(abi::RCX), reg(R11)]),
            ins(Mnemonic::Mov, &[Operand::MemSib { base: abi::RAX, index: None, scale: Scale::X1, disp: 0 }, reg(R11)]),
            ret(),
        ];
        assert_eq!(run(&p, &[], &[1, 2]), vec![Finding { site: 1, read: 3 }]);
    }

    #[test]
    fn elaborator_pair_with_dead_r11_is_quiet() {
        let p = [mov(R11, imm(WIDE)), ins(Mnemonic::Or, &[reg(abi::RCX), reg(R11)]), ret()];
        assert!(run(&p, &[], &[0, 1]).is_empty());
    }

    #[test]
    fn encoder_staging_with_live_r11_is_flagged() {
        let p = [
            mov(R11, reg(abi::RDI)),
            ins(Mnemonic::Add, &[reg(abi::RCX), imm(WIDE)]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert_eq!(run(&p, &[], &[]), vec![Finding { site: 1, read: 2 }]);
    }

    #[test]
    fn redefinition_before_read_is_quiet() {
        let p = [
            mov(R11, reg(abi::RDI)),
            ins(Mnemonic::Cmp, &[reg(abi::RCX), imm(WIDE)]),
            mov(R11, reg(abi::RSI)),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn zero_idiom_is_a_definition() {
        let p = [
            ins(Mnemonic::Sub, &[reg(abi::RCX), imm(WIDE)]),
            ins(Mnemonic::Xor, &[reg(R11), reg(R11)]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn narrow_zero_idiom_is_a_definition_only_at_32_bits() {
        let prog = |width| {
            [
                ins(Mnemonic::Sub, &[reg(abi::RCX), imm(WIDE)]),
                ins(Mnemonic::AluSized { op: AluOp::Xor, width }, &[reg(R11), reg(R11)]),
                mov(abi::RAX, reg(R11)),
                ret(),
            ]
        };
        assert!(run(&prog(IntWidth::W32), &[], &[]).is_empty());
        // r11b/r11w writes merge: the upper bits are still the staged immediate.
        assert_eq!(run(&prog(IntWidth::W8), &[], &[]), vec![Finding { site: 0, read: 1 }]);
    }

    #[test]
    fn narrow_alu_never_stages() {
        let p = [
            mov(R11, reg(abi::RDI)),
            ins(Mnemonic::AluSized { op: AluOp::And, width: IntWidth::W32 }, &[reg(abi::RCX), imm(0xFFFF_FFFF)]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn call_ends_liveness() {
        let p = [
            mov(R11, reg(abi::RDI)),
            ins(Mnemonic::Add, &[reg(abi::RCX), imm(WIDE)]),
            ins(Mnemonic::Call, &[Operand::SymbolRef { name: "g".into(), addend: 0 }]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn scratch_free_and_is_quiet() {
        let p = [
            mov(R11, reg(abi::RDI)),
            ins(Mnemonic::And, &[reg(abi::RCX), imm(0xFFFF_FFFF)]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn read_on_one_branch_is_flagged() {
        // add; je out; mov rax, r11; out: ret
        let p = [
            ins(Mnemonic::Add, &[reg(abi::RCX), imm(WIDE)]),
            ins(Mnemonic::Jcc(Cond::Eq), &[lbl("out")]),
            mov(abi::RAX, reg(R11)),
            ret(),
        ];
        assert_eq!(run(&p, &[("out", 3)], &[]), vec![Finding { site: 0, read: 2 }]);
    }

    #[test]
    fn loop_back_edge_carries_liveness() {
        // top: mov rax, [r11 + 8]; add rcx, imm64; jmp top
        let p = [
            ins(Mnemonic::Mov, &[reg(abi::RAX), Operand::MemSib { base: R11, index: None, scale: Scale::X1, disp: 8 }]),
            ins(Mnemonic::Add, &[reg(abi::RCX), imm(WIDE)]),
            ins(Mnemonic::Jmp, &[lbl("top")]),
        ];
        assert_eq!(run(&p, &[("top", 0)], &[]), vec![Finding { site: 1, read: 0 }]);
    }

    #[test]
    fn non_local_jmp_ends_liveness() {
        let p = [
            ins(Mnemonic::Add, &[reg(abi::RCX), imm(WIDE)]),
            ins(Mnemonic::Jmp, &[Operand::SymbolRef { name: "g".into(), addend: 0 }]),
        ];
        assert!(run(&p, &[], &[]).is_empty());
    }

    #[test]
    fn sysret_reads_r11() {
        let p = [ins(Mnemonic::Or, &[reg(abi::RCX), imm(WIDE)]), ins(Mnemonic::Sysret, &[])];
        assert_eq!(run(&p, &[], &[]), vec![Finding { site: 0, read: 1 }]);
    }

    #[test]
    fn render_shows_source_form_of_elaborator_pair() {
        let p = [mov(R11, imm(WIDE)), ins(Mnemonic::Or, &[reg(abi::RCX), reg(R11)])];
        let refs: Vec<&Instruction> = p.iter().collect();
        assert_eq!(source_form(&refs, 0), "or rcx, 0x100000000");
    }
}
