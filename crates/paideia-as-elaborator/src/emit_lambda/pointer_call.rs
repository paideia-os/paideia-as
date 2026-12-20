//! Calls through a pointer: function pointers and closures, under either ABI.
//!
//! The target is loaded into R11 by the same parallel move that sets up the arguments, because an
//! argument may live in R11 and the target in an argument register (#1631).

use paideia_as_ir::instruction::{Mnemonic, Operand, RegId};
use paideia_as_ir::let_meta::CallingConvention;
use paideia_as_ir::{IrArena, IrNodeId, abi};

use crate::emit_arg_moves::{ArgDst, ArgMove, ArgSrc, mem, scalar_home};
use crate::emit_walker::EmitWalker;
use crate::local_binding_table::BindingHome;

/// What a call through a pointer jumps to.
#[derive(Debug)]
pub(crate) enum PtrTarget {
    /// `call r11`: a code address.
    Code(ArgSrc),
    /// `mov r14, [r11]; call [r11 + 8]`: the address of a closure's `[env_ptr | code_ptr]` pair.
    Closure(RegId),
    /// `call [rip + name + addend]`: a code address in a module-level object.
    RipSym { name: String, addend: i32 },
}

impl EmitWalker {
    /// Emit `target(args)`, keeping `live` across the call. The result is in RAX.
    ///
    /// `callee_abi` is the target's annotation when the compiler can see it. A function-pointer
    /// type carries none, so every other target is called as an unannotated SysV function.
    pub(crate) fn emit_pointer_call(
        &mut self,
        lambda: IrNodeId,
        target: PtrTarget,
        callee_abi: Option<CallingConvention>,
        live: &[RegId],
        arg_ids: &[IrNodeId],
        arena: &IrArena,
    ) {
        let first_id = self.alloc_synthetic_id();
        self.record_lambda_entry(lambda, first_id);
        let mut first = Some(first_id);

        let bridge = abi::bridge_save_set(self.state.lambda_abi_option(lambda.get()), callee_abi);
        let saves: Vec<RegId> = bridge.iter().chain(live).copied().collect();
        for &reg in &saves {
            self.emit_next(&mut first, Mnemonic::Push, [Operand::Reg(reg)]);
        }

        // The stack arguments sit at the CALL's rsp, so the alignment pad goes above them.
        let cc = callee_abi.unwrap_or(CallingConvention::Sysv);
        let cross_abi = cc == CallingConvention::Ms || !bridge.is_empty();
        let pad = self.call_align_pad(8 * saves.len() as u32, cross_abi, arena);
        let reserved = abi::outgoing_arg_area(cc, arg_ids.len()) + pad;
        self.emit_rsp_reserve(reserved, &mut first);

        let is_closure = matches!(target, PtrTarget::Closure(_));
        let (r11_src, callee) = match target {
            PtrTarget::Code(src) => (Some(src), Operand::Reg(abi::R11)),
            PtrTarget::Closure(pair) => (Some(ArgSrc::Reg(pair)), mem(abi::R11, 8)),
            PtrTarget::RipSym { name, addend } => (None, Operand::MemRipRelSym { name, addend }),
        };
        let mut moves: Vec<ArgMove> =
            r11_src.map(|src| ArgMove::new(ArgDst::Reg(abi::R11), src)).into_iter().collect();
        moves.extend(self.pointer_call_args(cc, arg_ids, arena));
        self.emit_arg_moves(&moves, &mut first).expect("R11 and the argument registers are distinct");
        if is_closure {
            // After the arguments: they may be read from the caller's own environment.
            self.emit_next(&mut first, Mnemonic::Mov, [Operand::Reg(abi::R14), mem(abi::R11, 0)]);
        }
        self.emit_next(&mut first, Mnemonic::Call, [callee]);

        self.emit_rsp_release(reserved);
        for &reg in saves.iter().rev() {
            self.emit_next(&mut first, Mnemonic::Pop, [Operand::Reg(reg)]);
        }
    }

    /// Emit the body of `fn(..) -> target(args)`. Nothing is live after the call.
    pub(crate) fn emit_pointer_tail_call(
        &mut self,
        lambda: IrNodeId,
        target: PtrTarget,
        callee_abi: Option<CallingConvention>,
        arg_ids: &[IrNodeId],
        arena: &IrArena,
    ) {
        self.emit_pointer_call(lambda, target, callee_abi, &[], arg_ids, arena);
        let ret_id = self.alloc_synthetic_id();
        self.emit_ret(ret_id, arena);
    }

    /// The target of a call to local binding `name`; `None` when no closure or function pointer
    /// has that name. Local scope shadows module scope, so ask this before looking for a symbol.
    pub(crate) fn local_callee(&self, name: &str) -> Option<PtrTarget> {
        match self.state.local_bindings.get_home_in_scope(name)? {
            BindingHome::Closure(pair) => Some(PtrTarget::Closure(pair)),
            home @ (BindingHome::Reg(_) | BindingHome::StackSlot(_)) => scalar_home(home).map(PtrTarget::Code),
            // A capture does not record whether it holds a closure or a code address.
            BindingHome::EnvSlot(_) | BindingHome::RegPair(..) => None,
        }
    }

    /// Emit the call if `name` is a local callee, and say whether it was.
    pub(crate) fn emit_local_callee_call(
        &mut self,
        lambda: IrNodeId,
        name: &str,
        arg_ids: &[IrNodeId],
        arena: &IrArena,
    ) -> bool {
        let Some(target) = self.local_callee(name) else { return false };
        let bound = self.state.local_bindings.live_regs();
        let live: Vec<RegId> = abi::CALLER_SAVED_HOMES.into_iter().filter(|r| bound.contains(r)).collect();
        self.emit_pointer_call(lambda, target, None, &live, arg_ids, arena);
        true
    }
}
