//! Verify each .pdx file in pdx/ parses cleanly via paideia-as.

use std::path::PathBuf;
use std::process::Command;
use regex::Regex;
use std::collections::HashMap;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn paideia_as_bin() -> Option<PathBuf> {
    let release = workspace_root().join("target/release/paideia-as");
    let debug = workspace_root().join("target/debug/paideia-as");
    if release.exists() {
        Some(release)
    } else if debug.exists() {
        Some(debug)
    } else {
        None
    }
}

#[test]
fn paideia_as_stdlib_pdx_dir_exists() {
    assert!(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("pdx")
            .is_dir()
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn alloc_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/alloc.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore]
fn bump_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bump.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bump_new_creates_zero_offset_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bump_new_creates_zero_offset.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bump_alloc_advances_offset_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bump_alloc_advances_offset.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bump_alloc_respects_alignment_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bump_alloc_respects_alignment.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bump_reset_returns_offset_zero_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bump_reset_returns_offset_zero.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn arena_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/arena.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn arena_new_creates_arena_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/arena_new_creates_arena.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn arena_alloc_returns_pointer_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/arena_alloc_returns_pointer.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn arena_multi_region_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/arena_multi_region.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn arena_reset_releases_all_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/arena_reset_releases_all.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn box_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/box.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn box_new_returns_box_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/box_new_returns_box.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn box_deref_returns_inner_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/box_deref_returns_inner.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn box_linear_discipline_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/box_linear_discipline.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn box_drop_releases_pointer_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/box_drop_releases_pointer.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_new_creates_empty_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_new_creates_empty.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_with_capacity_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_with_capacity.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_push_appends_byte_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_push_appends_byte.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_from_str_coerces_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_from_str_coerces.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_some_construct_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_some_construct.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_none_construct_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_none_construct.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_unwrap_some_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_unwrap_some.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_unwrap_or_none_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_unwrap_or_none.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_map_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_map.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_and_then_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_and_then.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_ok_or_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_ok_or.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_ok_construct_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_ok_construct.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_err_construct_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_err_construct.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_unwrap_ok_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_unwrap_ok.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_map_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_map.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_map_err_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_map_err.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_u64_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_u64.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_match_some_extract_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_match_some_extract.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_match_none_default_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_match_none_default.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_match_wildcard_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_match_wildcard.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_match_guard_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_match_guard.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_match_or_pattern_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_match_or_pattern.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn option_fn_returns_option_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/option_fn_returns_option.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_u64_u64_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_u64_u64.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_match_ok_extract_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_match_ok_extract.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn result_match_err_extract_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/result_match_err_extract.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_ops_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_ops.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_new_op_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_new_op.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_from_str_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_from_str.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_push_str_appends_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_push_str_appends.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_push_char_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_push_char.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_len_op_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_len_op.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_as_str_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_as_str.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_chars_yields_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_chars_yields.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_bytes_yields_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_bytes_yields.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_split_yields_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_split_yields.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_starts_with_true_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_starts_with_true.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_starts_with_false_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_starts_with_false.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn string_str_round_trip_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/string_str_round_trip.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// v0.18 #998: Str type and field accessors (downgraded scope, 7 fixtures)
#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_len_ptr_form_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_len_ptr_form.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_ptr_ptr_form_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_ptr_ptr_form.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_eq_shape_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_eq_shape.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_hash_shape_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_hash_shape.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_substring_shape_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_substring_shape.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn str_split_at_shape_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_split_at_shape.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn io_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/io.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn io_stdin_open_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/io_stdin_open.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn io_stdout_write_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/io_stdout_write.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn io_stderr_write_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/io_stderr_write.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn io_println_macro_stub_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/io_println_macro_stub.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn mmio_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/mmio.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn mmio_read_u32_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/mmio_read_u32.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn mmio_write_u32_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/mmio_write_u32.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u8_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u8.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u8_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u8.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u16_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u16_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u16_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u16_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u16_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u16_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u16_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u16_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u32_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u32_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u32_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u32_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u32_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u32_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u32_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u32_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u64_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u64_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_get_u64_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_get_u64_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u64_be_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u64_be.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_put_u64_le_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_put_u64_le.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_version_ihl_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_version_ihl.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_total_length_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_total_length.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_identification_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_identification.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_ttl_proto_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_ttl_proto.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_src_addr_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_src_addr.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bytes_ipv4_dst_addr_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bytes_ipv4_dst_addr.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_zero_length_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_zero_length.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_single_16bit_word_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_single_16bit_word.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_two_words_no_carry_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_two_words_no_carry.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_two_words_with_carry_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_two_words_with_carry.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_rfc1071_example_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_rfc1071_example.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_odd_length_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_odd_length.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_all_ones_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_all_ones.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn checksum_20_byte_header_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/checksum_20_byte_header.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn percpu_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/percpu.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn pause_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/pause.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn percpu_inc_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/percpu_inc_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn percpu_add_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/percpu_add_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn percpu_inc_zero_offset_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/percpu_inc_zero_offset.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn percpu_add_various_offsets_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/percpu_add_various_offsets.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_incr_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount_incr_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_decr_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount_decr_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_decr_and_test_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount_decr_and_test_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_incr_decr_pair_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount_incr_decr_pair.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn refcount_atomic_lifecycle_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/refcount_atomic_lifecycle.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_get_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_get_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_word_count_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_word_count_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_set_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_set_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_first_free_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_first_free_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_claim_first_free_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_claim_first_free_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_atomic_ops_trio_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_atomic_ops_trio.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitmap_lifecycle_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitmap_lifecycle.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn freelist_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/freelist.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn freelist_push_pop_pair_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/freelist_push_pop_pair.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn freelist_empty_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/freelist_empty_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn freelist_stress_shape_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/freelist_stress_shape.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// PA-v0.21-012 (#1288): BitfieldOps trait + fixture parse-cleanliness.
#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitfield_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitfield.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitfield_get_bits_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitfield_get_bits_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitfield_set_bits_single_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitfield_set_bits_single.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bitfield_acpi_sdt_length_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bitfield_acpi_sdt_length.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn bulkmem_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/bulkmem.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn uefi_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/uefi.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn uefi_header_template_bytes_valid_pe32plus() {
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("pdx/uefi_header_template.bin");
    let bytes = std::fs::read(&template_path)
        .expect("Failed to read uefi_header_template.bin");

    // Check file size
    assert_eq!(bytes.len(), 512, "Template must be exactly 512 bytes");

    // DOS magic at bytes 0-1 should be "MZ"
    assert_eq!(&bytes[0..2], b"MZ", "DOS magic should be 'MZ'");

    // e_lfanew at bytes 60-63 should point to 64 (0x40)
    let e_lfanew = u32::from_le_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]);
    assert_eq!(e_lfanew, 64, "e_lfanew should point to offset 64 for PE signature");

    // PE signature at offset 64 should be "PE\0\0"
    assert_eq!(&bytes[64..68], b"PE\0\0", "PE signature should be present at offset 64");

    // COFF machine at offset 68-69 should be 0x8664 (AMD64)
    let machine = u16::from_le_bytes([bytes[68], bytes[69]]);
    assert_eq!(machine, 0x8664, "COFF machine should be 0x8664 (AMD64)");

    // PE32+ magic at offset 88 should be 0x020b
    let pe_magic = u16::from_le_bytes([bytes[88], bytes[89]]);
    assert_eq!(pe_magic, 0x020b, "PE32+ magic should be 0x020b");
}

#[test]
fn uefi_header_template_defaults_reproducible() {
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("pdx/uefi_header_template.bin");
    let bytes = std::fs::read(&template_path)
        .expect("Failed to read uefi_header_template.bin");

    // TimeDateStamp at bytes 72-75 should be 0
    let timestamp = u32::from_le_bytes([bytes[72], bytes[73], bytes[74], bytes[75]]);
    assert_eq!(timestamp, 0, "TimeDateStamp should be 0");

    // CheckSum at offset 152 (0x98) should be 0
    let checksum = u32::from_le_bytes([bytes[152], bytes[153], bytes[154], bytes[155]]);
    assert_eq!(checksum, 0, "CheckSum should be 0");

    // Subsystem at offset 156 (0x9C) should be 10 (EFI_APPLICATION)
    let subsystem = u16::from_le_bytes([bytes[156], bytes[157]]);
    assert_eq!(subsystem, 10, "Subsystem should be 10 (EFI_APPLICATION)");

    // ImageBase at offset 112-119 (0x70-0x77) should be 0x140000000
    let image_base = u64::from_le_bytes([
        bytes[0x70], bytes[0x71], bytes[0x72], bytes[0x73],
        bytes[0x74], bytes[0x75], bytes[0x76], bytes[0x77],
    ]);
    assert_eq!(image_base, 0x140000000, "ImageBase should be 0x140000000");

    // SectionAlignment at offset 120 (0x78) should be 0x1000
    let section_align = u32::from_le_bytes([bytes[0x78], bytes[0x79], bytes[0x7A], bytes[0x7B]]);
    assert_eq!(section_align, 0x1000, "SectionAlignment should be 0x1000");

    // FileAlignment at offset 124 (0x7C) should be 0x200
    let file_align = u32::from_le_bytes([bytes[0x7C], bytes[0x7D], bytes[0x7E], bytes[0x7F]]);
    assert_eq!(file_align, 0x200, "FileAlignment should be 0x200");
}

fn parse_off_constants(src: &str) -> HashMap<String, u64> {
    let mut constants = HashMap::new();
    let re = Regex::new(r"(?m)^\s*pub let\s+(OFF_\w+)\s*:\s*u64\s*=\s*0x([0-9A-Fa-f_]+)\b")
        .expect("regex should compile");

    for cap in re.captures_iter(src) {
        if let (Some(name_match), Some(value_match)) = (cap.get(1), cap.get(2)) {
            let name = name_match.as_str().to_string();
            let hex_str = value_match.as_str().replace('_', "");
            if let Ok(value) = u64::from_str_radix(&hex_str, 16) {
                constants.insert(name, value);
            }
        }
    }
    constants
}

#[test]
fn uefi_pdx_constants_match_template_bytes() {
    let pdx_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/uefi.pdx");
    let template_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("pdx/uefi_header_template.bin");

    // Read sources of truth
    let pdx_src = std::fs::read_to_string(&pdx_path)
        .expect("Failed to read uefi.pdx");
    let bytes = std::fs::read(&template_path)
        .expect("Failed to read uefi_header_template.bin");

    // Verify template is exactly 512 bytes
    assert_eq!(
        bytes.len(),
        512,
        "template blob is {} bytes, expected 512",
        bytes.len()
    );

    // Extract all OFF_* constants from uefi.pdx
    let extracted = parse_off_constants(&pdx_src);

    // Expected table: (name, width in bytes, expected_value)
    let expected_table: Vec<(&str, usize, u64)> = vec![
        ("OFF_COFF_NUM_SECTIONS", 2, 0),
        ("OFF_COFF_TIMESTAMP", 4, 0),
        ("OFF_OPT_SIZE_OF_CODE", 4, 0),
        ("OFF_OPT_ADDRESS_OF_ENTRY", 4, 0),
        ("OFF_OPT_SIZE_OF_IMAGE", 4, 0),
        ("OFF_OPT_SIZE_OF_HEADERS", 4, 0),
        ("OFF_OPT_CHECKSUM", 4, 0),
        ("OFF_OPT_SUBSYSTEM", 2, 10),
        ("OFF_SECTION_TABLE_START", 0, 0), // 0 width means in-bounds only, no value check
    ];

    // Forward consistency: each expected constant must exist and pass checks
    for (name, width, expected_value) in &expected_table {
        let offset = extracted.get(*name)
            .unwrap_or_else(|| panic!("uefi.pdx missing constant {}", name));

        // Check bounds
        let end = offset + *width as u64;
        assert!(
            end <= 512,
            "{} at 0x{:x} + {} exceeds 512-byte template",
            name, offset, width
        );

        // Check value (skip if width is 0, which means in-bounds only)
        if *width > 0 {
            let actual = match width {
                2 => u16::from_le_bytes([
                    bytes[*offset as usize],
                    bytes[(*offset + 1) as usize],
                ]) as u64,
                4 => u32::from_le_bytes([
                    bytes[*offset as usize],
                    bytes[(*offset + 1) as usize],
                    bytes[(*offset + 2) as usize],
                    bytes[(*offset + 3) as usize],
                ]) as u64,
                _ => panic!("unsupported width {}", width),
            };

            assert_eq!(
                actual, *expected_value,
                "{} at 0x{:x} reads {} in template, expected {}",
                name, offset, actual, expected_value
            );
        }
    }

    // Reverse consistency: every OFF_* in the extracted map must be in the expected table
    for name in extracted.keys() {
        let is_expected = expected_table.iter().any(|(expected_name, _, _)| {
            *expected_name == name
        });
        assert!(
            is_expected,
            "uefi.pdx defines {} but it is not in the expected test table",
            name
        );
    }
}

// v0.31 M1-003 (#1385): CICP-tagged image-encoding helpers
#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn cicp_pdx_parses_cleanly() {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/cicp.pdx");
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn cicp_pdx_source_declares_five_named_tuples() {
    // Source-of-truth check: the .pdx surface must document the same five
    // named accessors the Rust hook implements (BT.709 / sRGB / Display-P3
    // / BT.2020 PQ / BT.2020 HLG). If either file drifts, we want to know
    // without waiting on the paideia-as binary to be built.
    let pdx_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/cicp.pdx");
    let src = std::fs::read_to_string(&pdx_path)
        .expect("pdx/cicp.pdx missing — v0.31 M1-003 (#1385) surface not present");

    for tuple in [
        "cicp_bt709",
        "cicp_srgb",
        "cicp_display_p3",
        "cicp_bt2020_pq",
        "cicp_bt2020_hlg",
    ] {
        assert!(
            src.contains(tuple),
            "pdx/cicp.pdx does not declare `{}` — surface out of sync with src/cicp.rs",
            tuple
        );
    }

    // Struct name + full four-field surface must all be present.
    assert!(src.contains("struct CicpTag"), "pdx/cicp.pdx missing `struct CicpTag`");
    for field in ["colour_primaries", "transfer", "matrix", "full_range"] {
        assert!(
            src.contains(field),
            "pdx/cicp.pdx does not name CicpTag field `{}`",
            field
        );
    }
}

// =========================================================================
// R220.M4 (paideia-as #1418): Str::eq — byte-equal predicate.
// Closes #998b. Blocks semantic-shell R222 command dispatch and R228 tab
// completion. Parse-only fixtures at this landing; end-to-end lowering is
// a follow-on integration when the debugger cross-verifies the emitted
// binary against each fixture's fingerprint tag.
// =========================================================================

fn check_pdx_parses(rel_path: &str) {
    let bin = paideia_as_bin().expect("paideia-as binary not built");
    let pdx = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel_path);
    let result = Command::new(bin)
        .args(["check", &pdx.to_string_lossy()])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// Real module implementations (str_eq.pdx, str_hash.pdx) — the surface
// that shell R222/R228 links against.

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_module_parses_cleanly() {
    check_pdx_parses("pdx/str_eq.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_module_parses_cleanly() {
    check_pdx_parses("pdx/str_hash.pdx");
}

// R220.M4 — 15 Str::eq unit-test fixtures.

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_identical_bytes_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_identical_bytes.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_distinct_bytes_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_distinct_bytes.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_empty_both_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_empty_both.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_empty_vs_nonempty_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_empty_vs_nonempty.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_ascii_case_diff_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_ascii_case_diff.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_4byte_match_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_4byte_match.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_32byte_match_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_32byte_match.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_1024byte_match_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_1024byte_match.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_len_mismatch_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_len_mismatch.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_first_byte_diff_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_first_byte_diff.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_last_byte_diff_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_last_byte_diff.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_middle_byte_diff_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_middle_byte_diff.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_high_bit_bytes_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_high_bit_bytes.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_embedded_nul_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_embedded_nul.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m4_str_eq_prefix_match_shorter_parses_cleanly() {
    check_pdx_parses("pdx/str_eq_prefix_match_shorter.pdx");
}

// R220.M5 — 5 Str::hash vector fixtures.

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_empty_vector_parses_cleanly() {
    check_pdx_parses("pdx/str_hash_empty_vector.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_a_vector_parses_cleanly() {
    check_pdx_parses("pdx/str_hash_a_vector.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_ab_vector_parses_cleanly() {
    check_pdx_parses("pdx/str_hash_ab_vector.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_abc_vector_parses_cleanly() {
    check_pdx_parses("pdx/str_hash_abc_vector.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m5_str_hash_foobar_vector_parses_cleanly() {
    check_pdx_parses("pdx/str_hash_foobar_vector.pdx");
}

// -----------------------------------------------------------------------
// R220.M5 — algorithm cross-check tests (Rust-side authoritative).
//
// These tests run in the default `cargo test` invocation (no `--ignored`);
// they verify the FNV-1a-64 algorithm and constants documented in
// design/terminal/schema-registry.md §3 independently of paideia-as
// codegen. Purpose: (a) catch drift in the schema-registry constants,
// (b) provide authoritative expected values for the paideia-as .pdx
// fixtures once str_hash.pdx lowers end-to-end.
//
// If any of the `expected` constants baked into str_hash_*_vector.pdx
// disagrees with the value these tests compute, the corresponding
// `*_matches_spec` assertion prints both values; update the .pdx to
// match the printed hex.
// -----------------------------------------------------------------------

const FNV1A_64_OFFSET_BASIS: u64 = 0xCBF29CE484222325;
const FNV1A_64_PRIME: u64 = 0x100000001B3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = FNV1A_64_OFFSET_BASIS;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV1A_64_PRIME);
    }
    h
}

#[test]
fn r220m5_fnv1a_64_constants_match_schema_registry_doc() {
    // schema-registry.md §3:
    //   offset basis: 0xCBF29CE484222325
    //   prime:        0x00000100000001B3
    assert_eq!(FNV1A_64_OFFSET_BASIS, 0xCBF29CE484222325_u64);
    assert_eq!(FNV1A_64_PRIME, 0x0000_0100_0000_01B3_u64);
}

#[test]
fn r220m5_hash_empty_matches_offset_basis() {
    // hash("") is the offset basis, by construction.
    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
}

/// Parse the `pub let expected : u64 = 0x<hex>` line out of a vector
/// fixture and return the u64 value. Used by the "matches_spec" tests
/// below so a drifted constant in a fixture is caught at test time.
fn read_expected_u64(fixture_rel: &str) -> u64 {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(fixture_rel);
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("fixture {} not present", fixture_rel));
    let re = Regex::new(r"pub let expected\s*:\s*u64\s*=\s*0x([0-9A-Fa-f_]+)").unwrap();
    let caps = re
        .captures(&src)
        .unwrap_or_else(|| panic!("fixture {} lacks `pub let expected : u64 = 0x…`", fixture_rel));
    let hex = caps.get(1).unwrap().as_str().replace('_', "");
    u64::from_str_radix(&hex, 16)
        .unwrap_or_else(|_| panic!("fixture {} expected value not parseable as u64", fixture_rel))
}

fn assert_fixture_matches_spec(fixture_rel: &str, input: &[u8]) {
    let claimed = read_expected_u64(fixture_rel);
    let derived = fnv1a_64(input);
    assert_eq!(
        claimed, derived,
        "\n{} declares expected = 0x{:016X}\nbut FNV-1a-64({:?}) per schema-registry.md §3 = 0x{:016X}\n\
         → correct the fixture to `pub let expected : u64 = 0x{:016X}`",
        fixture_rel, claimed, input, derived, derived
    );
}

#[test]
fn r220m5_hash_empty_matches_spec() {
    assert_fixture_matches_spec("pdx/str_hash_empty_vector.pdx", b"");
}

#[test]
fn r220m5_hash_a_matches_spec() {
    assert_fixture_matches_spec("pdx/str_hash_a_vector.pdx", b"a");
}

#[test]
fn r220m5_hash_ab_matches_spec() {
    assert_fixture_matches_spec("pdx/str_hash_ab_vector.pdx", b"ab");
}

#[test]
fn r220m5_hash_abc_matches_spec() {
    assert_fixture_matches_spec("pdx/str_hash_abc_vector.pdx", b"abc");
}

#[test]
fn r220m5_hash_foobar_matches_spec() {
    assert_fixture_matches_spec("pdx/str_hash_foobar_vector.pdx", b"foobar");
}

// -----------------------------------------------------------------------
// R220.M5 — 100-string collision-cluster property test.
//
// Generates 100 short pseudo-random byte strings from a deterministic
// seed (so failure is reproducible), hashes each with FNV-1a-64, and
// asserts every hash is unique. Two-way collisions on 100 random inputs
// under a 64-bit hash have probability ≈ 100·99/2 / 2^64 ≈ 2.7e-16, so a
// hit is a bug in the algorithm or its constants. This is not a
// randomized test in the sense that a fresh seed each run risks
// flakiness — the seed is fixed at 0xDEADBEEF_CAFEBABE.
// -----------------------------------------------------------------------

#[test]
fn r220m5_fnv1a_64_no_collisions_over_100_random_strings() {
    // xorshift64 for a deterministic PRNG — no external dep.
    let mut rng_state: u64 = 0xDEADBEEF_CAFEBABE;
    fn next(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    let mut hashes: HashMap<u64, Vec<u8>> = HashMap::new();
    for _ in 0..100 {
        // Length 1..=24 to bias toward the "short shell command" case.
        let len = (next(&mut rng_state) as usize % 24) + 1;
        let mut buf = Vec::with_capacity(len);
        for _ in 0..len {
            buf.push((next(&mut rng_state) & 0xFF) as u8);
        }
        let h = fnv1a_64(&buf);
        if let Some(prev) = hashes.get(&h) {
            panic!(
                "FNV-1a-64 collision on 100-string cluster (seed 0xDEADBEEF_CAFEBABE):\n  \
                 {:?} and {:?} both hash to 0x{:016X}",
                prev, buf, h
            );
        }
        hashes.insert(h, buf);
    }
    assert_eq!(hashes.len(), 100, "expected 100 unique hashes");
}

// -----------------------------------------------------------------------
// R220.M4/M5 — source-of-truth checks (do not require the paideia-as
// binary; run under plain `cargo test`).
// -----------------------------------------------------------------------

#[test]
fn r220m4_str_eq_module_declares_signature_and_nfc_fixme() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_eq.pdx"),
    )
    .expect("str_eq.pdx must exist for R220.M4");
    assert!(src.contains("module StrEq"), "str_eq.pdx: missing `module StrEq`");
    assert!(
        src.contains("pub let str_eq"),
        "str_eq.pdx: missing `pub let str_eq` binding"
    );
    assert!(
        src.contains("FIXME(nfc)"),
        "str_eq.pdx: NFC deferral must be marked with `FIXME(nfc)` per SH-D9"
    );
}

#[test]
fn r220m5_str_hash_module_declares_signature_and_fixmes() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/str_hash.pdx"),
    )
    .expect("str_hash.pdx must exist for R220.M5");
    assert!(src.contains("module StrHash"), "str_hash.pdx: missing `module StrHash`");
    assert!(
        src.contains("pub let str_hash"),
        "str_hash.pdx: missing `pub let str_hash` binding"
    );
    assert!(
        src.contains("0xCBF29CE484222325"),
        "str_hash.pdx: FNV offset basis constant not present"
    );
    assert!(
        src.contains("0x100000001B3"),
        "str_hash.pdx: FNV prime constant not present"
    );
    assert!(
        src.contains("FIXME(nfc)") && src.contains("FIXME(blake3)"),
        "str_hash.pdx: must mark both NFC and BLAKE3 upgrade paths with FIXME tags"
    );
}

// -----------------------------------------------------------------------
// R220.M6 — HashMap<Str, u64> monomorphization (paideia-as #1420,
// closes #996b). Lifts the #1003 canary u64→u64 hash-dispatch into a
// real Str-keyed table backing semantic-shell R222 command dispatch
// and R228 tab completion.
// -----------------------------------------------------------------------

// Parse-checks (need paideia-as built; run with --ignored).

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_module_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_u64.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_shape_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_shape.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_fill_20_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_fill_20.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_fill_40_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_fill_40.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_fill_60_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_fill_60.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_fill_80_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_fill_80.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m6_hashmap_str_fill_100_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_fill_100.pdx");
}

// -----------------------------------------------------------------------
// R220.M6 — reference implementation. Byte-identical algorithm to
// hashmap_str_u64.pdx: FNV-1a-64 (schema-registry.md §3), linear
// probing, two-tier layout (small=128, large=512), load-factor gate
// at >0.75 in small triggering one-shot rehash into large.
//
// Cross-checked against the fill-percentile fixtures below: for each
// checkpoint (20/40/60/80/100 puts), the reference impl must reach
// exactly the fixture's declared (len, using_large) state.
// -----------------------------------------------------------------------

struct RefHashMapStrU64 {
    small_state: Vec<u8>,   // 128 entries; 0=empty, 1=occupied
    small_keys: Vec<Vec<u8>>,
    small_values: Vec<u64>,
    large_state: Vec<u8>,   // 512 entries
    large_keys: Vec<Vec<u8>>,
    large_values: Vec<u64>,
    len: u64,
    using_large: bool,
}

impl RefHashMapStrU64 {
    fn new() -> Self {
        Self {
            small_state: vec![0u8; 128],
            small_keys: vec![Vec::new(); 128],
            small_values: vec![0u64; 128],
            large_state: vec![0u8; 512],
            large_keys: vec![Vec::new(); 512],
            large_values: vec![0u64; 512],
            len: 0,
            using_large: false,
        }
    }

    fn put(&mut self, k: &[u8], v: u64) -> bool {
        let h = fnv1a_64(k);
        if !self.using_large {
            let base = (h & 0x7F) as usize;
            for disp in 0..128 {
                let idx = (base + disp) & 0x7F;
                match self.small_state[idx] {
                    0 => {
                        self.small_state[idx] = 1;
                        self.small_keys[idx] = k.to_vec();
                        self.small_values[idx] = v;
                        self.len += 1;
                        if self.len > 96 {
                            self.resize();
                        }
                        return true;
                    }
                    1 => {
                        if self.small_keys[idx].as_slice() == k {
                            self.small_values[idx] = v;
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        } else {
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let idx = (base + disp) & 0x1FF;
                match self.large_state[idx] {
                    0 => {
                        self.large_state[idx] = 1;
                        self.large_keys[idx] = k.to_vec();
                        self.large_values[idx] = v;
                        self.len += 1;
                        return true;
                    }
                    1 => {
                        if self.large_keys[idx].as_slice() == k {
                            self.large_values[idx] = v;
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        }
    }

    fn get(&self, k: &[u8]) -> Option<u64> {
        let h = fnv1a_64(k);
        if !self.using_large {
            let base = (h & 0x7F) as usize;
            for disp in 0..128 {
                let idx = (base + disp) & 0x7F;
                match self.small_state[idx] {
                    0 => return None,
                    1 => {
                        if self.small_keys[idx].as_slice() == k {
                            return Some(self.small_values[idx]);
                        }
                    }
                    _ => {}
                }
            }
            None
        } else {
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let idx = (base + disp) & 0x1FF;
                match self.large_state[idx] {
                    0 => return None,
                    1 => {
                        if self.large_keys[idx].as_slice() == k {
                            return Some(self.large_values[idx]);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
    }

    fn resize(&mut self) {
        // One-shot small→large rehash. Walk small tier; for each
        // occupied slot, hash into large tier via linear probe.
        for src_idx in 0..128 {
            if self.small_state[src_idx] != 1 {
                continue;
            }
            let key = self.small_keys[src_idx].clone();
            let value = self.small_values[src_idx];
            let h = fnv1a_64(&key);
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let dst_idx = (base + disp) & 0x1FF;
                if self.large_state[dst_idx] == 0 {
                    self.large_state[dst_idx] = 1;
                    self.large_keys[dst_idx] = key;
                    self.large_values[dst_idx] = value;
                    break;
                }
            }
        }
        self.using_large = true;
    }
}

/// Deterministic corpus generator: reuses the R220.M5 xorshift64 seed
/// so every R220 test agrees on the same 100-string trajectory.
fn r220m6_corpus(count: usize) -> Vec<Vec<u8>> {
    let mut state: u64 = 0xDEADBEEF_CAFEBABE;
    fn next(s: &mut u64) -> u64 {
        let mut x = *s;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *s = x;
        x
    }
    let mut keys = Vec::with_capacity(count);
    let mut seen: HashMap<Vec<u8>, ()> = HashMap::new();
    while keys.len() < count {
        // Length 1..=24 to bias toward short shell command names.
        let len = (next(&mut state) as usize % 24) + 1;
        let mut buf = Vec::with_capacity(len);
        for _ in 0..len {
            buf.push((next(&mut state) & 0xFF) as u8);
        }
        // De-duplicate: an identical byte-string later would be a
        // replace, not an insert, and would break the fill accounting.
        if seen.insert(buf.clone(), ()).is_none() {
            keys.push(buf);
        }
    }
    keys
}

/// Read `pub let expected_len : u64 = N` and
/// `pub let expected_using_large : u64 = M` out of a fixture.
fn read_fill_expectations(fixture_rel: &str) -> (u64, u64) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(fixture_rel);
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("fixture {} not present", fixture_rel));
    let len_re =
        Regex::new(r"pub let expected_len\s*:\s*u64\s*=\s*(\d+)").unwrap();
    let tier_re =
        Regex::new(r"pub let expected_using_large\s*:\s*u64\s*=\s*(\d+)")
            .unwrap();
    let len: u64 = len_re
        .captures(&src)
        .unwrap_or_else(|| {
            panic!("fixture {} missing `pub let expected_len : u64 = …`", fixture_rel)
        })
        .get(1)
        .unwrap()
        .as_str()
        .parse()
        .unwrap();
    let tier: u64 = tier_re
        .captures(&src)
        .unwrap_or_else(|| {
            panic!(
                "fixture {} missing `pub let expected_using_large : u64 = …`",
                fixture_rel
            )
        })
        .get(1)
        .unwrap()
        .as_str()
        .parse()
        .unwrap();
    (len, tier)
}

fn assert_ref_matches_fixture(fixture_rel: &str, put_count: usize) {
    let (expected_len, expected_tier) = read_fill_expectations(fixture_rel);
    let corpus = r220m6_corpus(put_count);
    let mut hm = RefHashMapStrU64::new();
    for (i, key) in corpus.iter().enumerate() {
        assert!(
            hm.put(key, i as u64),
            "{}: reference put failed on key #{} (unexpectedly full)",
            fixture_rel,
            i
        );
    }
    assert_eq!(
        hm.len, expected_len,
        "\n{} declares expected_len = {}\nbut reference-impl reached len = {} after {} puts",
        fixture_rel, expected_len, hm.len, put_count
    );
    let tier_bit: u64 = if hm.using_large { 1 } else { 0 };
    assert_eq!(
        tier_bit, expected_tier,
        "\n{} declares expected_using_large = {} but reference reached {}",
        fixture_rel, expected_tier, tier_bit
    );
    // Round-trip: every inserted key must read back its exact value.
    for (i, key) in corpus.iter().enumerate() {
        match hm.get(key) {
            Some(v) => assert_eq!(
                v, i as u64,
                "{}: reference get({:?}) returned {} but expected {}",
                fixture_rel, key, v, i
            ),
            None => panic!(
                "{}: reference get({:?}) returned None after put of value {}",
                fixture_rel, key, i
            ),
        }
    }
}

#[test]
fn r220m6_fill_20_matches_reference() {
    assert_ref_matches_fixture("pdx/hashmap_str_fill_20.pdx", 20);
}

#[test]
fn r220m6_fill_40_matches_reference() {
    assert_ref_matches_fixture("pdx/hashmap_str_fill_40.pdx", 40);
}

#[test]
fn r220m6_fill_60_matches_reference() {
    assert_ref_matches_fixture("pdx/hashmap_str_fill_60.pdx", 60);
}

#[test]
fn r220m6_fill_80_matches_reference() {
    assert_ref_matches_fixture("pdx/hashmap_str_fill_80.pdx", 80);
}

#[test]
fn r220m6_fill_100_matches_reference() {
    // The 100-put trajectory MUST cross the 96-live resize threshold
    // exactly once and end up on the large tier.
    assert_ref_matches_fixture("pdx/hashmap_str_fill_100.pdx", 100);
}

#[test]
fn r220m6_resize_triggers_at_97_not_96() {
    // Boundary regression: >96 (strictly greater) triggers, not >=96.
    let corpus = r220m6_corpus(97);
    let mut hm = RefHashMapStrU64::new();
    for (i, key) in corpus.iter().enumerate().take(96) {
        hm.put(key, i as u64);
    }
    assert!(!hm.using_large, "resize must NOT fire at len = 96 (0.75 boundary)");
    // 97th put crosses the strict-greater threshold.
    hm.put(&corpus[96], 96);
    assert!(hm.using_large, "resize MUST fire when len crosses 96 (> 0.75)");
    assert_eq!(hm.len, 97, "len preserved across resize");
}

#[test]
fn r220m6_hashmap_str_module_declares_full_surface() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/hashmap_str_u64.pdx"),
    )
    .expect("hashmap_str_u64.pdx must exist for R220.M6");
    assert!(
        src.contains("module HashMapStrU64"),
        "hashmap_str_u64.pdx: missing `module HashMapStrU64`"
    );
    for op in [
        "pub let hashmap_str_new",
        "pub let hashmap_str_put",
        "pub let hashmap_str_get",
        "pub let hashmap_str_contains",
        "pub let hashmap_str_len",
        "pub let hashmap_str_using_large",
    ] {
        assert!(
            src.contains(op),
            "hashmap_str_u64.pdx: missing `{}` binding",
            op
        );
    }
    // Two-tier layout witnesses.
    for slot in [
        "hm_s_state       : [u64; 128]",
        "hm_l_state       : [u64; 512]",
        "hm_using_large   : u64",
    ] {
        assert!(
            src.contains(slot),
            "hashmap_str_u64.pdx: missing layout witness `{}`",
            slot
        );
    }
    // FNV-1a-64 constants re-embedded in the local helper.
    assert!(
        src.contains("0xCBF29CE484222325") && src.contains("0x100000001B3"),
        "hashmap_str_u64.pdx: FNV-1a-64 constants must be present in the local hash helper"
    );
    // Deferral discipline.
    assert!(
        src.contains("FIXME(nfc)"),
        "hashmap_str_u64.pdx: NFC deferral must be marked FIXME(nfc) per SH-D9"
    );
    assert!(
        src.contains("FIXME(resize-uncapped)"),
        "hashmap_str_u64.pdx: single-tier resize deferral must be marked FIXME(resize-uncapped)"
    );
    assert!(
        src.contains("FIXME(remove)"),
        "hashmap_str_u64.pdx: remove-op deferral must be marked FIXME(remove)"
    );
}

#[test]
fn r220m6_hashmap_str_shape_declares_landed_trait() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/hashmap_str_shape.pdx"),
    )
    .expect("hashmap_str_shape.pdx must exist");
    assert!(
        src.contains("trait HashMapStrOps"),
        "hashmap_str_shape.pdx: missing trait HashMapStrOps"
    );
    // No stale DEFERRED banner on the trait-level lines; the file
    // may still mention historical deferral in prose, but the trait
    // body itself must be present.
    assert!(
        src.contains("fn hashmap_str_put") && src.contains("fn hashmap_str_get"),
        "hashmap_str_shape.pdx: trait must expose put/get"
    );
}

#[test]
fn r220m6_hashmap_pdx_lists_both_monomorphs() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/hashmap.pdx"),
    )
    .expect("hashmap.pdx must exist");
    assert!(
        src.contains("struct HashMapU64U64"),
        "hashmap.pdx: canary HashMapU64U64 monomorph must remain listed"
    );
    assert!(
        src.contains("struct HashMapStrU64"),
        "hashmap.pdx: R220.M6 HashMapStrU64 monomorph must be listed"
    );
    assert!(
        src.contains("trait HashMapStrOps"),
        "hashmap.pdx: trait HashMapStrOps surface must be documented"
    );
}

// -----------------------------------------------------------------------
// R220.M7 — HashMap<Str, ClosureFatPtr> monomorphization (paideia-as
// #1421, closes #996c). Widens the M6 8-B value slot to the 16-B
// closure fat pointer (code_ptr + env_ptr) that semantic-shell R222.M6
// light-vs-heavy dispatch and R229 session-scoped bindings consume.
// -----------------------------------------------------------------------

// Parse-checks (need paideia-as built; run with --ignored).

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m7_hashmap_str_closure_module_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_closure.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m7_hashmap_str_closure_shape_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_closure_shape.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m7_hashmap_str_closure_fill_30_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_closure_fill_30.pdx");
}

#[test]
#[ignore = "needs paideia-as built; run with --ignored after cargo build --release -p paideia-as"]
fn r220m7_hashmap_str_closure_fill_100_parses_cleanly() {
    check_pdx_parses("pdx/hashmap_str_closure_fill_100.pdx");
}

// -----------------------------------------------------------------------
// R220.M7 — reference implementation. Byte-identical algorithm to
// hashmap_str_closure.pdx: FNV-1a-64, linear probing, two-tier layout
// (small=128, large=512), load-factor gate at >0.75 in small
// triggering one-shot rehash. The value slot holds a 16-B pair
// (code_ptr, env_ptr) rather than a bare u64.
//
// Cross-checked against the fill fixtures below: for each checkpoint
// (30 / 100 puts) the reference impl must reach exactly the fixture's
// declared (len, using_large) state AND every put→get round-trip must
// return the exact 16-B pair inserted.
//
// Simulation window (per plan §4 R220.M7): the code_ptr slot holds a
// distinct u64 handler-id per key (1..=N) rather than a live callable.
// Env_ptr is 0 in the fixture. Dispatch = HashMap lookup + switch on
// returned code_ptr. See hashmap_str_closure.pdx FIXME(closure-invoke)
// for the promotion path.
// -----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RefClosureFatPtr {
    code_ptr: u64,
    env_ptr: u64,
}

struct RefHashMapStrClosure {
    small_state: Vec<u8>,
    small_keys: Vec<Vec<u8>>,
    small_values: Vec<RefClosureFatPtr>,
    large_state: Vec<u8>,
    large_keys: Vec<Vec<u8>>,
    large_values: Vec<RefClosureFatPtr>,
    len: u64,
    using_large: bool,
}

impl RefHashMapStrClosure {
    fn new() -> Self {
        Self {
            small_state: vec![0u8; 128],
            small_keys: vec![Vec::new(); 128],
            small_values: vec![RefClosureFatPtr { code_ptr: 0, env_ptr: 0 }; 128],
            large_state: vec![0u8; 512],
            large_keys: vec![Vec::new(); 512],
            large_values: vec![RefClosureFatPtr { code_ptr: 0, env_ptr: 0 }; 512],
            len: 0,
            using_large: false,
        }
    }

    fn put(&mut self, k: &[u8], v: RefClosureFatPtr) -> bool {
        let h = fnv1a_64(k);
        if !self.using_large {
            let base = (h & 0x7F) as usize;
            for disp in 0..128 {
                let idx = (base + disp) & 0x7F;
                match self.small_state[idx] {
                    0 => {
                        self.small_state[idx] = 1;
                        self.small_keys[idx] = k.to_vec();
                        self.small_values[idx] = v;
                        self.len += 1;
                        if self.len > 96 {
                            self.resize();
                        }
                        return true;
                    }
                    1 => {
                        if self.small_keys[idx].as_slice() == k {
                            self.small_values[idx] = v;
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        } else {
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let idx = (base + disp) & 0x1FF;
                match self.large_state[idx] {
                    0 => {
                        self.large_state[idx] = 1;
                        self.large_keys[idx] = k.to_vec();
                        self.large_values[idx] = v;
                        self.len += 1;
                        return true;
                    }
                    1 => {
                        if self.large_keys[idx].as_slice() == k {
                            self.large_values[idx] = v;
                            return true;
                        }
                    }
                    _ => {}
                }
            }
            false
        }
    }

    fn get(&self, k: &[u8]) -> Option<RefClosureFatPtr> {
        let h = fnv1a_64(k);
        if !self.using_large {
            let base = (h & 0x7F) as usize;
            for disp in 0..128 {
                let idx = (base + disp) & 0x7F;
                match self.small_state[idx] {
                    0 => return None,
                    1 => {
                        if self.small_keys[idx].as_slice() == k {
                            return Some(self.small_values[idx]);
                        }
                    }
                    _ => {}
                }
            }
            None
        } else {
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let idx = (base + disp) & 0x1FF;
                match self.large_state[idx] {
                    0 => return None,
                    1 => {
                        if self.large_keys[idx].as_slice() == k {
                            return Some(self.large_values[idx]);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
    }

    fn resize(&mut self) {
        for src_idx in 0..128 {
            if self.small_state[src_idx] != 1 {
                continue;
            }
            let key = self.small_keys[src_idx].clone();
            let value = self.small_values[src_idx];
            let h = fnv1a_64(&key);
            let base = (h & 0x1FF) as usize;
            for disp in 0..512 {
                let dst_idx = (base + disp) & 0x1FF;
                if self.large_state[dst_idx] == 0 {
                    self.large_state[dst_idx] = 1;
                    self.large_keys[dst_idx] = key;
                    self.large_values[dst_idx] = value;
                    break;
                }
            }
        }
        self.using_large = true;
    }
}

/// Reuse the R220.M6 corpus generator so R220.M6 and R220.M7 agree on
/// the same 100-string trajectory (identical xorshift64 seed).
fn r220m7_corpus(count: usize) -> Vec<Vec<u8>> {
    r220m6_corpus(count)
}

fn read_closure_fill_expectations(fixture_rel: &str) -> (u64, u64) {
    read_fill_expectations(fixture_rel)
}

fn assert_closure_ref_matches_fixture(fixture_rel: &str, put_count: usize) {
    let (expected_len, expected_tier) = read_closure_fill_expectations(fixture_rel);
    let corpus = r220m7_corpus(put_count);
    let mut hm = RefHashMapStrClosure::new();
    // Handler-id assignment per plan §4 R220.M7 simulation clause:
    // code_ptr = i+1 (avoids 0 which would collide with the "none"
    // sentinel semantics if a caller later probes an empty slot's
    // 0-init value); env_ptr = 0.
    for (i, key) in corpus.iter().enumerate() {
        let v = RefClosureFatPtr {
            code_ptr: (i as u64) + 1,
            env_ptr: 0,
        };
        assert!(
            hm.put(key, v),
            "{}: reference put failed on key #{} (unexpectedly full)",
            fixture_rel,
            i
        );
    }
    assert_eq!(
        hm.len, expected_len,
        "\n{} declares expected_len = {}\nbut reference-impl reached len = {} after {} puts",
        fixture_rel, expected_len, hm.len, put_count
    );
    let tier_bit: u64 = if hm.using_large { 1 } else { 0 };
    assert_eq!(
        tier_bit, expected_tier,
        "\n{} declares expected_using_large = {} but reference reached {}",
        fixture_rel, expected_tier, tier_bit
    );
    // Round-trip: every inserted key must read back its exact 16-B pair.
    for (i, key) in corpus.iter().enumerate() {
        match hm.get(key) {
            Some(v) => {
                assert_eq!(
                    v.code_ptr,
                    (i as u64) + 1,
                    "{}: reference get({:?}) code_ptr = {} but expected {}",
                    fixture_rel,
                    key,
                    v.code_ptr,
                    i + 1
                );
                assert_eq!(
                    v.env_ptr, 0,
                    "{}: reference get({:?}) env_ptr = {} but expected 0",
                    fixture_rel, key, v.env_ptr
                );
            }
            None => panic!(
                "{}: reference get({:?}) returned None after put of handler {}",
                fixture_rel, key, i
            ),
        }
    }
}

#[test]
fn r220m7_fill_30_matches_reference() {
    assert_closure_ref_matches_fixture(
        "pdx/hashmap_str_closure_fill_30.pdx",
        30,
    );
}

#[test]
fn r220m7_fill_100_matches_reference() {
    // The 100-put trajectory MUST cross the 96-live resize threshold
    // exactly once and end up on the large tier — and the rehash MUST
    // preserve every stored (code_ptr, env_ptr) pair.
    assert_closure_ref_matches_fixture(
        "pdx/hashmap_str_closure_fill_100.pdx",
        100,
    );
}

#[test]
fn r220m7_dispatch_on_named_handler() {
    // Plan §4 R220.M7 acceptance criterion (verbatim): "fixture with
    // 30 named handlers keyed by Str, dispatch on one → exit code
    // matches the chosen handler". Simulation form per the plan's
    // explicit "may be a simulation" clause: dispatch = HashMap
    // lookup + switch on returned code_ptr.
    let corpus = r220m7_corpus(30);
    let mut hm = RefHashMapStrClosure::new();
    for (i, key) in corpus.iter().enumerate() {
        hm.put(
            key,
            RefClosureFatPtr {
                code_ptr: (i as u64) + 1,
                env_ptr: 0,
            },
        );
    }
    // "Chosen handler": key #17 (arbitrary interior pick — proves
    // lookup returns the exact stored id, not a coincidence of first
    // or last).
    let chosen_idx = 17_usize;
    let chosen_key = &corpus[chosen_idx];
    let expected_exit: u64 = (chosen_idx as u64) + 1;

    let found = hm.get(chosen_key).expect("dispatch: chosen key must be present");
    let exit_code = match found.code_ptr {
        0 => panic!("dispatch: handler-id 0 is the empty-slot sentinel — must not match"),
        n => n, // "switch on returned value" — the simulated handler-id itself is the exit code.
    };
    assert_eq!(
        exit_code, expected_exit,
        "dispatch: chosen handler #{} returned exit {} but expected {}",
        chosen_idx, exit_code, expected_exit
    );
    // Env_ptr round-trip (proves the 16-B value slot is honest — the
    // second word is not lost across put+get).
    assert_eq!(found.env_ptr, 0, "dispatch: env_ptr must round-trip verbatim");

    // Negative case: a synthetic non-corpus key must miss.
    let missing_key = b"__paideia_never_inserted__";
    assert!(
        hm.get(missing_key).is_none(),
        "dispatch: absent key must return None"
    );
}

#[test]
fn r220m7_replace_preserves_fat_pointer() {
    // Two successive puts on the same key must overwrite BOTH code_ptr
    // and env_ptr — the M6 replace path only rewrote a single u64
    // value slot, so this is a genuinely new M7-only assertion.
    let mut hm = RefHashMapStrClosure::new();
    let key = b"handler-a";
    hm.put(key, RefClosureFatPtr { code_ptr: 0x1111, env_ptr: 0x2222 });
    hm.put(key, RefClosureFatPtr { code_ptr: 0x3333, env_ptr: 0x4444 });
    let got = hm.get(key).expect("replace: key must be present after second put");
    assert_eq!(got.code_ptr, 0x3333, "replace: code_ptr must reflect second put");
    assert_eq!(got.env_ptr, 0x4444, "replace: env_ptr must reflect second put");
    assert_eq!(hm.len, 1, "replace: len must stay at 1 (overwrite, not insert)");
}

#[test]
fn r220m7_resize_preserves_both_value_words() {
    // M7-specific resize regression: after the small→large rehash,
    // every migrated slot must carry BOTH stored value words verbatim.
    // (M6 only had to preserve a single u64; the M7 rehash copies four
    // data columns instead of three.)
    let corpus = r220m7_corpus(100);
    let mut hm = RefHashMapStrClosure::new();
    for (i, key) in corpus.iter().enumerate() {
        hm.put(
            key,
            RefClosureFatPtr {
                // Distinct sentinels per word — a bug that copied the
                // same column twice, or swapped column order, would
                // show up immediately.
                code_ptr: 0xC0DE_0000 + (i as u64),
                env_ptr:  0xE117_0000 + (i as u64),
            },
        );
    }
    assert!(hm.using_large, "resize must have fired after 100 puts");
    for (i, key) in corpus.iter().enumerate() {
        let got = hm.get(key).unwrap_or_else(|| {
            panic!("post-resize: get({:?}) returned None for key #{}", key, i)
        });
        assert_eq!(
            got.code_ptr,
            0xC0DE_0000 + (i as u64),
            "post-resize: code_ptr column corrupted for key #{}",
            i
        );
        assert_eq!(
            got.env_ptr,
            0xE117_0000 + (i as u64),
            "post-resize: env_ptr column corrupted for key #{}",
            i
        );
    }
}

#[test]
fn r220m7_hashmap_str_closure_module_declares_full_surface() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("pdx/hashmap_str_closure.pdx"),
    )
    .expect("hashmap_str_closure.pdx must exist for R220.M7");
    assert!(
        src.contains("module HashMapStrClosure"),
        "hashmap_str_closure.pdx: missing `module HashMapStrClosure`"
    );
    for op in [
        "pub let hashmap_str_closure_new",
        "pub let hashmap_str_closure_put",
        "pub let hashmap_str_closure_get",
        "pub let hashmap_str_closure_contains",
        "pub let hashmap_str_closure_len",
        "pub let hashmap_str_closure_using_large",
    ] {
        assert!(
            src.contains(op),
            "hashmap_str_closure.pdx: missing `{}` binding",
            op
        );
    }
    // Two-tier, four-value-column layout witnesses (distinct from M6's
    // three-column shape — key is inlined as (kptr, klen), value as
    // (code_ptr, env_ptr)).
    for slot in [
        "hm_c_s_state     : [u64; 128]",
        "hm_c_s_kptr      : [u64; 128]",
        "hm_c_s_klen      : [u64; 128]",
        "hm_c_s_code      : [u64; 128]",
        "hm_c_s_env       : [u64; 128]",
        "hm_c_l_state     : [u64; 512]",
        "hm_c_l_code      : [u64; 512]",
        "hm_c_l_env       : [u64; 512]",
        "hm_c_using_large : u64",
    ] {
        assert!(
            src.contains(slot),
            "hashmap_str_closure.pdx: missing layout witness `{}`",
            slot
        );
    }
    // 16-B closure fat pointer struct must be defined.
    assert!(
        src.contains("struct ClosureFatPtr { code_ptr: *u8, env_ptr: *u8 }"),
        "hashmap_str_closure.pdx: ClosureFatPtr struct must match #994 fat-ptr layout"
    );
    // FNV-1a-64 constants re-embedded in the local hash helper.
    assert!(
        src.contains("0xCBF29CE484222325") && src.contains("0x100000001B3"),
        "hashmap_str_closure.pdx: FNV-1a-64 constants must be present in the local hash helper"
    );
    // Deferral discipline (inherit M6's tags; add M7-specific one).
    assert!(
        src.contains("FIXME(nfc)"),
        "hashmap_str_closure.pdx: NFC deferral must be marked FIXME(nfc) per SH-D9"
    );
    assert!(
        src.contains("FIXME(resize-uncapped)"),
        "hashmap_str_closure.pdx: single-tier resize deferral must be marked FIXME(resize-uncapped)"
    );
    assert!(
        src.contains("FIXME(remove)"),
        "hashmap_str_closure.pdx: remove-op deferral must be marked FIXME(remove)"
    );
    assert!(
        src.contains("FIXME(closure-invoke)"),
        "hashmap_str_closure.pdx: simulation-vs-real-invoke deferral must be marked FIXME(closure-invoke)"
    );
}

#[test]
fn r220m7_hashmap_str_closure_shape_declares_landed_trait() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("pdx/hashmap_str_closure_shape.pdx"),
    )
    .expect("hashmap_str_closure_shape.pdx must exist");
    assert!(
        src.contains("trait HashMapStrClosureOps"),
        "hashmap_str_closure_shape.pdx: missing trait HashMapStrClosureOps"
    );
    assert!(
        src.contains("fn hashmap_str_closure_put")
            && src.contains("fn hashmap_str_closure_get"),
        "hashmap_str_closure_shape.pdx: trait must expose put/get"
    );
    assert!(
        src.contains("struct ClosureFatPtr"),
        "hashmap_str_closure_shape.pdx: must document the 16-B fat-ptr layout"
    );
}

#[test]
fn r220m7_hashmap_pdx_lists_all_three_monomorphs() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pdx/hashmap.pdx"),
    )
    .expect("hashmap.pdx must exist");
    assert!(
        src.contains("struct HashMapU64U64"),
        "hashmap.pdx: canary HashMapU64U64 monomorph must remain listed"
    );
    assert!(
        src.contains("struct HashMapStrU64"),
        "hashmap.pdx: R220.M6 HashMapStrU64 monomorph must remain listed"
    );
    assert!(
        src.contains("struct HashMapStrClosure"),
        "hashmap.pdx: R220.M7 HashMapStrClosure monomorph must be listed"
    );
    assert!(
        src.contains("trait HashMapStrClosureOps"),
        "hashmap.pdx: trait HashMapStrClosureOps surface must be documented"
    );
    assert!(
        src.contains("struct ClosureFatPtr"),
        "hashmap.pdx: shared ClosureFatPtr surface must be documented"
    );
}

#[test]
fn r220m7_fill_30_fixture_carries_fingerprint() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("pdx/hashmap_str_closure_fill_30.pdx"),
    )
    .expect("hashmap_str_closure_fill_30.pdx must exist");
    assert!(
        src.contains("\"r220m7-fill-30\\0\""),
        "fill_30 fixture must carry r220m7-fill-30\\0 fingerprint tag"
    );
    assert!(
        src.contains("expected_len        : u64      = 30"),
        "fill_30 fixture must declare expected_len = 30"
    );
    assert!(
        src.contains("expected_using_large: u64      = 0"),
        "fill_30 fixture must declare expected_using_large = 0 (below resize threshold)"
    );
}

#[test]
fn r220m7_fill_100_fixture_carries_fingerprint() {
    let src = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("pdx/hashmap_str_closure_fill_100.pdx"),
    )
    .expect("hashmap_str_closure_fill_100.pdx must exist");
    assert!(
        src.contains("\"r220m7-fill-100\""),
        "fill_100 fixture must carry r220m7-fill-100 fingerprint tag"
    );
    assert!(
        src.contains("expected_len        : u64      = 100"),
        "fill_100 fixture must declare expected_len = 100"
    );
    assert!(
        src.contains("expected_using_large: u64      = 1"),
        "fill_100 fixture must declare expected_using_large = 1 (resize path fired)"
    );
}
