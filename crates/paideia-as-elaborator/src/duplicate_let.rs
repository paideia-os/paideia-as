//! Module-level `let` names that cannot all reach the object file.
//!
//! The symbol table is keyed by bare name, so a second binding used to replace the first in
//! silence: callers of the first reached the second, and the first had no symbol.
//! Block-level `let` is not checked; rebinding there is ordinary shadowing.

use std::collections::HashMap;

use paideia_as_ast::{AstArena, ItemData, NodeId, NodeKind};
use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity, SourceMap, Span};

use crate::lower_type::get_ident_text;

/// A name bound twice in one structure.
pub const M_DUPLICATE_LET: u16 = 316;
/// Symbol layout invalid; here, one name bound in two structures of a file.
const B_SYMBOL_LAYOUT: u16 = 1703;

struct Binding {
    /// The structure that binds the name.
    scope: NodeId,
    name: String,
    span: Span,
    /// False for `let x = ()`: it has no bytes, so it never reaches the symbol table.
    symbol: bool,
}

/// `M0316` for each `let`, public or private, whose name its own structure already binds.
#[must_use]
pub fn check_duplicate_lets(ast: &AstArena, source_map: &SourceMap, root: NodeId) -> Vec<Diagnostic> {
    let mut first: HashMap<(NodeId, String), Span> = HashMap::new();
    let mut diags = Vec::new();
    for Binding { scope, name, span, .. } in bindings(ast, source_map, root) {
        if let Some(&at) = first.get(&(scope, name.clone())) {
            let msg = format!("`{name}` is already bound in this structure, at line {}", line(source_map, at));
            diags.push(conflict(Category::M, M_DUPLICATE_LET, msg, span, at));
        } else {
            first.insert((scope, name), span);
        }
    }
    diags
}

/// `B1703` for each name that two structures of one file bind. The source is legal, but object
/// symbols carry no module path, so only one of the bindings could be emitted.
#[must_use]
pub fn check_symbol_collisions(ast: &AstArena, source_map: &SourceMap, root: NodeId) -> Vec<Diagnostic> {
    let mut first: HashMap<String, (NodeId, Span)> = HashMap::new();
    let mut diags = Vec::new();
    for Binding { scope, name, span, symbol } in bindings(ast, source_map, root) {
        if !symbol {
            continue;
        }
        match first.get(&name) {
            Some(&(other, at)) if other != scope => {
                let msg = format!(
                    "`{name}` is also bound in another module of this file, at line {}; \
                     object symbols carry no module path, so rename one",
                    line(source_map, at)
                );
                diags.push(conflict(Category::B, B_SYMBOL_LAYOUT, msg, span, at));
            }
            Some(_) => {}
            None => {
                first.insert(name, (scope, span));
            }
        }
    }
    diags
}

fn line(source_map: &SourceMap, span: Span) -> u32 {
    source_map.byte_to_line_col(span.file(), span.byte_start()).map_or(0, |lc| lc.line)
}

fn conflict(category: Category, code: u16, message: String, span: Span, first: Span) -> Diagnostic {
    let code = DiagnosticCode::new(category, Severity::Error, code).expect("code is in its category's range");
    Diagnostic::error(code).message(message).with_span(span).with_label(first, "first bound here").finish()
}

/// Every module-level `let` under `root`, in source order.
fn bindings(ast: &AstArena, source_map: &SourceMap, root: NodeId) -> Vec<Binding> {
    let mut out = Vec::new();
    collect(ast, source_map, root, root, &mut out);
    out
}

fn collect(ast: &AstArena, source_map: &SourceMap, node: NodeId, scope: NodeId, out: &mut Vec<Binding>) {
    match ast.item_data(node) {
        Some(ItemData::Module { body, .. } | ItemData::Functor { body, .. }) => {
            collect(ast, source_map, *body, scope, out);
        }
        Some(ItemData::Structure { items, .. }) => {
            for &item in items {
                collect(ast, source_map, item, node, out);
            }
        }
        Some(ItemData::Let { name, value, .. }) => {
            if let (Ok(text), Some(n)) = (get_ident_text(ast, *name, source_map), ast.get(*name)) {
                let symbol = !is_unit(ast, source_map, *value);
                out.push(Binding { scope, name: text, span: n.span, symbol });
            }
        }
        _ => {}
    }
}

fn is_unit(ast: &AstArena, source_map: &SourceMap, value: NodeId) -> bool {
    let Some(node) = ast.get(value).filter(|n| n.kind == NodeKind::ExprLiteral) else { return false };
    let start = node.span.byte_start() as usize;
    let text = source_map.content(node.span.file()).get(start..start + node.span.byte_len() as usize);
    text.is_some_and(|t| t.chars().all(|c| matches!(c, '(' | ')') || c.is_whitespace()))
}
