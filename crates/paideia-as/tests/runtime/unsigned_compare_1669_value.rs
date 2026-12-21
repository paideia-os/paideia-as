//! #1669: u64 `<`, `<=`, `>` and `>=` used signed conditions, wrong once an operand reached 2^63.
//! Each entry packs one comparison per bit (see the fixture). Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "unsigned_compare_1669.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn an_if_condition_compares_unsigned() {
    check("entry_if_lt", 0b101);
    check("entry_if_le", 0b101);
    check("entry_if_gt", 0b101);
    check("entry_if_ge", 0b101);
}

#[test]
fn a_comparison_value_is_unsigned() {
    check("entry_val_lt", 0b01);
    check("entry_val_ge", 0b01);
}

#[test]
fn a_match_guard_compares_unsigned() {
    check("entry_guard_gt", 0b01);
}

#[test]
fn a_comparison_with_an_immediate_is_unsigned() {
    check("entry_imm", 0b10);
}

#[test]
fn an_i64_comparison_stays_signed() {
    check("entry_signed", 0b01);
}
