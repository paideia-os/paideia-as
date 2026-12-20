//! README.md's version line and CHANGELOG.md's top entry name the workspace version, so a release
//! bump cannot leave either behind (paideia-as#1640).
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workspace_version() -> String {
    let cargo = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    let pkg = cargo.split("[workspace.package]").nth(1).expect("[workspace.package]");
    let line = pkg.lines().find(|l| l.trim_start().starts_with("version")).expect("version line");
    line.split('"').nth(1).unwrap().to_string()
}

#[test]
fn readme_names_the_workspace_version() {
    let v = workspace_version();
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let want = format!("**Current workspace version:** `v{v}`");
    assert!(readme.contains(&want), "README.md line 3 must read `{want}`; Cargo.toml says {v}");
}

#[test]
fn changelog_top_entry_is_the_workspace_version() {
    let v = workspace_version();
    let changelog = fs::read_to_string(root().join("CHANGELOG.md")).unwrap();
    let top = changelog.lines().find(|l| l.starts_with("## ")).expect("a ## entry");
    assert!(top.contains(&format!("v{v} ")), "CHANGELOG.md top entry `{top}` must be v{v}");
}
