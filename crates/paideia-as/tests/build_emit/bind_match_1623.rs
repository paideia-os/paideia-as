//! paideia-as#1623: bind-and-match diagnostics were numbered outside Category T's
//! range, so one panicked the compiler and the other was dropped.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn bind_on_payload_variant_reports_t0580() {
    run_build(build_emit("bind_match_1623/payload_variant.pdx")).assert_diag("T0580");
}

#[test]
fn bind_on_stack_form_enum_reports_t0581() {
    let out = run_build(build_emit("bind_match_1623/stack_form_enum.pdx"));
    out.assert_diag("T0581");
    assert!(out.stderr_contains("stack_form_enum.pdx:6:"), "T0581 lacks a span:\n{}", out.stderr);
}
