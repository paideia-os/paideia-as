//! #1659: -O1 removed `add/sub r, 0` and rewrote `imul r, r, 2^k` to `shl` while a later jcc
//! read their flags. Each entry must return the same value at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

fn check(entry: &str, expected: i64) {
    let case = RuntimeCase { fixture_pdx: "peephole_flags_1659.pdx", entry, ret_ty: RetTy::I64, poison: &[], expected };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}

#[test]
fn a_zero_add_whose_carry_is_read_stays() {
    check("entry_zero_add", 5);
}

#[test]
fn a_zero_sub_whose_carry_is_read_stays() {
    check("entry_zero_sub", 6);
}

#[test]
fn a_power_of_two_imul_whose_overflow_is_read_stays() {
    check("entry_pow2_mul", 99);
}

#[test]
fn a_zero_add_before_a_flag_write_still_goes() {
    check("entry_dead_flags", 7);
}
