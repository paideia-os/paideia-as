//! #1663: a block's tail literal was not materialised after a statement call, so the block
//! returned the callee's RAX.
use super::harness::{RetTy, RuntimeCase, run_and_verify};

fn check(entry: &str, expected: i64) {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "block_tail_1663.pdx",
        entry,
        ret_ty: RetTy::I64,
        poison: &[],
        expected,
    });
}

#[test]
fn an_arm_block_returns_its_tail_literal_after_a_call() {
    check("entry_arm_literal", 7);
}

#[test]
fn a_function_block_returns_its_tail_literal_after_a_call() {
    check("entry_body_literal", 9);
}

#[test]
fn an_arm_block_returns_its_tail_complement_after_a_call() {
    check("entry_arm_not", 15);
}

#[test]
fn a_block_returns_its_tail_module_constant_after_a_call() {
    check("entry_body_constant", 12);
    check("entry_arm_constant", 12);
}
