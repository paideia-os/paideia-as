//! Call-site stack alignment (#1625): every compiler-emitted CALL lands with
//! rsp % 16 == 0. One depth model serves direct, intrinsic, bridge, closure
//! and indirect calls, so no emitter reasons about push parity on its own.

use paideia_as_ir::instruction::{Instruction, Mnemonic, Operand};
use paideia_as_ir::{IrArena, IrNodeId, SmallVec, abi};

use super::EmitWalker;

/// The caller's return address: the CALL that entered this function pushed it.
const RETURN_ADDRESS_BYTES: u32 = 8;

impl EmitWalker {
    /// Bytes the current function holds below its return address before a
    /// call sequence starts. `None` when hand-written asm owns rsp (statements
    /// inside `unsafe`, ISR stubs) or no function is being lowered.
    pub(crate) fn rsp_depth_below_return(&self, arena: &IrArena) -> Option<u32> {
        let f = self.state.current_function;
        if f == 0 || self.state.rsp_author_owned || self.state.lambda_interrupt(f).is_some() {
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

    /// Pad for a CALL whose own sequence pushes or reserves `seq_bytes`;
    /// `None` when the depth is unknown.
    pub(crate) fn call_align_pad(&self, seq_bytes: u32, arena: &IrArena) -> Option<u32> {
        self.rsp_depth_below_return(arena)
            .map(|depth| abi::call_align_pad(RETURN_ADDRESS_BYTES + depth + seq_bytes))
    }

    /// `sub rsp, pad` immediately before a CALL that passes no stack args.
    /// `id` is taken only when the sub is emitted, so a caller's reserved
    /// entry id stays on the function's first instruction. Returns the pad for
    /// [`Self::emit_rsp_release`]; an unknown depth pads nothing.
    pub(crate) fn emit_call_align_sub(
        &mut self,
        seq_bytes: u32,
        arena: &IrArena,
        id: &mut Option<IrNodeId>,
    ) -> u32 {
        let pad = self.call_align_pad(seq_bytes, arena).unwrap_or(0);
        if pad > 0 {
            let id = id.take().unwrap_or_else(|| self.alloc_synthetic_id());
            self.emit_rsp_adjust(id, Mnemonic::Sub, pad);
        }
        pad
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
