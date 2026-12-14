//! Callee-saved verifier for unsafe-bodied functions (B1711): warns when `ret` runs
//! while a callee-saved register no longer holds its entry value. Forward dataflow on
//! top of the stack-ABI pass's `off`, so pushes and stack stores pair with pops and reloads.

use std::collections::BTreeMap;

use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity};
use paideia_as_ir::instruction::{Instruction, IntWidth, Mnemonic, Operand, RegId};
use paideia_as_ir::{IrArena, abi};

use super::r11_live::{gpr_name, render};
use super::stack_abi::{self, SPL, State};
use super::unsafe_cfg::{FnStream, first_operand_is_read_only, successors};

/// Why a callee-saved register is reported at `ret`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    /// Instruction `i` wrote it.
    At(usize),
    /// It holds another register's entry value (a mismatched pop or copy).
    Holds(RegId),
    /// Paths that disagree on its content merge before the `ret`.
    Merge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Finding {
    pub reg: RegId,
    pub ret: usize,
    pub cause: Cause,
}

/// What a GPR or stack slot holds, relative to the entry values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Val {
    Entry(RegId),
    /// Not an entry value on at least one path; `Some(i)`: instruction `i` wrote it.
    Other(Option<usize>),
    /// Top: never reported.
    Unknown,
}

impl Val {
    /// May-join: a value lost on one path stays lost, so it is still reported; only
    /// `Unknown` absorbs. Disagreeing entry values cannot be restored by a later copy.
    fn join(self, o: Val) -> Val {
        match (self, o) {
            (a, b) if a == b => a,
            (Val::Unknown, _) | (_, Val::Unknown) => Val::Unknown,
            (Val::Other(Some(a)), Val::Other(Some(b))) => Val::Other(Some(a.min(b))),
            (Val::Other(a), Val::Other(b)) => Val::Other(a.or(b)),
            (Val::Other(a), Val::Entry(_)) | (Val::Entry(_), Val::Other(a)) => Val::Other(a),
            (Val::Entry(_), Val::Entry(_)) => Val::Other(None),
        }
    }
}

/// Where a memory operand points.
#[derive(Clone, Copy)]
enum Loc {
    /// The 8 bytes at this depth below the entry rsp.
    Slot(i64),
    /// The stack, at an address the pass cannot resolve.
    Stack,
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Regs {
    stack: State,
    gpr: [Val; 16],
    /// Slots by depth below the entry rsp; an absent slot is Unknown.
    slots: BTreeMap<i64, Val>,
    /// An entry value or a stack address reached untracked memory, so untracked loads may return an entry value.
    escaped: bool,
}

impl Regs {
    /// Only callee-saved entry values are worth tracking; the rest start as plain values.
    fn entry(entry_off: i64, callee_saved: &[RegId]) -> Regs {
        let mut gpr = [Val::Other(None); 16];
        for &r in callee_saved {
            gpr[usize::from(r.0)] = Val::Entry(r);
        }
        Regs { stack: State::entry(entry_off), gpr, slots: BTreeMap::new(), escaped: false }
    }

    fn join(&self, o: &Regs) -> Regs {
        let slots = self
            .slots
            .iter()
            .filter_map(|(d, v)| o.slots.get(d).map(|w| (*d, v.join(*w))))
            .filter(|(_, v)| *v != Val::Unknown)
            .collect();
        Regs {
            stack: self.stack.join(o.stack),
            gpr: std::array::from_fn(|i| self.gpr[i].join(o.gpr[i])),
            slots,
            escaped: self.escaped || o.escaped,
        }
    }

    /// A 64-bit source operand's value; `fresh` stands for a value no entry value can be.
    fn read(&self, op: &Operand, st: State, fresh: Val) -> Val {
        match op {
            Operand::Reg(abi::RSP) | Operand::Imm64(_) | Operand::SymbolRef { .. } | Operand::LabelRef { .. } => fresh,
            Operand::Reg(r) if r.0 < 16 => self.gpr[usize::from(r.0)],
            _ => loc(op, st).map_or(Val::Unknown, |l| self.load(l, fresh)),
        }
    }

    fn load(&self, l: Loc, fresh: Val) -> Val {
        match l {
            Loc::Slot(d) => self.slots.get(&d).copied().unwrap_or(Val::Unknown),
            Loc::Stack => Val::Unknown,
            Loc::Elsewhere if self.escaped => Val::Unknown,
            Loc::Elsewhere => fresh,
        }
    }

    /// An 8-byte store; `Unknown` also stands for partial or read-modify-write stores.
    fn store(&mut self, l: Loc, v: Val) {
        let escapes = matches!(v, Val::Entry(_));
        match l {
            Loc::Slot(d) => {
                self.slots.retain(|k, _| *k <= d - 8 || *k >= d + 8);
                if v != Val::Unknown {
                    self.slots.insert(d, v);
                }
            }
            Loc::Stack => {
                self.slots.clear();
                self.escaped |= escapes;
            }
            Loc::Elsewhere => self.escaped |= escapes,
        }
    }

    /// Write `v` to a register operand, or store it through a memory operand.
    fn put(&mut self, inst: &Instruction, op: &Operand, v: Val, at: usize, st: State) {
        match op {
            Operand::Reg(r) => match gpr_of(inst, *r) {
                // The site recorded is the write into this register, not an earlier one.
                Some((i, true)) => self.gpr[i] = if let Val::Other(_) = v { Val::Other(Some(at)) } else { v },
                Some((i, false)) => {
                    self.gpr[i] = Val::Unknown;
                    self.gpr[i - 4] = Val::Unknown;
                }
                None => {}
            },
            _ => {
                if let Some(l) = loc(op, st) {
                    self.store(l, v);
                }
            }
        }
    }

    /// Callees keep the SysV callee-saved set; a callee of unknown ABI may clobber the rest.
    fn call(&mut self, callee_saved: &[RegId], at: usize) {
        for (n, v) in (0u8..).zip(self.gpr.iter_mut()) {
            let r = RegId(n);
            if r == abi::RSP || abi::SYSV_CALLEE_SAVED.contains(&r) {
                continue;
            }
            *v = if callee_saved.contains(&r) { Val::Unknown } else { Val::Other(Some(at)) };
        }
    }
}

fn loc(op: &Operand, st: State) -> Option<Loc> {
    match op {
        Operand::MemSib { base: base @ (abi::RSP | abi::RBP), index, disp, .. } => {
            let anchor = if *base == abi::RSP { st.off } else { st.frame };
            Some(match (index, anchor) {
                (None, Some(k)) => Loc::Slot(k - i64::from(*disp)),
                _ => Loc::Stack,
            })
        }
        Operand::MemSib { .. }
        | Operand::MemDisp { .. }
        | Operand::MemRipRel { .. }
        | Operand::MemRipRelSym { .. }
        | Operand::MemSeg { .. }
        | Operand::MemSymIndexed { .. }
        | Operand::MemDispIndexed { .. } => Some(Loc::Elsewhere),
        _ => None,
    }
}

/// Byte forms, where register ids 4..=7 may mean ah..bh rather than spl..dil.
fn is_byte_form(m: Mnemonic) -> bool {
    use IntWidth::W8;
    matches!(
        m,
        Mnemonic::Setcc(_)
            | Mnemonic::AluSized { width: W8, .. }
            | Mnemonic::MovSized { width: W8 }
            | Mnemonic::Rol { width: W8 }
            | Mnemonic::Ror { width: W8 }
            | Mnemonic::Adc { width: W8 }
            | Mnemonic::Sbb { width: W8 }
            | Mnemonic::LockXadd { width: W8 }
    )
}

/// The GPR a register operand names, and whether that is certain: a byte-form id
/// 4..=7 is either the high byte of `id - 4` or the low byte of `id`.
fn gpr_of(inst: &Instruction, r: RegId) -> Option<(usize, bool)> {
    match r.0 {
        4..=7 if is_byte_form(inst.mnemonic) => Some((usize::from(r.0), false)),
        0..=15 => Some((usize::from(r.0), true)),
        33..=36 => Some((usize::from(r.0 - 29), true)),
        _ => None,
    }
}

/// GPRs written beyond the explicit operands, by index.
fn implicit_writes(inst: &Instruction) -> &'static [usize] {
    match inst.mnemonic {
        Mnemonic::Cpuid => &[0, 1, 2, 3],
        Mnemonic::RepMovsb | Mnemonic::RepMovsq => &[1, 6, 7],
        Mnemonic::RepStosb | Mnemonic::RepStosq => &[1, 7],
        Mnemonic::Mul | Mnemonic::Div | Mnemonic::Idiv | Mnemonic::Rdtsc | Mnemonic::Rdmsr | Mnemonic::Xgetbv => {
            &[0, 2]
        }
        Mnemonic::Imul if inst.operands.len() == 1 => &[0, 2],
        Mnemonic::LockCmpxchg | Mnemonic::LockCmpxchg32 => &[0],
        Mnemonic::LockCmpxchg16b => &[0, 2],
        _ => &[],
    }
}

/// An rsp write the stack pass cannot follow: the code may now run on another stack.
fn is_stack_switch(inst: &Instruction, pre: State) -> bool {
    use Operand::{MemSib, Reg};
    if !stack_abi::writes(inst, [abi::RSP, SPL]) {
        return false;
    }
    match (inst.mnemonic, inst.operands.as_slice()) {
        (Mnemonic::Mov, [Reg(abi::RSP), Reg(abi::RBP)])
        | (Mnemonic::Lea, [Reg(abi::RSP), MemSib { base: abi::RBP, index: None, .. }]) => pre.frame.is_none(),
        (Mnemonic::Lea, [Reg(abi::RSP), MemSib { base: abi::RSP, index: None, .. }]) => false,
        (m, _) => {
            m.alu_op().is_none()
                && !matches!(m, Mnemonic::AluSized { .. } | Mnemonic::Adc { .. } | Mnemonic::Sbb { .. })
        }
    }
}

/// A stack address copied into another register or memory makes stack slots reachable through untracked loads.
fn leaks_stack(inst: &Instruction, pre: State) -> bool {
    use Operand::{MemSib, Reg};
    let frame_reg = |r: &RegId| *r == abi::RSP || (*r == abi::RBP && pre.frame.is_some());
    match (inst.mnemonic, inst.operands.as_slice()) {
        (Mnemonic::Mov, [Reg(abi::RBP), Reg(abi::RSP)]) | (Mnemonic::Lea, [Reg(abi::RSP), _]) => false,
        (Mnemonic::Lea, [_, MemSib { base, .. }]) => frame_reg(base),
        (Mnemonic::Push | Mnemonic::Pop, _) => false,
        (_, [_, rest @ ..]) => rest.iter().any(|o| matches!(o, Reg(r) if frame_reg(r))),
        _ => false,
    }
}

fn step(inst: &Instruction, at: usize, s: &Regs, callee_saved: &[RegId]) -> Regs {
    let pre = s.stack;
    let post = stack_abi::transfer(inst, pre);
    if is_stack_switch(inst, pre) {
        return Regs { stack: post, gpr: [Val::Unknown; 16], slots: BTreeMap::new(), escaped: true };
    }
    let mut out = s.clone();
    out.stack = post;
    out.escaped |= leaks_stack(inst, pre);
    let fresh = Val::Other(Some(at));
    let push_slot = pre.off.map_or(Loc::Stack, |o| Loc::Slot(o + 8));
    match (inst.mnemonic, inst.operands.as_slice()) {
        (Mnemonic::Push, [src]) => {
            let v = out.read(src, pre, fresh);
            out.store(push_slot, v);
        }
        (Mnemonic::Pushfq, _) => out.store(push_slot, fresh),
        (Mnemonic::Pop, [dst]) => {
            let v = out.load(pre.off.map_or(Loc::Stack, Loc::Slot), fresh);
            out.put(inst, dst, v, at, post);
        }
        (
            Mnemonic::Mov | Mnemonic::MovSized { width: IntWidth::W64 } | Mnemonic::Movnti { width: IntWidth::W64 },
            [dst, src],
        ) => {
            let v = out.read(src, pre, fresh);
            out.put(inst, dst, v, at, pre);
        }
        (Mnemonic::Xchg | Mnemonic::LockXadd { .. }, ops) => {
            for op in ops {
                out.put(inst, op, Val::Unknown, at, pre);
            }
            out.escaped |= ops.iter().any(|o| loc(o, pre).is_some());
        }
        (Mnemonic::Call | Mnemonic::Syscall | Mnemonic::Int, _) => out.call(callee_saved, at),
        (_, ops) => {
            if let Some(first) = ops.first().filter(|_| !first_operand_is_read_only(inst)) {
                let v = if matches!(first, Operand::Reg(_)) { fresh } else { Val::Unknown };
                out.put(inst, first, v, at, pre);
            }
            for &i in implicit_writes(inst) {
                out.gpr[i] = fresh;
            }
            out.escaped |= matches!(inst.mnemonic, Mnemonic::RepMovsb | Mnemonic::RepMovsq);
        }
    }
    // Below rsp: dead, and an interrupt may overwrite it.
    if let Some(off) = out.stack.off {
        out.slots.retain(|d, _| *d <= off);
    }
    out
}

/// B1711 for one function stream.
pub(super) fn diagnostics(ir: &IrArena, f: &FnStream, entry_off: i64, callee_saved: &[RegId]) -> Vec<Diagnostic> {
    // The process entry point has no caller whose registers it must keep.
    if f.name == "_start" {
        return Vec::new();
    }
    let code = DiagnosticCode::new(Category::B, Severity::Warning, 1711).expect("B1711 is in the B range");
    analyze(&f.instrs, &f.labels, entry_off, callee_saved)
        .into_iter()
        .map(|c| {
            let how = match c.cause {
                Cause::At(i) => format!("`{}` overwrote it", render(f.instrs[i])),
                Cause::Holds(other) => format!("it holds the entry value of {}", gpr_name(other)),
                Cause::Merge => "paths reaching it leave different entry values in it".to_string(),
            };
            let msg = format!("ret in `{}` with callee-saved {} not restored: {how}", f.name, gpr_name(c.reg));
            let mut diag = Diagnostic::warning(code).message(msg);
            if let Some(node) = ir.get(f.ids[c.ret]) {
                diag = diag.with_span(node.span);
            }
            if let Cause::At(i) = c.cause
                && let Some(node) = ir.get(f.ids[i])
            {
                diag = diag.with_label(node.span, "overwritten here");
            }
            diag.finish()
        })
        .collect()
}

/// Report each callee-saved register that some path reaches a `ret` without restoring.
pub(super) fn analyze(
    instrs: &[&Instruction],
    labels: &std::collections::HashMap<&str, usize>,
    entry_off: i64,
    callee_saved: &[RegId],
) -> Vec<Finding> {
    if callee_saved.is_empty()
        || !instrs.iter().any(|i| i.mnemonic == Mnemonic::Ret)
        || instrs.iter().any(|i| i.mode != paideia_as_ir::instruction::InstrMode::Mode64)
    {
        return Vec::new();
    }
    let mut states: Vec<Option<Regs>> = vec![None; instrs.len()];
    states[0] = Some(Regs::entry(entry_off, callee_saved));
    let mut work = vec![0usize];
    while let Some(i) = work.pop() {
        let Some(s) = &states[i] else { continue };
        let out = step(instrs[i], i, s, callee_saved);
        for succ in successors(i, instrs, labels) {
            let merged = states[succ].as_ref().map_or_else(|| out.clone(), |old| old.join(&out));
            if states[succ].as_ref() != Some(&merged) {
                states[succ] = Some(merged);
                work.push(succ);
            }
        }
    }

    let mut found: Vec<Finding> = Vec::new();
    for (ret, s) in states.iter().enumerate().filter(|(i, _)| instrs[*i].mnemonic == Mnemonic::Ret) {
        // An unbalanced `ret` (B1710) is a jump, not a return, e.g. `push rax; ret`.
        let Some(s) = s.as_ref().filter(|s| s.stack.off.is_none_or(|o| o == entry_off)) else { continue };
        for &reg in callee_saved {
            let cause = match s.gpr[usize::from(reg.0)] {
                Val::Entry(r) if r == reg => continue,
                Val::Unknown => continue,
                Val::Entry(other) => Cause::Holds(other),
                Val::Other(Some(i)) => Cause::At(i),
                Val::Other(None) => Cause::Merge,
            };
            if !found.iter().any(|f| f.reg == reg) {
                found.push(Finding { reg, ret, cause });
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_ir::SmallVec;
    use paideia_as_ir::instruction::{Cond, InstrMode, Scale};
    use std::collections::HashMap;

    const SYSV: &[RegId] = &abi::SYSV_CALLEE_SAVED;
    const MS: &[RegId] = &abi::MS_CALLEE_SAVED;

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
    fn rsp(disp: i32) -> Operand {
        Operand::MemSib { base: abi::RSP, index: None, scale: Scale::X1, disp }
    }
    fn mov(d: Operand, s: Operand) -> Instruction {
        ins(Mnemonic::Mov, &[d, s])
    }
    fn push(r: RegId) -> Instruction {
        ins(Mnemonic::Push, &[reg(r)])
    }
    fn pop(r: RegId) -> Instruction {
        ins(Mnemonic::Pop, &[reg(r)])
    }
    fn ret() -> Instruction {
        ins(Mnemonic::Ret, &[])
    }
    fn run_abi(prog: &[Instruction], labels: &[(&'static str, usize)], cs: &[RegId]) -> Vec<Finding> {
        let refs: Vec<&Instruction> = prog.iter().collect();
        let labels: HashMap<&str, usize> = labels.iter().copied().collect();
        analyze(&refs, &labels, 0, cs)
    }
    fn run(prog: &[Instruction], labels: &[(&'static str, usize)]) -> Vec<Finding> {
        run_abi(prog, labels, SYSV)
    }
    fn regs(found: &[Finding]) -> Vec<RegId> {
        found.iter().map(|f| f.reg).collect()
    }

    #[test]
    fn unsaved_clobber_is_flagged() {
        let p = [mov(reg(abi::RBX), reg(abi::RDI)), ret()];
        assert_eq!(run(&p, &[]), vec![Finding { reg: abi::RBX, ret: 1, cause: Cause::At(0) }]);
    }

    #[test]
    fn push_pop_pair_is_quiet() {
        let p = [push(abi::RBX), mov(reg(abi::RBX), reg(abi::RDI)), pop(abi::RBX), ret()];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn swapped_pops_flag_both() {
        let p = [push(abi::RBX), push(abi::R12), pop(abi::RBX), pop(abi::R12), ret()];
        assert_eq!(
            run(&p, &[]),
            vec![
                Finding { reg: abi::RBX, ret: 4, cause: Cause::Holds(abi::R12) },
                Finding { reg: abi::R12, ret: 4, cause: Cause::Holds(abi::RBX) },
            ]
        );
    }

    #[test]
    fn stack_store_and_reload_is_quiet() {
        let p = [
            ins(Mnemonic::Sub, &[reg(abi::RSP), Operand::Imm64(24)]),
            mov(rsp(8), reg(abi::RBX)),
            mov(reg(abi::RBX), Operand::Imm64(1)),
            mov(reg(abi::RBX), rsp(8)),
            ins(Mnemonic::Add, &[reg(abi::RSP), Operand::Imm64(24)]),
            ret(),
        ];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn restore_on_one_branch_only_is_flagged() {
        // push rbx; xor rbx, rbx; test rdi, rdi; je out; pop rbx; ret; out: add rsp, 8; ret
        let p = [
            push(abi::RBX),
            ins(Mnemonic::Xor, &[reg(abi::RBX), reg(abi::RBX)]),
            ins(Mnemonic::Test, &[reg(abi::RDI), reg(abi::RDI)]),
            ins(Mnemonic::Jcc(Cond::Eq), &[Operand::LabelRef { name: "out".into(), addend: 0 }]),
            pop(abi::RBX),
            ret(),
            ins(Mnemonic::Add, &[reg(abi::RSP), Operand::Imm64(8)]),
            ret(),
        ];
        assert_eq!(run(&p, &[("out", 6)]), vec![Finding { reg: abi::RBX, ret: 7, cause: Cause::At(1) }]);
    }

    #[test]
    fn merge_keeps_one_sided_clobber() {
        // test rdi, rdi; je out; mov rbx, 1; out: ret
        let p = [
            ins(Mnemonic::Test, &[reg(abi::RDI), reg(abi::RDI)]),
            ins(Mnemonic::Jcc(Cond::Eq), &[Operand::LabelRef { name: "out".into(), addend: 0 }]),
            mov(reg(abi::RBX), Operand::Imm64(1)),
            ret(),
        ];
        assert_eq!(regs(&run(&p, &[("out", 3)])), vec![abi::RBX]);
    }

    #[test]
    fn context_switch_is_silent() {
        let p = [
            push(abi::RBX),
            mov(Operand::MemSib { base: abi::RSI, index: None, scale: Scale::X1, disp: 0 }, reg(abi::RSP)),
            mov(reg(abi::RSP), Operand::MemSib { base: abi::RDI, index: None, scale: Scale::X1, disp: 0 }),
            pop(abi::RBX),
            mov(reg(abi::R12), Operand::MemSib { base: abi::RDI, index: None, scale: Scale::X1, disp: 8 }),
            ret(),
        ];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn rsi_is_callee_saved_only_under_ms() {
        let p = [mov(reg(abi::RSI), Operand::Imm64(0)), ret()];
        assert_eq!(regs(&run_abi(&p, &[], MS)), vec![abi::RSI]);
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn narrow_write_clobbers() {
        let p = [
            ins(
                Mnemonic::AluSized { op: paideia_as_ir::instruction::AluOp::Add, width: IntWidth::W32 },
                &[reg(abi::R12), Operand::Imm64(1)],
            ),
            ret(),
        ];
        assert_eq!(regs(&run(&p, &[])), vec![abi::R12]);
    }

    #[test]
    fn cpuid_clobbers_rbx() {
        let p = [ins(Mnemonic::Cpuid, &[]), ret()];
        assert_eq!(run(&p, &[]), vec![Finding { reg: abi::RBX, ret: 1, cause: Cause::At(0) }]);
    }

    #[test]
    fn call_keeps_sysv_callee_saved_and_drops_ms_extras() {
        let call = ins(Mnemonic::Call, &[Operand::SymbolRef { name: "g".into(), addend: 0 }]);
        let p = [
            ins(Mnemonic::Sub, &[reg(abi::RSP), Operand::Imm64(8)]),
            call,
            ins(Mnemonic::Add, &[reg(abi::RSP), Operand::Imm64(8)]),
            ret(),
        ];
        assert!(run_abi(&p, &[], MS).is_empty());
    }

    #[test]
    fn copy_through_caller_saved_register_restores() {
        let p = [
            mov(reg(abi::RAX), reg(abi::RBX)),
            mov(reg(abi::RBX), Operand::Imm64(3)),
            mov(reg(abi::RBX), reg(abi::RAX)),
            ret(),
        ];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn reload_through_escaped_pointer_is_unknown() {
        let mem = Operand::MemSib { base: abi::RDI, index: None, scale: Scale::X1, disp: 0 };
        let p = [
            mov(mem.clone(), reg(abi::RBX)),
            mov(reg(abi::RBX), Operand::Imm64(3)),
            mov(reg(abi::RBX), mem.clone()),
            ret(),
        ];
        assert!(run(&p, &[]).is_empty());
        // Without the save, the load is a clobber.
        let p = [mov(reg(abi::RBX), mem), ret()];
        assert_eq!(regs(&run(&p, &[])), vec![abi::RBX]);
    }

    #[test]
    fn push_ret_jump_is_not_a_return() {
        let p = [mov(reg(abi::RBX), Operand::Imm64(1)), push(abi::RAX), ret()];
        assert!(run(&p, &[]).is_empty());
    }

    #[test]
    fn frame_pointer_idiom_is_quiet() {
        let p = [
            push(abi::RBP),
            mov(reg(abi::RBP), reg(abi::RSP)),
            ins(Mnemonic::And, &[reg(abi::RSP), Operand::Imm64(-16)]),
            mov(reg(abi::RSP), reg(abi::RBP)),
            pop(abi::RBP),
            ret(),
        ];
        assert!(run(&p, &[]).is_empty());
    }
}
