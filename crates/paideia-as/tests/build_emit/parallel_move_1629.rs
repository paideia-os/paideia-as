//! #1629: argument setup is sequenced as a parallel move. The runtime test
//! `parallel_move_call_args_value` executes these calls; this pins the sequences.

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

fn body(symbol: &str) -> Vec<u8> {
    let out = run_build(build_emit("parallel_move_call_args.pdx"));
    out.assert_ok();
    elf::symbol_bytes(&out.artifact_bytes(), symbol).unwrap_or_else(|| panic!("{symbol} missing"))
}

fn has(code: &[u8], seq: &[u8]) -> bool {
    code.windows(seq.len()).any(|w| w == seq)
}

#[test]
fn ms_call_moves_each_source_before_overwriting_it() {
    // mov r8,rdx; mov rdx,rsi; mov r9,rcx; mov rcx,rdi
    let seq = [0x49, 0x89, 0xD0, 0x48, 0x89, 0xF2, 0x49, 0x89, 0xC9, 0x48, 0x89, 0xF9];
    assert!(has(&body("ms_c"), &seq));
}

#[test]
fn swap_is_one_xchg() {
    // xchg rdi,rsi; call
    assert!(has(&body("swap2"), &[0x48, 0x87, 0xF7, 0xE8]));
}

#[test]
fn stack_argument_is_stored_before_the_cycle_turns() {
    // mov [rsp],rdi, then five xchg for the six-register rotation
    let code = body("stack7");
    let store = code.windows(4).position(|w| w == [0x48, 0x89, 0x3C, 0x24]).expect("store of a");
    let xchgs = code.windows(2).filter(|w| w[1] == 0x87 && (w[0] & 0xF8) == 0x48).count();
    assert_eq!(xchgs, 5);
    assert!(code.windows(2).position(|w| w[1] == 0x87 && (w[0] & 0xF8) == 0x48).unwrap() > store);
}

#[test]
fn indirect_call_swaps_after_saving_the_target() {
    // mov r11,rdx; xchg rdi,rsi; call r11
    assert!(has(&body("ind_swap"), &[0x49, 0x89, 0xD3, 0x48, 0x87, 0xF7, 0x41, 0xFF, 0xD3]));
}
