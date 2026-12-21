//! `Store` dispatch shared by the block walkers, `emit_action_stmt`, a store-bodied lambda and
//! the flat pass: one lowerer per [`StoreForm`].

use paideia_as_ir::{IrArena, IrKind, IrNodeId, StoreForm};

use crate::emit_walker::EmitWalker;

impl EmitWalker {
    /// Lower `store_id` by the form lowering recorded for it. A Store built without one (unit
    /// fixtures) is a field store when its first child is a FieldAccess, else a name store.
    pub(crate) fn dispatch_store(&mut self, store_id: IrNodeId, arena: &IrArena) {
        let form = arena.store_forms().get(store_id).copied().unwrap_or_else(|| {
            let first = arena.children(store_id).first().and_then(|&c| arena.get(c)).map(|n| n.kind);
            if first == Some(IrKind::FieldAccess) { StoreForm::Field } else { StoreForm::Name }
        });
        match form {
            StoreForm::Field => self.visit_field_assign(store_id, arena),
            StoreForm::Name => self.visit_var_assign(store_id, arena),
            StoreForm::Index => self.visit_index_store(store_id, arena),
            StoreForm::Deref => self.refuse_deref_store(store_id, arena),
        }
    }
}
