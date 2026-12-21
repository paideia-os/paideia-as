//! Signed comparisons (#1669). `<`, `<=`, `>` and `>=` compare unsigned unless an operand has a
//! signed integer type: a suffixed literal, a cast, a call returning one, or a name declared with
//! one. A name resolves innermost first: lambda parameters, earlier block `let`s, match binders
//! (unsigned: their payload types are not tracked here), then module `let`s.

use std::collections::HashMap;

use paideia_as_ast::{AstArena, ExprData, ItemData, NodeId, NodeKind, PatternData, StmtData, Term, TypeData};
use paideia_as_diagnostics::SourceMap;
use paideia_as_ir::{IrArena, IrNodeId};

const SIGNED_TYPES: [&str; 5] = ["i8", "i16", "i32", "i64", "isize"];

/// Mark every ordering comparison with a signed operand.
pub(super) fn populate_signed_compares(
    ast: &AstArena,
    ir: &mut IrArena,
    ast_to_ir: &HashMap<NodeId, IrNodeId>,
    source_map: &SourceMap,
) {
    let mut walk = Signs { ast, source_map, module: HashMap::new(), returns: HashMap::new(), scopes: Vec::new(), found: Vec::new() };
    let lets: Vec<NodeId> = (1..=ast.len() as u32)
        .filter_map(NodeId::new)
        .filter(|&id| ast.get(id).map(|n| n.kind) == Some(NodeKind::Let))
        .collect();
    for &id in &lets {
        walk.declare_module_let(id);
    }
    for &id in &lets {
        if let Some(ItemData::Let { value, .. }) = ast.item_data(id) {
            walk.expr(*value);
        }
    }
    for id in walk.found {
        if let Some(&ir_id) = ast_to_ir.get(&id) {
            ir.mark_signed_compare(ir_id);
        }
    }
}

struct Signs<'a> {
    ast: &'a AstArena,
    source_map: &'a SourceMap,
    /// Module `let` name -> signed.
    module: HashMap<String, bool>,
    /// Module function name -> returns a signed integer.
    returns: HashMap<String, bool>,
    scopes: Vec<HashMap<String, bool>>,
    found: Vec<NodeId>,
}

impl Signs<'_> {
    fn text(&self, id: NodeId) -> &str {
        let Some(node) = self.ast.get(id) else { return "" };
        let start = node.span.byte_start() as usize;
        let end = start + node.span.byte_len() as usize;
        self.source_map.content(node.span.file()).get(start..end).unwrap_or("")
    }

    fn signed_type(&self, ty: NodeId) -> bool {
        SIGNED_TYPES.contains(&self.text(ty).trim())
    }

    fn declare_module_let(&mut self, id: NodeId) {
        let Some(ItemData::Let { name, ty, value, .. }) = self.ast.item_data(id) else { return };
        let name = self.text(*name).to_string();
        let signed = match ty {
            Some(ty) => {
                if let Some(TypeData::FnPtr { ret, .. } | TypeData::Closure { ret, .. }) = self.ast.type_data(*ty) {
                    self.returns.insert(name.clone(), self.signed_type(*ret));
                }
                self.signed_type(*ty)
            }
            None => self.signed(*value),
        };
        self.module.insert(name, signed);
    }

    fn name_signed(&self, name: &str) -> bool {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
            .or_else(|| self.module.get(name).copied())
            .unwrap_or(false)
    }

    /// Whether `id` has a signed integer type, as far as its syntax shows.
    fn signed(&self, id: NodeId) -> bool {
        match self.ast.expr_data(id) {
            Some(ExprData::Literal { .. }) => {
                let text = self.text(id);
                SIGNED_TYPES.iter().any(|t| text.ends_with(t))
            }
            Some(ExprData::Cast { target_ty, .. }) => self.signed_type(*target_ty),
            Some(ExprData::Path { segments }) if segments.len() == 1 => self.name_signed(self.text(segments[0])),
            Some(ExprData::Prefix { expr, .. }) => self.signed(*expr),
            Some(ExprData::Infix { lhs, op, rhs }) => match self.text(*op) {
                "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" => self.signed(*lhs) || self.signed(*rhs),
                "<<" | ">>" => self.signed(*lhs),
                _ => false,
            },
            Some(ExprData::Call { callee, .. }) => self.returns.get(self.text(*callee)).copied().unwrap_or(false),
            None if self.ast.get(id).map(|n| n.kind) == Some(NodeKind::Ident) => self.name_signed(self.text(id)),
            _ => false,
        }
    }

    fn bind(&mut self, name: NodeId, signed: bool) {
        let name = self.text(name).to_string();
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, signed);
        }
    }

    /// Bind every name `pattern` introduces, unsigned.
    fn bind_pattern(&mut self, pattern: NodeId) {
        match self.ast.pattern_data(pattern) {
            Some(PatternData::Ident { name, .. }) => self.bind(*name, false),
            Some(PatternData::Binding { name, inner }) => {
                self.bind(*name, false);
                self.bind_pattern(*inner);
            }
            Some(PatternData::Tuple { elements: inner } | PatternData::EnumVariant { args: inner, .. } | PatternData::Or { alternatives: inner }) => {
                for &p in inner {
                    self.bind_pattern(p);
                }
            }
            Some(PatternData::Struct { fields, .. }) => {
                for field in fields {
                    self.bind_pattern(field.pattern);
                }
            }
            Some(PatternData::Reference { inner, .. }) => self.bind_pattern(*inner),
            _ if self.ast.get(pattern).map(|n| n.kind) == Some(NodeKind::PatIdent) => self.bind(pattern, false),
            _ => {}
        }
    }

    fn scoped(&mut self, scope: HashMap<String, bool>, body: impl FnOnce(&mut Self)) {
        self.scopes.push(scope);
        body(self);
        self.scopes.pop();
    }

    fn stmt(&mut self, id: NodeId) {
        match self.ast.stmt_data(id) {
            Some(StmtData::Let { name, ty, value, .. }) => {
                self.expr(*value);
                let signed = match ty {
                    Some(ty) => self.signed_type(*ty),
                    None => self.signed(*value),
                };
                self.bind(*name, signed);
            }
            Some(StmtData::Expr { expr }) => self.expr(*expr),
            Some(StmtData::Return { value: Some(value) }) => self.expr(*value),
            Some(_) => {}
            None => self.expr(id),
        }
    }

    fn expr(&mut self, id: NodeId) {
        match self.ast.expr_data(id) {
            Some(ExprData::Lambda { params, body, .. }) => {
                let scope = params
                    .iter()
                    .map(|&p| {
                        let ty = self.ast.pattern_type_hints().get(p);
                        (self.text(p).to_string(), ty.is_some_and(|t| self.signed_type(t)))
                    })
                    .collect();
                self.scoped(scope, |this| this.expr(*body));
            }
            Some(ExprData::Block { stmts, tail }) => self.scoped(HashMap::new(), |this| {
                stmts.iter().for_each(|&s| this.stmt(s));
                tail.iter().for_each(|&t| this.expr(t));
            }),
            Some(ExprData::ActionBlock { body, .. }) => {
                self.scoped(HashMap::new(), |this| body.iter().for_each(|&s| this.stmt(s)))
            }
            Some(ExprData::Match { scrutinee, arms, .. }) => {
                self.expr(*scrutinee);
                for arm in arms {
                    self.scoped(HashMap::new(), |this| {
                        this.bind_pattern(arm.pattern);
                        arm.guard.iter().for_each(|&g| this.expr(g));
                        this.expr(arm.body);
                    });
                }
            }
            Some(ExprData::Infix { lhs, op, rhs }) => {
                if matches!(self.text(*op), "<" | "<=" | ">" | ">=") && (self.signed(*lhs) || self.signed(*rhs)) {
                    self.found.push(id);
                }
                self.expr(*lhs);
                self.expr(*rhs);
            }
            Some(ExprData::For { pattern, iterable, body }) => {
                self.expr(*iterable);
                self.scoped(HashMap::new(), |this| {
                    this.bind_pattern(*pattern);
                    this.expr(*body);
                });
            }
            None => {}
            Some(_) => {
                for child in Term::new(self.ast, id).children() {
                    self.stmt(child.id());
                }
            }
        }
    }
}
