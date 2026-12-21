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

/// An array-typed module `let`: its element width, and its length when written as a literal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArrayShape {
    /// Bytes per element.
    pub elem_bytes: u8,
    /// Declared element count, when the `[T; N]` length is a literal.
    pub len: Option<u64>,
}

crate::impl_named_side_table!(
    /// Array-typed `let` node -> its shape.
    pub struct ArrayShapeTable, IrNodeId => ArrayShape
);
