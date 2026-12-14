//! Stack-ABI verifier for unsafe-bodied functions: warns on a `call` with rsp
//! misaligned for SysV (B1709) and on a `ret` with the stack unbalanced (B1710).
//! Unsafe bodies get no compiler prologue, so rsp is 8 (mod 16) at entry and the
//! pass tracks `off`, the bytes pushed since entry. It never changes emitted bytes.

use std::collections::{BTreeMap, HashMap};

use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity};
use paideia_as_ir::instruction::{InstrMode, Instruction, Mnemonic, Operand, RegId};
use paideia_as_ir::{IrArena, IrNodeId, abi};

/// Low-byte aliases of rsp/rbp in the `RegId` numbering.
const SPL: RegId = RegId(33);
const BPL: RegId = RegId(34);

/// One unsafe-bodied function to verify.
pub(super) struct UnsafeFn {
    pub lambda_id: u32,
    /// `off` at the first instruction: 0 after a `call`, 8 for an ISR whose CPU
    /// frame carries an error code (the CPU aligns rsp before pushing the frame).
    pub entry_off: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Finding {
    MisalignedCall { at: usize, off: i64 },
    UnbalancedRet { at: usize, off: i64 },
}

/// `None` = unknown. `frame` is `off` at the last `mov rbp, rsp` while rbp still holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    off: Option<i64>,
    frame: Option<i64>,
}

impl State {
    fn join(self, other: State) -> State {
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
    let wanted: HashMap<u32, i64> = fns.iter().map(|f| (f.lambda_id, f.entry_off)).collect();
    let mut by_fn: BTreeMap<u32, Vec<(u32, IrNodeId)>> = BTreeMap::new();
    for (id, inst) in ir.instructions().iter() {
        if let Some(lid) = instr_to_lambda.get(id).filter(|l| wanted.contains_key(l)) {
            by_fn.entry(*lid).or_default().push((inst.emission_order, *id));
        }
    }

    let mut diags = Vec::new();
    for (lid, mut order) in by_fn {
        // The text emitter's order, so analysis sees the bytes as laid out.
        order.sort_unstable();
        let ids: Vec<IrNodeId> = order.into_iter().map(|(_, id)| id).collect();
        let instrs: Vec<&Instruction> =
            ids.iter().filter_map(|id| ir.instructions().get(*id)).collect();
        let pos: HashMap<IrNodeId, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let labels: HashMap<&str, usize> = label_to_instr
            .iter()
            .filter_map(|(name, id)| pos.get(id).map(|&i| (name.as_str(), i)))
            .collect();

        let name = IrNodeId::new(lid)
            .and_then(|n| ir.symbols().lookup_by_ir_node(n))
            .map_or_else(|| format!("<lambda {lid}>"), |s| s.name.clone());
        let entry_off = wanted[&lid];
        for finding in analyze(&instrs, &labels, entry_off) {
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
            if let Some(node) = ir.get(ids[at]) {
                diag = diag.with_span(node.span);
            }
            diags.push(diag.finish());
        }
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

fn local_target(inst: &Instruction, labels: &HashMap<&str, usize>) -> Option<usize> {
    match inst.operands.first() {
        Some(Operand::LabelRef { name, addend: 0 }) => labels.get(name.as_str()).copied(),
        _ => None,
    }
}

fn successors(i: usize, instrs: &[&Instruction], labels: &HashMap<&str, usize>) -> Vec<usize> {
    let inst = instrs[i];
    let next = (i + 1 < instrs.len()).then_some(i + 1);
    match inst.mnemonic {
        Mnemonic::Ret
        | Mnemonic::Iret
        | Mnemonic::Iretq
        | Mnemonic::Sysret
        | Mnemonic::Ud2
        | Mnemonic::FarJmp => Vec::new(),
        // A non-local jmp is a tail call or jump table: the path leaves the function.
        Mnemonic::Jmp => local_target(inst, labels).into_iter().collect(),
        Mnemonic::Jcc(_) => next.into_iter().chain(local_target(inst, labels)).collect(),
        _ => next.into_iter().collect(),
    }
}

fn transfer(inst: &Instruction, s: State) -> State {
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
fn writes(inst: &Instruction, regs: [RegId; 2]) -> bool {
    let hit = |op: &Operand| matches!(op, Operand::Reg(r) if regs.contains(r));
    match inst.mnemonic {
        Mnemonic::Cmp
        | Mnemonic::CmpSized { .. }
        | Mnemonic::Test
        | Mnemonic::Bt { .. }
        | Mnemonic::Push
        | Mnemonic::Call
        | Mnemonic::Jmp
        | Mnemonic::Out { .. }
        | Mnemonic::MovCr { write: true }
        | Mnemonic::MovDr { write: true } => false,
        Mnemonic::Xchg | Mnemonic::LockXadd { .. } => inst.operands.iter().any(hit),
        _ => inst.operands.first().is_some_and(hit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_ir::SmallVec;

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
    fn tail_jmp_ends_path() {
        let p = [ins(Mnemonic::Push, &[reg(abi::RAX)]), ins(Mnemonic::Jmp, &[sym("g")]), ins(Mnemonic::Ret, &[])];
        assert!(run(&p, &[]).is_empty());
    }
}
