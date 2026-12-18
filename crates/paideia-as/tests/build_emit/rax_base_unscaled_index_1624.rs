//! #1624: an unscaled `[rax + reg (+ disp)]` kept rax only when it was not the base; `[base - reg]` encoded as `+`.

use object::{Object, ObjectSection};
use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/build-emit").join(name)
}

fn build(name: &str) -> (std::process::Output, PathBuf) {
    let out = tempfile::tempdir().unwrap().keep().join(format!("{name}.o"));
    let o = Command::new(env!("CARGO_BIN_EXE_paideia-as"))
        .args(["build", fixture(name).to_str().unwrap(), "--emit", "elf64", "-o", out.to_str().unwrap()])
        .env("NO_COLOR", "1")
        .output()
        .expect("run paideia-as");
    (o, out)
}

#[test]
fn rax_stays_the_base() {
    let (o, path) = build("rax_base_unscaled_index.pdx");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let bytes = std::fs::read(path).unwrap();
    let file = object::File::parse(&*bytes).unwrap();
    let text = file.sections().find(|s| s.name() == Ok(".text")).unwrap().data().unwrap().to_vec();
    let expected: &[u8] = &[
        0x4c, 0x8b, 0x84, 0x10, 0xa8, 0x00, 0x00, 0x00, // mov r8, [rax + rdx*1 + 168]
        0x4c, 0x8b, 0x04, 0x10, // mov r8, [rax + rdx*1]
        0x4c, 0x8b, 0x04, 0x02, // mov r8, [rdx + rax*1]
    ];
    assert!(text.windows(expected.len()).any(|w| w == expected), "got {text:02x?}");
}

#[test]
fn base_minus_register_is_rejected() {
    let (o, _) = build("base_minus_register.pdx");
    assert!(!o.status.success(), "[rbx - rcx] must not assemble");
}
