//! #1631: the target of a call through a pointer is one of its argument moves. Before, it was
//! loaded into r11 first, which destroyed an argument held there.
use super::harness::{RetTy, RuntimeCase, run_and_verify};

/// The fixture's checkers return this when every argument holds its own number.
const ALL_ARGS_OK: i64 = 42;

fn case(entry: &str, expected: i64) {
    case_in("pointer_call_r11.pdx", entry, expected);
}

fn case_in(fixture_pdx: &str, entry: &str, expected: i64) {
    run_and_verify(&RuntimeCase {
        fixture_pdx,
        entry,
        ret_ty: RetTy::I64,
        poison: &[],
        expected,
    });
}

#[test]
fn closure_call_passes_an_r11_held_argument_twice() {
    case("entry_clo_r11", ALL_ARGS_OK);
}

#[test]
fn indirect_call_swaps_target_and_r11_held_argument() {
    case("entry_ind_r11", ALL_ARGS_OK);
}

#[test]
fn indirect_call_with_stack_arguments() {
    case("entry_ind8_reg", ALL_ARGS_OK);
    case("entry_ind8_stack", ALL_ARGS_OK);
}

#[test]
fn closure_call_with_stack_arguments() {
    case("entry_clo8_regs", ALL_ARGS_OK);
    case("clo8_7", 7);
    case("clo8_8", 8);
}

#[test]
fn target_on_the_stack_or_behind_an_argument_register() {
    case("entry_stack_target", ALL_ARGS_OK);
    case("entry_field_target", ALL_ARGS_OK);
}

#[test]
fn ms_target_gets_ms_arguments() {
    case("entry_ms_target", ALL_ARGS_OK);
}

#[test]
fn innermost_binding_is_the_argument_and_the_callee() {
    case("entry_shadowed_arg", ALL_ARGS_OK);
    case("entry_shadowed_callee", ALL_ARGS_OK);
}

#[test]
fn out_of_scope_binding_is_not_the_callee() {
    for (entry, second_arg) in [("entry_other_function", 5), ("entry_closed_arm", 6), ("entry_self_named", 7)] {
        case_in("pointer_call_scope.pdx", entry, second_arg);
    }
}

/// The U1673 remedy: a copy made before the pair's `let` survives it.
#[test]
fn argument_copied_before_a_pair_let_survives() {
    case_in("pair_arg_own_home.pdx", "entry", 4);
}

/// #1654: the pair's `let` leaves the live parameter's register alone.
#[test]
fn parameter_live_across_a_pair_let_survives() {
    case_in("pair_arg_shared_home.pdx", "entry", 4);
}

/// Direct calls stage a wide stack immediate through r10 too: r11 holds argument 8 here.
#[test]
fn direct_call_wide_stack_immediate_spares_r11() {
    case_in("direct_call_wide_stack_arg.pdx", "entry_h", 3);
}
