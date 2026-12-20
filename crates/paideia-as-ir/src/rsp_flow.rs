//! rsp tracking over hand-written long-mode code: `off`, the bytes pushed since
//! function entry, at each instruction. The stack-ABI verifier (B1709-B1711) and
//! the call emitter's padding inside `unsafe` bodies share it, so the pad the
//! emitter picks is the one the verifier checks (#1617).

use std::collections::HashMap;

use crate::abi;
use crate::instruction::{AluOp, InstrMode, Instruction, Mnemonic, Operand, RegId};

/// Low-byte alias of rsp in the `RegId` numbering.
pub const SPL: RegId = RegId(33);
/// Low-byte alias of rbp in the `RegId` numbering.
pub const BPL: RegId = RegId(34);

/// `None` = unknown. `frame` is `off` at the last `mov rbp, rsp` while rbp still holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// Bytes pushed since entry.
    pub off: Option<i64>,
    /// `off` saved in rbp by `mov rbp, rsp`.
    pub frame: Option<i64>,
}

impl State {
    /// The state at a function's first instruction.
    #[must_use]
    pub fn entry(entry_off: i64) -> State {
        State { off: Some(entry_off), frame: None }
    }

    /// Merge of two paths: a field the paths disagree on becomes unknown.
    #[must_use]
    pub fn join(self, other: State) -> State {
        let agree = |a: Option<i64>, b: Option<i64>| if a == b { a } else { None };
        State { off: agree(self.off, other.off), frame: agree(self.frame, other.frame) }
    }

    fn shift(self, delta: i64) -> State {
        State { off: self.off.and_then(|o| o.checked_add(delta)), ..self }
    }
}

/// The state after `inst`.
#[must_use]
pub fn transfer(inst: &Instruction, s: State) -> State {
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
#[must_use]
pub fn writes(inst: &Instruction, regs: [RegId; 2]) -> bool {
    let hit = |op: &Operand| matches!(op, Operand::Reg(r) if regs.contains(r));
    match inst.mnemonic {
        _ if first_operand_is_read_only(inst) => false,
        Mnemonic::Xchg | Mnemonic::LockXadd { .. } => inst.operands.iter().any(hit),
        _ => inst.operands.first().is_some_and(hit),
    }
}

/// True when the mnemonic never writes its first operand (it only reads it, or the
/// operand is a source like `div`'s divisor).
#[must_use]
pub fn first_operand_is_read_only(inst: &Instruction) -> bool {
    match inst.mnemonic {
        Mnemonic::Imul => inst.operands.len() == 1,
        Mnemonic::AluSized { op, .. } => op == AluOp::Test,
        Mnemonic::MovCr { write } | Mnemonic::MovDr { write } => write,
        Mnemonic::Vmovdqu { is_store } => is_store,
        m => matches!(
            m,
            Mnemonic::Cmp
                | Mnemonic::CmpSized { .. }
                | Mnemonic::Test
                | Mnemonic::Bt { .. }
                | Mnemonic::Push
                | Mnemonic::Call
                | Mnemonic::Jmp
                | Mnemonic::Jcc(_)
                | Mnemonic::Out { .. }
                | Mnemonic::Ltr
                | Mnemonic::Invpcid
                | Mnemonic::Mul
                | Mnemonic::Div
                | Mnemonic::Idiv
                | Mnemonic::Ucomisd
                | Mnemonic::Ucomiss
                | Mnemonic::Comisd
                | Mnemonic::Comiss
        ),
    }
}

fn local_target(inst: &Instruction, labels: &HashMap<&str, usize>) -> Option<usize> {
    match inst.operands.first() {
        Some(Operand::LabelRef { name, addend: 0 }) => labels.get(name.as_str()).copied(),
        _ => None,
    }
}

/// True when control can reach the next instruction in the stream.
#[must_use]
pub fn falls_through(inst: &Instruction) -> bool {
    !matches!(
        inst.mnemonic,
        Mnemonic::Ret
            | Mnemonic::Iret
            | Mnemonic::Iretq
            | Mnemonic::Sysret
            | Mnemonic::Ud2
            | Mnemonic::FarJmp
            | Mnemonic::Jmp
    )
}

/// Intra-function successors of instruction `i`; paths that leave the function have none.
#[must_use]
pub fn successors(i: usize, instrs: &[&Instruction], labels: &HashMap<&str, usize>) -> Vec<usize> {
    let inst = instrs[i];
    let next = (i + 1 < instrs.len() && falls_through(inst)).then_some(i + 1);
    // A non-local jmp is a tail call or jump table: the path leaves the function.
    let jump = matches!(inst.mnemonic, Mnemonic::Jmp | Mnemonic::Jcc(_)).then(|| local_target(inst, labels));
    next.into_iter().chain(jump.flatten()).collect()
}

/// Forward dataflow: the state on entry to each instruction (`None` = unreachable).
/// Push width differs outside long mode, so such a stream is left all `None`.
#[must_use]
pub fn solve(instrs: &[&Instruction], labels: &HashMap<&str, usize>, entry_off: i64) -> Vec<Option<State>> {
    let mut states: Vec<Option<State>> = vec![None; instrs.len()];
    if instrs.is_empty() || instrs.iter().any(|i| i.mode != InstrMode::Mode64) {
        return states;
    }
    states[0] = Some(State::entry(entry_off));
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
    states
}

/// The state just before position `at` in a stream solved by [`solve`], where `at`
/// may be `instrs.len()` (after the last instruction). Code inserted at `at` must
/// leave rsp as it found it, since `states[at]` already joins any jumps to `at`.
#[must_use]
pub fn state_before(at: usize, instrs: &[&Instruction], states: &[Option<State>], entry_off: i64) -> Option<State> {
    if let Some(s) = states.get(at) {
        return *s;
    }
    if instrs.iter().any(|i| i.mode != InstrMode::Mode64) {
        return None;
    }
    match instrs.last() {
        None => Some(State::entry(entry_off)),
        Some(last) if falls_through(last) => states.last().copied().flatten().map(|s| transfer(last, s)),
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SmallVec;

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

    fn off_before(prog: &[Instruction], at: usize) -> Option<i64> {
        let refs: Vec<&Instruction> = prog.iter().collect();
        let states = solve(&refs, &HashMap::new(), 0);
        state_before(at, &refs, &states, 0).and_then(|s| s.off)
    }

    #[test]
    fn state_before_tracks_pushes_and_the_stream_end() {
        let prog = [ins(Mnemonic::Push, &[Operand::Reg(abi::RBX)]), ins(Mnemonic::Push, &[Operand::Reg(abi::R12)])];
        assert_eq!(off_before(&prog, 0), Some(0));
        assert_eq!(off_before(&prog, 1), Some(8));
        assert_eq!(off_before(&prog, 2), Some(16));
        assert_eq!(off_before(&[], 0), Some(0));
    }

    #[test]
    fn nothing_falls_through_a_ret() {
        let prog = [ins(Mnemonic::Push, &[Operand::Reg(abi::RBX)]), ins(Mnemonic::Ret, &[])];
        assert_eq!(off_before(&prog, 2), None);
    }

    #[test]
    fn untracked_rsp_write_is_unknown() {
        let prog = [ins(Mnemonic::Mov, &[Operand::Reg(abi::RSP), Operand::Reg(abi::RAX)])];
        assert_eq!(off_before(&prog, 1), None);
    }
}
