//! Reserved words as asm labels inside unsafe blocks: definitions (`loop:`),
//! bare operands (`jnz loop`) and memory operands (`[rip + record]`).
//! Outside an instruction operand they stay keywords.

use paideia_as_ast::{AstArena, NodeId, NodeKind};
use paideia_as_diagnostics::{Diagnostic, DiagnosticSink, VecSink};
use paideia_as_lexer::{Lexer, SourceText};
use paideia_as_parser::{ParseError, Parser};
use std::path::PathBuf;

fn parse(source: &str) -> (AstArena, Result<NodeId, ParseError>, Vec<Diagnostic>) {
    let mut source_map = paideia_as_diagnostics::SourceMap::new();
    let file = source_map.add_file(PathBuf::from("test.pdx"), source.to_string());
    let text = SourceText::from_bytes(file, source.as_bytes()).expect("utf-8");
    let mut arena = AstArena::new();
    let mut sink = VecSink::new();
    let mut collector = VecSink::new();
    let tokens = Lexer::new(file, &text).collect_tokens(&mut collector);
    for d in collector.into_diagnostics() {
        let _ = sink.emit(d);
    }
    let result = Parser::new(&tokens, text.content(), file, &mut arena, &mut sink).parse_source_file();
    (arena, result, sink.into_diagnostics())
}

fn unsafe_fn(block: &str) -> String {
    format!(
        "module M = structure {{\n  pub let f : () -> u64 !{{mem}} @{{}} =\n    fn () -> unsafe {{\n      \
         effects: {{mem}}, capabilities: {{}},\n      justification: \"labels\",\n      block: {{\n{block}\n      }}\n    }}\n}}\n"
    )
}

fn count(arena: &AstArena, kind: NodeKind) -> usize {
    arena.as_slice().iter().filter(|n| n.kind == kind).count()
}

#[test]
fn keyword_labels_define_and_reference() {
    let src = unsafe_fn(
        "        loop:\n        dec rcx;\n        jnz loop;\n        je if;\n        call record;\n        \
         lea rax, [rip + loop];\n        jmp match;\n        if:\n        record: match:\n        ret",
    );
    let (arena, result, diags) = parse(&src);
    assert!(result.is_ok() && diags.is_empty(), "{diags:?}");
    assert_eq!(count(&arena, NodeKind::StmtLabel), 4);
    assert_eq!(count(&arena, NodeKind::StmtInstruction), 7);
}

#[test]
fn bare_instruction_before_keyword_label_takes_no_operand() {
    let (arena, result, diags) = parse(&unsafe_fn("        ret\n        loop: hlt"));
    assert!(result.is_ok() && diags.is_empty(), "{diags:?}");
    assert_eq!(count(&arena, NodeKind::StmtLabel), 1);
}

#[test]
fn keywords_outside_operands_are_unchanged() {
    // A binding named `loop` is still refused with the rename hint.
    let (_a, _r, diags) = parse("module M = structure {\n  pub let loop : u64 = 0\n}\n");
    assert!(diags.iter().any(|d| d.message().contains("reserved keyword")), "{diags:?}");
    // Literal keywords keep their meaning as operands.
    let (_a, result, diags) = parse(&unsafe_fn("        mov rax, true;\n        ret"));
    assert!(result.is_ok() && diags.is_empty(), "{diags:?}");
}
