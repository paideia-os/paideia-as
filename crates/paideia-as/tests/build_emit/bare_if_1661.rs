//! paideia-as#1661: an `if` function body is emitted, and an `if` nothing lowers is refused.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn an_if_body_emits_its_function() {
    let out = run_build(build_emit("bare_if_1661.pdx"));
    out.assert_ok();
    assert!(!out.stderr_contains("B1704"), "a function lost its body:\n{}", out.stderr);
}

#[test]
fn an_if_let_right_hand_side_is_u1621() {
    run_build(build_emit("bare_if_1661/let_rhs.pdx")).assert_diag("U1621");
}
