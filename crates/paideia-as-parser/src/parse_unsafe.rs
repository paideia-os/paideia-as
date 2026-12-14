//! Unsafe block parsing.
//!
//! Implements §8 UnsafeExpr grammar: `unsafe { effects: ..., capabilities: ..., justification: ..., block: ... }`.
//!
//! The unsafe block must contain four mandatory fields in any order:
//! - `effects: { Ident, Ident, ... }`
//! - `capabilities: { Ident (. Ident)*, Ident (. Ident)*, ... }`
//! - `justification: "string literal"`
//! - `block: { Stmt+ }`
//!
//! Phase-1 implementation: Fields must appear in the order declared in §8.
//! If any field is missing when the closing `}` is encountered, emit exactly
//! one U1600 diagnostic listing all missing fields, spanning the closing brace.
//!
//! Capabilities support dotted paths (e.g., `Mmio.read_cap`) in phase-1 and later.
//!
//! **Instruction-stream grammar (§9.1-§9.2):**
//! The `block:` body accepts the instruction-stream grammar identical to `action { ... }`'s body.
//! Both use `parse_stmt(true)` to enable instruction-statement parsing. This allows the `block:`
//! to contain raw Intel instructions with operands: zero-operand mnemonics (e.g., `sfence`),
//! register operands (e.g., `mov rax, rbx`), memory references (e.g., `mov rax, [rbp - 8]`),
//! and immediates (e.g., `add rax, 42`). The only place in paideia-as where raw assembly
//! instructions appear without the typed surface in between (custom-assembler.md §9.1).

use paideia_as_ast::{ExprData, NodeId, NodeKind, StmtData};
use paideia_as_diagnostics::{Category, Diagnostic, DiagnosticCode, Severity, Span, SuggestedFix};

/// #1259: canonical shape of an unsafe block. Used as a SuggestedFix
/// on the two P0151/P0152 error paths so first-time authors see the
/// four required fields immediately, not a bare "expected `:`" line.
fn unsafe_shape_hint(span: Span) -> SuggestedFix {
    SuggestedFix {
        span,
        replacement: String::new(),
        description: "an unsafe block requires four named fields; \
                      minimal shape: `unsafe { effects: {}, capabilities: {}, \
                      justification: \"...\", block: { <asm> } }`".to_string(),
    }
}
use paideia_as_lexer::TokenKind;

use crate::parser::{ParseError, Parser};

impl<'tok, 'ast, 'snk> Parser<'tok, 'ast, 'snk> {
    /// Parse a single capability path, which can be:
    /// - bare identifier: `raw_cap`
    /// - dotted path: `Mmio.read_cap` (accumulated as sequential Ident nodes)
    ///
    /// Returns a Vec of NodeIds representing the path segments.
    /// For phase-1, we accumulate the segments just like `parse_cap_set()` does.
    fn parse_capability_path(&mut self) -> Result<Vec<NodeId>, ParseError> {
        let mut items = Vec::new();

        if self.at(TokenKind::Ident) {
            let ident_tok = self.bump().unwrap();
            items.push(self.arena_mut().alloc(NodeKind::Ident, ident_tok.span));

            // Check for dot-separated path continuation
            while self.at(TokenKind::Dot) {
                self.bump(); // consume `.`

                if let Some(next_tok) = self.peek() {
                    if next_tok.kind == TokenKind::Ident {
                        let next_ident_tok = self.bump().unwrap();
                        items.push(self.arena_mut().alloc(NodeKind::Ident, next_ident_tok.span));
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
        }

        Ok(items)
    }

    /// Parse an unsafe block: `unsafe { effects: {...}, capabilities: {...}, justification: "...", block: {...} }`.
    ///
    /// **Algorithm:**
    /// 1. Expect `KwUnsafe`.
    /// 2. Expect `LBrace`.
    /// 3. Parse four mandatory fields in the order: effects, capabilities, justification, block.
    ///    - Each field is identified by an Ident followed by `:`.
    ///    - Ident names are NOT validated at parse time (to avoid needing source text lookup).
    ///    - Expected order: effects, capabilities, justification, block.
    ///    - If a field body doesn't match the expected shape (e.g., `effects` should be `{...}`),
    ///      emit U1600 and return Err.
    /// 4. Track which fields have been seen.
    /// 5. If the closing `}` is reached before all 4 fields, emit exactly one U1600
    ///    diagnostic listing the missing fields and spanning the closing brace.
    /// 6. Allocate `ExprData::Unsafe { effects, capabilities, justification, block }`.
    ///
    /// Returns the `NodeId` of the allocated expression on success.
    pub(crate) fn parse_unsafe(&mut self) -> Result<NodeId, ParseError> {
        let unsafe_tok = self.expect(TokenKind::KwUnsafe)?;
        let span_start = unsafe_tok.span;

        // Expect opening brace
        self.expect(TokenKind::LBrace)?;

        let mut effects_opt = None;
        let mut capabilities_opt = None;
        let mut justification_opt = None;
        let mut block_opt = None;

        // Track which fields we've seen for error reporting
        let mut fields_seen = [false; 4]; // effects, capabilities, justification, block

        // Parse fields until closing brace
        loop {
            if self.at(TokenKind::RBrace) {
                break;
            }

            // Expect an identifier for the field name
            if !self.at(TokenKind::Ident) {
                let span = self.peek().map(|t| t.span).unwrap_or(span_start);
                let code =
                    DiagnosticCode::new(Category::P, Severity::Error, 151).expect("valid P code");
                let diag = Diagnostic::error(code)
                    .message("expected field name (effects, capabilities, justification, or block)")
                    .with_span(span)
                    .with_suggestion(unsafe_shape_hint(span))
                    .finish();
                self.emit_diagnostic(diag);
                return Err(ParseError);
            }

            let field_name_tok = self.bump().unwrap();
            let field_name_start = field_name_tok.span;

            // Expect colon
            if !self.eat(TokenKind::Colon) {
                let span = self.peek().map(|t| t.span).unwrap_or(field_name_start);
                let code =
                    DiagnosticCode::new(Category::P, Severity::Error, 152).expect("valid P code");
                // #1259: distinguish "you typed a raw asm mnemonic instead of a field"
                // from "you forgot the colon" — both fail here, but the first is the
                // common newcomer trap. Point at the consumed ident, not the peeked
                // next token, so the caret lands on the offending word.
                let diag = Diagnostic::error(code)
                    .message("expected `:` after field name — inside an `unsafe { }` block, \
                              the body is a record of four named fields, not raw statements")
                    .with_span(span)
                    .with_suggestion(unsafe_shape_hint(field_name_start))
                    .finish();
                self.emit_diagnostic(diag);
                return Err(ParseError);
            }

            // Determine which field this is by position and parse its body
            // We use field order: effects, capabilities, justification, block
            let field_index = if !fields_seen[0] {
                0 // Next field should be effects
            } else if !fields_seen[1] {
                1 // Next field should be capabilities
            } else if !fields_seen[2] {
                2 // Next field should be justification
            } else if !fields_seen[3] {
                3 // Next field should be block
            } else {
                // All fields already seen
                let code =
                    DiagnosticCode::new(Category::P, Severity::Error, 153).expect("valid P code");
                let diag = Diagnostic::error(code)
                    .message("too many fields in unsafe block (expected 4)")
                    .with_span(field_name_start)
                    .finish();
                self.emit_diagnostic(diag);
                return Err(ParseError);
            };

            match field_index {
                0 => {
                    // Parse effects: { Ident, Ident, ... }
                    if !self.at(TokenKind::EffectOpen) && !self.at(TokenKind::LBrace) {
                        let code = DiagnosticCode::new(Category::P, Severity::Error, 154)
                            .expect("valid P code");
                        let diag = Diagnostic::error(code)
                            .message("expected `!{` or `{` for effects field")
                            .with_span(self.peek().map(|t| t.span).unwrap_or(field_name_start))
                            .finish();
                        self.emit_diagnostic(diag);
                        return Err(ParseError);
                    }

                    if self.at(TokenKind::EffectOpen) {
                        effects_opt = Some(self.parse_effect_row()?);
                    } else {
                        // Accept bare { } as well
                        self.expect(TokenKind::LBrace)?;
                        let mut items = Vec::new();
                        while !self.at(TokenKind::RBrace) {
                            if self.at(TokenKind::Ident) {
                                let ident_tok = self.bump().unwrap();
                                let ident_id =
                                    self.arena_mut().alloc(NodeKind::Ident, ident_tok.span);
                                items.push(ident_id);

                                if !self.at(TokenKind::Comma) {
                                    break;
                                }
                                self.bump();
                            } else {
                                break;
                            }
                        }
                        let rbrace_tok = self.expect(TokenKind::RBrace)?;
                        let span = Span::new(
                            field_name_start.file(),
                            field_name_start.byte_start(),
                            rbrace_tok.span.byte_start() + rbrace_tok.span.byte_len()
                                - field_name_start.byte_start(),
                        );
                        effects_opt = Some(self.arena_mut().alloc_type(
                            NodeKind::TypeEffectRow,
                            span,
                            paideia_as_ast::TypeData::EffectRow { items, rest: None },
                        ));
                    }
                    fields_seen[0] = true;
                }
                1 => {
                    // Parse capabilities: { CapPath, CapPath, ... }
                    // where CapPath is either a bare identifier or a dotted path (Mmio.read_cap)
                    if !self.at(TokenKind::CapOpen) && !self.at(TokenKind::LBrace) {
                        let code = DiagnosticCode::new(Category::P, Severity::Error, 154)
                            .expect("valid P code");
                        let diag = Diagnostic::error(code)
                            .message("expected `@{` or `{` for capabilities field")
                            .with_span(self.peek().map(|t| t.span).unwrap_or(field_name_start))
                            .finish();
                        self.emit_diagnostic(diag);
                        return Err(ParseError);
                    }

                    if self.at(TokenKind::CapOpen) {
                        capabilities_opt = Some(self.parse_cap_set()?);
                    } else {
                        // Accept bare { } as well
                        self.expect(TokenKind::LBrace)?;
                        let mut items = Vec::new();
                        while !self.at(TokenKind::RBrace) {
                            // Parse capability paths (dotted or bare identifiers)
                            let cap_path = self.parse_capability_path()?;
                            items.extend(cap_path);

                            if !self.at(TokenKind::Comma) {
                                break;
                            }
                            self.bump();
                        }
                        let rbrace_tok = self.expect(TokenKind::RBrace)?;
                        let span = Span::new(
                            field_name_start.file(),
                            field_name_start.byte_start(),
                            rbrace_tok.span.byte_start() + rbrace_tok.span.byte_len()
                                - field_name_start.byte_start(),
                        );
                        capabilities_opt = Some(self.arena_mut().alloc_type(
                            NodeKind::TypeEffectRow,
                            span,
                            paideia_as_ast::TypeData::EffectRow { items, rest: None },
                        ));
                    }
                    fields_seen[1] = true;
                }
                2 => {
                    // Parse justification: StringLit
                    if !self.at(TokenKind::StringLit) {
                        let code = DiagnosticCode::new(Category::P, Severity::Error, 155)
                            .expect("valid P code");
                        let diag = Diagnostic::error(code)
                            .message("expected string literal for justification field")
                            .with_span(self.peek().map(|t| t.span).unwrap_or(field_name_start))
                            .finish();
                        self.emit_diagnostic(diag);
                        return Err(ParseError);
                    }

                    let lit_tok = self.bump().unwrap();
                    let lit_id = self.arena_mut().alloc(NodeKind::Placeholder, lit_tok.span);
                    justification_opt = Some(self.arena_mut().alloc_expr(
                        NodeKind::ExprLiteral,
                        lit_tok.span,
                        ExprData::Literal { lit: lit_id },
                    ));
                    fields_seen[2] = true;
                }
                3 => {
                    // Parse block: { Stmt+ }
                    // The block body uses the instruction-stream grammar (§9.1-§9.2),
                    // identical to action blocks. Pass in_action_context=true to enable
                    // instruction-statement parsing alongside let, return, and expression
                    // statements.
                    self.expect(TokenKind::LBrace)?;

                    let mut block_body = Vec::new();

                    loop {
                        if self.at(TokenKind::RBrace) {
                            break;
                        }

                        // Check for empty statements (leading or consecutive semicolons)
                        // Empty statements are an error (P0101), except trailing semicolons
                        // after a valid statement are allowed.
                        if self.at(TokenKind::Semicolon) {
                            // Peek ahead to see if this is a trailing semicolon (RBrace follows)
                            // or if there are more semicolons (indicating empty statement)
                            if let Some(next) = self.peek_at(1) {
                                match next.kind {
                                    TokenKind::RBrace => {
                                        // Trailing semicolon after a statement: allow it
                                        // (only valid if we already have at least one statement)
                                        if !block_body.is_empty() {
                                            self.bump(); // consume the trailing semicolon
                                            continue;
                                        } else {
                                            // Leading semicolon (empty statement at start)
                                            let semi_tok = self.bump().unwrap();
                                            let code = DiagnosticCode::new(
                                                Category::P,
                                                Severity::Error,
                                                101,
                                            )
                                            .expect("valid P code");
                                            let diag = Diagnostic::error(code)
                                                .message("expected statement, found empty statement (`;`)")
                                                .with_span(semi_tok.span)
                                                .finish();
                                            self.emit_diagnostic(diag);
                                            return Err(ParseError);
                                        }
                                    }
                                    TokenKind::Semicolon => {
                                        // Consecutive semicolons: empty statement
                                        let semi_tok = self.bump().unwrap();
                                        let code =
                                            DiagnosticCode::new(Category::P, Severity::Error, 101)
                                                .expect("valid P code");
                                        let diag = Diagnostic::error(code)
                                            .message(
                                                "expected statement, found empty statement (`;`)",
                                            )
                                            .with_span(semi_tok.span)
                                            .finish();
                                        self.emit_diagnostic(diag);
                                        return Err(ParseError);
                                    }
                                    _ => {
                                        // Semicolon followed by another token (not RBrace or semicolon)
                                        // This is a statement separator; consume it and continue
                                        self.bump();
                                    }
                                }
                            } else {
                                // EOF reached while looking ahead (unusual)
                                let semi_tok = self.bump().unwrap();
                                let code = DiagnosticCode::new(Category::P, Severity::Error, 101)
                                    .expect("valid P code");
                                let diag = Diagnostic::error(code)
                                    .message("expected statement, found empty statement (`;`)")
                                    .with_span(semi_tok.span)
                                    .finish();
                                self.emit_diagnostic(diag);
                                return Err(ParseError);
                            }
                        }

                        if self.at(TokenKind::RBrace) {
                            break;
                        }

                        // Phase 6 m4-002: Check for label declaration (ident followed by colon).
                        // If we see `ident:` pattern, parse as label declaration.
                        // Otherwise, parse as regular statement.
                        if self.asm_name_at(0)
                            && self.peek_at(1).map(|t| t.kind) == Some(TokenKind::Colon)
                        {
                            // Parse label declaration: `label_name:` (reserved words allowed)
                            let label_tok = self.bump().unwrap();
                            let label_id = self.arena_mut().alloc(NodeKind::Ident, label_tok.span);

                            self.expect(TokenKind::Colon)?;

                            let rbrace_span =
                                self.peek().map(|tok| tok.span).unwrap_or(label_tok.span);
                            let label_span = Span::new(
                                label_tok.span.file(),
                                label_tok.span.byte_start(),
                                rbrace_span.byte_start() - label_tok.span.byte_start(),
                            );

                            let label_stmt = self.arena_mut().alloc_stmt(
                                NodeKind::StmtLabel,
                                label_span,
                                StmtData::Label { name: label_id },
                            );
                            block_body.push(label_stmt);
                        } else {
                            // Unsafe block statements: pass in_action_context=true
                            let stmt = self.parse_stmt(true)?;
                            block_body.push(stmt);
                        }
                    }

                    // At least one statement is required
                    if block_body.is_empty() {
                        let rbrace_tok = self.peek().ok_or(ParseError)?;
                        let code = DiagnosticCode::new(Category::P, Severity::Error, 156)
                            .expect("valid P code");
                        let diag = Diagnostic::error(code)
                            .message("unsafe block must contain at least one statement")
                            .with_span(rbrace_tok.span)
                            .finish();
                        self.emit_diagnostic(diag);
                        return Err(ParseError);
                    }

                    self.expect(TokenKind::RBrace)?;
                    block_opt = Some(block_body);
                    fields_seen[3] = true;
                }
                _ => unreachable!(),
            }

            // Check for comma separator (optional between fields)
            self.eat(TokenKind::Comma);
        }

        // Check for missing fields
        let missing_fields: Vec<&str> = vec![
            ("effects", fields_seen[0]),
            ("capabilities", fields_seen[1]),
            ("justification", fields_seen[2]),
            ("block", fields_seen[3]),
        ]
        .into_iter()
        .filter(|(_, seen)| !seen)
        .map(|(name, _)| name)
        .collect();

        if !missing_fields.is_empty() {
            let rbrace_tok = self.expect(TokenKind::RBrace)?;
            let missing_str = missing_fields.join(", ");
            // Use U1600 diagnostic code (unsafe-field violation)
            let code =
                DiagnosticCode::new(Category::U, Severity::Error, 1600).expect("valid U code");
            let diag = Diagnostic::error(code)
                .message(format!(
                    "unsafe block missing required fields: {}",
                    missing_str
                ))
                .with_span(rbrace_tok.span)
                .finish();
            self.emit_diagnostic(diag);
            return Err(ParseError);
        }

        // Expect closing brace
        let rbrace_tok = self.expect(TokenKind::RBrace)?;
        let span_end = rbrace_tok.span;

        let span = Span::new(
            span_start.file(),
            span_start.byte_start(),
            span_end.byte_start() + span_end.byte_len() - span_start.byte_start(),
        );

        // Extract effects from the parsed row (if present)
        // For phase-1, we store the effect row node as a single-element vector
        // since ExprData::Unsafe expects Vec<NodeId> for effects and capabilities.
        // A future refinement could store the items directly.
        let effects_vec = if let Some(eff_node) = effects_opt {
            vec![eff_node]
        } else {
            vec![]
        };

        let capabilities_vec = if let Some(cap_node) = capabilities_opt {
            vec![cap_node]
        } else {
            vec![]
        };

        Ok(self.arena_mut().alloc_expr(
            NodeKind::ExprUnsafe,
            span,
            ExprData::Unsafe {
                effects: effects_vec,
                capabilities: capabilities_vec,
                justification: justification_opt.ok_or(ParseError)?,
                block: block_opt.ok_or(ParseError)?,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_ast::AstArena;
    use paideia_as_diagnostics::{FileId, VecSink};
    use paideia_as_lexer::{Token, TokenKind};

    fn tok(kind: TokenKind, byte_start: u32) -> Token {
        Token::new(kind, Span::new(FileId::new(1).unwrap(), byte_start, 1))
    }

    fn parse_unsafe_block(
        tokens: Vec<Token>,
    ) -> (
        AstArena,
        Result<NodeId, ParseError>,
        Vec<paideia_as_diagnostics::Diagnostic>,
    ) {
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        // Use a dummy source that covers all possible byte positions in tests.
        let dummy_source = "effects capabilities justification block sfence mov rax rbx add rcx comma semicolon lfence mfence ret pause bar base off rdi r8";
        let result = {
            let mut p = Parser::new(
                &tokens,
                dummy_source,
                FileId::new(1).unwrap(),
                &mut arena,
                &mut sink,
            );
            p.parse_unsafe()
        };
        (arena, result, sink.diagnostics().to_vec())
    }

    #[test]
    fn unsafe_capabilities_accepts_bare_ident() {
        // unsafe { effects: {}, capabilities: {raw_cap}, justification: "...", block: { sfence } }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::Ident, 37), // raw_cap
            tok(TokenKind::RBrace, 45),
            tok(TokenKind::Comma, 46),
            tok(TokenKind::Ident, 48), // justification
            tok(TokenKind::Colon, 61),
            tok(TokenKind::StringLit, 63),
            tok(TokenKind::Comma, 85),
            tok(TokenKind::Ident, 87), // block
            tok(TokenKind::Colon, 92),
            tok(TokenKind::LBrace, 94),
            tok(TokenKind::Ident, 96), // sfence
            tok(TokenKind::RBrace, 102),
            tok(TokenKind::RBrace, 104),
            tok(TokenKind::Eof, 105),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_capabilities_accepts_dotted_path() {
        // unsafe { effects: {}, capabilities: {Mmio.read_cap}, justification: "...", block: { sfence } }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::Ident, 37), // Mmio
            tok(TokenKind::Dot, 41),
            tok(TokenKind::Ident, 42), // read_cap
            tok(TokenKind::RBrace, 50),
            tok(TokenKind::Comma, 51),
            tok(TokenKind::Ident, 53), // justification
            tok(TokenKind::Colon, 66),
            tok(TokenKind::StringLit, 68),
            tok(TokenKind::Comma, 90),
            tok(TokenKind::Ident, 92), // block
            tok(TokenKind::Colon, 97),
            tok(TokenKind::LBrace, 99),
            tok(TokenKind::Ident, 101), // sfence
            tok(TokenKind::RBrace, 107),
            tok(TokenKind::RBrace, 109),
            tok(TokenKind::Eof, 110),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_capabilities_accepts_multiple_dotted() {
        // unsafe { effects: {}, capabilities: {Mmio.read_cap, Pci.config_read_cap}, justification: "...", block: { sfence } }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::Ident, 37), // Mmio
            tok(TokenKind::Dot, 41),
            tok(TokenKind::Ident, 42), // read_cap
            tok(TokenKind::Comma, 50),
            tok(TokenKind::Ident, 52), // Pci
            tok(TokenKind::Dot, 55),
            tok(TokenKind::Ident, 56), // config_read_cap
            tok(TokenKind::RBrace, 70),
            tok(TokenKind::Comma, 71),
            tok(TokenKind::Ident, 73), // justification
            tok(TokenKind::Colon, 86),
            tok(TokenKind::StringLit, 88),
            tok(TokenKind::Comma, 110),
            tok(TokenKind::Ident, 112), // block
            tok(TokenKind::Colon, 117),
            tok(TokenKind::LBrace, 119),
            tok(TokenKind::Ident, 121), // sfence
            tok(TokenKind::RBrace, 127),
            tok(TokenKind::RBrace, 129),
            tok(TokenKind::Eof, 130),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_capabilities_mixed_bare_and_dotted() {
        // unsafe { effects: {}, capabilities: {raw_cap, Mmio.read_cap}, justification: "...", block: { sfence } }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::Ident, 37), // raw_cap
            tok(TokenKind::Comma, 45),
            tok(TokenKind::Ident, 47), // Mmio
            tok(TokenKind::Dot, 51),
            tok(TokenKind::Ident, 52), // read_cap
            tok(TokenKind::RBrace, 60),
            tok(TokenKind::Comma, 61),
            tok(TokenKind::Ident, 63), // justification
            tok(TokenKind::Colon, 76),
            tok(TokenKind::StringLit, 78),
            tok(TokenKind::Comma, 100),
            tok(TokenKind::Ident, 102), // block
            tok(TokenKind::Colon, 107),
            tok(TokenKind::LBrace, 109),
            tok(TokenKind::Ident, 111), // sfence
            tok(TokenKind::RBrace, 117),
            tok(TokenKind::RBrace, 119),
            tok(TokenKind::Eof, 120),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_block_accepts_zero_operand_mnemonic() {
        // Regression test: block: { sfence }
        // Confirms backward compatibility with zero-operand mnemonics.
        // Note: zero-operand mnemonics parse as expression statements (not StmtInstruction)
        // because the heuristic in parse_stmt requires a following operand token.
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // sfence
            tok(TokenKind::RBrace, 94),
            tok(TokenKind::RBrace, 96),
            tok(TokenKind::Eof, 97),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        // Verify block contains a statement
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert!(!block.is_empty(), "Block should contain statements");
            let stmt_node = arena.get(block[0]).unwrap();
            // Phase 6 m6-001: Zero-operand mnemonics now parse as instruction statements
            // after extending the heuristic to include RBrace and Semicolon
            assert_eq!(stmt_node.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    #[test]
    fn unsafe_block_accepts_register_operands() {
        // block: { mov rax, rbx }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // mov
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::Ident, 97), // rbx
            tok(TokenKind::RBrace, 100),
            tok(TokenKind::RBrace, 102),
            tok(TokenKind::Eof, 103),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert!(!block.is_empty());
            let stmt_node = arena.get(block[0]).unwrap();
            assert_eq!(stmt_node.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    #[test]
    fn unsafe_block_accepts_immediate_operand() {
        // block: { add rax, 42 }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // add
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::IntLit, 97), // 42
            tok(TokenKind::RBrace, 99),
            tok(TokenKind::RBrace, 101),
            tok(TokenKind::Eof, 102),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_block_accepts_memref_operand() {
        // block: { mov rax, [rbp - 8] }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // mov
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::LBracket, 97), // [
            tok(TokenKind::Ident, 98),    // rbp
            tok(TokenKind::Minus, 102),
            tok(TokenKind::IntLit, 104), // 8
            tok(TokenKind::RBracket, 105),
            tok(TokenKind::RBrace, 107),
            tok(TokenKind::RBrace, 109),
            tok(TokenKind::Eof, 110),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_block_accepts_dotted_memref_operand() {
        // block: { mov rax, [bar.base + off] }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // mov
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::LBracket, 97), // [
            tok(TokenKind::Ident, 98),    // bar
            tok(TokenKind::Dot, 101),
            tok(TokenKind::Ident, 102), // base
            tok(TokenKind::Plus, 107),
            tok(TokenKind::Ident, 109), // off
            tok(TokenKind::RBracket, 112),
            tok(TokenKind::RBrace, 114),
            tok(TokenKind::RBrace, 116),
            tok(TokenKind::Eof, 117),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    #[test]
    fn unsafe_block_accepts_multiple_instructions() {
        // block: { mov rax, [rdi] ; ret rax }
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // mov
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::LBracket, 97), // [
            tok(TokenKind::Ident, 98),    // rdi
            tok(TokenKind::RBracket, 101),
            tok(TokenKind::Semicolon, 103),
            tok(TokenKind::Ident, 105), // ret
            tok(TokenKind::Ident, 109), // rax
            tok(TokenKind::RBrace, 112),
            tok(TokenKind::RBrace, 114),
            tok(TokenKind::Eof, 115),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics");
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(block.len(), 2, "Block should contain 2 statements");
            for stmt_id in block {
                let stmt_node = arena.get(*stmt_id).unwrap();
                assert_eq!(stmt_node.kind, NodeKind::StmtInstruction);
            }
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    #[test]
    fn unsafe_block_parity_with_action_block() {
        // Verify that the same instruction sequence produces identical stmt kinds
        // when parsed in action block vs unsafe block.
        // action { mov rax, rbx ; sfence } vs unsafe { ..., block: { mov rax, rbx ; sfence } }
        let action_tokens = vec![
            tok(TokenKind::KwAction, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9),  // mov
            tok(TokenKind::Ident, 13), // rax
            tok(TokenKind::Comma, 16),
            tok(TokenKind::Ident, 18), // rbx
            tok(TokenKind::Semicolon, 21),
            tok(TokenKind::Ident, 23), // sfence
            tok(TokenKind::RBrace, 29),
            tok(TokenKind::Eof, 30),
        ];

        let unsafe_tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // mov
            tok(TokenKind::Ident, 92), // rax
            tok(TokenKind::Comma, 95),
            tok(TokenKind::Ident, 97), // rbx
            tok(TokenKind::Semicolon, 100),
            tok(TokenKind::Ident, 102), // sfence
            tok(TokenKind::RBrace, 108),
            tok(TokenKind::RBrace, 110),
            tok(TokenKind::Eof, 111),
        ];

        let (action_arena, action_result, action_diags) =
            crate::parser::parse_action_block_for_test(action_tokens);
        let (unsafe_arena, unsafe_result, _unsafe_diags) = parse_unsafe_block(unsafe_tokens);

        assert_eq!(action_diags.len(), 0);
        assert!(action_result.is_ok());
        assert!(unsafe_result.is_ok());

        // Extract bodies from both
        let action_expr = action_result.unwrap();
        let action_body =
            if let Some(ExprData::ActionBlock { body, .. }) = action_arena.expr_data(action_expr) {
                body
            } else {
                panic!("Expected ActionBlock")
            };

        let unsafe_expr = unsafe_result.unwrap();
        let unsafe_body =
            if let Some(ExprData::Unsafe { block, .. }) = unsafe_arena.expr_data(unsafe_expr) {
                block
            } else {
                panic!("Expected Unsafe")
            };

        // Both should have 2 statements
        assert_eq!(action_body.len(), unsafe_body.len());

        // Check that stmt kinds match
        for (act_stmt_id, unsafe_stmt_id) in action_body.iter().zip(unsafe_body.iter()) {
            let act_stmt = action_arena.get(*act_stmt_id).unwrap();
            let unsafe_stmt = unsafe_arena.get(*unsafe_stmt_id).unwrap();
            assert_eq!(
                act_stmt.kind, unsafe_stmt.kind,
                "Parity failure: action and unsafe stmt kinds differ"
            );
        }
    }

    /// Phase 6 m2-002: Test 1 — Accept single statement with trailing semicolon.
    /// `unsafe { ..., block: { hlt; } }` parses.
    #[test]
    fn unsafe_block_single_stmt_with_trailing_semi() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88),     // hlt
            tok(TokenKind::Semicolon, 91), // trailing semicolon
            tok(TokenKind::RBrace, 92),
            tok(TokenKind::RBrace, 94),
            tok(TokenKind::Eof, 95),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);
    }

    /// Phase 6 m2-002: Test 2 — Accept multiple statements with trailing semicolon.
    /// `unsafe { ..., block: { cli; hlt; } }` parses.
    #[test]
    fn unsafe_block_multi_stmt_with_trailing_semi() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88), // cli
            tok(TokenKind::Semicolon, 91),
            tok(TokenKind::Ident, 93),     // hlt
            tok(TokenKind::Semicolon, 96), // trailing semicolon
            tok(TokenKind::RBrace, 97),
            tok(TokenKind::RBrace, 99),
            tok(TokenKind::Eof, 100),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        // Verify block contains both statements
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(block.len(), 2, "Block should contain 2 statements");
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    /// Phase 6 m2-002: Test 3 — Reject empty statement (leading semicolon).
    /// `unsafe { ..., block: { ; } }` rejects with P0101.
    #[test]
    fn unsafe_block_reject_leading_semi() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Semicolon, 87), // leading semicolon (empty statement)
            tok(TokenKind::RBrace, 88),
            tok(TokenKind::RBrace, 90),
            tok(TokenKind::Eof, 91),
        ];
        let (_arena, result, diags) = parse_unsafe_block(tokens);

        assert!(result.is_err(), "Expected parse failure");

        // Check for P0101 diagnostic
        let p0101_found = diags
            .iter()
            .any(|d| d.code().category() == Category::P && d.code().number() == 101);
        assert!(p0101_found, "Expected P0101 diagnostic for empty statement");
    }

    /// Phase 6 m2-002: Test 4 — Reject consecutive semicolons (empty statements).
    /// `unsafe { ..., block: { ;; } }` rejects with P0101.
    #[test]
    fn unsafe_block_reject_consecutive_semis() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Semicolon, 87), // first semicolon
            tok(TokenKind::Semicolon, 88), // second semicolon (empty statement)
            tok(TokenKind::RBrace, 89),
            tok(TokenKind::RBrace, 91),
            tok(TokenKind::Eof, 92),
        ];
        let (_arena, result, diags) = parse_unsafe_block(tokens);

        assert!(result.is_err(), "Expected parse failure");

        // Check for P0101 diagnostic
        let p0101_found = diags
            .iter()
            .any(|d| d.code().category() == Category::P && d.code().number() == 101);
        assert!(
            p0101_found,
            "Expected P0101 diagnostic for empty statement (consecutive semis)"
        );
    }

    /// Phase 6 m4-002: Test 1 — Accept label declaration followed by instruction.
    /// `unsafe { ..., block: { fail_label: cli } }` parses and emits 2 statements.
    #[test]
    fn unsafe_block_accepts_label_followed_by_instruction() {
        // Test: fail_label: cli
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 97),  // fail_label
            tok(TokenKind::Colon, 107), // :
            tok(TokenKind::Ident, 109), // cli
            tok(TokenKind::RBrace, 112),
            tok(TokenKind::RBrace, 114),
            tok(TokenKind::Eof, 115),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        // Verify block contains 2 statements: label + instruction
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(
                block.len(),
                2,
                "Block should contain 2 statements (label + instruction)"
            );
            let label_stmt = arena.get(block[0]).unwrap();
            let instr_stmt = arena.get(block[1]).unwrap();
            assert_eq!(label_stmt.kind, NodeKind::StmtLabel);
            // Phase 6 m6-001: cli parses as instruction stmt (zero-operand instructions now recognized)
            assert_eq!(instr_stmt.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    /// Phase 6 m4-002: Test 2 — Accept multiple labels and instructions.
    /// `unsafe { ..., block: { loop_start: cli; end_loop: hlt } }` parses.
    #[test]
    fn unsafe_block_accepts_multiple_labels_and_instructions() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88),  // loop_start
            tok(TokenKind::Colon, 98),  // :
            tok(TokenKind::Ident, 100), // cli
            tok(TokenKind::Semicolon, 103),
            tok(TokenKind::Ident, 105), // end_loop
            tok(TokenKind::Colon, 114), // :
            tok(TokenKind::Ident, 116), // hlt
            tok(TokenKind::RBrace, 119),
            tok(TokenKind::RBrace, 121),
            tok(TokenKind::Eof, 122),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        // Verify block contains 4 statements: label + cli + label + hlt
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(block.len(), 4, "Block should contain 4 statements");
            let stmt0 = arena.get(block[0]).unwrap();
            let stmt1 = arena.get(block[1]).unwrap();
            let stmt2 = arena.get(block[2]).unwrap();
            let stmt3 = arena.get(block[3]).unwrap();
            assert_eq!(stmt0.kind, NodeKind::StmtLabel);
            // Phase 6 m6-001: cli and hlt now parse as instruction stmts
            assert_eq!(stmt1.kind, NodeKind::StmtInstruction);
            assert_eq!(stmt2.kind, NodeKind::StmtLabel);
            assert_eq!(stmt3.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    /// Phase 6 m4-002: Test 3 — Accept label with instruction and semicolon.
    /// `unsafe { ..., block: { fail_label: cli; } }` parses.
    #[test]
    fn unsafe_block_label_with_trailing_semicolon() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 97),  // fail_label
            tok(TokenKind::Colon, 107), // :
            tok(TokenKind::Ident, 109), // cli
            tok(TokenKind::Semicolon, 112),
            tok(TokenKind::RBrace, 113),
            tok(TokenKind::RBrace, 115),
            tok(TokenKind::Eof, 116),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(block.len(), 2);
            let stmt0 = arena.get(block[0]).unwrap();
            let stmt1 = arena.get(block[1]).unwrap();
            assert_eq!(stmt0.kind, NodeKind::StmtLabel);
            // Phase 6 m6-001: cli now parses as instruction stmt
            assert_eq!(stmt1.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }

    /// paideia-as#1320: A bare zero-operand instruction (`ret`) with no
    /// trailing `;` immediately followed by a label declaration must not
    /// consume the label's identifier as a stray operand. Regression test:
    /// `unsafe { ..., block: { start: ret done: hlt } }` — two labels
    /// separated by a bare `ret` (no semicolon) — must parse cleanly as
    /// four statements (label, ret, label, hlt) with zero diagnostics.
    #[test]
    fn unsafe_block_bare_ret_before_label() {
        let tokens = vec![
            tok(TokenKind::KwUnsafe, 0),
            tok(TokenKind::LBrace, 7),
            tok(TokenKind::Ident, 9), // effects
            tok(TokenKind::Colon, 16),
            tok(TokenKind::LBrace, 18),
            tok(TokenKind::RBrace, 19),
            tok(TokenKind::Comma, 20),
            tok(TokenKind::Ident, 22), // capabilities
            tok(TokenKind::Colon, 34),
            tok(TokenKind::LBrace, 36),
            tok(TokenKind::RBrace, 37),
            tok(TokenKind::Comma, 38),
            tok(TokenKind::Ident, 40), // justification
            tok(TokenKind::Colon, 53),
            tok(TokenKind::StringLit, 55),
            tok(TokenKind::Comma, 77),
            tok(TokenKind::Ident, 79), // block
            tok(TokenKind::Colon, 84),
            tok(TokenKind::LBrace, 86),
            tok(TokenKind::Ident, 88),  // start (label)
            tok(TokenKind::Colon, 98),  // :
            tok(TokenKind::Ident, 100), // ret (bare, no semicolon before next label)
            tok(TokenKind::Ident, 105), // done (label; immediately follows `ret`)
            tok(TokenKind::Colon, 114), // :
            tok(TokenKind::Ident, 116), // hlt
            tok(TokenKind::RBrace, 119),
            tok(TokenKind::RBrace, 121),
            tok(TokenKind::Eof, 122),
        ];
        let (arena, result, diags) = parse_unsafe_block(tokens);

        assert_eq!(diags.len(), 0, "Expected no diagnostics; got: {:?}", diags);
        assert!(result.is_ok(), "Expected parse success");

        let expr_id = result.unwrap();
        let expr_node = arena.get(expr_id).unwrap();
        assert_eq!(expr_node.kind, NodeKind::ExprUnsafe);

        // Verify block contains 4 statements: label + ret + label + hlt
        if let Some(ExprData::Unsafe { block, .. }) = arena.expr_data(expr_id) {
            assert_eq!(block.len(), 4, "Block should contain 4 statements");
            let stmt0 = arena.get(block[0]).unwrap();
            let stmt1 = arena.get(block[1]).unwrap();
            let stmt2 = arena.get(block[2]).unwrap();
            let stmt3 = arena.get(block[3]).unwrap();
            assert_eq!(stmt0.kind, NodeKind::StmtLabel);
            assert_eq!(stmt1.kind, NodeKind::StmtInstruction);
            if let Some(StmtData::Instruction { operands, .. }) = arena.stmt_data(block[1]) {
                assert_eq!(
                    operands.len(),
                    0,
                    "bare `ret` before a label must have zero operands"
                );
            } else {
                panic!("Expected StmtData::Instruction for block[1]");
            }
            assert_eq!(stmt2.kind, NodeKind::StmtLabel);
            assert_eq!(stmt3.kind, NodeKind::StmtInstruction);
        } else {
            panic!("Expected ExprUnsafe");
        }
    }
}
