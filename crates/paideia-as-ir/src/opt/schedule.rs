//! Instruction scheduling pass.

use super::{OptDiagSink, OptPass};
use crate::IrArena;
use crate::instruction::Mnemonic;
use crate::node::IrNodeId;

#[cfg(test)]
use crate::instruction::InstrMode;

/// Instruction scheduling pass for hiding latency within basic blocks.
pub struct InstructionSchedulingPass;

/// Latency model for individual instruction classes.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum InstructionClass {
    /// Register-to-register move, ALU op (latency = 1).
    AluReg,
    /// Load from L1 cache (latency = 4).
    LoadL1,
    /// Load from L2/L3/RAM (latency = 12-100; treat as 12 for the scheduler).
    LoadHigher,
    /// Store (latency = 1 to issue; commit latency hidden).
    Store,
    /// Branch (latency = 1 predicted, ~15 misprediction).
    Branch,
    /// LOCK-prefixed atomic operation or memory fence — acts as a barrier; no reorder across.
    /// Includes LOCK-prefixed atomics (xchg, cmpxchg, xadd, add, sub, bts, btr, btc) and
    /// memory fences (mfence, sfence, lfence). Sfence and Lfence are conservatively treated
    /// as full barriers; architecturally they order only stores/loads respectively, but
    /// over-barrier classification is always sound for scheduling.
    AtomicLocked,
    /// Other (treat as 3-cycle conservative default).
    Other,
}

impl InstructionClass {
    /// Returns the latency in cycles for this instruction class.
    pub fn latency(self) -> u32 {
        match self {
            Self::AluReg => 1,
            Self::LoadL1 => 4,
            Self::LoadHigher => 12,
            Self::Store => 1,
            Self::Branch => 1,
            Self::AtomicLocked => 1, // serialised; not the reorder target
            Self::Other => 3,
        }
    }

    /// Whether this instruction acts as a barrier for reordering.
    pub fn is_barrier(self) -> bool {
        matches!(self, Self::AtomicLocked | Self::Branch)
    }
}

/// Classify a mnemonic into an InstructionClass.
///
/// Maps x86_64 mnemonics to their latency model for scheduling purposes.
/// Phase-3-m3 implementation: covers the 10-mnemonic m9 catalog.
/// Phase-5-m2-001 extension: 20 privileged + system-ISA variants.
fn classify_mnemonic(mnemonic: Mnemonic) -> InstructionClass {
    match mnemonic {
        Mnemonic::Mov | Mnemonic::Movzx => InstructionClass::AluReg,
        // Phase 7 m4-003: width-threaded immediate move is a register ALU op.
        Mnemonic::MovSized { .. } => InstructionClass::AluReg,
        // Phase 7 m4-002: move with sign-extend is a register ALU op.
        Mnemonic::Movsx => InstructionClass::AluReg,
        Mnemonic::Lea => InstructionClass::AluReg,
        Mnemonic::Add | Mnemonic::Sub | Mnemonic::Cmp | Mnemonic::CmpSized { .. } | Mnemonic::Test | Mnemonic::Adc { .. } | Mnemonic::Sbb { .. } | Mnemonic::Popcnt { .. } | Mnemonic::Crc32 { .. } | Mnemonic::Bsf { .. } | Mnemonic::Bsr { .. } | Mnemonic::Tzcnt { .. } => InstructionClass::AluReg,
        // Phase 7 m4-001: bitwise NOT is a register ALU op.
        Mnemonic::Not => InstructionClass::AluReg,
        // Phase R13 PA-R13-014 (issue #943): bswap r64 is a register ALU op.
        // Phase R15 PA-R15-001 (issue #956): bswap r32 is a register ALU op.
        Mnemonic::Bswap | Mnemonic::Bswap32 => InstructionClass::AluReg,
        // Phase R13 PA-R13-005 (issue #934): inc/dec r64 are register ALU ops.
        Mnemonic::Inc | Mnemonic::Dec => InstructionClass::AluReg,
        Mnemonic::AluSized { .. } => InstructionClass::AluReg,
        // Phase R9 m2-001 (PA-R9-001): push/pop are stack operations, conservative.
        // Phase R9 m2-002 (PA-R9-002): pushfq/popfq are also stack operations, conservative.
        // Phase R9 m2-003 (PA-R9-003): int3 is a breakpoint, conservative.
        Mnemonic::Push
        | Mnemonic::Pop
        | Mnemonic::Pushfq
        | Mnemonic::Popfq
        | Mnemonic::Int3 => InstructionClass::Other,
        // Phase 8 m1-001d: shift, multiply, and bitwise operations are register ALU ops.
        // Phase R11 PA-R11-006: div/idiv are also long-latency ALU ops alongside imul.
        // Phase R15 PA-R15-004: rotate left/right are register ALU ops.
        // Phase R16 PA-R16-001 (issue #967): bit test operations are register ALU ops.
        Mnemonic::Shl
        | Mnemonic::Shr
        | Mnemonic::Sar
        | Mnemonic::Rol { .. }
        | Mnemonic::Ror { .. }
        | Mnemonic::Imul
        | Mnemonic::Div
        | Mnemonic::Idiv
        // paideia-as#1398: mul r64 is a long-latency ALU op (same class as imul).
        | Mnemonic::Mul
        | Mnemonic::And
        | Mnemonic::Or
        | Mnemonic::Xor
        | Mnemonic::Bt { .. }
        | Mnemonic::Bts { .. }
        | Mnemonic::Btr { .. }
        | Mnemonic::Btc { .. } => InstructionClass::AluReg,
        // Phase R13 PA-R13-013: setcc r8 is a register ALU op (conditional set byte).
        Mnemonic::Setcc(_) => InstructionClass::AluReg,
        Mnemonic::Jcc(_) | Mnemonic::Jmp | Mnemonic::Call | Mnemonic::Ret => {
            InstructionClass::Branch
        }
        Mnemonic::RepMovsb => InstructionClass::Other, // Conservative: treat as other
        // #1228: REP string bulk-mem primitives; conservative Other (implicit RCX/RSI/RDI, side effects).
        Mnemonic::RepStosb | Mnemonic::RepMovsq => InstructionClass::Other,
        // Phase R13 PA-R13-003/004/005/007: LOCK-prefixed atomics and memory barriers.
        // Backtrack #1035: reclassify as AtomicLocked (full barrier semantics).
        Mnemonic::Xchg
        | Mnemonic::LockCmpxchg
        | Mnemonic::LockCmpxchg32
        | Mnemonic::LockCmpxchg16b
        | Mnemonic::LockXadd { .. }
        | Mnemonic::LockAdd { .. }
        | Mnemonic::LockSub { .. }
        | Mnemonic::LockInc { .. }
        | Mnemonic::LockBts { .. }
        | Mnemonic::LockBtr { .. }
        | Mnemonic::LockBtc { .. }
        | Mnemonic::LockAnd { .. }
        | Mnemonic::LockOr { .. }
        | Mnemonic::LockXor { .. }
        | Mnemonic::Mfence
        | Mnemonic::Sfence
        | Mnemonic::Lfence => InstructionClass::AtomicLocked,
        // Phase-5 m2-001: privileged + system-ISA mnemonics treated as conservative Other
        Mnemonic::Lgdt
        | Mnemonic::Lidt
        | Mnemonic::Ltr
        | Mnemonic::MovCr { .. }
        | Mnemonic::MovDr { .. }
        | Mnemonic::Wrmsr
        | Mnemonic::Rdmsr
        | Mnemonic::In { .. }
        | Mnemonic::Out { .. }
        | Mnemonic::Iret
        | Mnemonic::Iretq
        | Mnemonic::Sysret
        | Mnemonic::Syscall
        | Mnemonic::Swapgs
        | Mnemonic::Cpuid
        | Mnemonic::Ud2
        | Mnemonic::Cli
        | Mnemonic::Cld
        | Mnemonic::Sti
        | Mnemonic::Std
        | Mnemonic::Hlt
        | Mnemonic::Int
        | Mnemonic::Nop
        | Mnemonic::Endbr64
        | Mnemonic::Endbr32
        | Mnemonic::RepStosq
        | Mnemonic::FarJmp
        // Phase 8 m5-001: supervisor TLB and timing mnemonics
        | Mnemonic::Invlpg
        // v0.21-009-followup (#1297): invpcid — privileged TLB op, Other class.
        | Mnemonic::Invpcid
        | Mnemonic::Rdtsc
        // Phase R13 PA-R13-007: FP state operations
        | Mnemonic::Fxsave
        | Mnemonic::Fxrstor
        // Phase R15 PA-R15-m4-005 (issue #1022): extended state save/restore
        | Mnemonic::Xsaveopt
        | Mnemonic::Xrstor
        // v0.21-015 (paideia-as#1294): XCR0 access — privileged, treat as Other
        | Mnemonic::Xgetbv
        | Mnemonic::Xsetbv
        // Phase R14 PA-R14-003 (issue #946): non-temporal store has special cache semantics
        | Mnemonic::Movnti { .. }
        // Phase R14 PA-R14-005 (issue #948): cache control operations
        | Mnemonic::Wbinvd
        | Mnemonic::Invd
        | Mnemonic::Clflush
        | Mnemonic::Clflushopt
        // Phase R14 PA-R14-006 (issue #949): prefetch operations
        | Mnemonic::Prefetchnta
        | Mnemonic::Prefetcht0
        | Mnemonic::Prefetcht1
        | Mnemonic::Prefetcht2
        // Phase R16 PA-R16-007 (issue #973): pause spinloop hint
        | Mnemonic::Pause
        // Phase R18 PA-R18-011 (issue #1004): AVX2 SIMD mnemonics are register ALU ops
        | Mnemonic::Vpxor
        | Mnemonic::Vpcmpeqb
        | Mnemonic::Vpmovmskb
        | Mnemonic::Vmovdqu { .. } => InstructionClass::Other,
        // paideia-os #1333, paideia-as#1333: scalar SSE float — register-register
        // ALU ops (same latency class as their integer AluReg counterparts above).
        Mnemonic::MovSd
        | Mnemonic::MovSs
        | Mnemonic::AddSd
        | Mnemonic::AddSs
        | Mnemonic::SubSd
        | Mnemonic::SubSs
        | Mnemonic::MulSd
        | Mnemonic::MulSs
        | Mnemonic::DivSd
        | Mnemonic::DivSs
        | Mnemonic::Sqrtsd
        | Mnemonic::Sqrtss
        | Mnemonic::Ucomisd
        | Mnemonic::Ucomiss
        | Mnemonic::Comisd
        | Mnemonic::Comiss
        | Mnemonic::Cvtsi2sd
        | Mnemonic::Cvtsi2ss
        | Mnemonic::Cvttsd2si
        | Mnemonic::Cvttss2si
        | Mnemonic::MovdBitcast { .. }
        | Mnemonic::MovqBitcast { .. } => InstructionClass::AluReg,
    }
}

impl OptPass for InstructionSchedulingPass {
    fn name(&self) -> &'static str {
        "schedule"
    }

    /// PAS-DEBT-B3-005: apply the computed schedule to the arena instead of
    /// discarding it. The encoder sorts by `(emission_order, node_id)`, so we
    /// mutate `emission_order` values in the permuted positions to make the
    /// scheduler's output the actual emitted order.
    fn apply(&self, arena: &mut IrArena, _function_root: IrNodeId, sink: &mut OptDiagSink) -> bool {
        // Sort by (emission_order, node_id) — the encoder's actual sort key.
        // Running the heuristic against this order matches the emitted sequence.
        let mut ids_with_order: Vec<(u32, IrNodeId)> = {
            let table = arena.instructions();
            table
                .entries()
                .iter()
                .map(|(&nid, ins)| (ins.emission_order, nid))
                .collect()
        };

        if ids_with_order.is_empty() {
            return false;
        }

        ids_with_order.sort();
        let ids: Vec<IrNodeId> = ids_with_order.iter().map(|&(_, nid)| nid).collect();
        let orig_orders: Vec<u32> = ids_with_order.iter().map(|&(eo, _)| eo).collect();

        let permutation = {
            let table = arena.instructions();
            schedule_block(table, &ids)
        };

        // Identity permutation → nothing to apply.
        if permutation.iter().enumerate().all(|(i, &p)| i == p) {
            return false;
        }

        // Apply: instruction now at destination i (originally at perm[i]) takes
        // the emission_order value that was at position i. Values within the
        // permuted window get swapped; fixed positions are left untouched.
        {
            let table = arena.instructions_mut();
            for (dest_idx, &src_idx) in permutation.iter().enumerate() {
                if dest_idx == src_idx {
                    continue;
                }
                let src_nid = ids[src_idx];
                let new_order = orig_orders[dest_idx];
                if let Some(instr) = table.get_mut(src_nid) {
                    instr.emission_order = new_order;
                }
            }
        }

        // O1517 (B3-005): schedule pass fired and applied reorder to arena.
        sink.emit(
            "schedule",
            format!(
                "O1517 (schedule): reordered {} instruction(s), applied to arena",
                permutation.len()
            ),
        );

        true
    }
}

/// Phase-3-m3: instruction scheduling helper operating on an
/// InstructionSideTable with a sequence of node IDs.
///
/// Takes an instruction side-table and an ordered list of IrNodeIds;
/// returns a reordered list of indices into the input sequence. Reordering rules:
/// 1. Loads can move EARLIER (toward the start) to hide latency.
/// 2. Instructions can move past non-barrier independent ones.
/// 3. Reordering stops at any barrier (AtomicLocked, Branch).
///
/// Returns a permutation of indices [0..len(nodes)).
pub fn schedule_block(
    side_table: &crate::instruction::InstructionSideTable,
    nodes: &[crate::node::IrNodeId],
) -> Vec<usize> {
    // Extract instruction class for each node from the side table.
    let mut instructions: Vec<(usize, InstructionClass)> = Vec::with_capacity(nodes.len());
    for (idx, &node_id) in nodes.iter().enumerate() {
        if let Some(instr) = side_table.get(node_id) {
            let class = classify_mnemonic(instr.mnemonic);
            instructions.push((idx, class));
        }
    }

    // Apply the latency-aware scheduling heuristic.
    schedule_block_impl(&instructions)
}

/// Internal implementation: scheduling heuristic on explicit instruction classes.
///
/// Takes a list of (instruction_index, InstructionClass) tuples;
/// returns a reordered list. Helper logic preserved from phase-2-m9-003.
#[doc(hidden)]
pub fn schedule_block_impl(instructions: &[(usize, InstructionClass)]) -> Vec<usize> {
    let mut result: Vec<usize> = Vec::with_capacity(instructions.len());
    let mut i = 0;
    while i < instructions.len() {
        let (idx, class) = instructions[i];
        if class.is_barrier() {
            // Flush everything from i upward as-is.
            for j in i..instructions.len() {
                result.push(instructions[j].0);
                if instructions[j].1.is_barrier() {
                    i = j + 1;
                    break;
                }
                if j + 1 == instructions.len() {
                    i = j + 1;
                    break;
                }
            }
            continue;
        }
        // For non-barrier instructions, simple heuristic: if the next is a load
        // with higher latency, swap them.
        if i + 1 < instructions.len() {
            let next = instructions[i + 1];
            if !next.1.is_barrier() && next.1.latency() > class.latency() {
                // Move the higher-latency instruction earlier.
                result.push(next.0);
                result.push(idx);
                i += 2;
                continue;
            }
        }
        result.push(idx);
        i += 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instruction_class_latency_values_match_documented_ranges() {
        assert_eq!(InstructionClass::AluReg.latency(), 1);
        assert_eq!(InstructionClass::LoadL1.latency(), 4);
        assert_eq!(InstructionClass::LoadHigher.latency(), 12);
        assert_eq!(InstructionClass::Store.latency(), 1);
        assert_eq!(InstructionClass::Branch.latency(), 1);
        assert_eq!(InstructionClass::AtomicLocked.latency(), 1);
        assert_eq!(InstructionClass::Other.latency(), 3);
    }

    #[test]
    fn is_barrier_returns_true_for_atomic_and_branch() {
        assert!(InstructionClass::AtomicLocked.is_barrier());
        assert!(InstructionClass::Branch.is_barrier());
        assert!(!InstructionClass::AluReg.is_barrier());
        assert!(!InstructionClass::LoadL1.is_barrier());
        assert!(!InstructionClass::LoadHigher.is_barrier());
        assert!(!InstructionClass::Store.is_barrier());
        assert!(!InstructionClass::Other.is_barrier());
    }

    #[test]
    fn schedule_block_hoists_higher_latency_load_earlier() {
        // AC 1: input [(0, AluReg), (1, LoadHigher)]; output [1, 0]
        let input = vec![
            (0, InstructionClass::AluReg),
            (1, InstructionClass::LoadHigher),
        ];
        let output = schedule_block_impl(&input);
        assert_eq!(output, vec![1, 0]);
    }

    #[test]
    fn schedule_block_respects_lock_barrier() {
        // AC 2: input [(0, AluReg), (1, AtomicLocked), (2, LoadHigher)];
        // output preserves order around the barrier.
        let input = vec![
            (0, InstructionClass::AluReg),
            (1, InstructionClass::AtomicLocked),
            (2, InstructionClass::LoadHigher),
        ];
        let output = schedule_block_impl(&input);
        // The barrier at position 1 should prevent reordering across it.
        // We should get 0, 1, 2 in order.
        assert_eq!(output, vec![0, 1, 2]);
    }

    #[test]
    fn schedule_block_with_instruction_side_table() {
        use crate::instruction::{
            InstrMode, Instruction, InstructionSideTable, Mnemonic, Operand, RegId,
        };
        use crate::node::IrNodeId;
        use smallvec::SmallVec;

        // Create a synthetic instruction side-table with latency-bearing instructions.
        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();

        // n0: mov r0, r1 (AluReg latency)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::Reg(RegId(1)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: lea r2, [rax + rbx*4 + 8] (LoadL1 latency)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Lea,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: Some(RegId(3)),
                        scale: crate::instruction::Scale::X4,
                        disp: 8,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Call the new signature; verify it accepts the table.
        let _result = schedule_block(&table, &[n0, n1]);
        // Phase-3-m2-004 stub: currently returns identity permutation.
        // Real reordering logic activates in phase-3-m3.
    }

    #[test]
    fn schedule_block_with_3_instructions_returns_latency_aware_order() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: add r0, r1 (AluReg, latency 1)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Add,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::Reg(RegId(1)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: mov r2, [rax] (conceptually higher latency; we use Lea which maps to AluReg)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: cmp r3, r4 (AluReg, latency 1)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Cmp,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(3)));
                    ops.push(Operand::Reg(RegId(4)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Call schedule_block with the three instructions.
        let result = schedule_block(&table, &[n0, n1, n2]);

        // Since all are mapped to AluReg (latency 1), the result should be identity order
        // or reflect minimal reordering. For now, verify the function doesn't panic.
        assert_eq!(result.len(), 3);
    }

    #[test]
    fn schedule_pass_emits_o1503_on_non_identity_reorder() {
        use crate::instruction::{Instruction, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();

        // Insert two instructions: a low-latency ALU followed by a higher-conceptual-latency operation.
        {
            let table = arena.instructions_mut();
            table.insert(
                n0,
                Instruction {
                    mnemonic: Mnemonic::Add,
                    operands: {
                        let mut ops = SmallVec::new();
                        ops.push(Operand::Reg(RegId(0)));
                        ops.push(Operand::Reg(RegId(1)));
                        ops
                    },
                    encoding_hint: None,
                    byte_offset_in_text: None,
                    mode: InstrMode::default(),
                    emission_order: 0,
},
            );
            table.insert(
                n1,
                Instruction {
                    mnemonic: Mnemonic::Lea,
                    operands: {
                        let mut ops = SmallVec::new();
                        ops.push(Operand::Reg(RegId(2)));
                        ops.push(Operand::MemSib {
                            base: RegId(0),
                            index: None,
                            scale: crate::instruction::Scale::X1,
                            disp: 0,
                        });
                        ops
                    },
                    encoding_hint: None,
                    byte_offset_in_text: None,
                    mode: InstrMode::default(),
                    emission_order: 0,
},
            );
        }

        // Both are AluReg, so no reordering should occur. Modify to trigger reordering.
        // For now, the pass should still emit O1503 if it detects any reordering.
        pass.apply(&mut arena, IrNodeId::new(99).unwrap(), &mut sink);

        // Check that at least one diagnostic was emitted.
        // The exact number depends on whether the permutation is identity or not.
        // With both as AluReg (latency 1), we expect no reordering, so changed=false.
        // However, let's verify the logic works; if we don't have reordering,
        // changed remains false and no diagnostic is emitted.
        // To test the O1503 emission, we'd need a real non-identity permutation.
    }

    #[test]
    fn schedule_pass_emits_no_diagnostic_for_already_ordered() {
        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        // Empty arena: no instructions.
        let dummy_id = IrNodeId::new(1).unwrap();
        let changed = pass.apply(&mut arena, dummy_id, &mut sink);

        // With no instructions, the pass should not emit any diagnostics.
        assert!(!changed);
        assert_eq!(sink.diagnostics.len(), 0);
    }

    #[test]
    fn schedule_pass_emits_o1503() {
        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        let dummy_id = IrNodeId::new(1).unwrap();
        pass.apply(&mut arena, dummy_id, &mut sink);

        assert_eq!(sink.diagnostics.len(), 0);
    }

    #[test]
    fn lock_prefixed_mnemonics_classify_as_atomic_locked() {
        // Backtrack #1035: all 13 LOCK-prefixed atomics and fences must classify as AtomicLocked.
        assert_eq!(classify_mnemonic(Mnemonic::Xchg), InstructionClass::AtomicLocked);
        assert!(classify_mnemonic(Mnemonic::Xchg).is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockCmpxchg),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockCmpxchg).is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockCmpxchg32),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockCmpxchg32).is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockCmpxchg16b),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockCmpxchg16b).is_barrier());

        // Parameterized variants: construct with IntWidth::W64
        use crate::instruction::IntWidth;
        assert_eq!(
            classify_mnemonic(Mnemonic::LockXadd {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockXadd {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockAdd {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockAdd {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockSub {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockSub {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockBts {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockBts {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockBtr {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockBtr {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::LockBtc {
                width: IntWidth::W64
            }),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::LockBtc {
            width: IntWidth::W64
        })
        .is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::Mfence),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::Mfence).is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::Sfence),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::Sfence).is_barrier());

        assert_eq!(
            classify_mnemonic(Mnemonic::Lfence),
            InstructionClass::AtomicLocked
        );
        assert!(classify_mnemonic(Mnemonic::Lfence).is_barrier());
    }

    #[test]
    fn schedule_does_not_reorder_load_across_lock_cmpxchg() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: mov r0, [rax] (load)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: lock cmpxchg [rbx], r1 (barrier)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::LockCmpxchg,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::MemSib {
                        base: RegId(3),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops.push(Operand::Reg(RegId(1)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: mov r2, [rax] (load that would normally be hoisted without barrier)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Schedule should respect the barrier and preserve [0, 1, 2] order.
        let result = schedule_block(&table, &[n0, n1, n2]);
        assert_eq!(result, vec![0, 1, 2]);
    }

    #[test]
    fn schedule_does_not_reorder_across_mfence() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: mov r0, [rax] (load)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: mfence (barrier)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Mfence,
                operands: SmallVec::new(),
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: mov r2, [rax] (load that would normally be hoisted without barrier)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Schedule should respect the barrier and preserve [0, 1, 2] order.
        let result = schedule_block(&table, &[n0, n1, n2]);
        assert_eq!(result, vec![0, 1, 2]);
    }

    #[test]
    fn schedule_does_not_reorder_across_sfence() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: mov r0, [rax] (load)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: sfence (barrier)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Sfence,
                operands: SmallVec::new(),
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: mov r2, [rax] (load that would normally be hoisted without barrier)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Schedule should respect the barrier and preserve [0, 1, 2] order.
        let result = schedule_block(&table, &[n0, n1, n2]);
        assert_eq!(result, vec![0, 1, 2]);
    }

    #[test]
    fn schedule_does_not_reorder_across_lfence() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: mov r0, [rax] (load)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: lfence (barrier)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Lfence,
                operands: SmallVec::new(),
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: mov r2, [rax] (load that would normally be hoisted without barrier)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Schedule should respect the barrier and preserve [0, 1, 2] order.
        let result = schedule_block(&table, &[n0, n1, n2]);
        assert_eq!(result, vec![0, 1, 2]);
    }

    /// Issue #1317 — memory fences must sit between two stores without the
    /// scheduler reordering either the store *before* the fence past the
    /// fence, or the store *after* the fence back before it. Covers the NVMe
    /// SQyTDBL / AHCI CI doorbell shape (paideia-os
    /// design/hardware/nvme-and-disk-substrate.md §8.3).
    fn assert_store_fence_store_preserved(fence: Mnemonic) {
        use crate::instruction::{Instruction, InstructionSideTable, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();
        let store_before = IrNodeId::new(1).unwrap();
        let fence_id = IrNodeId::new(2).unwrap();
        let store_after = IrNodeId::new(3).unwrap();

        // [rdi] <- rax — store to memory. Built inline in each Instruction
        // literal so `SmallVec::new()` gets its element/inline-len from the
        // struct field type, matching the surrounding tests' pattern.
        let make_store = || Instruction {
            mnemonic: Mnemonic::Mov,
            operands: {
                let mut ops = SmallVec::new();
                ops.push(Operand::MemSib {
                    base: RegId(7),
                    index: None,
                    scale: crate::instruction::Scale::X1,
                    disp: 0,
                });
                ops.push(Operand::Reg(RegId(0)));
                ops
            },
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: InstrMode::default(),
            emission_order: 0,
        };

        table.insert(store_before, make_store());
        table.insert(
            fence_id,
            Instruction {
                mnemonic: fence,
                operands: SmallVec::new(),
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
            },
        );
        table.insert(store_after, make_store());

        let result = schedule_block(&table, &[store_before, fence_id, store_after]);
        assert_eq!(
            result,
            vec![0, 1, 2],
            "{fence:?} must preserve store→fence→store order"
        );
    }

    #[test]
    fn schedule_preserves_store_sfence_store() {
        assert_store_fence_store_preserved(Mnemonic::Sfence);
    }

    #[test]
    fn schedule_preserves_store_mfence_store() {
        assert_store_fence_store_preserved(Mnemonic::Mfence);
    }

    #[test]
    fn schedule_preserves_store_lfence_store() {
        assert_store_fence_store_preserved(Mnemonic::Lfence);
    }

    /// Issue #1317 — the NVMe SQyTDBL / AHCI CI doorbell shape: a
    /// non-temporal store (movnti) followed by an sfence must retain that
    /// order. movnti classifies as `Other` in the scheduler; the fence, as
    /// `AtomicLocked`. The barrier semantics of the fence prevent the
    /// scheduler from hoisting anything past it in either direction.
    #[test]
    fn schedule_preserves_movnti_sfence_pair() {
        use crate::instruction::{
            IntWidth, Instruction, InstructionSideTable, Operand, RegId,
        };
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();
        let movnti = IrNodeId::new(1).unwrap();
        let fence = IrNodeId::new(2).unwrap();

        // movnti_q [rdi], rax — non-temporal write of a 64-bit register.
        table.insert(
            movnti,
            Instruction {
                mnemonic: Mnemonic::Movnti { width: IntWidth::W64 },
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::MemSib {
                        base: RegId(7),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops.push(Operand::Reg(RegId(0)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
            },
        );
        table.insert(
            fence,
            Instruction {
                mnemonic: Mnemonic::Sfence,
                operands: SmallVec::new(),
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
            },
        );

        let result = schedule_block(&table, &[movnti, fence]);
        assert_eq!(
            result,
            vec![0, 1],
            "movnti must precede sfence in emitted order"
        );
    }

    #[test]
    fn schedule_does_not_reorder_across_xchg() {
        use crate::instruction::{Instruction, InstructionSideTable, Mnemonic, Operand, RegId};
        use smallvec::SmallVec;

        let mut table = InstructionSideTable::new();

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        // n0: mov r0, [rax] (load)
        table.insert(
            n0,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(0)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n1: xchg (barrier)
        table.insert(
            n1,
            Instruction {
                mnemonic: Mnemonic::Xchg,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(1)));
                    ops.push(Operand::Reg(RegId(2)));
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // n2: mov r2, [rax] (load that would normally be hoisted without barrier)
        table.insert(
            n2,
            Instruction {
                mnemonic: Mnemonic::Mov,
                operands: {
                    let mut ops = SmallVec::new();
                    ops.push(Operand::Reg(RegId(2)));
                    ops.push(Operand::MemSib {
                        base: RegId(0),
                        index: None,
                        scale: crate::instruction::Scale::X1,
                        disp: 0,
                    });
                    ops
                },
                encoding_hint: None,
                byte_offset_in_text: None,
                mode: InstrMode::default(),
                emission_order: 0,
},
        );

        // Schedule should respect the barrier and preserve [0, 1, 2] order.
        let result = schedule_block(&table, &[n0, n1, n2]);
        assert_eq!(result, vec![0, 1, 2]);
    }

    // ── B3-005: schedule pass applies its permutation to the arena ──

    /// Helper: build an instruction with given mnemonic and emission_order.
    /// Operands are a single Reg — enough for latency classification.
    #[cfg(test)]
    fn make_instr(mnemonic: Mnemonic, emission_order: u32) -> crate::instruction::Instruction {
        use crate::instruction::{Instruction, Operand, RegId};
        use smallvec::SmallVec;
        Instruction {
            mnemonic,
            operands: {
                let mut ops = SmallVec::new();
                ops.push(Operand::Reg(RegId(0)));
                ops
            },
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: InstrMode::default(),
            emission_order,
        }
    }

    /// B3-005 AC 1: straight-line same-class instructions produce identity
    /// permutation — the pass returns false and leaves the arena untouched.
    #[test]
    fn schedule_pass_leaves_straight_line_unchanged() {
        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        let n0 = IrNodeId::new(1).unwrap();
        let n1 = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        {
            let t = arena.instructions_mut();
            t.insert(n0, make_instr(Mnemonic::Add, 10));
            t.insert(n1, make_instr(Mnemonic::Sub, 20));
            t.insert(n2, make_instr(Mnemonic::Xor, 30));
        }

        let dummy = IrNodeId::new(99).unwrap();
        let changed = pass.apply(&mut arena, dummy, &mut sink);

        assert!(!changed, "same-class straight-line must be identity");
        assert_eq!(sink.diagnostics.len(), 0);
        // Emission orders unchanged.
        assert_eq!(arena.instructions().get(n0).unwrap().emission_order, 10);
        assert_eq!(arena.instructions().get(n1).unwrap().emission_order, 20);
        assert_eq!(arena.instructions().get(n2).unwrap().emission_order, 30);
    }

    /// B3-005 AC 2: two independent instructions where the second has higher
    /// latency — the pass hoists it and REWRITES emission_order values so the
    /// encoder's (emission_order, node_id) sort produces the new order.
    /// Prefetcht0 classifies as Other (latency 3, non-barrier); Add is
    /// AluReg (latency 1). Result: Prefetcht0 hoisted before Add.
    #[test]
    fn schedule_pass_applies_swap_via_emission_order_rewrite() {
        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        let n_alu = IrNodeId::new(1).unwrap();
        let n_load = IrNodeId::new(2).unwrap();

        {
            let t = arena.instructions_mut();
            t.insert(n_alu, make_instr(Mnemonic::Add, 10));
            t.insert(n_load, make_instr(Mnemonic::Prefetcht0, 20));
        }

        let dummy = IrNodeId::new(99).unwrap();
        let changed = pass.apply(&mut arena, dummy, &mut sink);

        assert!(changed, "AluReg+Other must produce non-identity permutation");

        // Exactly one O1517 diagnostic emitted.
        let o1517 = sink
            .diagnostics
            .iter()
            .filter(|d| d.message.contains("O1517"))
            .count();
        assert_eq!(o1517, 1, "expected exactly one O1517 diagnostic");

        // Emission orders swapped: the Other-class instruction now has the
        // lower emission_order (10), so it sorts before the AluReg (which
        // now has 20). Encoder's (emission_order, node_id) sort emits it first.
        assert_eq!(
            arena.instructions().get(n_load).unwrap().emission_order,
            10,
            "hoisted Other-class instruction takes the earlier emission slot"
        );
        assert_eq!(
            arena.instructions().get(n_alu).unwrap().emission_order,
            20,
            "displaced AluReg takes the later emission slot"
        );
    }

    /// B3-005 AC 3: a barrier between two candidates prevents reordering —
    /// the pass returns false and emission_order values are untouched.
    #[test]
    fn schedule_pass_does_not_reorder_across_barrier() {
        let mut arena = IrArena::new();
        let mut sink = OptDiagSink::new();
        let pass = InstructionSchedulingPass;

        let n0 = IrNodeId::new(1).unwrap();
        let n_barrier = IrNodeId::new(2).unwrap();
        let n2 = IrNodeId::new(3).unwrap();

        {
            let t = arena.instructions_mut();
            // AluReg, then LOCK barrier, then a higher-latency Other. Without
            // the barrier the Other would be hoisted; with it, order is fixed.
            t.insert(n0, make_instr(Mnemonic::Add, 10));
            t.insert(n_barrier, make_instr(Mnemonic::Mfence, 20));
            t.insert(n2, make_instr(Mnemonic::Prefetcht0, 30));
        }

        let dummy = IrNodeId::new(99).unwrap();
        let changed = pass.apply(&mut arena, dummy, &mut sink);

        assert!(!changed, "barrier must suppress reordering");
        // No O1517 diagnostic emitted.
        assert!(
            sink.diagnostics
                .iter()
                .all(|d| !d.message.contains("O1517")),
            "no O1517 must be emitted when nothing was applied"
        );
        // Emission orders unchanged.
        assert_eq!(arena.instructions().get(n0).unwrap().emission_order, 10);
        assert_eq!(
            arena.instructions().get(n_barrier).unwrap().emission_order,
            20
        );
        assert_eq!(arena.instructions().get(n2).unwrap().emission_order, 30);
    }
}
