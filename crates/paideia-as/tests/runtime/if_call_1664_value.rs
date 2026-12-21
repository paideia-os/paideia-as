//! #1664: an `if` whose condition calls a function made no call and compared nothing.
//! Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "if_call_1664.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn a_call_on_the_left_of_a_comparison_is_made_and_compared() {
    check("entry_left_taken", 11);
    check("entry_left_not", 22);
}

#[test]
fn a_call_on_the_right_runs_before_the_left_operand_and_parameters_survive_it() {
    check("entry_right_taken", 7);
    check("entry_right_not", 3);
}

#[test]
fn a_call_alone_is_tested_for_zero() {
    check("entry_alone", 3);
}
