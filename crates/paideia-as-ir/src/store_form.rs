//! What a `Store` node writes, decided where the assignment is lowered (#1670).

use crate::node::IrNodeId;

/// The l-value of an `=`. Each form fixes the meaning of the Store's three children.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreForm {
    /// `name = v`: `[Var(name), op, value]`.
    Name,
    /// `a[i] = v`: `[Var(a), index, value]`.
    Index,
    /// `*p = v`: `[pointer, op, value]`.
    Deref,
    /// `r.f = v` and `(*p).f = v`: `[FieldAccess, op, value]`.
    Field,
}

crate::impl_named_side_table!(
    /// Store node -> the form of its l-value.
    pub struct StoreFormTable, IrNodeId => StoreForm
);

crate::impl_named_side_table!(
    /// Array-typed `let` node -> the byte width of one element.
    pub struct ArrayElemBytesTable, IrNodeId => u8
);
