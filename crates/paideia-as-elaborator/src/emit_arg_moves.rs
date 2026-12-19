//! Call-argument setup as one parallel move (#1629).
//!
//! Every call kind collects its argument moves here instead of emitting them in argument order;
//! [`paideia_as_ir::parallel_move::sequence`] orders them so none reads a clobbered register.

use paideia_as_ir::instruction::{Instruction, Mnemonic, Operand, RegId, Scale};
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

/// Where an argument comes from.
#[derive(Clone, Debug)]
pub(crate) enum ArgSrc {
    Reg(RegId),
    Imm(i64),
    /// 8-byte load of a module-level object. A stack store stages it through R10.
    RipSym(String),
    /// `lea dst, [rsp|rbp + disp]`: the hidden sret pointer.
    Lea(Operand),
    /// A binding `resolve_var_operands` rewrites later; its home is memory or unknown here.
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

    fn shape(&self) -> Move {
        let src = match self.src {
            ArgSrc::Reg(r) => Some(r),
            _ => None,
        };
        match self.dst {
            ArgDst::Reg(r) => Move { dst: Some(r), src, scratch: None },
            ArgDst::Stack(_) => {
                let scratch = matches!(self.src, ArgSrc::RipSym(_)).then_some(abi::R10);
                Move { dst: None, src, scratch }
            }
        }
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
            match (moves[index].dst, &moves[index].src) {
                (ArgDst::Reg(d), ArgSrc::Reg(_)) => {
                    self.emit_mov_reg_to_reg_with_id(id, src.expect("register source"), d)
                }
                (ArgDst::Reg(d), ArgSrc::Imm(v)) => self.emit_mov_literal_to_reg_with_id(id, d, *v),
                (ArgDst::Reg(d), ArgSrc::RipSym(name)) => {
                    self.emit_mem_read_via_rip_sym(id, d, name.clone(), 0, 8, false)
                }
                (ArgDst::Reg(d), ArgSrc::Lea(mem)) => {
                    self.emit_inst(id, self.inst(Mnemonic::Lea, [Operand::Reg(d), mem.clone()]))
                }
                (ArgDst::Reg(d), ArgSrc::Var(name)) => {
                    let var = Operand::Var { name: name.clone() };
                    self.emit_inst(id, self.inst(Mnemonic::Mov, [Operand::Reg(d), var]))
                }
                (ArgDst::Stack(disp), ArgSrc::Reg(_)) => {
                    self.emit_inst(id, self.inst(Mnemonic::Mov, [rsp_slot(disp), Operand::Reg(src.expect("register source"))]))
                }
                (ArgDst::Stack(disp), ArgSrc::Imm(v)) => {
                    self.emit_inst(id, self.inst(Mnemonic::Mov, [rsp_slot(disp), Operand::Imm64(*v)]))
                }
                (ArgDst::Stack(disp), ArgSrc::RipSym(name)) => {
                    self.emit_mem_read_via_rip_sym(id, abi::R10, name.clone(), 0, 8, false);
                    let store_id = self.alloc_synthetic_id();
                    self.emit_inst(store_id, self.inst(Mnemonic::Mov, [rsp_slot(disp), Operand::Reg(abi::R10)]));
                }
                (ArgDst::Stack(_), ArgSrc::Lea(_) | ArgSrc::Var(_)) => {
                    unreachable!("stack arguments are registers, immediates or module objects")
                }
            }
        }
        Ok(())
    }

    /// Marshal an indirect or closure call's arguments into the SysV argument registers.
    pub(crate) fn emit_sysv_reg_args(
        &mut self,
        arg_ids: &[IrNodeId],
        arena: &IrArena,
        first: &mut Option<IrNodeId>,
    ) {
        if arg_ids.len() > abi::ARG_REGS.len() {
            self.push_typed_diag(
                t0521_code(),
                format!("call through a pointer with {} args: at most {} are supported", arg_ids.len(), abi::ARG_REGS.len()),
            );
        }
        let moves: Vec<ArgMove> = arg_ids
            .iter()
            .zip(abi::ARG_REGS)
            .filter_map(|(&arg_id, dst)| {
                let src = match arena.get(arg_id)?.kind {
                    IrKind::Literal => ArgSrc::Imm(arena.literal_values().get(arg_id)?),
                    IrKind::Var => self.late_bound_arg_src(arena.binding_names().get(arg_id)?),
                    _ => return None,
                };
                Some(ArgMove::new(ArgDst::Reg(dst), src))
            })
            .collect();
        self.emit_arg_moves(&moves, first).expect("SysV argument registers are distinct");
    }

    /// Source of a call argument the indirect and closure paths name by binding. Register homes are
    /// resolved now, against the table `resolve_var_operands` will use, so the sequencer sees them.
    fn late_bound_arg_src(&self, name: &str) -> ArgSrc {
        let table = self
            .state
            .per_lambda_bindings
            .get(&self.state.current_function)
            .unwrap_or(&self.state.local_bindings);
        match table.get_home(name) {
            Some(BindingHome::Reg(r) | BindingHome::RegPair(r, _) | BindingHome::Closure(r)) => ArgSrc::Reg(r),
            _ => ArgSrc::Var(name.to_string()),
        }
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

/// `qword [rsp + disp]`.
fn rsp_slot(disp: i32) -> Operand {
    Operand::MemSib { base: abi::RSP, index: None, scale: Scale::X1, disp }
}
