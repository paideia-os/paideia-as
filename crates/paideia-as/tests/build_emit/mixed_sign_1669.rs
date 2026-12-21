//! paideia-as#1669: an ordering comparison of a signed and an unsigned operand is T0583; it
//! compared signed.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn a_signed_left_operand_against_an_unsigned_one_is_t0583() {
    run_build(build_emit("mixed_sign_1669/signed_lhs.pdx")).assert_diag("T0583");
}

#[test]
fn an_unsigned_left_operand_against_a_signed_one_is_t0583() {
    run_build(build_emit("mixed_sign_1669/signed_rhs.pdx")).assert_diag("T0583");
}

#[test]
fn a_u64_against_a_signed_literal_is_t0583() {
    run_build(build_emit("mixed_sign_1669/signed_literal.pdx")).assert_diag("T0583");
}
