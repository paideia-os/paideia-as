//! Parser plumbing: state struct, expect/peek primitives, recovery
//! synchronization.
//!
//! Phase-1 produces parser diagnostics in the `P0100-P0299` range per
//! `diagnostics.md` §2. `expect` emits `P0100` ("unexpected token") on
//! mismatch and returns `Err(())`; the parser body matches on that to
//! call [`Parser::recover_to_one_of`] and continue.

use std::path::{Path, PathBuf};

use paideia_as_ast::AstArena;
use paideia_as_diagnostics::{
    Category, Diagnostic, DiagnosticCode, DiagnosticSink, FileId, Severity,
};
use paideia_as_lexer::{Token, TokenKind};

/// Error returned when [`Parser::expect`] sees the wrong token. Carries
/// no payload because the diagnostic has already been emitted; callers
/// check for `Err` and dispatch to [`Parser::recover_to_one_of`].
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct ParseError;

use crate::cursor::TokenCursor;

/// Parser state: cursor + arena + diagnostic sink + the source file.
///
/// The sink is borrowed mutably; the arena is borrowed mutably; the
/// cursor is owned by the parser and can be cheaply restored from a
/// snapshot. The lifetime parameters: `'tok` is the token slice, `'ast`
/// is the AST arena, `'snk` is the sink.
pub struct Parser<'tok, 'ast, 'snk> {
    cursor: TokenCursor<'tok>,
    source: &'tok str,
    arena: &'ast mut AstArena,
    sink: &'snk mut dyn DiagnosticSink,
    file: FileId,
    /// Depth counter for nested `quote { ... }` blocks.
    /// Used to disambiguate `~(` as antiquote vs. affine-drop.
    /// Package-private to quote module; use `in_quote()` method publicly.
    pub(crate) in_quote_depth: u32,
    /// Depth counter for `@gpu_context(engine) { … }` blocks
    /// (paideia-as#1370, v0.28-M1-001).
    ///
    /// Incremented on entry, decremented on exit. The `parse_gpu_context`
    /// entry emits `P0293` when this is already > 0 — a single-level rule:
    /// the implicit GPU-submission effect row is scoped to exactly one
    /// dynamic-extent frame, and stacking frames would either mask the outer
    /// engine or silently pick one. Both are surprising.
    pub(crate) gpu_context_depth: u32,
    /// Set while parsing an instruction operand, where reserved words name labels.
    pub(crate) in_asm_operand: bool,
    /// Optional source directory for resolving @include_bytes paths.
    /// Used by parse_include_bytes_literal to resolve relative paths.
    source_dir: Option<PathBuf>,
    /// (Test only) Override for MAX_EMBED_BYTES limit. When set, uses this value
    /// instead of 16 MiB for @include_bytes file size checks.
    pub(crate) test_max_embed_bytes: Option<u64>,
}

impl<'tok, 'ast, 'snk> Parser<'tok, 'ast, 'snk> {
    /// Construct a parser over `tokens` writing AST into `arena` and
    /// diagnostics into `sink`.
    ///
    /// The `source` string is used to extract text slices for interning
    /// mnemonics in assembly instruction statements.
    pub fn new(
        tokens: &'tok [Token],
        source: &'tok str,
        file: FileId,
        arena: &'ast mut AstArena,
        sink: &'snk mut dyn DiagnosticSink,
    ) -> Self {
        Self {
            cursor: TokenCursor::new(tokens, file),
            source,
            arena,
            sink,
            file,
            in_quote_depth: 0,
            gpu_context_depth: 0,
            in_asm_operand: false,
            source_dir: None,
            test_max_embed_bytes: None,
        }
    }

    /// Borrow the arena (immutable view).
    #[must_use]
    pub fn arena(&self) -> &AstArena {
        self.arena
    }

    /// Borrow the arena mutably.
    pub fn arena_mut(&mut self) -> &mut AstArena {
        self.arena
    }

    /// The file this parser is parsing.
    #[must_use]
    pub fn file(&self) -> FileId {
        self.file
    }

    /// Borrow the source text.
    #[must_use]
    pub fn source(&self) -> &str {
        self.source
    }

    /// Set the source directory for resolving @include_bytes paths.
    /// This is a chainable setter used by cmd_build and cmd_check.
    pub fn with_source_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.source_dir = dir;
        self
    }

    /// Get the source directory (if set).
    #[must_use]
    pub fn source_dir(&self) -> Option<&Path> {
        self.source_dir.as_deref()
    }

    /// (Test only) Set the maximum file size for @include_bytes (for testing oversized-file rejection).
    #[cfg(test)]
    pub fn with_test_max_embed_bytes(mut self, max_bytes: Option<u64>) -> Self {
        self.test_max_embed_bytes = max_bytes;
        self
    }

    /// Check if we are currently inside a `quote { ... }` block.
    #[must_use]
    pub fn in_quote(&self) -> bool {
        self.in_quote_depth > 0
    }

    /// Get the current span (of the current/next token).
    #[must_use]
    pub(crate) fn current_span(&self) -> paideia_as_diagnostics::Span {
        self.cursor.current_span()
    }

    /// Get the span of the previously consumed token.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn previous_span(&self) -> paideia_as_diagnostics::Span {
        self.cursor.previous_span()
    }

    /// Peek the current token (None past EOF).
    #[must_use]
    pub fn peek(&self) -> Option<&'tok Token> {
        self.cursor.peek()
    }

    /// Peek at the token `n` positions ahead (0 = current, 1 = next, etc.).
    /// Returns None if out of bounds.
    #[must_use]
    pub(crate) fn peek_at(&self, n: usize) -> Option<&'tok Token> {
        self.cursor.peek_at(n)
    }

    /// `true` if the current token is `kind`.
    #[must_use]
    pub fn at(&self, kind: TokenKind) -> bool {
        self.cursor.at(kind)
    }

    /// Whether the token `n` ahead can name an asm label: an identifier or a label keyword.
    pub(crate) fn asm_name_at(&self, n: usize) -> bool {
        self.peek_at(n).is_some_and(|t| t.kind == TokenKind::Ident || is_label_keyword(t.kind))
    }

    /// Peek at the text of the current token if it is an identifier.
    ///
    /// Returns `Some(&str)` if the current token is `TokenKind::Ident`,
    /// containing the identifier's source text. Returns `None` otherwise.
    #[must_use]
    pub(crate) fn peek_ident_text(&self) -> Option<&str> {
        if self.at(TokenKind::Ident) {
            let tok = self.peek()?;
            let source = self.source();
            let start = tok.span.byte_start() as usize;
            let end = (tok.span.byte_start() + tok.span.byte_len()) as usize;
            if start <= source.len() && end <= source.len() {
                Some(&source[start..end])
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Consume and return the current token.
    pub fn bump(&mut self) -> Option<Token> {
        self.cursor.bump()
    }

    /// Consume the current token if it matches `kind`, returning whether
    /// the consumption occurred. Useful for optional punctuation.
    pub fn eat(&mut self, kind: TokenKind) -> bool {
        if self.cursor.at(kind) {
            self.cursor.bump();
            true
        } else {
            false
        }
    }

    /// Consume the current token if its kind equals `kind` (returning it
    /// on success), or emit `P0100` and return `Err(())` on mismatch.
    ///
    /// The diagnostic message reads `"expected <kind>, found <actual>"`.
    /// On error, the cursor is NOT advanced — the parser body is
    /// responsible for calling [`Parser::recover_to_one_of`] to skip
    /// ahead.
    pub fn expect(&mut self, kind: TokenKind) -> Result<Token, ParseError> {
        if self.cursor.at(kind) {
            Ok(self.cursor.bump().expect("at(kind) implies peek() is Some"))
        } else {
            let actual = self.cursor.current_kind();
            let span = self.cursor.current_span();

            // #1263: when the user tried to use a reserved keyword where an
            // identifier is expected (e.g. `let loop = 42`), spell that out
            // and hint at the workaround. The bare "found `loop`" was
            // confusing — it didn't say *why* `loop` couldn't work.
            //
            // #1327: routed through `reserved_keyword_hint` so `expect` and
            // `error_expected_expression` share one wording and one keyword
            // table — no more diverging "reserved keyword" surfaces.
            let msg = if kind == TokenKind::Ident
                && let Some(hint) = reserved_keyword_hint(actual, "identifier")
            {
                hint
            } else if actual == TokenKind::Eof
                && matches!(kind, TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket)
            {
                // #1262: expected close-delimiter, reached EOF. The zero-width
                // Eof span points at column 1 of a blank line — an empty caret.
                // Reword to name the missing delimiter explicitly so the user
                // isn't looking at an unlabeled arrow.
                let want = match kind {
                    TokenKind::RBrace => "`}`",
                    TokenKind::RParen => "`)`",
                    TokenKind::RBracket => "`]`",
                    _ => unreachable!(),
                };
                format!(
                    "unclosed delimiter — reached end of input while looking for {}; \
                     an opening delimiter earlier in the file has no matching close",
                    want
                )
            } else {
                format!(
                    "expected {}, found {}",
                    debug_kind(kind),
                    debug_kind(actual)
                )
            };

            // #1262: for the EOF close-delim case, anchor at the end of the
            // last real token instead of a phantom zero-width span at EOF —
            // that gives the caret something visible to point at.
            let anchor = if actual == TokenKind::Eof
                && matches!(kind, TokenKind::RBrace | TokenKind::RParen | TokenKind::RBracket)
            {
                self.cursor.previous_span()
            } else {
                span
            };

            let diag = Diagnostic::error(p_code(100))
                .message(msg)
                .with_span(anchor)
                .finish();
            let _ = self.sink.emit(diag);
            Err(ParseError)
        }
    }

    /// Expect the current token to be a contextual keyword with the given text.
    ///
    /// A contextual keyword is an identifier that carries semantic meaning in a
    /// specific parsing context. This method:
    /// 1. Expects the current token to be `TokenKind::Ident`.
    /// 2. Extracts the token's text from the source using its span.
    /// 3. Compares it to the expected `text`.
    /// 4. On mismatch, emits P0100 and returns `Err(())`.
    /// 5. On success, consumes the token and returns `Ok(token)`.
    pub fn expect_contextual(&mut self, text: &'static str) -> Result<Token, ParseError> {
        if self.cursor.at(TokenKind::Ident) {
            let tok = self
                .peek()
                .expect("at(Ident) implies peek() is Some")
                .clone();
            let source = self.source();
            let start = tok.span.byte_start() as usize;
            let end = (tok.span.byte_start() + tok.span.byte_len()) as usize;
            let ident_text = if start <= source.len() && end <= source.len() {
                &source[start..end]
            } else {
                ""
            };

            if ident_text == text {
                Ok(self
                    .cursor
                    .bump()
                    .expect("at(Ident) implies peek() is Some"))
            } else {
                let span = tok.span;
                let diag = Diagnostic::error(p_code(100))
                    .message(format!(
                        "expected contextual keyword '{}', found '{}'",
                        text, ident_text
                    ))
                    .with_span(span)
                    .finish();
                let _ = self.sink.emit(diag);
                Err(ParseError)
            }
        } else {
            let actual = self.cursor.current_kind();
            let span = self.cursor.current_span();
            let diag = Diagnostic::error(p_code(100))
                .message(format!(
                    "expected contextual keyword '{}', found {}",
                    text,
                    debug_kind(actual)
                ))
                .with_span(span)
                .finish();
            let _ = self.sink.emit(diag);
            Err(ParseError)
        }
    }

    #[cfg(test)]
    pub(crate) fn cursor_position_for_test(&self) -> usize {
        self.cursor.position()
    }

    #[cfg(test)]
    pub(crate) fn cursor_current_kind_for_test(&self) -> TokenKind {
        self.cursor.current_kind()
    }

    #[cfg(test)]
    pub(crate) fn cursor_is_at_end_for_test(&self) -> bool {
        self.cursor.is_at_end()
    }

    /// Skip tokens until the current token's kind is one of `kinds` (or
    /// EOF). Does not consume the matching token. Used to synchronize
    /// after a parse error to a known recovery point — typically the
    /// next statement separator or a closing brace.
    pub fn recover_to_one_of(&mut self, kinds: &[TokenKind]) {
        loop {
            if self.cursor.is_at_end() {
                return;
            }
            let cur = self.cursor.current_kind();
            if kinds.contains(&cur) {
                return;
            }
            self.cursor.bump();
        }
    }

    /// Emit a diagnostic through the sink. Used by parsers to report errors.
    pub(crate) fn emit_diagnostic(&mut self, diag: Diagnostic) {
        let _ = self.sink.emit(diag);
    }
}

/// Construct a P-category diagnostic code at the given number, returning
/// the `DiagnosticCode`.
fn p_code(n: u16) -> DiagnosticCode {
    DiagnosticCode::new(Category::P, Severity::Error, n).expect("valid P code")
}

/// #1263: if `kind` is a reserved keyword variant, return its source
/// spelling (without backticks). Non-keyword variants return None.
/// Used by `expect(Ident)` (and, via [`reserved_keyword_hint`], by
/// `error_expected_expression`) to enhance P0100 diagnostics when a user
/// tries to write a keyword where an identifier / expression is required.
///
/// #1327 (extension): the mapping must cover **every** `Kw*` variant the
/// lexer produces. The mount.pdx regression was a `record` binding — a
/// keyword since #637 — that hit the `_ => None` fallback and degraded
/// the diagnostic to "found token", stripping the actionable hint. Any
/// future keyword added to `paideia_as_lexer::keyword_kind` must be
/// mirrored here — the `_ => None` catchall stays because non-keyword
/// variants (`Ident`, `Plus`, …) need it, so the match is not compiler-
/// enforced to be exhaustive over `Kw*`. Backstop:
/// `keyword_source_text_covers_every_reserved_word` walks
/// `paideia_as_lexer::RESERVED_WORDS` at test time and fails on any gap.
pub(crate) fn keyword_source_text(kind: TokenKind) -> Option<&'static str> {
    use TokenKind::*;
    match kind {
        // Item declarations
        KwLet => Some("let"),
        KwFn => Some("fn"),
        KwModule => Some("module"),
        KwSignature => Some("signature"),
        KwStructure => Some("structure"),
        KwFunctor => Some("functor"),
        KwEffect => Some("effect"),
        KwCapability => Some("capability"),
        KwExtern => Some("extern"),
        KwImport => Some("import"),
        KwExport => Some("export"),
        KwPub => Some("pub"),
        // Control flow
        KwIf => Some("if"),
        KwElse => Some("else"),
        KwMatch => Some("match"),
        KwWhen => Some("when"),
        KwDo => Some("do"),
        KwWith => Some("with"),
        KwLoop => Some("loop"),
        KwWhile => Some("while"),
        KwFor => Some("for"),
        KwBreak => Some("break"),
        KwContinue => Some("continue"),
        KwReturn => Some("return"),
        KwYield => Some("yield"),
        // Effect system (action blocks)
        KwAction => Some("action"),
        // Type system
        KwType => Some("type"),
        KwEnum => Some("enum"),
        KwStruct => Some("struct"),
        // #1327: `record` was made reserved by #637 (m7-001, record-type
        // grammar). Missing from this table caused mount.pdx's
        // `pub let mut record : ... = uninit @align(8)` to emit
        // "expected identifier, found token" instead of the actionable
        // reserved-keyword hint.
        KwRecord => Some("record"),
        KwTrait => Some("trait"),
        KwImpl => Some("impl"),
        KwWhere => Some("where"),
        KwForall => Some("forall"),
        KwOrdered => Some("ordered"),
        KwLinear => Some("linear"),
        KwAffine => Some("affine"),
        KwUnrestricted => Some("unrestricted"),
        // Effect system
        KwPerform => Some("perform"),
        KwResume => Some("resume"),
        KwFinally => Some("finally"),
        // Substructural / unsafe
        KwUnsafe => Some("unsafe"),
        KwMove => Some("move"),
        KwBorrow => Some("borrow"),
        KwConsume => Some("consume"),
        KwDrop => Some("drop"),
        KwOwn => Some("own"),
        KwMut => Some("mut"),
        // Literals and constants
        KwTrue => Some("true"),
        KwFalse => Some("false"),
        KwNull => Some("null"),
        KwSelfType => Some("Self"),
        KwSelfValue => Some("self"),
        // Memory and addressing
        KwSizeof => Some("sizeof"),
        KwAlignof => Some("alignof"),
        KwOffsetof => Some("offsetof"),
        KwAsm => Some("asm"),
        // Module operations
        KwIn => Some("in"),
        KwAs => Some("as"),
        KwUse => Some("use"),
        // Future reservations (paideia-as §3.4): parser has no dispatch
        // for these yet, but the lexer already claims them — so a user
        // writing `let async = 42` deserves the same actionable hint as
        // any other reserved-word collision.
        KwAbstract => Some("abstract"),
        KwAsync => Some("async"),
        KwAwait => Some("await"),
        KwCoroutine => Some("coroutine"),
        KwDeriving => Some("deriving"),
        KwDyn => Some("dyn"),
        KwImplicit => Some("implicit"),
        KwLemma => Some("lemma"),
        KwProof => Some("proof"),
        KwReflect => Some("reflect"),
        KwVirtual => Some("virtual"),
        _ => None,
    }
}

/// #1327: shared "reserved keyword" hint used by both `expect(Ident)` and
/// `error_expected_expression`. Returns `Some(msg)` when `kind` is a
/// reserved-word variant per [`keyword_source_text`], where `msg` names
/// the offender and suggests a rename. `context` names the syntactic
/// slot the token appeared in (`"identifier"`, `"expression"`, …) so the
/// wording lands in the right register.
/// Reserved words that may name an asm label (`loop:`, `jmp loop`): all but
/// those that already mean something inside an operand.
pub(crate) fn is_label_keyword(kind: TokenKind) -> bool {
    use TokenKind::*;
    keyword_source_text(kind).is_some()
        && !matches!(kind, KwTrue | KwFalse | KwNull | KwSelfType | KwSelfValue | KwSizeof | KwAlignof | KwOffsetof)
}

pub(crate) fn reserved_keyword_hint(kind: TokenKind, context: &str) -> Option<String> {
    keyword_source_text(kind).map(|kw_text| {
        format!(
            "`{}` is a reserved keyword and cannot be used as {} — \
             rename it (e.g. `{}_` or a namespaced form like `fn_{}`)",
            kw_text,
            match context {
                // Small article agreement so the message reads naturally
                // without callers having to think about it.
                "identifier" => "an identifier",
                "expression" => "the start of an expression",
                other => other,
            },
            kw_text,
            kw_text
        )
    })
}

/// Human-readable label for a TokenKind. Used in P0100 error messages.
/// Intentionally not exhaustive: every variant maps to its source-text
/// form where one exists, falling back to the variant name.
fn debug_kind(kind: TokenKind) -> &'static str {
    use TokenKind::*;
    match kind {
        // Keywords print as their source spelling.
        KwLet => "`let`",
        KwFn => "`fn`",
        KwModule => "`module`",
        KwSignature => "`signature`",
        KwStructure => "`structure`",
        KwFunctor => "`functor`",
        KwEffect => "`effect`",
        KwCapability => "`capability`",
        KwExtern => "`extern`",
        KwImport => "`import`",
        KwExport => "`export`",
        KwPub => "`pub`",
        KwIf => "`if`",
        KwElse => "`else`",
        KwMatch => "`match`",
        KwWhen => "`when`",
        KwDo => "`do`",
        KwWith => "`with`",
        KwLoop => "`loop`",
        KwWhile => "`while`",
        KwFor => "`for`",
        KwBreak => "`break`",
        KwContinue => "`continue`",
        KwReturn => "`return`",
        KwYield => "`yield`",
        KwAction => "`action`",
        KwType => "`type`",
        KwEnum => "`enum`",
        KwStruct => "`struct`",
        // #1327: KwRecord / KwImpl were previously falling through to
        // "token", which hid the actual token identity in every P0100
        // "expected X, found <kind>" message downstream of them.
        KwRecord => "`record`",
        KwTrait => "`trait`",
        KwImpl => "`impl`",
        KwWhere => "`where`",
        KwForall => "`forall`",
        KwOrdered => "`ordered`",
        KwLinear => "`linear`",
        KwAffine => "`affine`",
        KwUnrestricted => "`unrestricted`",
        KwPerform => "`perform`",
        KwResume => "`resume`",
        KwFinally => "`finally`",
        KwUnsafe => "`unsafe`",
        KwMove => "`move`",
        KwBorrow => "`borrow`",
        KwConsume => "`consume`",
        KwDrop => "`drop`",
        KwOwn => "`own`",
        // #1327: KwMut previously fell through to "token".
        KwMut => "`mut`",
        KwTrue => "`true`",
        KwFalse => "`false`",
        KwNull => "`null`",
        KwSelfType => "`Self`",
        KwSelfValue => "`self`",
        KwSizeof => "`sizeof`",
        KwAlignof => "`alignof`",
        KwOffsetof => "`offsetof`",
        KwAsm => "`asm`",
        KwIn => "`in`",
        KwAs => "`as`",
        KwUse => "`use`",
        KwAbstract | KwAsync | KwAwait | KwCoroutine | KwDeriving | KwDyn | KwImplicit
        | KwLemma | KwProof | KwReflect | KwVirtual => "reserved word",
        Ident => "identifier",
        IntLit | FloatLit | CharLit | StringLit | ByteLit | ByteStringLit | UnitLit => "literal",
        LParen => "`(`",
        RParen => "`)`",
        LBrace => "`{`",
        RBrace => "`}`",
        LBracket => "`[`",
        RBracket => "`]`",
        Comma => "`,`",
        Semicolon => "`;`",
        Colon => "`:`",
        Dot => "`.`",
        EffectOpen => "`!{`",
        CapOpen => "`@{`",
        LinearMark => "linear-consume marker",
        AffineMark => "`~`",
        Plus => "`+`",
        Minus => "`-`",
        Star => "`*`",
        Slash => "`/`",
        Percent => "`%`",
        Assign => "`=`",
        Eq => "`==`",
        Neq => "`!=`",
        Lt => "`<`",
        Gt => "`>`",
        Le => "`<=`",
        Ge => "`>=`",
        AndAnd => "`&&`",
        OrOr => "`||`",
        Bang => "`!`",
        Amp => "`&`",
        Pipe => "`|`",
        Caret => "`^`",
        Shl => "`<<`",
        Shr => "`>>`",
        Arrow => "`->`",
        FatArrow => "`=>`",
        ColonColon => "`::`",
        Question => "`?`",
        At => "`@`",
        Hash => "`#`",
        Eof => "end of input",
        _ => "token",
    }
}

/// Test helper for parsing action blocks.
/// Used by parse_unsafe tests to verify parity with unsafe block instruction parsing.
#[cfg(test)]
pub(crate) fn parse_action_block_for_test(
    tokens: Vec<Token>,
) -> (
    AstArena,
    Result<paideia_as_ast::NodeId, ParseError>,
    Vec<paideia_as_diagnostics::Diagnostic>,
) {
    use paideia_as_diagnostics::VecSink;
    let mut arena = AstArena::new();
    let mut sink = VecSink::new();
    let dummy_source = "mov rax rbx sfence ret add lfence mfence pause ret bar base off rdi rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15";
    let result = {
        let mut p = Parser::new(
            &tokens,
            dummy_source,
            paideia_as_diagnostics::FileId::new(1).unwrap(),
            &mut arena,
            &mut sink,
        );
        p.parse_action()
    };
    (arena, result, sink.diagnostics().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use paideia_as_diagnostics::{Span, VecSink};

    fn span(byte_start: u32, byte_len: u32) -> Span {
        Span::new(FileId::new(1).unwrap(), byte_start, byte_len)
    }

    fn tok(kind: TokenKind, byte_start: u32, byte_len: u32) -> Token {
        Token::new(kind, span(byte_start, byte_len))
    }

    #[test]
    fn expect_passes_on_match() {
        let toks = vec![tok(TokenKind::KwLet, 0, 3)];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        let tok_consumed = p.expect(TokenKind::KwLet).unwrap();
        assert_eq!(tok_consumed.kind, TokenKind::KwLet);
        assert_eq!(sink.diagnostics().len(), 0);
    }

    #[test]
    fn expect_emits_p0100_on_mismatch() {
        let toks = vec![tok(TokenKind::KwFn, 0, 2)];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        {
            let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
            let result = p.expect(TokenKind::KwLet);
            assert!(result.is_err());
            // Cursor not advanced: re-peek should still see `fn`.
            assert!(p.at(TokenKind::KwFn));
        }
        assert_eq!(sink.diagnostics().len(), 1);
        let diag = &sink.diagnostics()[0];
        assert_eq!(diag.code().category(), Category::P);
        assert_eq!(diag.code().number(), 100);
        assert!(diag.message().contains("`let`"));
        assert!(diag.message().contains("`fn`"));
    }

    #[test]
    fn at_is_non_consuming() {
        let toks = vec![tok(TokenKind::KwLet, 0, 3)];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        assert!(p.at(TokenKind::KwLet));
        assert!(!p.at(TokenKind::KwFn));
        assert_eq!(p.cursor_position_for_test(), 0);
    }

    #[test]
    fn eat_consumes_on_match() {
        let toks = vec![tok(TokenKind::Semicolon, 0, 1), tok(TokenKind::KwLet, 1, 3)];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        assert!(p.eat(TokenKind::Semicolon));
        assert_eq!(p.cursor_position_for_test(), 1);
        assert!(!p.eat(TokenKind::Semicolon));
        assert_eq!(p.cursor_position_for_test(), 1);
    }

    #[test]
    fn recover_to_one_of_skips_through_semicolon() {
        let toks = vec![
            tok(TokenKind::KwLet, 0, 3),
            tok(TokenKind::Ident, 4, 1),
            tok(TokenKind::Plus, 5, 1),
            tok(TokenKind::Semicolon, 6, 1),
            tok(TokenKind::KwFn, 7, 2),
        ];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        p.recover_to_one_of(&[TokenKind::Semicolon, TokenKind::RBrace]);
        // Stopped at the semicolon (not consumed).
        assert_eq!(p.cursor_current_kind_for_test(), TokenKind::Semicolon);
    }

    #[test]
    fn recover_to_one_of_handles_eof_without_panic() {
        let toks = vec![tok(TokenKind::KwLet, 0, 3), tok(TokenKind::Ident, 4, 1)];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        // No matching kind in the stream — must terminate at end-of-input.
        p.recover_to_one_of(&[TokenKind::Semicolon, TokenKind::RBrace]);
        assert!(p.cursor_is_at_end_for_test());
    }

    #[test]
    fn recover_to_one_of_stops_at_brace_close() {
        let toks = vec![
            tok(TokenKind::KwLet, 0, 3),
            tok(TokenKind::Ident, 4, 1),
            tok(TokenKind::RBrace, 5, 1),
            tok(TokenKind::KwFn, 6, 2),
        ];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        p.recover_to_one_of(&[TokenKind::Semicolon, TokenKind::RBrace]);
        assert_eq!(p.cursor_current_kind_for_test(), TokenKind::RBrace);
    }

    #[test]
    fn expect_then_recover_round_trip() {
        // Simulate: expected `let`, got `fn`; recover to `;` and continue.
        let toks = vec![
            tok(TokenKind::KwFn, 0, 2),
            tok(TokenKind::Ident, 3, 1),
            tok(TokenKind::Semicolon, 4, 1),
            tok(TokenKind::KwLet, 5, 3),
        ];
        let mut arena = AstArena::new();
        let mut sink = VecSink::new();
        let mut p = Parser::new(&toks, "", FileId::new(1).unwrap(), &mut arena, &mut sink);
        let result = p.expect(TokenKind::KwLet);
        assert!(result.is_err());
        p.recover_to_one_of(&[TokenKind::Semicolon]);
        assert_eq!(p.cursor_current_kind_for_test(), TokenKind::Semicolon);
        p.bump();
        let next = p.expect(TokenKind::KwLet);
        assert!(next.is_ok());
    }

    /// #1327 backstop: `keyword_source_text` must cover every reserved
    /// word the lexer knows. This walks `paideia_as_lexer::RESERVED_WORDS`
    /// — the canonical §3.4 list — resolves each spelling through the
    /// lexer's `keyword_kind`, and asserts the parser side echoes the
    /// same spelling. A `Kw*` variant added upstream without a matching
    /// row here (the mount.pdx `record` regression) fails this test with
    /// the offender named.
    #[test]
    fn keyword_source_text_covers_every_reserved_word() {
        use paideia_as_lexer::{RESERVED_WORDS, keyword_kind};

        for &word in RESERVED_WORDS {
            let kind = keyword_kind(word)
                .unwrap_or_else(|| panic!("lexer does not map reserved word {:?}", word));
            let got = keyword_source_text(kind).unwrap_or_else(|| {
                panic!(
                    "keyword_source_text missing an entry for {:?} ({:?}) — \
                     add a row so `expect(Ident)` / `error_expected_expression` \
                     emit the actionable reserved-keyword hint",
                    word, kind
                )
            });
            assert_eq!(
                got, word,
                "keyword_source_text({:?}) returned {:?}, expected {:?}",
                kind, got, word
            );
        }
    }
}
