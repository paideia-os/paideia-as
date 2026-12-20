//! Folds constant expressions in static initialisers to literals.
//!
//! Runs just before the data pass, so its encoders see one shape for `-1`, `1 << 11` and `A * B`.
//! Values are 64-bit and wrap, like the code generator's arithmetic; a narrower slot keeps the low bytes.
//! A constant read by name is first cut to its own declared width, as a load from its slot would.

use std::collections::HashMap;

use paideia_as_ast::{AstArena, ItemData, NodeKind};
use paideia_as_diagnostics::SourceMap;
use paideia_as_elaborator::LoweringResult;
use paideia_as_ir::{IrArena, IrKind, IrNodeId};

/// Rewrite every constant expression in a module-level `let` initialiser to a `Literal` node.
/// What does not fold is left for the data pass to reject.
pub(super) fn fold_static_initialisers(ast: &AstArena, source_map: &SourceMap, lowering: &mut LoweringResult) {
    let ir = &lowering.ir;
    let mut pending = Vec::new();
    let mut constants = HashMap::new();
    for let_id in (1..=ir.len() as u32).filter_map(IrNodeId::new) {
        if ir.get(let_id).is_none_or(|n| n.kind != IrKind::Let) || ir.is_stmt_let(let_id) {
            continue;
        }
        let Some(&value) = ir.children(let_id).first() else { continue };
        pending.push(value);
        if let Some(name) = ir.binding_names().get(let_id)
            && !ir.let_meta().get(let_id).is_some_and(|info| info.mutable)
        {
            constants.insert(name, (value, slot(ast, source_map, let_id)));
        }
    }

    let mut folder = Folder { ir, source_map, constants, values: HashMap::new() };
    let mut folded = Vec::new();
    while let Some(id) = pending.pop() {
        match ir.get(id).map(|n| n.kind) {
            // Child 0 of a record is its type name.
            Some(IrKind::RecordCons) => pending.extend(ir.children(id).iter().skip(1)),
            Some(IrKind::ArrayLit | IrKind::EnumCons) => pending.extend(ir.children(id)),
            Some(IrKind::App | IrKind::BitNot | IrKind::Neg | IrKind::Var) => {
                folded.extend(folder.value(id).map(|v| (id, v)));
            }
            _ => {}
        }
    }

    for (id, value) in folded {
        if let Some(node) = lowering.ir.get_mut(id) {
            node.kind = IrKind::Literal;
        }
        lowering.ir.literal_values_mut().insert(id, value);
    }
}

/// Width in bits and signedness, for an integer narrower than 64 bits.
type Slot = Option<(u32, bool)>;

struct Folder<'a> {
    ir: &'a IrArena,
    source_map: &'a SourceMap,
    /// Initialiser of each immutable module-level `let`, by name, with its slot's width in bits and signedness
    /// when narrower than 64.
    constants: HashMap<&'a str, (IrNodeId, Slot)>,
    /// Initialisers already evaluated; `None` also marks one in progress, which ends a cycle.
    values: HashMap<IrNodeId, Option<i64>>,
}

impl Folder<'_> {
    fn value(&mut self, id: IrNodeId) -> Option<i64> {
        let ir = self.ir;
        let node = ir.get(id)?;
        match (node.kind, ir.children(id)) {
            (IrKind::Literal, _) => ir.literal_values().get(id),
            (IrKind::BitNot, &[a]) => Some(!self.value(a)?),
            (IrKind::Neg, &[a]) => Some(self.value(a)?.wrapping_neg()),
            (IrKind::Var, _) => {
                let start = node.span.byte_start() as usize;
                let name = self
                    .source_map
                    .content(node.span.file())
                    .get(start..start + node.span.byte_len() as usize)?;
                let (init, slot) = *self.constants.get(name)?;
                let value = match self.values.get(&init) {
                    Some(&known) => known,
                    None => {
                        self.values.insert(init, None);
                        let value = self.value(init);
                        self.values.insert(init, value);
                        value
                    }
                };
                value.map(|v| slot.map_or(v, |(bits, signed)| fit(v, bits, signed)))
            }
            (IrKind::App, args) => {
                let op = ir.call_sites().get(id)?.callee_name.as_str();
                match *args.get(1..)? {
                    [a] if op == "-" => Some(self.value(a)?.wrapping_neg()),
                    [a, b] => binary(op, self.value(a)?, self.value(b)?),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// `None` where signed and unsigned readings of the operands would give different bits.
fn binary(op: &str, a: i64, b: i64) -> Option<i64> {
    let sign_free = a >= 0 && b >= 0;
    match op {
        "+" => Some(a.wrapping_add(b)),
        "-" => Some(a.wrapping_sub(b)),
        "*" => Some(a.wrapping_mul(b)),
        "&" => Some(a & b),
        "|" => Some(a | b),
        "^" => Some(a ^ b),
        "<<" => (0..64).contains(&b).then(|| a << b),
        ">>" if sign_free && b < 64 => Some(a >> b),
        "/" if sign_free => a.checked_div(b),
        "%" if sign_free => a.checked_rem(b),
        _ => None,
    }
}

/// The width in bits and signedness of a `let` declared as an integer narrower than 64 bits.
fn slot(ast: &AstArena, source_map: &SourceMap, let_id: IrNodeId) -> Slot {
    let id = paideia_as_ast::NodeId::new(let_id.get())?;
    let Some(ItemData::Let { ty: Some(ty), .. }) = ast.item_data(id) else { return None };
    let node = ast.get(*ty).filter(|n| n.kind == NodeKind::TypeName)?;
    let start = node.span.byte_start() as usize;
    match source_map.content(node.span.file()).get(start..start + node.span.byte_len() as usize)? {
        "u8" => Some((8, false)),
        "u16" => Some((16, false)),
        "u32" | "char" => Some((32, false)),
        "i8" => Some((8, true)),
        "i16" => Some((16, true)),
        "i32" => Some((32, true)),
        _ => None,
    }
}

/// `v` as a `bits`-wide integer, widened back to 64 bits.
fn fit(v: i64, bits: u32, signed: bool) -> i64 {
    let shift = 64 - bits;
    if signed { (v << shift) >> shift } else { ((v as u64) << shift >> shift) as i64 }
}
