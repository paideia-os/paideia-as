//! A line comment ends before its CRLF terminator; the `\r\n` is one Newline trivium.

use paideia_as_diagnostics::{FileId, VecSink};
use paideia_as_lexer::{Lexer, SourceText, TriviaKind, scan_comment};

/// Lex `src`, returning each trivium as (kind, text).
fn trivia(src: &str) -> Vec<(TriviaKind, String)> {
    let file = FileId::new(1).unwrap();
    let st = SourceText::from_bytes(file, src.as_bytes()).unwrap();
    let mut lexer = Lexer::new(file, &st);
    let mut sink = VecSink::new();
    let _ = lexer.collect_tokens(&mut sink);
    lexer
        .take_trivia()
        .into_iter()
        .map(|t| {
            let s = t.span.byte_start() as usize;
            (t.kind, src[s..s + t.span.byte_len() as usize].to_string())
        })
        .collect()
}

#[test]
fn line_comment_then_crlf() {
    assert_eq!(
        trivia("// a\r\nlet\r\n"),
        [
            (TriviaKind::LineComment, "// a".into()),
            (TriviaKind::Newline, "\r\n".into()),
            (TriviaKind::Newline, "\r\n".into()),
        ]
    );
}

#[test]
fn doc_comment_then_crlf() {
    assert_eq!(
        trivia("/// d\r\nlet"),
        [
            (TriviaKind::DocLineComment, "/// d".into()),
            (TriviaKind::Newline, "\r\n".into()),
        ]
    );
}

#[test]
fn line_comment_at_eof_without_newline() {
    assert_eq!(trivia("// a"), [(TriviaKind::LineComment, "// a".into())]);
}

#[test]
fn block_comment_keeps_inner_crlf() {
    assert_eq!(
        trivia("/* a\r\nb */\r\n"),
        [
            (TriviaKind::BlockComment, "/* a\r\nb */".into()),
            (TriviaKind::Newline, "\r\n".into()),
        ]
    );
}

#[test]
fn lone_cr_stays_in_comment_text() {
    // SourceText rejects lone CR, so reach the scanner directly.
    let f = FileId::new(1).unwrap();
    assert_eq!(scan_comment(f, "// a\rb\n", 0).byte_len, 6);
    // `\r\r\n`: the first CR is comment text, the second starts the terminator.
    assert_eq!(scan_comment(f, "// a\r\r\nx", 0).byte_len, 5);
    // A trailing CR at EOF has no LF after it.
    assert_eq!(scan_comment(f, "// a\r", 0).byte_len, 5);
}
