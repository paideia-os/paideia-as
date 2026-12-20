//! #1631: the target of a call through a pointer is sequenced with its arguments. The runtime
//! test `pointer_call_r11_value` executes these calls; this pins the sequences.

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

fn body(symbol: &str) -> Vec<u8> {
    let out = run_build(build_emit("pointer_call_r11.pdx"));
    out.assert_ok();
    elf::symbol_bytes(&out.artifact_bytes(), symbol).unwrap_or_else(|| panic!("{symbol} missing"))
}

/// How often `seq` occurs in `symbol`.
fn count(symbol: &str, seq: &[u8]) -> usize {
    body(symbol).windows(seq.len()).filter(|w| *w == seq).count()
}

const CALL_R11: [u8; 3] = [0x41, 0xFF, 0xD3];

#[test]
fn closure_address_follows_the_argument_held_in_r11() {
    let seq = [
        0x4C, 0x89, 0xDF, // mov rdi, r11
        0x49, 0x89, 0xCB, // mov r11, rcx
        0x4C, 0x89, 0xD6, // mov rsi, r10
        0x4D, 0x8B, 0x33, // mov r14, [r11]
        0x41, 0xFF, 0x53, 0x08, // call [r11 + 8]
    ];
    assert_eq!(count("clo_r11", &seq), 2);
}

#[test]
fn target_and_argument_trading_places_is_one_xchg() {
    let seq = [&[0x49, 0x87, 0xFB], CALL_R11.as_slice()].concat(); // xchg r11, rdi; call r11
    assert_eq!(count("ind_r11", &seq), 2);
}

#[test]
fn wide_stack_immediate_is_staged_through_r10() {
    let seq = [
        0x49, 0xBA, 0x08, 0, 0, 0, 0x08, 0, 0, 0, // movabs r10, 0x800000008
        0x4C, 0x89, 0x54, 0x24, 0x08, // mov [rsp + 8], r10
    ];
    for f in ["ind8_reg", "ind8_stack", "clo8_regs"] {
        assert_eq!(count(f, &seq), 1, "{f}");
    }
}

#[test]
fn target_is_loaded_from_the_stack_or_through_an_argument_register() {
    // mov r11, [rbp + 16]; xchg rdi, rcx; xchg rsi, rdx; call r11
    let stack = [&[0x4C, 0x8B, 0x5D, 0x10, 0x48, 0x87, 0xCF, 0x48, 0x87, 0xD6], CALL_R11.as_slice()].concat();
    assert_eq!(count("stack_target", &stack), 1);
    // mov r11, [rdi + 8]; mov rdi, rdx; call r11
    let field = [&[0x4C, 0x8B, 0x5F, 0x08, 0x48, 0x89, 0xD7], CALL_R11.as_slice()].concat();
    assert_eq!(count("field_target", &field), 1);
}

#[test]
fn ms_object_target_gets_shadow_space_and_stack_arguments() {
    let seq = [
        0x41, 0x57, 0x41, 0x56, // push r15; push r14
        0x48, 0x83, 0xEC, 0x30, // sub rsp, 48
    ];
    assert_eq!(count("ms_target", &seq), 1);
    assert_eq!(count("ms_target", &[0x4C, 0x89, 0x44, 0x24, 0x20]), 1, "mov [rsp + 32], r8");
    assert_eq!(count("ms_target", &[0x4C, 0x89, 0x4C, 0x24, 0x28]), 1, "mov [rsp + 40], r9");
    assert_eq!(count("ms_target", &[0xFF, 0x15]), 1, "call [rip + pms6]");
}

#[test]
fn unsupported_argument_is_an_error() {
    let out = run_build(build_emit("pointer_call_bad_args.pdx"));
    assert!(!out.status.success());
    assert_eq!(out.stderr.matches("error[T0521]").count(), 2, "{}", out.stderr);
}

/// What U1673 still protects: the parallel move would copy the overwritten register.
#[test]
fn pair_let_over_a_live_parameter_is_u1673() {
    let out = run_build(build_emit("pair_arg_shared_home.pdx"));
    assert!(out.stderr_contains("error[U1673]"), "{}", out.stderr);
    run_build(build_emit("pair_arg_own_home.pdx")).assert_ok();
}
