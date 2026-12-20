//! #1653: a call kept only the bindings in RCX, RDX, R8 and R9, so a parameter in RDI or RSI
//! read after it saw the callee's value. #1654: a block `let` took a live parameter's register.
use super::harness::{RetTy, RuntimeCase, run_and_verify};

fn check(entry: &str, expected: i64) {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "call_liveness_1653.pdx",
        entry,
        ret_ty: RetTy::I64,
        poison: &[],
        expected,
    });
}

#[test]
fn a_statement_call_keeps_parameters_its_arguments_overwrite() {
    check("entry_twice", 1);
}

#[test]
fn a_statement_call_keeps_every_parameter_read_after_it() {
    check("entry_after_call", 31);
}

#[test]
fn a_let_call_keeps_parameters_read_after_it() {
    check("entry_let_call", 3);
}

#[test]
fn a_let_leaves_a_live_parameter_register_alone() {
    check("entry_let_keeps_param", 15);
}

#[test]
fn a_let_takes_a_register_no_binding_holds() {
    check("entry_lets_keep_params", 31);
}

#[test]
fn a_match_guard_keeps_the_parameters_it_reads() {
    check("entry_guard", 9);
}
