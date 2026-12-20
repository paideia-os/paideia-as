//! Call-argument setup as one parallel move (#1629).
//!
//! Every call kind collects its argument moves here instead of emitting them in argument order;
//! [`paideia_as_ir::parallel_move::sequence`] orders them so none reads a clobbered register.

use paideia_as_ir::instruction::{Instruction, Mnemonic, Operand, RegId, Scale};
use paideia_as_ir::let_meta::CallingConvention;
use paideia_as_ir::parallel_move::{self, DuplicateDst, Move, Step};
use paideia_as_ir::{IrArena, IrKind, IrNodeId, SmallVec, abi};

use crate::emit_call::t0521_code;
use crate::emit_walker::EmitWalker;
use crate::local_binding_table::BindingHome;

/// Where an argument goes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ArgDst {
    Reg(RegId),
    /// `[rsp + disp]`: a stack-passed argument.
    Stack(i32),
}

/// Where an argument, or a call target, comes from.
#[derive(Clone, Debug)]
pub(crate) enum ArgSrc {
    Reg(RegId),
    Imm(i64),
    /// 8-byte load of a module-level object.
    RipSym(String),
    /// `lea dst, [rsp|rbp + disp]`: the hidden sret pointer.
    Lea(Operand),
    /// 8-byte load from `[rbp|r14 + disp]`: a stack parameter or a closure capture.
    Mem(Operand),
    /// 8-byte load from `[base + disp]`, where another move of the set may write `base`.
    Deref { base: RegId, disp: i32 },
    /// A name with no binding here; `resolve_var_operands` reports it.
    Var(String),
}

#[derive(Clone, Debug)]
pub(crate) struct ArgMove {
    pub dst: ArgDst,
    pub src: ArgSrc,
}

impl ArgMove {
    pub(crate) fn new(dst: ArgDst, src: ArgSrc) -> Self {
        Self { dst, src }
    }

    /// A stack store that needs a register to carry its value. It goes through R10, never R11: the
    /// encoder stages a wide immediate through R11, which holds a call target or an argument (#1631).
    fn staged(&self) -> bool {
        match (self.dst, &self.src) {
            (ArgDst::Reg(_), _) | (_, ArgSrc::Reg(_)) => false,
            (_, ArgSrc::Imm(v)) => i32::try_from(*v).is_err(),
            _ => true,
        }
    }

    fn shape(&self) -> Move {
        let (src, load) = match self.src {
            ArgSrc::Reg(r) => (Some(r), false),
            ArgSrc::Deref { base, .. } => (Some(base), true),
            _ => (None, false),
        };
        let dst = match self.dst {
            ArgDst::Reg(r) => Some(r),
            ArgDst::Stack(_) => None,
        };
        Move { dst, src, load, scratch: self.staged().then_some(abi::R10) }
    }
}

impl EmitWalker {
    /// Emit `moves` as one parallel move; the first instruction takes `first` if it is still unused.
    pub(crate) fn emit_arg_moves(
        &mut self,
        moves: &[ArgMove],
        first: &mut Option<IrNodeId>,
    ) -> Result<(), DuplicateDst> {
        let shapes: Vec<Move> = moves.iter().map(ArgMove::shape).collect();
        for step in parallel_move::sequence(&shapes)? {
            let id = first.take().unwrap_or_else(|| self.alloc_synthetic_id());
            let (index, src) = match step {
                Step::Move { index, src } => (index, src),
                Step::Swap(a, b) => {
                    self.emit_inst(id, self.inst(Mnemonic::Xchg, [Operand::Reg(a), Operand::Reg(b)]));
                    continue;
                }
            };
            let arg = &moves[index];
            match arg.dst {
                ArgDst::Reg(d) => self.emit_arg_load(id, d, &arg.src, src),
                ArgDst::Stack(disp) => {
                    let (store_id, value) = if arg.staged() {
                        self.emit_arg_load(id, abi::R10, &arg.src, src);
                        (self.alloc_synthetic_id(), Operand::Reg(abi::R10))
                    } else if let ArgSrc::Imm(v) = arg.src {
                        (id, Operand::Imm64(v))
                    } else {
                        (id, Operand::Reg(src.expect("register source")))
                    };
                    self.emit_inst(store_id, self.inst(Mnemonic::Mov, [mem(abi::RSP, disp), value]));
                }
            }
        }
        Ok(())
    }

    /// `d <- value`, where `reg` holds a register source, or a load's base, now.
    fn emit_arg_load(&mut self, id: IrNodeId, d: RegId, value: &ArgSrc, reg: Option<RegId>) {
        let (mnemonic, src) = match value {
            ArgSrc::Imm(v) => return self.emit_mov_literal_to_reg_with_id(id, d, *v),
            ArgSrc::RipSym(name) => return self.emit_mem_read_via_rip_sym(id, d, name.clone(), 0, 8, false),
            ArgSrc::Reg(_) => (Mnemonic::Mov, Operand::Reg(reg.expect("register source"))),
            ArgSrc::Deref { disp, .. } => (Mnemonic::Mov, mem(reg.expect("load base"), *disp)),
            ArgSrc::Lea(address) => (Mnemonic::Lea, address.clone()),
            ArgSrc::Mem(home) => (Mnemonic::Mov, home.clone()),
            ArgSrc::Var(name) => (Mnemonic::Mov, Operand::Var { name: name.clone() }),
        };
        self.emit_inst(id, self.inst(mnemonic, [Operand::Reg(d), src]));
    }

    /// The moves that pass `arg_ids` to a callee known only by its pointer.
    pub(crate) fn pointer_call_args(
        &mut self,
        cc: CallingConvention,
        arg_ids: &[IrNodeId],
        arena: &IrArena,
    ) -> Vec<ArgMove> {
        let regs = abi::int_arg_regs(cc);
        let mut moves = Vec::with_capacity(arg_ids.len() + 1);
        for (i, &arg_id) in arg_ids.iter().enumerate() {
            let dst = match regs.get(i) {
                Some(&r) => ArgDst::Reg(r),
                None => ArgDst::Stack(abi::stack_arg_disp(cc, i)),
            };
            match self.pointer_arg_src(arg_id, arena) {
                Some(src) => moves.push(ArgMove::new(dst, src)),
                None => self.push_typed_diag(
                    t0521_code(),
                    format!("argument {i} of a call through a pointer is not a literal, a scalar binding or a unit enum variant (use a let-binding)"),
                ),
            }
        }
        moves
    }

    fn pointer_arg_src(&mut self, arg_id: IrNodeId, arena: &IrArena) -> Option<ArgSrc> {
        match arena.get(arg_id)?.kind {
            IrKind::Literal => arena.literal_values().get(arg_id).map(ArgSrc::Imm),
            IrKind::EnumCons if arena.children(arg_id).is_empty() => {
                let info = arena.enum_cons_info().get(arg_id)?;
                self.state.mark_enum_cons_handled(arg_id.get());
                Some(ArgSrc::Imm(i64::from(info.variant_index)))
            }
            IrKind::Var => {
                let name = arena.binding_names().get(arg_id)?;
                match self.state.local_bindings.get_home_in_scope(name) {
                    // The caller half of a register pair has no pointer-call lowering.
                    Some(BindingHome::RegPair(..)) => None,
                    Some(BindingHome::Closure(r)) => Some(ArgSrc::Reg(r)),
                    Some(home) => scalar_home(home),
                    None => Some(ArgSrc::Var(name.to_string())),
                }
            }
            _ => None,
        }
    }

    /// Emit `mnemonic operands` with the next id; the first instruction takes `first`.
    pub(crate) fn emit_next<const N: usize>(
        &mut self,
        first: &mut Option<IrNodeId>,
        mnemonic: Mnemonic,
        operands: [Operand; N],
    ) {
        let id = first.take().unwrap_or_else(|| self.alloc_synthetic_id());
        self.emit_inst(id, self.inst(mnemonic, operands));
    }

    fn inst<const N: usize>(&self, mnemonic: Mnemonic, operands: [Operand; N]) -> Instruction {
        Instruction {
            mnemonic,
            operands: operands.into_iter().collect::<SmallVec<_>>(),
            encoding_hint: None,
            byte_offset_in_text: None,
            mode: self.current_mode(),
            emission_order: 0,
        }
    }
}

/// Where a one-word binding lives; `None` for a register pair or a closure.
pub(crate) fn scalar_home(home: BindingHome) -> Option<ArgSrc> {
    match home {
        BindingHome::Reg(r) => Some(ArgSrc::Reg(r)),
        BindingHome::EnvSlot(disp) => Some(ArgSrc::Mem(mem(abi::R14, disp))),
        BindingHome::StackSlot(disp) => Some(ArgSrc::Mem(mem(abi::RBP, disp))),
        BindingHome::RegPair(..) | BindingHome::Closure(_) => None,
    }
}

/// `qword [base + disp]`.
pub(crate) fn mem(base: RegId, disp: i32) -> Operand {
    Operand::MemSib { base, index: None, scale: Scale::X1, disp }
}
