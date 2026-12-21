//! #1669: match binders counted as unsigned, so an i64 payload below zero compared as huge.
//! Checked at -O0 and -O1.
use super::harness::{RetTy, RuntimeCase, run_and_verify_with};

#[test]
fn a_binder_takes_the_payload_signedness() {
    let case = RuntimeCase { fixture_pdx: "binder_sign_1669.pdx", entry: "entry", ret_ty: RetTy::I64, poison: &[], expected: 0b01 };
    run_and_verify_with(&case, &[]);
    run_and_verify_with(&case, &["-O", "1"]);
}
