//! r11-liveness errors (U1617) on unsafe-bodied functions.

use crate::common::fixture::build_emit;
use crate::common::harness::{BuildOutcome, run_build};

fn flagged(out: &BuildOutcome, func: &str) -> bool {
    out.stderr.contains("error[U1617]")
        && out.stderr.lines().any(|l| l.contains(&format!("in `{func}` stages its immediate through r11")))
}

fn build() -> BuildOutcome {
    let out = run_build(build_emit("r11_live_verify.pdx"));
    assert!(!out.status.success(), "live r11 cases must fail the build\n{}", out.stderr);
    out
}

#[test]
fn r11_live_across_elaborator_expansion_errors() {
    assert!(flagged(&build(), "rl_or_live"));
}

#[test]
fn r11_live_across_encoder_staging_errors() {
    assert!(flagged(&build(), "rl_add_live"));
}

#[test]
fn r11_redefined_before_read_is_quiet() {
    let out = build();
    assert!(!flagged(&out, "rl_redefined"), "{}", out.stderr);
}

#[test]
fn r11_read_after_call_is_quiet() {
    let out = build();
    assert!(!flagged(&out, "rl_after_call"), "{}", out.stderr);
}

#[test]
fn r11_and_low_mask_is_quiet() {
    let out = build();
    assert!(!flagged(&out, "rl_and_mask"), "{}", out.stderr);
}
