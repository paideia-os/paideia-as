//! Stack-ABI verifier for unsafe-bodied functions: warns on a `call` with rsp
//! misaligned for SysV (B1709) and on a `ret` with the stack unbalanced (B1710).
//! Unsafe bodies get no compiler prologue, so rsp is 8 (mod 16) at entry and the
//! pass tracks `off`, the bytes pushed since entry. It never changes emitted bytes.
//! The callee-saved check (B1711) rides on the same `off`; see `callee_saved`.

use std::collections::{HashMap, HashSet};

use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity};
use paideia_as_ir::instruction::{InstrMode, Instruction, IntWidth, Mnemonic, Operand, RegId};
use paideia_as_ir::{IrArena, IrNodeId, abi};

use super::callee_saved;
use super::unsafe_cfg::{first_operand_is_read_only, fn_streams, successors};

/// Low-byte aliases of rsp/rbp in the `RegId` numbering.
pub(super) const SPL: RegId = RegId(33);
const BPL: RegId = RegId(34);

/// One unsafe-bodied function to verify.
pub(super) struct UnsafeFn {
    pub lambda_id: u32,
    /// `off` at the first instruction: 0 after a `call`, 8 for an ISR whose CPU
    /// frame carries an error code (the CPU aligns rsp before pushing the frame).
    pub entry_off: i64,
    /// GPRs that must hold their entry value at `ret`; empty where no `ret` is expected (ISRs).
    pub callee_saved: &'static [RegId],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finding {
    MisalignedCall { at: usize, off: i64 },
    UnbalancedRet { at: usize, off: i64 },
}

/// `None` = unknown. `frame` is `off` at the last `mov rbp, rsp` while rbp still holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct State {
    pub off: Option<i64>,
    pub frame: Option<i64>,
}

impl State {
    pub(super) fn entry(entry_off: i64) -> State {
        State { off: Some(entry_off), frame: None }
    }

    pub(super) fn join(self, other: State) -> State {
        let agree = |a: Option<i64>, b: Option<i64>| if a == b { a } else { None };
        State { off: agree(self.off, other.off), frame: agree(self.frame, other.frame) }
    }

    fn shift(self, delta: i64) -> State {
        State { off: self.off.and_then(|o| o.checked_add(delta)), ..self }
    }
}

/// Verify every function in `fns`; returns at most one diagnostic per (function, kind).
pub(super) fn verify(
    ir: &IrArena,
    fns: &[UnsafeFn],
    instr_to_lambda: &HashMap<IrNodeId, u32>,
    label_to_instr: &HashMap<String, IrNodeId>,
) -> Vec<Diagnostic> {
    let wanted: HashMap<u32, &UnsafeFn> = fns.iter().map(|f| (f.lambda_id, f)).collect();
    let ids: HashSet<u32> = wanted.keys().copied().collect();
    let mut diags = Vec::new();
    for f in fn_streams(ir, &ids, instr_to_lambda, label_to_instr) {
        let name = &f.name;
        let UnsafeFn { entry_off, callee_saved, .. } = *wanted[&f.lambda_id];
        for finding in analyze(&f.instrs, &f.labels, entry_off) {
            let (code, at, msg) = match finding {
                Finding::MisalignedCall { at, off } => (
                    1709,
                    at,
                    format!("call in `{name}` with rsp misaligned: {off} bytes pushed since entry, need 8 (mod 16)"),
                ),
                Finding::UnbalancedRet { at, off } => (
                    1710,
                    at,
                    format!("ret in `{name}` with stack unbalanced: {off} bytes pushed since entry, expected {entry_off}"),
                ),
            };
            let code = DiagnosticCode::new(Category::B, Severity::Warning, code)
                .expect("B1709/B1710 are in the B range");
            let mut diag = Diagnostic::warning(code).message(msg);
            if let Some(node) = ir.get(f.ids[at]) {
                diag = diag.with_span(node.span);
            }
            diags.push(diag.finish());
        }
        diags.extend(callee_saved::diagnostics(ir, &f, entry_off, callee_saved));
    }
    diags
}

/// Forward dataflow over one function's instruction stream.
pub(super) fn analyze(instrs: &[&Instruction], labels: &HashMap<&str, usize>, entry_off: i64) -> Vec<Finding> {
    // Push width differs outside long mode; out of scope.
    if instrs.is_empty() || instrs.iter().any(|i| i.mode != InstrMode::Mode64) {
        return Vec::new();
    }
    let mut states: Vec<Option<State>> = vec![None; instrs.len()];
    states[0] = Some(State { off: Some(entry_off), frame: None });
    let mut work = vec![0usize];
    while let Some(i) = work.pop() {
        let Some(s) = states[i] else { continue };
        let out = transfer(instrs[i], s);
        for succ in successors(i, instrs, labels) {
            let merged = states[succ].map_or(out, |old| old.join(out));
            if states[succ] != Some(merged) {
                states[succ] = Some(merged);
                work.push(succ);
            }
        }
    }

    let mut call = None;
    let mut ret = None;
    for (at, (inst, s)) in instrs.iter().zip(&states).enumerate() {
        let Some(off) = s.and_then(|s| s.off) else { continue };
        match inst.mnemonic {
            Mnemonic::Call if call.is_none() && (off + 8).rem_euclid(16) != 0 => {
                call = Some(Finding::MisalignedCall { at, off });
            }
            Mnemonic::Ret if ret.is_none() && off != entry_off => {
                ret = Some(Finding::UnbalancedRet { at, off });
            }
            _ => {}
        }
    }
    call.into_iter().chain(ret).collect()
}

pub(super) fn transfer(inst: &Instruction, s: State) -> State {
    use Operand::{MemSib, Reg};
    const RSP: RegId = abi::RSP;
    const RBP: RegId = abi::RBP;
    match (&inst.mnemonic, inst.operands.as_slice()) {
        (Mnemonic::Push | Mnemonic::Pushfq, _) => s.shift(8),
        (Mnemonic::Popfq, _) => s.shift(-8),
        (Mnemonic::Pop, [Reg(RSP)]) => State { off: None, ..s },
        (Mnemonic::Pop, [Reg(RBP)]) => State { frame: None, ..s.shift(-8) },
        (Mnemonic::Pop, _) => s.shift(-8),
        (Mnemonic::Sub, [Reg(RSP), Operand::Imm64(v)]) => s.shift(*v),
        (Mnemonic::Add, [Reg(RSP), Operand::Imm64(v)]) => {
            v.checked_neg().map_or(State { off: None, ..s }, |d| s.shift(d))
        }
        (Mnemonic::Mov, [Reg(RSP), Reg(RBP)]) => State { off: s.frame, ..s },
        (Mnemonic::Mov, [Reg(RBP), Reg(RSP)]) => State { frame: s.off, ..s },
        (Mnemonic::Lea, [Reg(RSP), MemSib { base: RBP, index: None, disp, .. }]) => {
            State { off: s.frame.map(|k| k - i64::from(*disp)), ..s }
        }
        (Mnemonic::Lea, [Reg(RSP), MemSib { base: RSP, index: None, disp, .. }]) => {
            s.shift(-i64::from(*disp))
        }
        _ => State {
            off: if writes(inst, [RSP, SPL]) { None } else { s.off },
            frame: if writes(inst, [RBP, BPL]) { None } else { s.frame },
        },
    }
}

/// Conservative: treats the first register operand as written unless the
/// mnemonic only reads it; exchanges write every register operand.
pub(super) fn writes(inst: &Instruction, regs: [RegId; 2]) -> bool {
    let hit = |op: &Operand| matches!(op, Operand::Reg(r) if regs.contains(r));
    match inst.mnemonic {
        _ if first_operand_is_read_only(inst) => false,
        Mnemonic::Xchg | Mnemonic::LockXadd { .. } => inst.operands.iter().any(hit),
        // At 8 bits ids 4/5 name ah/ch; only spl/bpl alias rsp/rbp.
        Mnemonic::AluSized { width: IntWidth::W8, .. } => {
            matches!(inst.operands.first(), Some(Operand::Reg(r)) if regs.contains(r) && r.0 > 15)
        }
        _ => inst.operands.first().is_some_and(hit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_ir::SmallVec;
    use paideia_as_ir::instruction::AluOp;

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
    fn sym(n: &str) -> Operand {
        Operand::SymbolRef { name: n.into(), addend: 0 }
    }
    fn lbl(n: &str) -> Operand {
        Operand::LabelRef { name: n.into(), addend: 0 }
    }
    fn run(prog: &[Instruction], labels: &[(&'static str, usize)]) -> Vec<Finding> {
        let refs: Vec<&Instruction> = prog.iter().collect();
        analyze(&refs, &labels.iter().copied().collect(), 0)
    }

    #[test]
    fn aligned_call_is_quiet() {
        let p = [
            ins(Mnemonic::Push, &[reg(abi::RBX)]),
            ins(Mnemonic::Call, &[sym("g")]),
            ins(Mnemonic::Pop, &[reg(abi::RBX)]),
            ins(Mnemonic::Ret, &[]),
        ];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn call_at_entry_is_misaligned() {
        let p = [ins(Mnemonic::Call, &[sym("g")]), ins(Mnemonic::Ret, &[])];
        assert_eq!(run(&p, &[]), vec![Finding::MisalignedCall { at: 0, off: 0 }]);
    }

    #[test]
    fn unbalanced_ret_is_flagged() {
        let p = [
            ins(Mnemonic::Sub, &[reg(abi::RSP), Operand::Imm64(24)]),
            ins(Mnemonic::Call, &[sym("g")]),
            ins(Mnemonic::Add, &[reg(abi::RSP), Operand::Imm64(16)]),
            ins(Mnemonic::Ret, &[]),
        ];
        assert_eq!(run(&p, &[]), vec![Finding::UnbalancedRet { at: 3, off: 8 }]);
    }

    #[test]
    fn conflicting_merge_goes_unknown() {
        // je skip; push rax; skip: call g; ret  -> off is 0 or 8 at the call.
        let p = [
            ins(Mnemonic::Jcc(paideia_as_ir::instruction::Cond::Eq), &[lbl("skip")]),
            ins(Mnemonic::Push, &[reg(abi::RAX)]),
            ins(Mnemonic::Call, &[sym("g")]),
            ins(Mnemonic::Ret, &[]),
        ];
        assert!(run(&p, &[("skip", 2)]).is_empty());
    }

    #[test]
    fn frame_idiom_restores_offset() {
        let p = [
            ins(Mnemonic::Push, &[reg(abi::RBP)]),
            ins(Mnemonic::Mov, &[reg(abi::RBP), reg(abi::RSP)]),
            ins(Mnemonic::And, &[reg(abi::RSP), reg(abi::RAX)]),
            ins(Mnemonic::Mov, &[reg(abi::RSP), reg(abi::RBP)]),
            ins(Mnemonic::Call, &[sym("g")]),
            ins(Mnemonic::Pop, &[reg(abi::RBP)]),
            ins(Mnemonic::Push, &[reg(abi::RAX)]),
            ins(Mnemonic::Ret, &[]),
        ];
        assert_eq!(run(&p, &[]), vec![Finding::UnbalancedRet { at: 7, off: 8 }]);
    }

    #[test]
    fn unknown_rsp_write_silences_checks() {
        let p = [
            ins(Mnemonic::Mov, &[reg(abi::RSP), reg(abi::RAX)]),
            ins(Mnemonic::Call, &[sym("g")]),
            ins(Mnemonic::Ret, &[]),
        ];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn narrow_writes_to_rsp_alias_are_tracked_by_width() {
        let alu = |width, r| ins(Mnemonic::AluSized { op: AluOp::Add, width }, &[reg(r), Operand::Imm64(1)]);
        let prog = |i| [i, ins(Mnemonic::Call, &[sym("g")]), ins(Mnemonic::Ret, &[])];
        // `add ah, 1` leaves rsp alone, so the misaligned call is still seen.
        assert_eq!(run(&prog(alu(IntWidth::W8, abi::RSP)), &[]), vec![Finding::MisalignedCall { at: 1, off: 0 }]);
        // `add spl, 1` and `add esp, 1` make rsp unknown.
        assert!(run(&prog(alu(IntWidth::W8, SPL)), &[]).is_empty());
        assert!(run(&prog(alu(IntWidth::W32, abi::RSP)), &[]).is_empty());
    }

    #[test]
    fn tail_jmp_ends_path() {
        let p = [ins(Mnemonic::Push, &[reg(abi::RAX)]), ins(Mnemonic::Jmp, &[sym("g")]), ins(Mnemonic::Ret, &[])];
        assert!(run(&p, &[]).is_empty());
    }
}
