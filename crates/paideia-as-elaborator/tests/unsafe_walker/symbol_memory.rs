//! Tests for symbol memory operand parsing (v15-m6-001a).
//!
//! Verifies that UnsafeWalker correctly handles memory operands with symbol references
//! and optional integer addends: [symbol], [symbol + N], [symbol - N].

use paideia_as_ast::{AstArena, ExprData, NodeId, NodeKind, StmtData};
use paideia_as_diagnostics::{SourceMap, Span, VecSink};
use paideia_as_elaborator::{LocalBindingTable, unsafe_walker::UnsafeWalker};
use paideia_as_ir::instruction::Operand;
use paideia_as_ir::{InstrMode, IrArena};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::common::test_span;

/// Build an AST node for an identifier at specific source position.
fn build_ident_at(ast: &mut AstArena, source_pos: u32, source_len: u32) -> NodeId {
    let span = Span::new(
        paideia_as_diagnostics::FileId::new(1).unwrap(),
        source_pos,
        source_len,
    );
    ast.alloc(NodeKind::Ident, span)
}

/// Build an AST node for an integer literal at specific source position.
fn build_intlit_at(ast: &mut AstArena, source_pos: u32, source_len: u32) -> NodeId {
    let span = Span::new(
        paideia_as_diagnostics::FileId::new(1).unwrap(),
        source_pos,
        source_len,
    );
    let placeholder = ast.alloc(NodeKind::Placeholder, span);
    ast.alloc_expr(
        NodeKind::ExprLiteral,
        span,
        ExprData::Literal { lit: placeholder },
    )
}

/// Build an AST node for a binary infix expression.
fn build_infix(
    ast: &mut AstArena,
    lhs: NodeId,
    op_pos: u32,
    op: &str,
    rhs: NodeId,
    total_span: Span,
) -> NodeId {
    // Create operator node with appropriate span pointing at the actual operator in source
    let op_span = Span::new(total_span.file(), op_pos, op.len() as u32);
    let op_node = ast.alloc(NodeKind::Placeholder, op_span);

    ast.alloc_expr(
        NodeKind::ExprInfix,
        total_span,
        ExprData::Infix {
            op: op_node,
            lhs,
            rhs,
        },
    )
}

/// Build a memory reference operand (OperandMemoryRef).
fn build_memref(ast: &mut AstArena, addr: NodeId, span: Span) -> NodeId {
    ast.alloc_expr(
        NodeKind::OperandMemoryRef,
        span,
        ExprData::OperandMemoryRef { segment: None, addr },
    )
}

/// Helper to run a single `mov [symbol], 0` instruction through UnsafeWalker
/// and return the resulting operand.
fn mov_symbol_memory_operand(source: &str, ast: &mut AstArena, memref_operand: NodeId) -> Operand {
    let mut ir = IrArena::new();

    let stmt_span = test_span();

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Immediate operand `0`: the placeholder spans the trailing `0` of `source`.
    let zero_span = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), source.len() as u32 - 1, 1);
    let lit_placeholder = ast.alloc(NodeKind::Placeholder, zero_span);
    let imm_operand = ast.alloc_expr(
        NodeKind::ExprLiteral,
        stmt_span,
        ExprData::Literal {
            lit: lit_placeholder,
        },
    );

    let mnemonic_id = ast.intern_mnemonic("mov");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![memref_operand, imm_operand],
},
    );

    let _unsafe_expr = ast.alloc_expr(
        NodeKind::ExprUnsafe,
        stmt_span,
        ExprData::Unsafe {
            effects: vec![],
            capabilities: vec![],
            justification,
            block: vec![inst_stmt],
        },
    );

    let ir_unsafe = ir.alloc(paideia_as_ir::IrKind::Unsafe, stmt_span);

    let mut source_map = SourceMap::new();
    let _ = source_map.add_file(PathBuf::from("test.pdx"), source.to_string());

    let mut sink = VecSink::new();
    let record_layouts = HashMap::new();
    let local_bindings = LocalBindingTable::new();
    let mut next_emission_order = 1u32;
    let (_unsafe_labels, _label_to_instr, _first_instrs, _diags) = UnsafeWalker::run(
        &mut ir,
        &ast,
        vec![ir_unsafe.get()],
        &source_map,
        &mut sink,
        &record_layouts,
        &local_bindings,
        InstrMode::Mode64,
        &HashSet::new(),
        &HashMap::new(),
        &mut HashMap::new(),
        &mut next_emission_order,
        &mut HashMap::new(),
    );

    assert_eq!(
        ir.instructions().len(),
        1,
        "expected exactly one instruction"
    );
    ir.instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present")
        .operands[0]
        .clone()
}

/// Test: [pml4] → MemRipRelSym { name: "pml4", addend: 0 }
/// PA-R13-003: Bracketed symbols return MemRipRelSym to distinguish from bare SymbolRef.
#[test]
fn bare_symbol_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [pml4], 0`
    // Position of "pml4": 5-8
    let pml4_ident = build_ident_at(&mut ast, 5, 4);
    let memref = build_memref(&mut ast, pml4_ident, test_span());

    let source = "mov [pml4], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 0);
        }
        other => panic!("Expected MemRipRelSym, got {:?}", other),
    }
}

/// Test: [pml4 + 4] → MemRipRelSym { name: "pml4", addend: 4 }
#[test]
fn symbol_plus_intlit_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [pml4 + 4], 0`
    // Position of "pml4": 5-8
    // Position of "+": 10
    // Position of "4": 12
    let pml4_ident = build_ident_at(&mut ast, 5, 4);
    let intlit_4 = build_intlit_at(&mut ast, 12, 1);

    let span = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 8);
    let infix = build_infix(&mut ast, pml4_ident, 10, "+", intlit_4, span);
    let memref = build_memref(&mut ast, infix, test_span());

    let source = "mov [pml4 + 4], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 4);
        }
        other => panic!("Expected MemRipRelSym with addend 4, got {:?}", other),
    }
}

/// Test: [pdpt - 16] → MemRipRelSym { name: "pdpt", addend: -16 }
#[test]
fn symbol_minus_intlit_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [pdpt - 16], 0`
    // Position of "pdpt": 5-8
    // Position of "-": 10
    // Position of "16": 12-13
    let pdpt_ident = build_ident_at(&mut ast, 5, 4);
    let intlit_16 = build_intlit_at(&mut ast, 12, 2);

    let span = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 8);
    let infix = build_infix(&mut ast, pdpt_ident, 10, "-", intlit_16, span);
    let memref = build_memref(&mut ast, infix, test_span());

    let source = "mov [pdpt - 16], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pdpt");
            assert_eq!(addend, -16);
        }
        other => panic!("Expected MemRipRelSym with addend -16, got {:?}", other),
    }
}

/// Test: Commutative form [8 + pml4] → MemRipRelSym { name: "pml4", addend: 8 }
#[test]
fn intlit_plus_symbol_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [8 + pml4], 0`
    // Position of "8": 5
    // Position of "+": 7
    // Position of "pml4": 9-12
    let intlit_8 = build_intlit_at(&mut ast, 5, 1);
    let pml4_ident = build_ident_at(&mut ast, 9, 4);

    let span = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 8);
    let infix = build_infix(&mut ast, intlit_8, 7, "+", pml4_ident, span);
    let memref = build_memref(&mut ast, infix, test_span());

    let source = "mov [8 + pml4], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 8);
        }
        other => panic!("Expected MemRipRelSym with addend 8, got {:?}", other),
    }
}

/// Test: [rip + pml4 + 4] → MemRipRelSym { name: "pml4", addend: 4 }
#[test]
fn rip_plus_symbol_plus_intlit_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [rip + pml4 + 4], 0`
    // Position of "rip": 5-7
    // Position of "+": 9 (first operator)
    // Position of "pml4": 11-14
    // Position of "+": 16 (second operator)
    // Position of "4": 18
    let rip_ident = build_ident_at(&mut ast, 5, 3);
    let pml4_ident = build_ident_at(&mut ast, 11, 4);
    let intlit_4 = build_intlit_at(&mut ast, 18, 1);

    // Build: rip + pml4
    let span_rip_pml4 = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 10);
    let infix_rip_pml4 = build_infix(&mut ast, rip_ident, 9, "+", pml4_ident, span_rip_pml4);

    // Build: (rip + pml4) + 4
    let span_total = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 14);
    let infix_total = build_infix(&mut ast, infix_rip_pml4, 16, "+", intlit_4, span_total);
    let memref = build_memref(&mut ast, infix_total, test_span());

    let source = "mov [rip + pml4 + 4], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 4);
        }
        other => panic!("Expected MemRipRelSym with addend 4, got {:?}", other),
    }
}

/// Test: [rip + pdpt - 16] → MemRipRelSym { name: "pdpt", addend: -16 }
#[test]
fn rip_plus_symbol_minus_intlit_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [rip + pdpt - 16], 0`
    // Position of "rip": 5-7
    // Position of "+": 9 (first operator)
    // Position of "pdpt": 11-14
    // Position of "-": 16 (second operator)
    // Position of "16": 18-19
    let rip_ident = build_ident_at(&mut ast, 5, 3);
    let pdpt_ident = build_ident_at(&mut ast, 11, 4);
    let intlit_16 = build_intlit_at(&mut ast, 18, 2);

    // Build: rip + pdpt
    let span_rip_pdpt = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 10);
    let infix_rip_pdpt = build_infix(&mut ast, rip_ident, 9, "+", pdpt_ident, span_rip_pdpt);

    // Build: (rip + pdpt) - 16
    let span_total = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 14);
    let infix_total = build_infix(&mut ast, infix_rip_pdpt, 16, "-", intlit_16, span_total);
    let memref = build_memref(&mut ast, infix_total, test_span());

    let source = "mov [rip + pdpt - 16], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pdpt");
            assert_eq!(addend, -16);
        }
        other => panic!("Expected MemRipRelSym with addend -16, got {:?}", other),
    }
}

/// Test: [rip + (pml4 + 8)] → MemRipRelSym { name: "pml4", addend: 8 }
#[test]
fn rip_plus_paren_symbol_plus_intlit_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [rip + (pml4 + 8)], 0`
    // Position of "rip": 5-7
    // Position of "+": 9 (outer operator)
    // Position of "pml4": 12-15
    // Position of "+": 17 (inner operator)
    // Position of "8": 19
    let rip_ident = build_ident_at(&mut ast, 5, 3);
    let pml4_ident = build_ident_at(&mut ast, 12, 4);
    let intlit_8 = build_intlit_at(&mut ast, 19, 1);

    // Build: pml4 + 8
    let span_pml4_8 = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 12, 8);
    let infix_pml4_8 = build_infix(&mut ast, pml4_ident, 17, "+", intlit_8, span_pml4_8);

    // Build: rip + (pml4 + 8)
    let span_total = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 15);
    let infix_total = build_infix(&mut ast, rip_ident, 9, "+", infix_pml4_8, span_total);
    let memref = build_memref(&mut ast, infix_total, test_span());

    let source = "mov [rip + (pml4 + 8)], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 8);
        }
        other => panic!("Expected MemRipRelSym with addend 8, got {:?}", other),
    }
}

/// Test: [8 + rip + pml4] → MemRipRelSym { name: "pml4", addend: 8 }
#[test]
fn intlit_plus_rip_plus_symbol_operand() {
    let mut ast = AstArena::new();

    // Source: `mov [8 + rip + pml4], 0`
    // Position of "8": 5
    // Position of "+": 7 (first operator)
    // Position of "rip": 9-11
    // Position of "+": 13 (second operator)
    // Position of "pml4": 15-18
    let intlit_8 = build_intlit_at(&mut ast, 5, 1);
    let rip_ident = build_ident_at(&mut ast, 9, 3);
    let pml4_ident = build_ident_at(&mut ast, 15, 4);

    // Build: 8 + rip
    let span_8_rip = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 10);
    let infix_8_rip = build_infix(&mut ast, intlit_8, 7, "+", rip_ident, span_8_rip);

    // Build: (8 + rip) + pml4
    let span_total = Span::new(paideia_as_diagnostics::FileId::new(1).unwrap(), 5, 14);
    let infix_total = build_infix(&mut ast, infix_8_rip, 13, "+", pml4_ident, span_total);
    let memref = build_memref(&mut ast, infix_total, test_span());

    let source = "mov [8 + rip + pml4], 0";
    let operand = mov_symbol_memory_operand(source, &mut ast, memref);

    match operand {
        Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "pml4");
            assert_eq!(addend, 8);
        }
        other => panic!("Expected MemRipRelSym with addend 8, got {:?}", other),
    }
}
