//! Signed comparisons (#1669). `<`, `<=`, `>` and `>=` compare unsigned unless an operand has a
//! signed integer type, and an operand of each signedness is T0583. A type is known from a
//! suffixed literal, a cast, a call, a field of a typed record, or a name's declaration:
//! lambda parameters, `let`s, and match binders through their variant's payload types.

use std::collections::HashMap;

use paideia_as_ast::{AstArena, EnumVariant, ExprData, ItemData, NodeId, NodeKind, PatternData, StmtData, Term, TypeData};
use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, DiagnosticSink, Severity, SourceMap};
use paideia_as_ir::{IrArena, IrNodeId};

const MIXED_SIGNS: DiagnosticCode = DiagnosticCode::new_const(Category::T, Severity::Error, 583);
const SIGNED_TYPES: [&str; 5] = ["i8", "i16", "i32", "i64", "isize"];
const UNSIGNED_TYPES: [&str; 5] = ["u8", "u16", "u32", "u64", "usize"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Sign {
    Signed,
    Unsigned,
}

/// What the pass knows about a value's type.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
enum Known {
    #[default]
    Unknown,
    Int(Sign),
    /// Any other type, by its source text: records resolve their fields through it.
    Named(String),
}

impl Known {
    fn of_type(text: &str) -> Self {
        let text = text.trim();
        if SIGNED_TYPES.contains(&text) {
            Known::Int(Sign::Signed)
        } else if UNSIGNED_TYPES.contains(&text) {
            Known::Int(Sign::Unsigned)
        } else if text.is_empty() {
            Known::Unknown
        } else {
            Known::Named(text.to_string())
        }
    }

    fn sign(&self) -> Option<Sign> {
        match self {
            Known::Int(sign) => Some(*sign),
            _ => None,
        }
    }
}

/// Insert `name -> value`; a name declared twice with different values maps to `None`.
fn declare<T: PartialEq>(map: &mut HashMap<String, Option<T>>, name: String, value: T) {
    match map.get(&name) {
        Some(Some(old)) if *old != value => {
            map.insert(name, None);
        }
        Some(_) => {}
        None => {
            map.insert(name, Some(value));
        }
    }
}

/// The last segment of a path such as `E::V` or `Inner.r`.
fn last_segment(text: &str) -> &str {
    text.rsplit([':', '.']).next().unwrap_or(text).trim()
}

/// Mark every ordering comparison with a signed operand; T0583 for one of each signedness.
pub(super) fn populate_signed_compares(
    ast: &AstArena,
    ir: &mut IrArena,
    ast_to_ir: &HashMap<NodeId, IrNodeId>,
    source_map: &SourceMap,
    sink: &mut dyn DiagnosticSink,
) {
    let mut walk = Signs {
        ast,
        source_map,
        module: HashMap::new(),
        returns: HashMap::new(),
        tuple_payloads: HashMap::new(),
        record_fields: HashMap::new(),
        scopes: Vec::new(),
        signed: Vec::new(),
        mixed: Vec::new(),
    };
    let ids: Vec<NodeId> = (1..=ast.len() as u32).filter_map(NodeId::new).collect();
    for &id in &ids {
        walk.declare_item(id);
    }
    for &id in &ids {
        if ast.get(id).map(|n| n.kind) == Some(NodeKind::Let)
            && let Some(ItemData::Let { value, .. }) = ast.item_data(id)
        {
            walk.expr(*value);
        }
    }
    for id in walk.signed {
        if let Some(&ir_id) = ast_to_ir.get(&id) {
            ir.mark_signed_compare(ir_id);
        }
    }
    for (id, op) in walk.mixed {
        let Some(node) = ast.get(id) else { continue };
        let _ = sink.emit(
            Diagnostic::error(MIXED_SIGNS)
                .message(format!("`{op}` compares a signed and an unsigned operand; cast one side so both agree"))
                .with_span(node.span)
                .finish(),
        );
    }
}

struct Signs<'a> {
    ast: &'a AstArena,
    source_map: &'a SourceMap,
    /// Module `let` name -> its type.
    module: HashMap<String, Option<Known>>,
    /// Module function name -> its return type.
    returns: HashMap<String, Option<Known>>,
    /// Tuple-variant name -> payload type texts.
    tuple_payloads: HashMap<String, Option<Vec<String>>>,
    /// Struct or record-variant name -> field name -> type text.
    record_fields: HashMap<String, Option<HashMap<String, String>>>,
    scopes: Vec<HashMap<String, Known>>,
    signed: Vec<NodeId>,
    /// Comparisons of a signed and an unsigned operand, with their operator.
    mixed: Vec<(NodeId, String)>,
}

impl Signs<'_> {
    fn text(&self, id: NodeId) -> &str {
        let Some(node) = self.ast.get(id) else { return "" };
        let start = node.span.byte_start() as usize;
        let end = start + node.span.byte_len() as usize;
        self.source_map.content(node.span.file()).get(start..end).unwrap_or("")
    }

    fn type_known(&self, ty: NodeId) -> Known {
        Known::of_type(self.text(ty))
    }

    fn declare_item(&mut self, id: NodeId) {
        match self.ast.item_data(id) {
            Some(ItemData::Let { name, ty, value, .. }) if self.ast.get(id).map(|n| n.kind) == Some(NodeKind::Let) => {
                let name = self.text(*name).to_string();
                let known = match ty {
                    Some(ty) => {
                        if let Some(TypeData::FnPtr { ret, .. } | TypeData::Closure { ret, .. }) = self.ast.type_data(*ty) {
                            let ret = self.type_known(*ret);
                            declare(&mut self.returns, name.clone(), ret);
                        }
                        self.type_known(*ty)
                    }
                    None => self.expr_known(*value),
                };
                declare(&mut self.module, name, known);
            }
            Some(ItemData::Struct { name, fields, .. }) => {
                let (name, fields) = (self.text(*name).to_string(), self.field_types(fields));
                declare(&mut self.record_fields, name, fields);
            }
            Some(ItemData::Enum { variants, .. }) => {
                for variant in variants {
                    match variant {
                        EnumVariant::Unit { .. } => {}
                        EnumVariant::Tuple { name, payload } => {
                            let types = payload.iter().map(|&t| self.text(t).trim().to_string()).collect();
                            let name = self.text(*name).to_string();
                            declare(&mut self.tuple_payloads, name, types);
                        }
                        EnumVariant::Record { name, fields } => {
                            let (name, fields) = (self.text(*name).to_string(), self.field_types(fields));
                            declare(&mut self.record_fields, name, fields);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn field_types(&self, fields: &[(NodeId, NodeId)]) -> HashMap<String, String> {
        fields.iter().map(|&(name, ty)| (self.text(name).to_string(), self.text(ty).trim().to_string())).collect()
    }

    fn name_known(&self, name: &str) -> Known {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
            .or_else(|| self.module.get(name).cloned().flatten())
            .unwrap_or_default()
    }

    /// The type of `id`, as far as its syntax shows.
    fn expr_known(&self, id: NodeId) -> Known {
        match self.ast.expr_data(id) {
            Some(ExprData::Literal { .. }) => {
                let text = self.text(id);
                let suffix = |types: &[&str]| types.iter().any(|t| text.ends_with(t));
                if suffix(&SIGNED_TYPES) {
                    Known::Int(Sign::Signed)
                } else if suffix(&UNSIGNED_TYPES) {
                    Known::Int(Sign::Unsigned)
                } else {
                    Known::Unknown
                }
            }
            Some(ExprData::Cast { target_ty, .. }) => self.type_known(*target_ty),
            Some(ExprData::Path { segments }) if segments.len() == 1 => self.name_known(self.text(segments[0])),
            Some(ExprData::Prefix { expr, .. }) => self.expr_known(*expr),
            Some(ExprData::Infix { lhs, op, rhs }) => match self.text(*op) {
                "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" => {
                    match (self.expr_known(*lhs).sign(), self.expr_known(*rhs).sign()) {
                        (Some(a), Some(b)) if a != b => Known::Unknown,
                        (a, b) => a.or(b).map_or(Known::Unknown, Known::Int),
                    }
                }
                "<<" | ">>" => self.expr_known(*lhs),
                _ => Known::Unknown,
            },
            Some(ExprData::Call { callee, .. }) => {
                self.returns.get(last_segment(self.text(*callee))).cloned().flatten().unwrap_or_default()
            }
            Some(ExprData::FieldAccess { receiver, field }) => match self.expr_known(*receiver) {
                Known::Named(ty) => self
                    .record_fields
                    .get(last_segment(&ty))
                    .and_then(|fields| fields.as_ref()?.get(self.text(*field)))
                    .map_or(Known::Unknown, |t| Known::of_type(t)),
                _ => Known::Unknown,
            },
            None if self.ast.get(id).map(|n| n.kind) == Some(NodeKind::Ident) => self.name_known(self.text(id)),
            _ => Known::Unknown,
        }
    }

    fn bind(&mut self, name: NodeId, known: Known) {
        let name = self.text(name).to_string();
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, known);
        }
    }

    /// Bind every name `pattern` introduces; `known` is the type of the value it matches.
    fn bind_pattern(&mut self, pattern: NodeId, known: Known) {
        match self.ast.pattern_data(pattern) {
            Some(PatternData::Ident { name, .. }) => self.bind(*name, known),
            Some(PatternData::Binding { name, inner }) => {
                self.bind(*name, known.clone());
                self.bind_pattern(*inner, known);
            }
            Some(PatternData::EnumVariant { path, args }) => {
                let payload = self.tuple_payloads.get(last_segment(self.text(*path))).cloned().flatten();
                for (i, &arg) in args.iter().enumerate() {
                    let ty = payload.as_ref().and_then(|types| types.get(i)).map_or(Known::Unknown, |t| Known::of_type(t));
                    self.bind_pattern(arg, ty);
                }
            }
            Some(PatternData::Struct { path, fields }) => {
                let types = self.record_fields.get(last_segment(self.text(*path))).cloned().flatten();
                for field in fields {
                    let name = self.text(field.name).to_string();
                    let ty = types.as_ref().and_then(|t| t.get(&name)).map_or(Known::Unknown, |t| Known::of_type(t));
                    self.bind_pattern(field.pattern, ty);
                }
            }
            Some(PatternData::Or { alternatives }) => {
                for &p in alternatives {
                    self.bind_pattern(p, known.clone());
                }
            }
            Some(PatternData::Tuple { elements }) => {
                for &p in elements {
                    self.bind_pattern(p, Known::Unknown);
                }
            }
            Some(PatternData::Reference { inner, .. }) => self.bind_pattern(*inner, Known::Unknown),
            Some(_) => {}
            None if matches!(self.ast.get(pattern).map(|n| n.kind), Some(NodeKind::PatIdent | NodeKind::Ident)) => {
                self.bind(pattern, known)
            }
            None => {}
        }
    }

    fn scoped(&mut self, scope: HashMap<String, Known>, body: impl FnOnce(&mut Self)) {
        self.scopes.push(scope);
        body(self);
        self.scopes.pop();
    }

    fn stmt(&mut self, id: NodeId) {
        match self.ast.stmt_data(id) {
            Some(StmtData::Let { name, ty, value, .. }) => {
                self.expr(*value);
                let known = match ty {
                    Some(ty) => self.type_known(*ty),
                    None => self.expr_known(*value),
                };
                self.bind_pattern(*name, known);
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
                        let known = self.ast.pattern_type_hints().get(p).map_or(Known::Unknown, |t| self.type_known(t));
                        (self.text(p).to_string(), known)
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
                let known = self.expr_known(*scrutinee);
                for arm in arms {
                    self.scoped(HashMap::new(), |this| {
                        this.bind_pattern(arm.pattern, known.clone());
                        arm.guard.iter().for_each(|&g| this.expr(g));
                        this.expr(arm.body);
                    });
                }
            }
            Some(ExprData::For { pattern, iterable, body }) => {
                self.expr(*iterable);
                self.scoped(HashMap::new(), |this| {
                    this.bind_pattern(*pattern, Known::Unknown);
                    this.expr(*body);
                });
            }
            Some(ExprData::Infix { lhs, op, rhs }) => {
                let op_text = self.text(*op);
                if matches!(op_text, "<" | "<=" | ">" | ">=") {
                    match (self.expr_known(*lhs).sign(), self.expr_known(*rhs).sign()) {
                        (Some(a), Some(b)) if a != b => self.mixed.push((id, op_text.to_string())),
                        (Some(Sign::Signed), _) | (_, Some(Sign::Signed)) => self.signed.push(id),
                        _ => {}
                    }
                }
                self.expr(*lhs);
                self.expr(*rhs);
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
