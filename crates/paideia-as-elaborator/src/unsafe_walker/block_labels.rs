//! The labels one `unsafe` block declares, by written name.

use std::collections::HashSet;

use paideia_as_ir::block_label;

/// One unsafe block's labels; references resolve to [`block_label::scoped`] names.
#[derive(Clone, Debug, Default)]
pub struct BlockLabels {
    block: u32,
    names: HashSet<String>,
}

impl BlockLabels {
    /// An empty label set for the unsafe block with IR id `block`.
    #[must_use]
    pub fn new(block: u32) -> Self {
        Self { block, names: HashSet::new() }
    }

    /// Declare `written`; false when the block already declares it.
    pub fn declare(&mut self, written: &str) -> bool {
        self.names.insert(written.to_string())
    }

    /// Whether the block declares `written`.
    #[must_use]
    pub fn contains(&self, written: &str) -> bool {
        self.names.contains(written)
    }

    /// The internal name of `written` in this block.
    #[must_use]
    pub fn scoped(&self, written: &str) -> String {
        block_label::scoped(written, self.block)
    }

    /// Whether `scoped` names one of this block's labels.
    #[must_use]
    pub fn owns(&self, scoped: &str) -> bool {
        self.contains(block_label::written(scoped)) && self.scoped(block_label::written(scoped)) == scoped
    }

    /// Internal names of every declared label.
    pub fn scoped_names(&self) -> impl Iterator<Item = String> + '_ {
        self.names.iter().map(|n| self.scoped(n))
    }
}
