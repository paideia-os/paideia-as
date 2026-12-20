//! One source gives the same bytes and the same diagnostics in every process.
//! Each hash map is seeded per process, so only fresh processes can show a dependence on its order.

use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, BuildOutcome, EmitFmt, run_build_with};

const RUNS: usize = 12;

fn build(fixture: &str, fmt: EmitFmt, scratch: &ScratchDir) -> BuildOutcome {
    let input = build_emit(&format!("reproducible_1643/{fixture}"));
    run_build_with(BuildOpts::new(input).emit(fmt).output(scratch.artifact("out")))
}

fn assert_same_bytes(fixture: &str, fmt: EmitFmt) {
    let scratch = ScratchDir::new("repro");
    let mut bytes = (0..RUNS).map(|_| {
        let out = build(fixture, fmt, &scratch);
        out.assert_ok();
        out.artifact_bytes()
    });
    let first = bytes.next().expect("RUNS > 0");
    for (i, other) in bytes.enumerate() {
        assert!(first == other, "{fixture}: run {} differs from run 1", i + 2);
    }
}

#[test]
fn match_objects_are_reproducible_elf() {
    assert_same_bytes("matches.pdx", EmitFmt::Elf64);
}

#[test]
fn match_objects_are_reproducible_pe() {
    assert_same_bytes("matches.pdx", EmitFmt::PeCoff);
}

#[test]
fn interrupt_tails_are_reproducible() {
    assert_same_bytes("interrupts.pdx", EmitFmt::Elf64);
}

#[test]
fn diagnostics_are_reproducible_and_in_source_order() {
    let scratch = ScratchDir::new("repro");
    let first = build("errors.pdx", EmitFmt::Elf64, &scratch);
    first.assert_diag("T0557").assert_diag("T0539");
    for _ in 1..RUNS {
        assert_eq!(first.stderr, build("errors.pdx", EmitFmt::Elf64, &scratch).stderr);
    }
    let order = |names: &[&str]| -> Vec<usize> {
        names.iter().map(|n| first.stderr.find(n).unwrap_or_else(|| panic!("no {n} in:\n{}", first.stderr))).collect()
    };
    assert!(order(&["variant P", "variant R", "variant T", "variant V"]).is_sorted(), "{}", first.stderr);
    assert!(order(&["field 'f'", "field 'e'", "field 'd'", "field 'c'"]).is_sorted(), "{}", first.stderr);
}
