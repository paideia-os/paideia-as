//! The labels one `unsafe` block declares, by written name.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use paideia_as_ast::{AstArena, ExprData, ItemData, NodeId, NodeKind, StmtData};
use paideia_as_ir::block_label;

/// One unsafe block's labels; references resolve to [`block_label::scoped`] names.
#[derive(Clone, Debug, Default)]
pub struct BlockLabels {
    block: u32,
    names: HashSet<String>,
    /// The function the block is the body of, for diagnostics.
    owner: Option<String>,
    /// Labels of the module's other blocks that no module item shares.
    elsewhere: Rc<HashSet<String>>,
}

impl BlockLabels {
    /// An empty label set for the unsafe block with IR id `block`.
    #[must_use]
    pub fn new(block: u32) -> Self {
        Self { block, ..Self::default() }
    }

    /// An empty label set for `block` in a module whose labels are `module`.
    #[must_use]
    pub fn in_module(block: u32, module: &ModuleLabels, owner: Option<u32>) -> Self {
        Self {
            block,
            names: HashSet::new(),
            owner: owner.and_then(|f| module.functions.get(&f).cloned()),
            elsewhere: Rc::clone(&module.labels),
        }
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

    /// Whether `written` is a label of another block and no module item: a reference to it
    /// from this block is a mistake, not a symbol (#1660).
    #[must_use]
    pub fn foreign(&self, written: &str) -> bool {
        !self.contains(written) && self.elsewhere.contains(written)
    }

    /// The function this block belongs to, when known.
    #[must_use]
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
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

/// The module-wide facts a block's label references are checked against.
#[derive(Debug, Default)]
pub struct ModuleLabels {
    /// Written label names of every block, less the module's item names.
    labels: Rc<HashSet<String>>,
    /// Item name of each function value, by node id (the IR lambda shares it).
    functions: HashMap<u32, String>,
}

impl ModuleLabels {
    /// Collect the labels and item names `ast` declares.
    #[must_use]
    pub fn of(ast: &AstArena, source_map: &paideia_as_diagnostics::SourceMap) -> Self {
        let text = |id: NodeId| {
            let span = ast.get(id)?.span;
            let source = source_map.content(span.file());
            source.get(span.byte_start() as usize..(span.byte_start() + span.byte_len()) as usize)
        };
        let mut labels = HashSet::new();
        let mut items = HashSet::new();
        let mut functions = HashMap::new();
        for id in (1..=ast.len() as u32).filter_map(NodeId::new) {
            match ast.get(id).map(|n| n.kind) {
                Some(NodeKind::StmtLabel) => {
                    if let Some(StmtData::Label { name }) = ast.stmt_data(id)
                        && let Some(t) = text(*name)
                    {
                        labels.insert(t.to_string());
                    }
                }
                Some(NodeKind::Let) => {
                    if let Some(ItemData::Let { name, value, .. }) = ast.item_data(id)
                        && let Some(t) = text(*name)
                    {
                        items.insert(t.to_string());
                        // A curried `fn (a) (b) -> unsafe` owns its block through the innermost lambda.
                        let mut f = Some(*value);
                        while let Some(id) = f {
                            functions.insert(id.get(), t.to_string());
                            f = match ast.expr_data(id) {
                                Some(ExprData::Lambda { body, .. }) => Some(*body),
                                _ => None,
                            };
                        }
                    }
                }
                _ => {}
            }
        }
        labels.retain(|l| !items.contains(l));
        Self { labels: Rc::new(labels), functions }
    }
}
