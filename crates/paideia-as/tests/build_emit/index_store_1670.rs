//! paideia-as#1670: stores the compiler cannot place are refused, not written to the wrong address.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn a_store_through_a_pointer_is_t0540() {
    run_build(build_emit("index_store_1670/deref.pdx")).assert_diag("T0540");
}

#[test]
fn an_indexed_store_through_a_local_is_t0540() {
    run_build(build_emit("index_store_1670/local_base.pdx")).assert_diag("T0540");
}

#[test]
fn an_index_expression_is_t0540() {
    run_build(build_emit("index_store_1670/index_expr.pdx")).assert_diag("T0540");
}

#[test]
fn a_literal_index_past_the_end_is_t0584() {
    run_build(build_emit("index_store_1670/past_end.pdx")).assert_diag("T0584");
}
