//! Sequencing of a parallel move, for call-argument setup (#1629).
//!
//! Argument moves are simultaneous: every source is read before any destination is written.
//! [`sequence`] is the textbook topological sort with cycle breaking: a move goes once no pending
//! move reads what it writes, and a blocked cycle is turned with `xchg`, so no free register is
//! needed (Rideau, Serpette and Leroy, "Tilting at windmills with Coq: formal verification of a
//! compilation algorithm for parallel moves", JAR 41(3-4), 2008, verify the temporary-register
//! form). The earliest ready move always goes first, so an order that is already safe is kept.
//!
//! A load through a register is a move too: it reads its base like a source (#1631). A swap only
//! relocates the base of a load, so the load itself stays pending and runs through the new base.

use crate::instruction::RegId;

/// One move of a parallel set, described by the registers it reads and writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// Register written; `None` for a store to memory that no move of the set reads.
    pub dst: Option<RegId>,
    /// Register read; `None` for an immediate or a memory operand addressed through no destination.
    pub src: Option<RegId>,
    /// The value is the memory `src` points at, not `src` itself.
    pub load: bool,
    /// Staging register also written. Only a memory store with no register source may have one,
    /// and it must not be a destination of the set.
    pub scratch: Option<RegId>,
}

/// One instruction of a sequenced parallel move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Emit move `index` of the input, reading `src`: its source register after earlier swaps.
    Move {
        /// Position of the move in the input slice.
        index: usize,
        /// Register that holds the move's source value, or a load's base, now.
        src: Option<RegId>,
    },
    /// `xchg a, b`.
    Swap(RegId, RegId),
}

/// Two moves of the set write the same register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuplicateDst(pub RegId);

/// Order `moves` so executing the steps in turn equals executing the moves simultaneously.
///
/// Register moves whose source already is their destination are dropped. Registers other than the
/// destinations and scratch registers are left unchanged.
pub fn sequence(moves: &[Move]) -> Result<Vec<Step>, DuplicateDst> {
    for (i, m) in moves.iter().enumerate() {
        if let Some(d) = m.dst
            && moves[..i].iter().any(|n| n.dst == Some(d))
        {
            return Err(DuplicateDst(d));
        }
        debug_assert!(
            m.scratch.is_none_or(|s| m.dst.is_none() && m.src.is_none() && moves.iter().all(|n| n.dst != Some(s))),
            "scratch staging is only for register-free stores, through a non-destination register"
        );
        debug_assert!(!m.load || (m.dst.is_some() && m.src.is_some()), "a load has a base and a destination register");
    }

    let is_noop = |i: usize, src: Option<RegId>| !moves[i].load && moves[i].dst.is_some() && moves[i].dst == src;
    let mut pending: Vec<(usize, Option<RegId>)> =
        moves.iter().enumerate().map(|(i, m)| (i, m.src)).filter(|&(i, s)| !is_noop(i, s)).collect();
    let mut steps = Vec::with_capacity(pending.len());

    while !pending.is_empty() {
        let read_by_other =
            |k: usize, r: RegId| pending.iter().enumerate().any(|(j, &(_, s))| j != k && s == Some(r));
        let ready = (0..pending.len()).find(|&k| {
            let m = moves[pending[k].0];
            [m.dst, m.scratch].into_iter().flatten().all(|r| !read_by_other(k, r))
        });
        if let Some(k) = ready {
            let (index, src) = pending.remove(k);
            steps.push(Step::Move { index, src });
            continue;
        }

        // Nothing is ready, so the pending moves form disjoint cycles: each reads a register
        // exactly one other writes. Swapping completes a register move; a load then reads its
        // base from its own destination, which nothing else reads, so it is ready next.
        let k = (0..pending.len())
            .find(|&k| {
                let (i, src) = pending[k];
                moves[i].dst.is_some() && src.is_some_and(|s| pending.iter().any(|&(j, _)| moves[j].dst == Some(s)))
            })
            .expect("a blocked parallel move holds a register cycle");
        let (i, src) = pending[k];
        let (Some(d), Some(s)) = (moves[i].dst, src) else { unreachable!("cycle moves name two registers") };
        steps.push(Step::Swap(d, s));
        for (_, r) in pending.iter_mut() {
            if *r == Some(d) {
                *r = Some(s);
            } else if *r == Some(s) {
                *r = Some(d);
            }
        }
        pending.retain(|&(j, r)| !is_noop(j, r));
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::{R8, R9, R10, R11, RAX, RBX, RCX, RDI, RDX, RSI};
    use proptest::prelude::*;

    fn mv(dst: RegId, src: RegId) -> Move {
        Move { dst: Some(dst), src: Some(src), load: false, scratch: None }
    }
    fn load(dst: RegId, base: RegId) -> Move {
        Move { load: true, ..mv(dst, base) }
    }
    fn imm(dst: RegId) -> Move {
        Move { dst: Some(dst), src: None, load: false, scratch: None }
    }
    fn store(src: Option<RegId>, scratch: Option<RegId>) -> Move {
        Move { dst: None, src, load: false, scratch }
    }

    /// Runs `steps` over registers holding their own ids; a register-free source of move `i`
    /// yields `1000 + i`, and memory at address `a` holds `5000 + a`. Returns the final registers
    /// and the stored value per move index.
    fn run(moves: &[Move], steps: &[Step]) -> ([u64; 16], Vec<Option<u64>>) {
        let mut regs: [u64; 16] = core::array::from_fn(|r| r as u64);
        let mut stored = vec![None; moves.len()];
        for step in steps {
            match *step {
                Step::Move { index, src } => {
                    let m = moves[index];
                    if let Some(s) = m.scratch {
                        regs[s.0 as usize] = 0xdead;
                    }
                    let v = src.map_or(1000 + index as u64, |s| regs[s.0 as usize] + if m.load { 5000 } else { 0 });
                    match m.dst {
                        Some(d) => regs[d.0 as usize] = v,
                        None => stored[index] = Some(v),
                    }
                }
                Step::Swap(a, b) => regs.swap(a.0 as usize, b.0 as usize),
            }
        }
        (regs, stored)
    }

    /// Asserts the steps realise the parallel assignment.
    fn check(moves: &[Move]) -> Vec<Step> {
        let steps = sequence(moves).expect("distinct destinations");
        let (regs, stored) = run(moves, &steps);
        for (i, m) in moves.iter().enumerate() {
            let want = m.src.map_or(1000 + i as u64, |s| s.0 as u64 + if m.load { 5000 } else { 0 });
            match m.dst {
                Some(d) => assert_eq!(regs[d.0 as usize], want, "move {i} into {d:?}: {steps:?}"),
                None => assert_eq!(stored[i], Some(want), "store {i}: {steps:?}"),
            }
        }
        for r in 0..16u8 {
            let touched = moves.iter().any(|m| m.dst == Some(RegId(r)) || m.scratch == Some(RegId(r)));
            assert!(touched || regs[r as usize] == r as u64, "r{r} changed: {steps:?}");
        }
        steps
    }

    fn swaps(steps: &[Step]) -> usize {
        steps.iter().filter(|s| matches!(s, Step::Swap(..))).count()
    }

    #[test]
    fn identity_emits_nothing() {
        assert!(check(&[mv(RDI, RDI), mv(RSI, RSI)]).is_empty());
    }

    #[test]
    fn order_is_kept_unless_unsafe() {
        let steps = check(&[mv(RDI, RAX), mv(RSI, RDI), imm(RDX)]);
        assert_eq!(
            steps,
            [
                Step::Move { index: 1, src: Some(RDI) },
                Step::Move { index: 0, src: Some(RAX) },
                Step::Move { index: 2, src: None },
            ]
        );
        let steps = check(&[mv(RSI, RDI), mv(RDI, RAX), imm(RDX)]);
        assert!(steps.iter().enumerate().all(|(k, s)| matches!(s, Step::Move { index, .. } if *index == k)));
    }

    #[test]
    fn chain_is_reversed() {
        // The #1629 repro, minus its cycle: rcx<-rdi, rdx<-rsi, r8<-rdx, r9<-rcx.
        let moves = [mv(RCX, RDI), mv(RDX, RSI), mv(R8, RDX), mv(R9, RCX)];
        let steps = check(&moves);
        assert_eq!(swaps(&steps), 0);
        assert_eq!(steps.len(), 4);
    }

    #[test]
    fn two_cycle_is_one_swap() {
        let steps = check(&[mv(RDI, RSI), mv(RSI, RDI)]);
        assert_eq!(steps, [Step::Swap(RDI, RSI)]);
    }

    #[test]
    fn three_cycle_is_two_swaps() {
        let steps = check(&[mv(RDI, RSI), mv(RSI, RDX), mv(RDX, RDI)]);
        assert_eq!((steps.len(), swaps(&steps)), (2, 2));
    }

    #[test]
    fn cycle_with_chain() {
        // rdi<->rsi, and rdx, rcx read the cycle before it turns.
        let steps = check(&[mv(RDI, RSI), mv(RSI, RDI), mv(RDX, RDI), mv(RCX, RDX)]);
        assert_eq!(swaps(&steps), 1);
    }

    #[test]
    fn fan_out() {
        let steps = check(&[mv(RSI, RDI), mv(RDX, RDI), mv(RDI, RCX)]);
        assert_eq!((steps.len(), swaps(&steps)), (3, 0));
        check(&[mv(RDI, RSI), mv(RSI, RDI), mv(RDX, RSI), mv(RCX, RDI)]);
    }

    #[test]
    fn stores_read_before_their_source_is_overwritten() {
        // MS m5(a,b,c,d,e) from a SysV caller: e sits in r8.
        check(&[mv(RCX, RDI), mv(RDX, RSI), mv(R8, RDX), mv(R9, RCX), store(Some(R8), None)]);
    }

    #[test]
    fn scratch_store_waits_for_readers_of_scratch() {
        let steps = check(&[store(None, Some(R10)), mv(RDI, R10)]);
        assert_eq!(steps[0], Step::Move { index: 1, src: Some(R10) });
    }

    #[test]
    fn call_target_load_waits_for_r11_readers() {
        // #1631: the target moves into r11 after the argument held there leaves it.
        let steps = check(&[mv(R11, RCX), mv(RDI, R11)]);
        assert_eq!(steps, [Step::Move { index: 1, src: Some(R11) }, Step::Move { index: 0, src: Some(RCX) }]);
        // Target in the register its r11-held argument needs: one swap completes both.
        assert_eq!(check(&[mv(R11, RDI), mv(RDI, R11)]), [Step::Swap(R11, RDI)]);
    }

    #[test]
    fn load_on_a_cycle_runs_through_its_relocated_base() {
        let want = [Step::Swap(R11, RDI), Step::Move { index: 0, src: Some(R11) }];
        assert_eq!(check(&[load(R11, RDI), mv(RDI, R11)]), want);
        // r11 <- [rdi], rdi <- rsi, rsi <- r11
        let steps = check(&[load(R11, RDI), mv(RDI, RSI), mv(RSI, R11)]);
        assert_eq!((steps.len(), swaps(&steps)), (3, 2));
        // Two loads on one cycle.
        check(&[load(R11, RDI), load(RDI, R11)]);
    }

    #[test]
    fn load_through_its_own_destination_is_emitted() {
        assert_eq!(check(&[load(R11, R11)]), [Step::Move { index: 0, src: Some(R11) }]);
    }

    #[test]
    fn duplicate_destination_is_rejected() {
        assert_eq!(sequence(&[mv(RDX, RDI), imm(RDX)]), Err(DuplicateDst(RDX)));
    }

    const POOL: [RegId; 9] = [RAX, RCX, RDX, RBX, RSI, RDI, R8, R9, R11];

    proptest! {
        /// A permutation of up to six registers, presented in any order.
        #[test]
        fn permutations_match_parallel_assignment(
            (perm, order) in (0usize..=6).prop_flat_map(|n| {
                let ids: Vec<usize> = (0..n).collect();
                (Just(ids.clone()).prop_shuffle(), Just(ids).prop_shuffle())
            }),
        ) {
            let moves: Vec<Move> = order.iter().map(|&i| mv(POOL[i], POOL[perm[i]])).collect();
            let steps = check(&moves);
            let fixed = (0..perm.len()).filter(|&i| perm[i] == i).count();
            prop_assert!(steps.len() <= perm.len() - fixed);
        }

        /// Arbitrary sources (fan-out), immediates, loads, stores and staged stores.
        #[test]
        fn mixed_sets_match_parallel_assignment(
            dsts in Just(POOL.to_vec()).prop_shuffle(),
            picks in proptest::collection::vec((0usize..11, 0usize..6), 0..=9),
        ) {
            let mut moves = Vec::new();
            for (k, &(src, kind)) in picks.iter().enumerate() {
                let src = (src < POOL.len()).then(|| POOL[src]);
                moves.push(match kind {
                    0..=2 => Move { dst: Some(dsts[k]), src, load: false, scratch: None },
                    3 => Move { dst: Some(dsts[k]), src, load: src.is_some(), scratch: None },
                    4 => store(src, None),
                    _ => store(None, Some(R10)),
                });
            }
            check(&moves);
        }
    }

    #[test]
    fn true_permutations_of_six() {
        // Every permutation of six registers: 720 cases, each a set of disjoint cycles.
        fn perms(v: &mut Vec<usize>, k: usize, out: &mut Vec<Vec<usize>>) {
            if k == v.len() {
                out.push(v.clone());
            }
            for i in k..v.len() {
                v.swap(k, i);
                perms(v, k + 1, out);
                v.swap(k, i);
            }
        }
        let mut all = Vec::new();
        perms(&mut (0..6).collect(), 0, &mut all);
        for p in all {
            let moves: Vec<Move> = (0..6).map(|i| mv(POOL[i], POOL[p[i]])).collect();
            let steps = check(&moves);
            let fixed = (0..6).filter(|&i| p[i] == i).count();
            assert!(steps.len() <= 6 - fixed, "{p:?}: {steps:?}");
        }
    }
}
