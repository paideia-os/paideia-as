//! Per-function instruction streams and control flow for unsafe-bodied functions,
//! shared by the stack-ABI, callee-saved and r11-liveness verifiers.

use std::collections::{BTreeMap, HashMap, HashSet};

use paideia_as_ir::instruction::{AluOp, Instruction, Mnemonic, Operand};
use paideia_as_ir::{IrArena, IrNodeId};

/// One function's instructions in emission order, with its local labels.
pub(super) struct FnStream<'a> {
    pub lambda_id: u32,
    pub name: String,
    pub ids: Vec<IrNodeId>,
    pub instrs: Vec<&'a Instruction>,
    pub labels: HashMap<&'a str, usize>,
}

/// Group the instructions of each function in `wanted` into a stream.
pub(super) fn fn_streams<'a>(
    ir: &'a IrArena,
    wanted: &HashSet<u32>,
    instr_to_lambda: &HashMap<IrNodeId, u32>,
    label_to_instr: &'a HashMap<String, IrNodeId>,
) -> Vec<FnStream<'a>> {
    let mut by_fn: BTreeMap<u32, Vec<(u32, IrNodeId, &'a Instruction)>> = BTreeMap::new();
    for (id, inst) in ir.instructions().iter() {
        if let Some(lid) = instr_to_lambda.get(id).filter(|l| wanted.contains(l)) {
            by_fn.entry(*lid).or_default().push((inst.emission_order, *id, inst));
        }
    }
    by_fn
        .into_iter()
        .map(|(lambda_id, mut order)| {
            // The text emitter's order, so analysis sees the bytes as laid out.
            order.sort_unstable_by_key(|&(o, id, _)| (o, id));
            let ids: Vec<IrNodeId> = order.iter().map(|&(_, id, _)| id).collect();
            let instrs = order.iter().map(|&(_, _, inst)| inst).collect();
            let pos: HashMap<IrNodeId, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
            let labels = label_to_instr
                .iter()
                .filter_map(|(name, id)| pos.get(id).map(|&i| (name.as_str(), i)))
                .collect();
            let name = IrNodeId::new(lambda_id)
                .and_then(|n| ir.symbols().lookup_by_ir_node(n))
                .map_or_else(|| format!("<lambda {lambda_id}>"), |s| s.name.clone());
            FnStream { lambda_id, name, ids, instrs, labels }
        })
        .collect()
}

fn local_target(inst: &Instruction, labels: &HashMap<&str, usize>) -> Option<usize> {
    match inst.operands.first() {
        Some(Operand::LabelRef { name, addend: 0 }) => labels.get(name.as_str()).copied(),
        _ => None,
    }
}

/// Intra-function successors of instruction `i`; paths that leave the function have none.
pub(super) fn successors(i: usize, instrs: &[&Instruction], labels: &HashMap<&str, usize>) -> Vec<usize> {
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

/// True when the mnemonic never writes its first operand (it only reads it, or the
/// operand is a source like `div`'s divisor).
pub(super) fn first_operand_is_read_only(inst: &Instruction) -> bool {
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
