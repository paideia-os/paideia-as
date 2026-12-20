//! Call-site stack alignment (#1625): every compiler-emitted CALL lands with
//! rsp % 16 == 0. One depth model serves direct, intrinsic, bridge, closure
//! and indirect calls, so no emitter reasons about push parity on its own.
//! Inside `unsafe` bodies the depth comes from `rsp_flow` over the hand-written
//! asm, the model B1709 checks (#1617).

use std::collections::{HashMap, HashSet};

use paideia_as_ir::instruction::{Instruction, Mnemonic, Operand};
use paideia_as_ir::{IrArena, IrNodeId, SmallVec, abi, rsp_flow};

use super::EmitWalker;
use crate::emit_pass_state::RspOwner;

/// The caller's return address: the CALL that entered this function pushed it.
const RETURN_ADDRESS_BYTES: u32 = 8;

impl EmitWalker {
    /// Bytes the current function holds below its return address before a
    /// call sequence starts. `None` when no function is being lowered, in a
    /// compiler-lowered ISR body, or where hand-written asm leaves rsp unknown.
    pub(crate) fn rsp_depth_below_return(&self, arena: &IrArena) -> Option<u32> {
        let f = self.state.current_function;
        if f == 0 {
            return None;
        }
        if let RspOwner::Author { depth } = self.state.rsp_owner {
            return depth.map(|d| d + self.state.inflight_call_bytes);
        }
        if self.state.lambda_interrupt(f).is_some() {
            return None;
        }
        let lambda = IrNodeId::new(f)?;
        let mut depth: u64 = 0;
        if self.state.has_frame_push(f) {
            depth += 8;
        }
        // Mirrors the prologue reservations `visit_lambda` emits.
        if !self.state.is_lambda_no_frame(f) {
            depth += u64::from(arena.caller_sret_frame_bump_table().get(lambda).copied().unwrap_or(0));
        }
        depth += arena.closure_frame_meta().get(lambda).map_or(0, |l| l.total_size);
        depth += u64::from(self.state.inflight_call_bytes);
        u32::try_from(depth).ok()
    }

    /// Author depth at each `unsafe` statement of the `pending` bodies, keyed
    /// by the statement's reserved emission-order base; a statement whose
    /// depth `rsp_flow` cannot follow is absent. Statements are rsp-neutral,
    /// so only the raw asm already in `arena` is analysed.
    pub(crate) fn author_statement_depths(&self, pending: &[u32], arena: &IrArena) -> HashMap<u32, u32> {
        let pending: HashSet<u32> = pending.iter().copied().collect();
        let mut bases_by_fn: HashMap<u32, Vec<u32>> = HashMap::new();
        for (&(unsafe_id, _), &base) in &self.state.unsafe_stmt_expr_order_base {
            if pending.contains(&unsafe_id)
                && let Some(&lambda) = self.state.unsafe_body_to_lambda.get(&unsafe_id)
            {
                bases_by_fn.entry(lambda).or_default().push(base);
            }
        }
        let mut streams: HashMap<u32, Vec<(u32, IrNodeId, &Instruction)>> = HashMap::new();
        for (id, inst) in arena.instructions().iter() {
            if let Some(lambda) = self.state.instr_to_lambda.get(id).filter(|l| bases_by_fn.contains_key(l)) {
                streams.entry(*lambda).or_default().push((inst.emission_order, *id, inst));
            }
        }
        let mut depths = HashMap::new();
        for (lambda, bases) in bases_by_fn {
            let mut order = streams.remove(&lambda).unwrap_or_default();
            order.sort_unstable_by_key(|&(o, id, _)| (o, id));
            let pos: HashMap<IrNodeId, usize> = order.iter().enumerate().map(|(i, &(_, id, _))| (id, i)).collect();
            let labels = self
                .state
                .label_to_instr
                .iter()
                .filter_map(|(name, id)| pos.get(id).map(|&i| (name.as_str(), i)))
                .collect();
            let instrs: Vec<&Instruction> = order.iter().map(|&(_, _, inst)| inst).collect();
            let entry_off = self.state.entry_rsp_offset(lambda);
            let states = rsp_flow::solve(&instrs, &labels, entry_off);
            for base in bases {
                let at = order.partition_point(|&(o, _, _)| o < base);
                let off = rsp_flow::state_before(at, &instrs, &states, entry_off).and_then(|s| s.off);
                if let Some(depth) = off.and_then(|o| u32::try_from(o).ok()) {
                    depths.insert(base, depth);
                }
            }
        }
        depths
    }

    /// Pad for a CALL whose own sequence pushes `seq_bytes`. Where author-owned
    /// rsp cannot be followed, a `cross_abi` call assumes nothing was pushed
    /// since entry and a plain call is left alone.
    pub(crate) fn call_align_pad(&self, seq_bytes: u32, cross_abi: bool, arena: &IrArena) -> u32 {
        match self.rsp_depth_below_return(arena) {
            Some(depth) => abi::call_align_pad(RETURN_ADDRESS_BYTES + depth + seq_bytes),
            None if cross_abi => abi::call_align_pad(RETURN_ADDRESS_BYTES + seq_bytes),
            None => 0,
        }
    }

    /// `sub rsp, bytes` before a call's arguments are set up; a no-op for zero.
    /// `first` is taken only when the sub is emitted, so a caller's reserved
    /// entry id stays on the function's first instruction.
    pub(crate) fn emit_rsp_reserve(&mut self, bytes: u32, first: &mut Option<IrNodeId>) {
        if bytes > 0 {
            let id = first.take().unwrap_or_else(|| self.alloc_synthetic_id());
            self.emit_rsp_adjust(id, Mnemonic::Sub, bytes);
        }
    }

    /// `add rsp, bytes` after the CALL; a no-op for zero.
    pub(crate) fn emit_rsp_release(&mut self, bytes: u32) {
        if bytes > 0 {
            let id = self.alloc_synthetic_id();
            self.emit_rsp_adjust(id, Mnemonic::Add, bytes);
        }
    }

    fn emit_rsp_adjust(&mut self, id: IrNodeId, mnemonic: Mnemonic, bytes: u32) {
        let mut ops: SmallVec<[Operand; 3]> = SmallVec::new();
        ops.push(Operand::Reg(abi::RSP));
        ops.push(Operand::Imm64(i64::from(bytes)));
        let inst = Instruction {
            mnemonic,
            operands: ops,
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        };
        self.emit_inst(id, inst);
    }
}
