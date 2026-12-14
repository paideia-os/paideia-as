//! Stack-ABI verifier warnings on unsafe-bodied functions.

use crate::common::fixture::build_emit;
use crate::common::harness::{BuildOutcome, run_build};

fn warned(out: &BuildOutcome, code: &str, func: &str) -> bool {
    out.stderr
        .lines()
        .any(|l| l.contains(&format!("warning[{code}]")) && l.contains(&format!("`{func}`")))
}

fn build() -> BuildOutcome {
    let out = run_build(build_emit("stack_abi_verify.pdx"));
    out.assert_ok();
    out
}

#[test]
fn stack_abi_aligned_call_is_quiet() {
    let out = build();
    assert!(!warned(&out, "B1709", "sa_aligned") && !warned(&out, "B1710", "sa_aligned"), "{}", out.stderr);
}

#[test]
fn stack_abi_call_at_entry_warns_b1709() {
    let out = build();
    assert!(warned(&out, "B1709", "sa_misaligned"), "{}", out.stderr);
}

#[test]
fn stack_abi_unbalanced_ret_warns_b1710() {
    let out = build();
    assert!(warned(&out, "B1710", "sa_unbalanced"), "{}", out.stderr);
}

#[test]
fn stack_abi_conflicting_merge_is_quiet() {
    let out = build();
    assert!(!warned(&out, "B1709", "sa_merged") && !warned(&out, "B1710", "sa_merged"), "{}", out.stderr);
}

#[test]
fn stack_abi_frame_restore_is_tracked() {
    // Offset survives `sub rsp, rax` only through `mov rsp, rbp`; the call then sits at entry alignment.
    let out = build();
    assert!(warned(&out, "B1709", "sa_framed"), "{}", out.stderr);
    assert!(!warned(&out, "B1710", "sa_framed"), "{}", out.stderr);
}

/// B1711 lines for `func` naming `reg`.
fn callee_saved_warned(out: &BuildOutcome, func: &str, reg: &str) -> bool {
    out.stderr.lines().any(|l| {
        l.contains("warning[B1711]") && l.contains(&format!("`{func}`")) && l.contains(&format!("callee-saved {reg} "))
    })
}

#[test]
fn callee_saved_unsaved_clobber_warns_b1711() {
    let out = build();
    assert!(callee_saved_warned(&out, "cs_unsaved", "rbx"), "{}", out.stderr);
}

#[test]
fn callee_saved_quiet_cases() {
    let out = build();
    for f in ["cs_paired", "cs_slot", "cs_switch", "cs_sysv_rsi", "sa_aligned", "sa_framed"] {
        assert!(!warned(&out, "B1711", f), "{f}: {}", out.stderr);
    }
}

#[test]
fn callee_saved_swapped_pops_warn_for_both() {
    let out = build();
    assert!(callee_saved_warned(&out, "cs_swapped", "rbx"), "{}", out.stderr);
    assert!(callee_saved_warned(&out, "cs_swapped", "r12"), "{}", out.stderr);
}

#[test]
fn callee_saved_one_branch_restores_warns_b1711() {
    let out = build();
    assert!(callee_saved_warned(&out, "cs_branch", "rbx"), "{}", out.stderr);
}

#[test]
fn callee_saved_rsi_only_under_ms() {
    let out = build();
    assert!(callee_saved_warned(&out, "cs_ms_rsi", "rsi"), "{}", out.stderr);
}
