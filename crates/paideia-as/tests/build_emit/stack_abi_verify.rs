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
