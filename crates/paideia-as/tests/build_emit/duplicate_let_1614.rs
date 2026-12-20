//! A module-level name bound twice is an error that names both places.

use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, BuildOutcome, EmitFmt, run_build, run_build_with, run_check};

fn build(name: &str) -> BuildOutcome {
    run_build(build_emit(&format!("duplicate_let_1614/{name}")))
}

fn count(out: &BuildOutcome, needle: &str) -> usize {
    out.stderr.matches(needle).count()
}

#[test]
fn second_pub_let_is_m0316_at_both_lines() {
    let out = build("dup_pub.pdx");
    out.assert_diag("error[M0316]");
    assert!(out.stderr_contains("`f` is already bound in this structure, at line 3"), "{}", out.stderr);
    assert!(out.stderr_contains("dup_pub.pdx:5:11"), "{}", out.stderr);
    assert!(out.stderr_contains("dup_pub.pdx:3:11"), "{}", out.stderr);
}

#[test]
fn private_data_and_mixed_duplicates_are_m0316() {
    let out = build("dup_kinds.pdx");
    out.assert_diag("error[M0316]");
    for name in ["priv_fn", "datum", "mixed", "thrice"] {
        assert!(out.stderr_contains(&format!("`{name}` is already bound")), "{name}:\n{}", out.stderr);
    }
    // `thrice` is reported for its second and third binding.
    assert_eq!(count(&out, "error[M0316]"), 5, "{}", out.stderr);
}

#[test]
fn check_reports_the_duplicate_too() {
    run_check(build_emit("duplicate_let_1614/dup_pub.pdx")).assert_diag("error[M0316]");
}

#[test]
fn block_level_shadowing_stays_legal() {
    build("shadowing.pdx").assert_ok();
}

#[test]
fn one_name_in_two_modules_is_legal_source_but_cannot_be_emitted() {
    let input = build_emit("duplicate_let_1614/nested.pdx");
    run_check(&input).assert_ok();
    let scratch = ScratchDir::new("nested");
    for fmt in [EmitFmt::Elf64, EmitFmt::PeCoff] {
        let out = run_build_with(BuildOpts::new(&input).emit(fmt).output(scratch.artifact("out")));
        out.assert_diag("error[B1703]");
        assert_eq!(count(&out, "error[M0316]"), 0, "{}", out.stderr);
        assert!(out.stderr_contains("`f` is also bound in another module of this file, at line 4"), "{}", out.stderr);
    }
}

#[test]
fn a_unit_binding_has_no_symbol_to_collide() {
    build("unit_twice.pdx").assert_ok();
}

#[test]
fn functor_bodies_collide_like_structures() {
    build("functors.pdx").assert_diag("error[B1703]");
}
