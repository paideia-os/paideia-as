//! #1654: a `let` whose every register holds a live parameter is refused with T0527.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn let_with_no_free_register_emits_t0527() {
    let out = run_build(build_emit("let_pool_spent_t0527.pdx"));
    out.assert_diag("T0527");
    assert!(!out.status.success(), "a T0527 build must fail");
}
