//! paideia-as#1665: a local enum over 16 bytes is refused as a scrutinee, not read through RDI.

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn a_local_stack_form_scrutinee_is_t0540() {
    run_build(build_emit("enum_scrutinee_1665/local.pdx")).assert_diag("T0540");
}
