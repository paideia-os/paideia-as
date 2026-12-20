//! paideia-as#1644: an ISR's register save, body and restore are contiguous
//! inside its own symbol, for unsafe and expression bodies alike.

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

/// 13 pushes (rax..r15 without rbx, rbp, rsp) and `cld`.
const SAVE: &[u8] = &[
    0x50, 0x51, 0x52, 0x56, 0x57, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x41, 0x54, 0x41, 0x55, 0x41,
    0x56, 0x41, 0x57, 0xFC,
];
/// The pops in reverse.
const RESTORE: &[u8] = &[
    0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C, 0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5F, 0x5E,
    0x5A, 0x59, 0x58,
];
const SKIP_ERROR_CODE: &[u8] = &[0x48, 0x83, 0xC4, 0x08]; // add rsp, 8
const IRETQ: &[u8] = &[0x48, 0xCF];

fn mov_rax(v: u8) -> [u8; 7] {
    [0x48, 0xC7, 0xC0, v, 0, 0, 0]
}

#[test]
fn each_isr_saves_runs_and_restores_inside_its_symbol() {
    let out = run_build(build_emit("interrupt_layout_1644/isrs.pdx"));
    out.assert_ok();
    let obj = out.artifact_bytes();
    let isrs = [
        ("isr_a", [SAVE, &mov_rax(1), RESTORE, IRETQ].concat()),
        ("isr_b", [SAVE, &mov_rax(2), RESTORE, SKIP_ERROR_CODE, IRETQ].concat()),
        ("isr_c", [SAVE, &mov_rax(3), RESTORE, IRETQ].concat()),
    ];
    let mut covered = elf::symbol_bytes(&obj, "plain").expect("`plain`").len();
    for (name, want) in isrs {
        let got = elf::symbol_bytes(&obj, name).unwrap_or_else(|| panic!("no `{name}`"));
        assert_eq!(got, want, "`{name}`: {got:02x?}");
        covered += got.len();
    }
    assert_eq!(elf::text_bytes(&obj).len(), covered, "bytes outside every symbol");
}
