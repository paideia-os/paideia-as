//! #1670: `a[i] = v` into a module array wrote slot 0 whatever the index. Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "index_store_1670.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn two_stores_land_in_their_own_slots() {
    check("entry_two_slots", 5 * 8 + 3);
}

#[test]
fn a_computed_value_is_stored_at_the_index() {
    check("entry_value_expr", 6 * 8);
}

#[test]
fn a_literal_index_is_a_displacement() {
    check("entry_literal_index", 8 + 7);
}

#[test]
fn a_u32_array_stores_four_bytes_per_slot() {
    check("entry_narrow", 5 * 8 + 3);
}
