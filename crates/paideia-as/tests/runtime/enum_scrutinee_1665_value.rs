//! #1665: a module enum over 16 bytes was matched through RDI, over the first parameter.
//! Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "enum_scrutinee_1665.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn an_arm_reads_the_first_parameter() {
    check("entry_pick", 40);
}

#[test]
fn the_first_parameter_is_read_after_the_match() {
    check("entry_after", 4 + 30);
}

#[test]
fn binders_load_while_the_first_parameter_is_live() {
    check("entry_field", 2 + 20);
}
