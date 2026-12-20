//! #1630: B1708 covers `@abi("ms")`, whose stack parameters start at the fifth.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn ms_x64_5arg_no_frame_emits_b1708() {
    let out = run_build(build_emit("ms_x64_5arg_no_frame_b1708.pdx"));
    out.assert_diag("B1708");
    assert!(!out.status.success(), "a B1708 build must fail");
}
