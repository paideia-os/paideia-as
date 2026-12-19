//! #1629: call arguments are set up as a parallel move. Before, an MS call from a
//! SysV function read `rdx`/`rcx` after overwriting them, and every register cycle
//! (a swap, a rotation, a closure or indirect call) passed one value twice.
use super::harness::{run_and_verify, RetTy, RuntimeCase};

fn case(entry: &str, expected: i64) {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "parallel_move_call_args.pdx",
        entry,
        ret_ty: RetTy::I64,
        poison: &[],
        expected,
    });
}

#[test]
fn ms_call_reads_parameters_before_overwriting_them() {
    case("entry_ms_c", 3);
    case("entry_ms_d", 4);
}

#[test]
fn register_cycles_are_swapped() {
    case("entry_swap2", 1);
    case("entry_rot3_x", 2);
    case("entry_rot3_z", 1);
}

#[test]
fn stack_argument_is_stored_before_its_register_is_reused() {
    case("entry_stack7", 1);
}

#[test]
fn closure_call_arguments_form_a_parallel_move() {
    case("entry_clo_swap", 1);
}
