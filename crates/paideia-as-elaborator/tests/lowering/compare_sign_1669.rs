//! paideia-as#1669: an ordering comparison is signed only when an operand has a signed type.

use paideia_as_ast::{AstArena, ExprData, NodeKind};
use paideia_as_diagnostics::{SourceMap, VecSink};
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
    let s2 : u64 = a < -1i64;
    let s3 : u64 = (a as i32) < 3u64;
    let s4 : u64 = a < NEG;
    let s5 : u64 = less(1i64) > 0u64;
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

/// The source text of each `<`/`>` comparison, paired with whether lowering marked it signed.
fn marks() -> Vec<(String, bool)> {
    let mut source_map = SourceMap::new();
    let file = source_map.add_file("compare_sign.pdx".into(), SRC.to_string());
    let source = SourceText::from_bytes(file, SRC.as_bytes()).expect("source text");
    let tokens = Lexer::new(file, &source).collect_tokens(&mut VecSink::new());
    let mut ast = AstArena::new();
    let _ = Parser::new(&tokens, source.content(), file, &mut ast, &mut VecSink::new()).parse_source_file();
    let lowered = lower_ast_to_ir(&ast, &source_map, &mut VecSink::new(), &StructRegistry::empty(), &EnumRegistry::empty(), &Default::default());
    let text = |span: paideia_as_diagnostics::Span| {
        let start = span.byte_start() as usize;
        SRC[start..start + span.byte_len() as usize].to_string()
    };
    (1..=ast.len() as u32)
        .filter_map(paideia_as_ast::NodeId::new)
        .filter(|&id| ast.get(id).map(|n| n.kind) == Some(NodeKind::ExprInfix))
        .filter_map(|id| match ast.expr_data(id) {
            Some(ExprData::Infix { op, .. }) if matches!(text(ast[*op].span).as_str(), "<" | ">") => {
                let ir = IrNodeId::new(id.get()).expect("AST and IR ids coincide");
                Some((text(ast[id].span), lowered.ir.is_signed_compare(ir)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_comparison_is_signed_exactly_when_an_operand_is() {
    let marks = marks();
    // In source order: a < 5u64, s < t, s < 0i64, a < -1i64, (a as i32) < 3u64, a < NEG,
    // less(1i64) > 0u64, s < a after `s` is rebound as u64, then binders: x and lo from i64
    // payloads, hi from a u64 field.
    let signed: Vec<bool> = marks.iter().map(|(_, s)| *s).collect();
    assert_eq!(signed, [false, true, true, true, true, true, true, false, true, true, false], "{marks:?}");
}
