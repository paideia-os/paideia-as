//! #1662: a register-form match staged its payload in RDX over a live parameter, and a pair-returning
//! `let` call restored a parameter saved from RDX over the payload.
use super::harness::{RetTy, RuntimeCase, run_and_verify};

fn check(entry: &str, expected: i64) {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "match_binder_1662.pdx",
        entry,
        ret_ty: RetTy::I64,
        poison: &[],
        expected,
    });
}

#[test]
fn a_payload_binder_leaves_a_parameter_in_rdx_alone() {
    check("entry_local_binder", 7);
}

#[test]
fn a_pair_call_keeps_its_payload_from_a_restored_parameter() {
    check("entry_call_binder", 5);
}

#[test]
fn a_module_scrutinee_payload_leaves_a_parameter_in_rdx_alone() {
    check("entry_module_binder", 6);
}
