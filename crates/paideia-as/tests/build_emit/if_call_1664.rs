//! paideia-as#1664: a condition comparing two calls is refused, not miscompiled.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn a_comparison_of_two_calls_is_t0540() {
    run_build(build_emit("if_call_1664/two_calls.pdx")).assert_diag("T0540");
}
