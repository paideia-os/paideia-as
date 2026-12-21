//! #1661: a function whose body is a bare `if` emitted no code (B1704), and an `if` in a block
//! never evaluated its condition. Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "bare_if_1661.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn a_bare_if_body_returns_the_taken_arm() {
    check("entry_pick_then", 5);
    check("entry_pick_else", 9);
}

#[test]
fn a_bare_if_body_tests_its_comparison() {
    check("entry_below", 1);
    check("entry_not_below", 2);
}

#[test]
fn an_else_if_chain_takes_the_first_true_arm() {
    check("entry_chain_first", 10);
    check("entry_chain_second", 20);
    check("entry_chain_last", 30);
}

#[test]
fn a_block_tail_if_reads_the_blocks_let() {
    check("entry_tail_then", 5);
    check("entry_tail_else", 0);
}

#[test]
fn a_match_arm_may_be_an_if() {
    check("entry_in_arm", 40);
}

#[test]
fn an_arm_naming_a_module_constant_loads_it() {
    check("entry_guard_denied", 33);
    check("entry_guard_ok", 5);
}

#[test]
fn a_statement_if_runs_its_arm_only_when_taken() {
    check("entry_stmt_taken", 7);
    check("entry_stmt_skipped", 0);
}
