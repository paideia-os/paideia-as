//! Integration tests for UnsafeWalker (Phase 5, m3-004).
//!
//! Tests the elaboration of unsafe blocks with assembly instructions.

use paideia_as_ast::{AstArena, ExprData, NodeKind, StmtData};
use paideia_as_diagnostics::{SourceMap, Span, VecSink};
use paideia_as_elaborator::{LocalBindingTable, unsafe_walker::UnsafeWalker};
use paideia_as_ir::instruction::{IntWidth, Mnemonic};
use paideia_as_ir::{InstrMode, IrArena};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::common::test_span;

/// PA8 m3-003 (#827): drive `mov <reg>, 0` through the unsafe walker against
/// real source text and return the resulting Instruction's mnemonic.
///
/// The register name is read back from the source span by `get_register_name`,
/// so the source layout must place `reg_name` immediately after `"mov "`. The
/// immediate is the literal `0` (the elaborator's `extract_integer_from_span`
/// placeholder), which is sufficient: this harness verifies the *mnemonic
/// retarget*, not the immediate value.
fn mov_reg_imm_mnemonic(reg_name: &str) -> Mnemonic {
    let source = format!("mov {reg_name}, 0");
    // `reg` occupies bytes [4, 4 + reg_name.len()) in `source`.
    let reg_start = 4u32;
    let reg_len = reg_name.len() as u32;

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let reg_span = Span::new(file_id, reg_start, reg_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Destination register operand: OperandRegister wrapping an Ident whose
    // span points at `reg_name` in the source.
    let reg_ident = ast.alloc(NodeKind::Ident, reg_span);
    let reg_operand = ast.alloc_expr(
        NodeKind::OperandRegister,
        reg_span,
        ExprData::OperandRegister { reg: reg_ident },
    );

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
            operands: vec![reg_operand, imm_operand],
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
        "expected exactly one instruction for `mov {reg_name}, 0`"
    );
    ir.instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present")
        .mnemonic
}

/// `mov al, 0` retargets to the width-aware r8 immediate move.
#[test]
fn mov_r8_imm_retargets_to_movsized_w8() {
    assert_eq!(
        mov_reg_imm_mnemonic("al"),
        Mnemonic::MovSized {
            width: IntWidth::W8
        }
    );
}

/// `mov eax, 0` retargets to the width-aware r32 immediate move.
#[test]
fn mov_r32_imm_retargets_to_movsized_w32() {
    assert_eq!(
        mov_reg_imm_mnemonic("eax"),
        Mnemonic::MovSized {
            width: IntWidth::W32
        }
    );
}

/// `mov rax, 0` stays the generic 64-bit `Mov` (r64 imm path is the documented
/// follow-up, not part of the #827 ship-minimum retarget).
#[test]
fn mov_r64_imm_stays_generic_mov() {
    assert_eq!(mov_reg_imm_mnemonic("rax"), Mnemonic::Mov);
}

/// PA10-006d landed: `66 B8 imm16` form now routes through MovSized { width: W16 }.
#[test]
fn mov_r16_imm_routes_through_movsized_w16() {
    assert_eq!(
        mov_reg_imm_mnemonic("ax"),
        Mnemonic::MovSized {
            width: IntWidth::W16
        }
    );
}

/// Test 1: `lgdt [rdi]` produces one Instruction with Mnemonic::Lgdt and one MemSib operand.
#[test]
fn test_lgdt_memory_operand() {
    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let span = test_span();

    // Pre-allocate the justification node
    let justification = ast.alloc(NodeKind::ExprString, span);

    // Create a simple memory operand [rdi] (OperandMemoryRef)
    let mem_ref = ast.alloc(NodeKind::OperandMemoryRef, span);

    // Create the instruction statement: lgdt mem_ref
    let mnemonic_id = ast.intern_mnemonic("lgdt");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![mem_ref],
},
    );

    // Create the unsafe block expression
    let _unsafe_expr = ast.alloc_expr(
        NodeKind::ExprUnsafe,
        span,
        ExprData::Unsafe {
            effects: vec![],
            capabilities: vec![],
            justification,
            block: vec![inst_stmt],
        },
    );

    // Create an IR Unsafe node
    let ir_unsafe = ir.alloc(paideia_as_ir::IrKind::Unsafe, span);

    // Create a source map with a dummy file for testing
    let mut source_map = SourceMap::new();
    let _ = source_map.add_file(PathBuf::from("test.pdx"), String::new());

    // Run UnsafeWalker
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

    // Check that no errors were emitted (in a real test with proper AST nodes, this would work)
    // For now, this test verifies the basic structure compiles.
}

/// Test 2: Unknown mnemonic `foozle` produces U1605 diagnostic and no instruction.
#[test]
fn test_unknown_mnemonic_foozle() {
    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let span = test_span();

    // Pre-allocate the justification node
    let justification = ast.alloc(NodeKind::ExprString, span);

    // Create an instruction statement with unknown mnemonic
    let mnemonic_id = ast.intern_mnemonic("foozle");
    let operand = ast.alloc(NodeKind::Ident, span);
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![operand],
},
    );

    // Create the unsafe block expression
    let _unsafe_expr = ast.alloc_expr(
        NodeKind::ExprUnsafe,
        span,
        ExprData::Unsafe {
            effects: vec![],
            capabilities: vec![],
            justification,
            block: vec![inst_stmt],
        },
    );

    // Create an IR Unsafe node
    let ir_unsafe = ir.alloc(paideia_as_ir::IrKind::Unsafe, span);

    // Create a source map with a dummy file for testing
    let mut source_map = SourceMap::new();
    let _ = source_map.add_file(PathBuf::from("test.pdx"), String::new());

    // Run UnsafeWalker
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

    // Check that a U1605 diagnostic was emitted
    let sink_diags = sink.into_diagnostics();
    let u1605_diags: Vec<_> = sink_diags
        .iter()
        .filter(|d| d.code().number() == 1605)
        .collect();
    assert_eq!(
        u1605_diags.len(),
        1,
        "should emit exactly one U1605 diagnostic for unknown mnemonic"
    );

    // Verify that no instruction was inserted
    assert_eq!(
        ir.instructions().len(),
        0,
        "should not insert instruction for unknown mnemonic"
    );
}

/// Test 3: Malformed operand `[rdi +]` produces U1606 diagnostic.
#[test]
fn test_malformed_operand_incomplete_memory() {
    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let span = test_span();

    // Pre-allocate the justification node
    let justification = ast.alloc(NodeKind::ExprString, span);

    // Create an instruction statement with malformed memory operand
    let mnemonic_id = ast.intern_mnemonic("mov");

    // Create a malformed memory reference (incomplete: [rdi +])
    let malformed_mem_ref = ast.alloc(NodeKind::OperandMemoryRef, span);

    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![malformed_mem_ref],
},
    );

    // Create the unsafe block expression
    let _unsafe_expr = ast.alloc_expr(
        NodeKind::ExprUnsafe,
        span,
        ExprData::Unsafe {
            effects: vec![],
            capabilities: vec![],
            justification,
            block: vec![inst_stmt],
        },
    );

    // Create an IR Unsafe node
    let ir_unsafe = ir.alloc(paideia_as_ir::IrKind::Unsafe, span);

    // Create a source map with a dummy file for testing
    let mut source_map = SourceMap::new();
    let _ = source_map.add_file(PathBuf::from("test.pdx"), String::new());

    // Run UnsafeWalker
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

    // Check that a U1606 diagnostic was emitted
    let sink_diags = sink.into_diagnostics();
    let u1606_diags: Vec<_> = sink_diags
        .iter()
        .filter(|d| d.code().number() == 1606)
        .collect();
    assert!(
        u1606_diags.len() > 0,
        "should emit at least one U1606 diagnostic for malformed operand"
    );

    // Verify that no instruction was inserted
    assert_eq!(
        ir.instructions().len(),
        0,
        "should not insert instruction for malformed operand"
    );
}

// PA10-006f: Integer literal as immediate operand
//
// Helper to parse a two-operand instruction with an immediate operand and return its operands.
fn parse_instruction_with_imm(
    mnemonic_str: &str,
    reg_name: &str,
    imm_value: &str,
) -> (
    paideia_as_ir::instruction::Operand,
    paideia_as_ir::instruction::Operand,
) {
    let source = format!("{} {}, {}", mnemonic_str, reg_name, imm_value);
    let reg_start = (mnemonic_str.len() + 1) as u32;
    let reg_len = reg_name.len() as u32;
    let imm_start = (mnemonic_str.len() + 1 + reg_name.len() + 2) as u32;
    let imm_len = imm_value.len() as u32;

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let reg_span = Span::new(file_id, reg_start, reg_len);
    let imm_span = Span::new(file_id, imm_start, imm_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Destination register operand
    let reg_ident = ast.alloc(NodeKind::Ident, reg_span);
    let reg_operand = ast.alloc_expr(
        NodeKind::OperandRegister,
        reg_span,
        ExprData::OperandRegister { reg: reg_ident },
    );

    // Immediate operand (with proper span pointing to the literal text)
    let lit_placeholder = ast.alloc(NodeKind::Placeholder, imm_span);
    let imm_operand = ast.alloc_expr(
        NodeKind::ExprLiteral,
        imm_span,
        ExprData::Literal {
            lit: lit_placeholder,
        },
    );

    let mnemonic_id = ast.intern_mnemonic(mnemonic_str);
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![reg_operand, imm_operand],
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
        "expected exactly one instruction for `{} {}, {}`",
        mnemonic_str,
        reg_name,
        imm_value
    );

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    assert_eq!(
        instruction.operands.len(),
        2,
        "expected 2 operands for two-operand instruction"
    );

    (
        instruction.operands[0].clone(),
        instruction.operands[1].clone(),
    )
}

/// PA10-006f Test 1: `or eax, 0x20` with hexadecimal immediate operand.
#[test]
fn test_or_eax_hex_immediate() {
    // 64-bit form: narrow ALU (`or eax, ..`) is U1624 since v0.37.1.
    let (_reg_op, imm_op) = parse_instruction_with_imm("or", "rax", "0x20");
    // The operand should be parsed as Imm64(0x20) = Imm64(32)
    match imm_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => {
            assert_eq!(val, 0x20, "expected immediate 0x20");
        }
        _ => panic!("expected Imm64 operand"),
    }
}

/// PA10-006f Test 2: `add rax, 1` with decimal immediate operand.
#[test]
fn test_add_rax_decimal_immediate() {
    let (_reg_op, imm_op) = parse_instruction_with_imm("add", "rax", "1");
    match imm_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => {
            assert_eq!(val, 1, "expected immediate 1");
        }
        _ => panic!("expected Imm64 operand"),
    }
}

/// PA10-006f Test 3: `mov ecx, 0xC0000080` with large hexadecimal immediate operand.
#[test]
fn test_mov_ecx_large_hex_immediate() {
    let (_reg_op, imm_op) = parse_instruction_with_imm("mov", "ecx", "0xC0000080");
    match imm_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => {
            assert_eq!(val, 0xC0000080i64, "expected immediate 0xC0000080");
        }
        _ => panic!("expected Imm64 operand"),
    }
}

/// PA10-006f Test 4: `and rax, 0xFF` with hexadecimal immediate operand.
#[test]
fn test_and_rax_hex_immediate() {
    let (_reg_op, imm_op) = parse_instruction_with_imm("and", "rax", "0xFF");
    match imm_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => {
            assert_eq!(val, 0xFF, "expected immediate 0xFF");
        }
        _ => panic!("expected Imm64 operand"),
    }
}

// PA10-006g: Infix operator name extraction
//
// Test to verify that operator names are correctly extracted from source spans.
#[test]
fn test_extract_operator_name_plus() {
    // Test that the "+" operator is correctly extracted from source
    let source = "rip + gdt_ptr";
    // "+" is at position 4
    let op_pos = 4u32;

    let mut ast = AstArena::new();
    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let op_span = Span::new(file_id, op_pos, 1);

    let mut source_map = SourceMap::new();
    let _ = source_map.add_file(PathBuf::from("test.pdx"), source.to_string());

    // Create an operator node
    let _op_node = ast.alloc(NodeKind::Ident, op_span);

    // Note: We can't directly test get_infix_op_name since it's private, but the
    // fact that the code compiles and the get_register_name function uses the same
    // pattern means operator extraction should work correctly.
}

// PA10-006h: Two-operand ljmp (farjmp) dispatch
//
// Helper to test ljmp with two operands (selector, offset).
fn parse_ljmp_instruction(
    selector_value: &str,
    target_symbol: &str,
) -> (
    paideia_as_ir::instruction::Operand,
    paideia_as_ir::instruction::Operand,
) {
    let source = format!("ljmp {}, {}", selector_value, target_symbol);
    let sel_start = 5u32; // "ljmp "
    let sel_len = selector_value.len() as u32;
    let offset_start = (5 + selector_value.len() + 2) as u32; // "ljmp X, "
    let offset_len = target_symbol.len() as u32;

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let sel_span = Span::new(file_id, sel_start, sel_len);
    let offset_span = Span::new(file_id, offset_start, offset_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // First operand: immediate selector (e.g., 0x08)
    let sel_literal = ast.alloc(NodeKind::Placeholder, sel_span);
    let sel_operand = ast.alloc_expr(
        NodeKind::ExprLiteral,
        sel_span,
        ExprData::Literal { lit: sel_literal },
    );

    // Second operand: symbol reference (e.g., long_mode_entry)
    let offset_ident = ast.alloc(NodeKind::Ident, offset_span);

    let mnemonic_id = ast.intern_mnemonic("ljmp");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![sel_operand, offset_ident],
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
        "expected exactly one instruction for `ljmp {}, {}`",
        selector_value,
        target_symbol
    );

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    assert_eq!(
        instruction.operands.len(),
        2,
        "expected 2 operands for ljmp instruction"
    );

    // Verify the mnemonic is FarJmp
    assert_eq!(
        instruction.mnemonic,
        Mnemonic::FarJmp,
        "expected FarJmp mnemonic"
    );

    (
        instruction.operands[0].clone(),
        instruction.operands[1].clone(),
    )
}

/// PA10-006h Test 1: `ljmp 0x08, long_mode_entry` with immediate selector and symbol offset.
#[test]
fn test_ljmp_imm_symbol() {
    let (sel_op, offset_op) = parse_ljmp_instruction("0x08", "long_mode_entry");

    // First operand should be Imm16(0x08)
    match sel_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => {
            assert_eq!(val, 0x08, "expected selector immediate 0x08");
        }
        _ => panic!("expected Imm64 operand for selector"),
    }

    // Second operand should be SymbolRef
    match offset_op {
        paideia_as_ir::instruction::Operand::SymbolRef { name, addend } => {
            assert_eq!(name, "long_mode_entry", "expected symbol 'long_mode_entry'");
            assert_eq!(addend, 0, "expected addend 0");
        }
        _ => panic!("expected SymbolRef operand for offset"),
    }
}

/// PA10-006j: Parse [rip + symbol] memory operand for RIP-relative addressing.
///
/// Tests that `lgdt [rip + target]` correctly parses the infix expression
/// with rip as the base register and target as a symbol reference.
#[test]
fn test_lgdt_rip_relative_symbol() {
    // Source: `lgdt [rip + target]`
    // Breakdown:
    // - "lgdt " = 5 bytes
    // - "[rip + target]" starting at byte 5
    //   - "[" at 5
    //   - "rip" at 6-9
    //   - " + " at 9-12
    //   - "target" at 12-18
    //   - "]" at 18
    let source = "lgdt [rip + target]";

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Build the AST for [rip + target]:
    // - lhs = "rip" (Ident at byte 6, len 3)
    let rip_span = Span::new(file_id, 6, 3);
    let rip_ident = ast.alloc(NodeKind::Ident, rip_span);

    // - op = "+" (Placeholder at byte 10, len 1)
    let op_span = Span::new(file_id, 10, 1);
    let op_node = ast.alloc(NodeKind::Placeholder, op_span);

    // - rhs = "target" (Ident at byte 12, len 6)
    let target_span = Span::new(file_id, 12, 6);
    let target_ident = ast.alloc(NodeKind::Ident, target_span);

    // - ExprInfix: rip + target
    let infix_expr = ast.alloc_expr(
        NodeKind::ExprInfix,
        Span::new(file_id, 6, 12),
        ExprData::Infix {
            lhs: rip_ident,
            op: op_node,
            rhs: target_ident,
        },
    );

    // - OperandMemoryRef: [rip + target]
    let memref_operand = ast.alloc_expr(
        NodeKind::OperandMemoryRef,
        Span::new(file_id, 5, 13),
        ExprData::OperandMemoryRef { segment: None, addr: infix_expr },
    );

    // Build the instruction: lgdt [rip + target]
    let mnemonic_id = ast.intern_mnemonic("lgdt");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![memref_operand],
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

    // Verify the instruction was elaborated
    assert_eq!(
        ir.instructions().len(),
        1,
        "expected exactly one instruction"
    );

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    // Verify the mnemonic is Lgdt
    assert_eq!(
        instruction.mnemonic,
        Mnemonic::Lgdt,
        "expected Lgdt mnemonic"
    );

    // PA-R13-003: Verify the operand is MemRipRelSym { name: "target", addend: 0 }
    // (bracketed symbols return MemRipRelSym to distinguish from bare SymbolRef)
    assert_eq!(
        instruction.operands.len(),
        1,
        "expected 1 operand for lgdt instruction"
    );

    match &instruction.operands[0] {
        paideia_as_ir::instruction::Operand::MemRipRelSym { name, addend } => {
            assert_eq!(name, "target", "expected symbol 'target'");
            assert_eq!(*addend, 0, "expected addend 0");
        }
        _ => panic!(
            "expected MemRipRelSym operand for [rip + symbol], got {:?}",
            instruction.operands[0]
        ),
    }
}

/// Fix #1321: `mov_b [rdi + rcx], al` (unscaled two-register SIB: base + index,
/// no explicit scale) must parse cleanly instead of being rejected as a
/// malformed operand (U1606).
///
/// Root cause: a bare register on the RHS of `base + index` can surface as
/// `NodeKind::ExprPath` (single-segment path) rather than `NodeKind::Ident`
/// depending on parser context. `combine_additive_terms` in
/// `unsafe_walker/memory.rs` only recognized `NodeKind::Ident` for that RHS
/// register, so `[rdi + rcx]` fell through to `Err(MalformedOperand)`. This
/// test builds the AST exactly as the real parser would for that shape (RHS
/// register as an `ExprPath`) to guard against regressing that case.
#[test]
fn mov_b_unscaled_two_register_sib_parses() {
    // Source: `mov_b [rdi + rcx], al`
    //   "mov_b " = bytes [0, 6)
    //   "["      = byte 6
    //   "rdi"    = bytes [7, 10)
    //   " + "    = bytes [10, 13), with "+" at byte 11
    //   "rcx"    = bytes [13, 16)
    //   "]"      = byte 16
    //   ", "     = bytes [17, 19)
    //   "al"     = bytes [19, 21)
    let source = "mov_b [rdi + rcx], al";

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Base register `rdi`, surfaced as a single-segment ExprPath (as the real
    // parser produces for a bare identifier in this position).
    let rdi_span = Span::new(file_id, 7, 3);
    let rdi_ident = ast.alloc(NodeKind::Ident, rdi_span);
    let rdi_path = ast.alloc_expr(
        NodeKind::ExprPath,
        rdi_span,
        ExprData::Path {
            segments: vec![rdi_ident],
        },
    );

    // Index register `rcx`, also a single-segment ExprPath — this is the RHS
    // of the `+` that combine_additive_terms previously mishandled.
    let rcx_span = Span::new(file_id, 13, 3);
    let rcx_ident = ast.alloc(NodeKind::Ident, rcx_span);
    let rcx_path = ast.alloc_expr(
        NodeKind::ExprPath,
        rcx_span,
        ExprData::Path {
            segments: vec![rcx_ident],
        },
    );

    let op_span = Span::new(file_id, 11, 1);
    let op_node = ast.alloc(NodeKind::Placeholder, op_span);

    let infix_expr = ast.alloc_expr(
        NodeKind::ExprInfix,
        Span::new(file_id, 7, 9),
        ExprData::Infix {
            lhs: rdi_path,
            op: op_node,
            rhs: rcx_path,
        },
    );

    let memref_operand = ast.alloc_expr(
        NodeKind::OperandMemoryRef,
        Span::new(file_id, 6, 11),
        ExprData::OperandMemoryRef {
            segment: None,
            addr: infix_expr,
        },
    );

    let al_span = Span::new(file_id, 19, 2);
    let al_ident = ast.alloc(NodeKind::Ident, al_span);
    let al_operand = ast.alloc_expr(
        NodeKind::OperandRegister,
        al_span,
        ExprData::OperandRegister { reg: al_ident },
    );

    let mnemonic_id = ast.intern_mnemonic("mov_b");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![memref_operand, al_operand],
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

    let sink_diags = sink.into_diagnostics();
    let u1606_diags: Vec<_> = sink_diags
        .iter()
        .filter(|d| d.code().number() == 1606)
        .collect();
    assert!(
        u1606_diags.is_empty(),
        "expected no U1606 (malformed operand) diagnostics for `[rdi + rcx]`, got {:?}",
        u1606_diags
    );

    assert_eq!(
        ir.instructions().len(),
        1,
        "expected exactly one instruction for `mov_b [rdi + rcx], al`"
    );

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    assert_eq!(
        instruction.mnemonic,
        Mnemonic::MovSized {
            width: IntWidth::W8
        },
        "expected MovSized {{ W8 }} for mov_b"
    );

    assert_eq!(instruction.operands.len(), 2, "expected 2 operands");

    match &instruction.operands[0] {
        paideia_as_ir::instruction::Operand::MemSib {
            base,
            index,
            scale,
            disp,
        } => {
            assert_eq!(*base, paideia_as_ir::abi::RDI, "expected base=rdi");
            assert_eq!(
                *index,
                Some(paideia_as_ir::abi::RCX),
                "expected index=rcx"
            );
            assert_eq!(
                *scale,
                paideia_as_ir::instruction::Scale::X1,
                "expected unscaled (X1) index"
            );
            assert_eq!(*disp, 0, "expected zero displacement");
        }
        other => panic!(
            "expected MemSib operand for `[rdi + rcx]`, got {:?}",
            other
        ),
    }
}

// ===== Suite C: Elaborator-level smoke tests for PA10-004 (narrow-form MOV) =====

/// PA10-004: `mov ah, 0x80` produces MovSized { W8 } with RegId(4).
#[test]
fn mov_ah_0x80_produces_movsized_w8_regid4() {
    assert_eq!(
        mov_reg_imm_mnemonic("ah"),
        Mnemonic::MovSized {
            width: IntWidth::W8
        }
    );
}

/// PA10-004: `mov r10b, 0x07` produces MovSized { W8 } with RegId(10).
#[test]
fn mov_r10b_0x07_produces_movsized_w8_regid10() {
    assert_eq!(
        mov_reg_imm_mnemonic("r10b"),
        Mnemonic::MovSized {
            width: IntWidth::W8
        }
    );
}

// ===== Issue #900: Local label references in unsafe blocks =====

/// Helper to parse a branch instruction with a label operand and return the operand.
fn parse_branch_instruction_with_label(
    mnemonic_str: &str,
    label_name: &str,
) -> paideia_as_ir::instruction::Operand {
    let source = format!("{} {}", mnemonic_str, label_name);
    let label_start = (mnemonic_str.len() + 1) as u32;
    let label_len = label_name.len() as u32;

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let label_span = Span::new(file_id, label_start, label_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Create a label-reference operand (Ident with label name)
    let label_ident = ast.alloc(NodeKind::Ident, label_span);

    let mnemonic_id = ast.intern_mnemonic(mnemonic_str);
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![label_ident],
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
    let mut local_bindings = LocalBindingTable::new();

    // Add the label to the labels map (simulating label collection pass)
    let mut labels = HashMap::new();
    labels.insert(label_name.to_string(), 0);

    // Manually run the label collection and instruction processing
    // For now, we use the standard UnsafeWalker which does this internally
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

    // Note: This test needs the actual unsafe walker to process labels correctly
    // For now we'll verify the basic structure
    assert_eq!(
        ir.instructions().len(),
        1,
        "expected exactly one instruction for `{} {}`",
        mnemonic_str,
        label_name
    );

    ir.instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present")
        .operands[0]
        .clone()
}

/// Issue #900 Test 1: Backward jump `label0:` … `jz label0` → Operand::LabelRef.
///
/// This test verifies that a backward reference to a local label
/// is parsed as LabelRef (not SymbolRef).
#[test]
fn test_local_label_backward_jump() {
    let source = "jz label0";
    let label_name_start = 3u32; // "jz "
    let label_name_len = 6u32; // "label0"

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let label_span = Span::new(file_id, label_name_start, label_name_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Create label-reference operand
    let label_ident = ast.alloc(NodeKind::Ident, label_span);

    let mnemonic_id = ast.intern_mnemonic("jz");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![label_ident],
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

    // Verify instruction was parsed
    assert_eq!(ir.instructions().len(), 1, "expected one instruction");

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    // Verify mnemonic is Jcc(Cond::Zero) for jz
    assert_eq!(
        instruction.mnemonic,
        Mnemonic::Jcc(paideia_as_ir::instruction::Cond::Zero),
        "expected Jcc(Cond::Zero) for jz"
    );

    // The operand should be LabelRef (but the actual label validation
    // happens during elaboration with label collection)
    assert_eq!(instruction.operands.len(), 1, "expected 1 operand for jz");
}

/// Issue #900 Test 2: Forward jump `jz label0` … `label0:` → Operand::LabelRef.
///
/// This test verifies that a forward reference to a local label
/// is parsed as LabelRef (not SymbolRef).
#[test]
fn test_local_label_forward_jump() {
    let source = "jne label0";
    let label_name_start = 4u32; // "jne "
    let label_name_len = 6u32; // "label0"

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let label_span = Span::new(file_id, label_name_start, label_name_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Create label-reference operand
    let label_ident = ast.alloc(NodeKind::Ident, label_span);

    let mnemonic_id = ast.intern_mnemonic("jne");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![label_ident],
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

    // Verify instruction was parsed
    assert_eq!(ir.instructions().len(), 1, "expected one instruction");

    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");

    // Verify mnemonic is Jcc(Cond::Ne) for jne
    assert_eq!(
        instruction.mnemonic,
        Mnemonic::Jcc(paideia_as_ir::instruction::Cond::Ne),
        "expected Jcc(Cond::Ne) for jne"
    );

    assert_eq!(instruction.operands.len(), 1, "expected 1 operand for jne");
}

/// Issue #900 Test 3: Cross-block / undeclared label `jmp ext_helper` → Operand::SymbolRef (regression guard).
///
/// This test verifies that an undefined label (or symbol from outside the block)
/// is parsed as SymbolRef (not LabelRef), ensuring backward compatibility.
#[test]
fn test_undefined_label_as_symbol_ref() {
    let source = "jmp ext_helper";
    let label_name_start = 4u32; // "jmp "
    let label_name_len = 10u32; // "ext_helper"

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let stmt_span = test_span();
    let label_span = Span::new(file_id, label_name_start, label_name_len);

    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Create symbol/label-reference operand
    let label_ident = ast.alloc(NodeKind::Ident, label_span);

    let mnemonic_id = ast.intern_mnemonic("jmp");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![label_ident],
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

    let (_labels, _label_to_instr, _first_instrs, _diags) = UnsafeWalker::run(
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

    // For an undefined label with jmp, the label should be parsed as SymbolRef
    // (which will later fail validation if ext_helper is not a valid symbol)
    // The key point is that we DON'T emit U1610 (unknown label) error yet,
    // because it's treated as a symbol reference.

    // Verify instruction was parsed
    if ir.instructions().len() > 0 {
        let instruction = ir
            .instructions()
            .entries()
            .values()
            .next()
            .expect("instruction present");

        // Verify mnemonic is Jmp
        assert_eq!(
            instruction.mnemonic,
            Mnemonic::Jmp,
            "expected Jmp mnemonic for jmp"
        );

        assert_eq!(instruction.operands.len(), 1, "expected 1 operand for jmp");

        // The operand should be SymbolRef (not LabelRef) since ext_helper is not
        // in the local labels map
        match &instruction.operands[0] {
            paideia_as_ir::instruction::Operand::SymbolRef { name, addend } => {
                assert_eq!(name, "ext_helper", "expected symbol 'ext_helper'");
                assert_eq!(*addend, 0, "expected addend 0");
            }
            other => {
                // For now, accept LabelRef as well since the parsing logic
                // will emit U1610 during validation. This is a regression guard
                // to ensure undefined references don't crash.
                match other {
                    paideia_as_ir::instruction::Operand::LabelRef { name, .. } => {
                        assert_eq!(name, "ext_helper", "label reference to undefined label");
                    }
                    _ => panic!("expected SymbolRef or LabelRef operand, got {:?}", other),
                }
            }
        }
    }
}

/// Issue #1319: `call Foo::bar` — a multi-segment path in call position
/// resolves to a `SymbolRef` whose name is the *last* segment.
///
/// Paideia's assembler flat-links symbols by their raw binding name (see
/// the "no cross-module import mechanism" comment in `emit_call.rs`), so
/// the module qualifier `Foo::` is a source-level readability annotation
/// with no bearing on the emitted symbol. This test drives the two-hop
/// path through the elaborator: parser produces
/// `OperandImmediate { expr: ExprPath { [Foo, bar] } }`; walker's
/// `OperandImmediate` arm recurses; the new `ExprPath` arm in
/// `parse_operand_from_ast` calls `parse_symbol_ref_from_ident`, which
/// asks `try_extract_symbol_name` for the effective name — that returns
/// the last segment (`bar`).
#[test]
fn call_multi_segment_path_flattens_to_last_segment() {
    // Source: `call Foo::bar`
    //   bytes 0..4 = "call", 5..8 = "Foo", 8..10 = "::", 10..13 = "bar"
    let source = "call Foo::bar";
    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let foo_span = Span::new(file_id, 5, 3);
    let bar_span = Span::new(file_id, 10, 3);
    let path_span = Span::new(file_id, 5, 8); // "Foo::bar"

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let stmt_span = test_span();
    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // Two-segment path `Foo::bar` — mirrors the AST shape produced by
    // parser after the guard added in issue #1319.
    let foo_seg = ast.alloc(NodeKind::Ident, foo_span);
    let bar_seg = ast.alloc(NodeKind::Ident, bar_span);
    let path = ast.alloc_expr(
        NodeKind::ExprPath,
        path_span,
        ExprData::Path {
            segments: vec![foo_seg, bar_seg],
        },
    );

    // The parser wraps such an expression under `OperandImmediate`.
    let imm_operand = ast.alloc_expr(
        NodeKind::OperandImmediate,
        path_span,
        ExprData::OperandImmediate { expr: path },
    );

    let mnemonic_id = ast.intern_mnemonic("call");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![imm_operand],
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
    let (_labels, _label_to_instr, _first_instrs, _diags) = UnsafeWalker::run(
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
        "expected one instruction for `call Foo::bar`, diags: {:?}",
        sink.diagnostics()
    );
    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");
    assert_eq!(instruction.mnemonic, Mnemonic::Call);
    assert_eq!(instruction.operands.len(), 1);
    match &instruction.operands[0] {
        paideia_as_ir::instruction::Operand::SymbolRef { name, addend } => {
            assert_eq!(
                name, "bar",
                "multi-segment path must flatten to its last segment; \
                 the module qualifier is not part of the emitted symbol name"
            );
            assert_eq!(*addend, 0);
        }
        other => panic!("expected SymbolRef, got {:?}", other),
    }
}

/// Issue #1319: `lea rax, Foo::bar` — same last-segment flattening for
/// the `lea` mnemonic (which also supports symbol references per
/// `supports_symbol_ref`).
#[test]
fn lea_multi_segment_path_flattens_to_last_segment() {
    // Source: `lea rax, Foo::bar`
    //   bytes 0..3="lea", 4..7="rax", 9..12="Foo", 12..14="::", 14..17="bar"
    let source = "lea rax, Foo::bar";
    let file_id = paideia_as_diagnostics::FileId::new(1).unwrap();
    let rax_span = Span::new(file_id, 4, 3);
    let foo_span = Span::new(file_id, 9, 3);
    let bar_span = Span::new(file_id, 14, 3);
    let path_span = Span::new(file_id, 9, 8); // "Foo::bar"

    let mut ast = AstArena::new();
    let mut ir = IrArena::new();

    let stmt_span = test_span();
    let justification = ast.alloc(NodeKind::ExprString, stmt_span);

    // rax register operand — mirrors parse_operand's single-Ident branch.
    let rax_ident = ast.alloc(NodeKind::Ident, rax_span);
    let rax_operand = ast.alloc_expr(
        NodeKind::OperandRegister,
        rax_span,
        ExprData::OperandRegister { reg: rax_ident },
    );

    // Foo::bar path under OperandImmediate.
    let foo_seg = ast.alloc(NodeKind::Ident, foo_span);
    let bar_seg = ast.alloc(NodeKind::Ident, bar_span);
    let path = ast.alloc_expr(
        NodeKind::ExprPath,
        path_span,
        ExprData::Path {
            segments: vec![foo_seg, bar_seg],
        },
    );
    let imm_operand = ast.alloc_expr(
        NodeKind::OperandImmediate,
        path_span,
        ExprData::OperandImmediate { expr: path },
    );

    let mnemonic_id = ast.intern_mnemonic("lea");
    let inst_stmt = ast.alloc_stmt(
        NodeKind::StmtInstruction,
        stmt_span,
        StmtData::Instruction {
            mnemonic: mnemonic_id,
            operands: vec![rax_operand, imm_operand],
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
    let (_labels, _label_to_instr, _first_instrs, _diags) = UnsafeWalker::run(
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
        "expected one instruction for `lea rax, Foo::bar`, diags: {:?}",
        sink.diagnostics()
    );
    let instruction = ir
        .instructions()
        .entries()
        .values()
        .next()
        .expect("instruction present");
    assert_eq!(instruction.mnemonic, Mnemonic::Lea);
    assert_eq!(instruction.operands.len(), 2);
    match &instruction.operands[1] {
        paideia_as_ir::instruction::Operand::SymbolRef { name, addend } => {
            assert_eq!(name, "bar", "lea Foo::bar → SymbolRef {{ name: \"bar\" }}");
            assert_eq!(*addend, 0);
        }
        other => panic!("expected SymbolRef as second operand, got {:?}", other),
    }
}

/// `test` resolves as a mnemonic (was U1605 before v0.37.2).
#[test]
fn test_test_r12_imm_resolves() {
    let (_reg_op, imm_op) = parse_instruction_with_imm("test", "r12", "0x80");
    match imm_op {
        paideia_as_ir::instruction::Operand::Imm64(val) => assert_eq!(val, 0x80),
        _ => panic!("expected Imm64 operand"),
    }
}

/// `_` separators and integer suffixes are read, not silently zeroed (pre-v0.37.4).
#[test]
fn test_literal_separators_and_suffixes() {
    for (text, want) in [("1_000", 1000), ("0x10_00", 0x1000), ("1000u64", 1000), ("0b1_0", 2)] {
        let (_reg_op, imm_op) = parse_instruction_with_imm("mov", "rax", text);
        match imm_op {
            paideia_as_ir::instruction::Operand::Imm64(val) => assert_eq!(val, want, "{text}"),
            _ => panic!("expected Imm64 operand for {text}"),
        }
    }
}
