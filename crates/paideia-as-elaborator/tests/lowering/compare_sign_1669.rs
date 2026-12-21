//! paideia-as#1669: an ordering comparison is signed only when an operand has a signed type, and
//! one with a signed and an unsigned operand is T0583.

use paideia_as_ast::{AstArena, ExprData, NodeKind};
use paideia_as_diagnostics::{SourceMap, Span, VecSink};
use paideia_as_elaborator::{EnumRegistry, StructRegistry, lower_ast_to_ir};
use paideia_as_ir::IrNodeId;
use paideia_as_lexer::{Lexer, SourceText};
use paideia_as_parser::Parser;

const SRC: &str = "module M = structure {
  struct Pair { lo: i64, hi: u64 }
  enum E { V(i64), W(Pair), N }
  let NEG : i64 = 0
  let less : (i64) -> i64 = fn (x: i64) -> x
  pub let f : (u64, i64, i64) -> u64 = fn (a: u64, s: i64, t: i64) -> {
    let u1 : u64 = a < 5u64;
    let s0 : u64 = s < t;
    let s1 : u64 = s < 0i64;
    let s2 : u64 = s < -1;
    let s3 : u64 = (a as i32) < 3;
    let s4 : u64 = s < NEG;
    let s5 : u64 = less(1i64) > 0;
    let m1 : u64 = a < -1i64;
    let m2 : u64 = a < NEG;
    let m3 : u64 = s > 3u64;
    let s : u64 = 0u64;
    let u2 : u64 = s < a;
    let e : E = E::V(NEG);
    let s6 : u64 = match e {
      V(x) => x < 0
      W(Pair { lo, hi }) => lo < 0
      _ => 0u64
    };
    let u3 : u64 = match e {
      W(Pair { lo, hi }) => hi < 1
      _ => 0u64
    };
    u1
  }
}
";

fn text(span: Span) -> String {
    let start = span.byte_start() as usize;
    SRC[start..start + span.byte_len() as usize].to_string()
}

/// Whether lowering marked each `<`/`>` comparison signed, in source order, and the text of
/// each comparison refused as T0583.
fn lower() -> (Vec<(String, bool)>, Vec<String>) {
    let mut source_map = SourceMap::new();
    let file = source_map.add_file("compare_sign.pdx".into(), SRC.to_string());
    let source = SourceText::from_bytes(file, SRC.as_bytes()).expect("source text");
    let tokens = Lexer::new(file, &source).collect_tokens(&mut VecSink::new());
    let mut ast = AstArena::new();
    let _ = Parser::new(&tokens, source.content(), file, &mut ast, &mut VecSink::new()).parse_source_file();
    let mut sink = VecSink::new();
    let lowered = lower_ast_to_ir(&ast, &source_map, &mut sink, &StructRegistry::empty(), &EnumRegistry::empty(), &Default::default());
    let marks = (1..=ast.len() as u32)
        .filter_map(paideia_as_ast::NodeId::new)
        .filter(|&id| ast.get(id).map(|n| n.kind) == Some(NodeKind::ExprInfix))
        .filter_map(|id| match ast.expr_data(id) {
            Some(ExprData::Infix { op, .. }) if matches!(text(ast[*op].span).as_str(), "<" | ">") => {
                let ir = IrNodeId::new(id.get()).expect("AST and IR ids coincide");
                Some((text(ast[id].span), lowered.ir.is_signed_compare(ir)))
            }
            _ => None,
        })
        .collect();
    let mixed = sink
        .diagnostics()
        .iter()
        .filter(|d| d.code().to_string() == "T0583")
        .filter_map(|d| d.primary_span().map(text))
        .collect();
    (marks, mixed)
}

#[test]
fn a_comparison_is_signed_exactly_when_an_operand_is() {
    let (marks, _) = lower();
    // In source order: u1, s0..s5, m1..m3 (refused, unmarked), u2 after `s` is rebound as u64,
    // then binders: x and lo from i64 payloads, hi from a u64 field.
    let signed: Vec<bool> = marks.iter().map(|(_, s)| *s).collect();
    let expect = [false, true, true, true, true, true, true, false, false, false, false, true, true, false];
    assert_eq!(signed, expect, "{marks:?}");
}

#[test]
fn a_signed_and_an_unsigned_operand_are_t0583() {
    let (_, mixed) = lower();
    assert_eq!(mixed, ["a < -1i64", "a < NEG", "s > 3u64"]);
}
