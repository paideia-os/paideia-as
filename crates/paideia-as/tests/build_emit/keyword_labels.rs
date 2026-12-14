//! Reserved words (`loop`, `if`, `record`) as local labels resolve like identifiers.

use crate::common::elf::text_bytes;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn keyword_labels_resolve_to_local_branch_targets() {
    let out = run_build(build_emit("keyword_labels.pdx"));
    out.assert_ok();
    let want: &[u8] = &[
        0x48, 0xFF, 0xC9, //                   loop: dec rcx
        0x0F, 0x85, 0xF7, 0xFF, 0xFF, 0xFF, // jnz loop
        0x0F, 0x84, 0x05, 0x00, 0x00, 0x00, // je if
        0xE9, 0x03, 0x00, 0x00, 0x00, //       jmp record
        0x48, 0xFF, 0xC0, //                   if: inc rax
        0xC3, //                               record: ret
    ];
    assert_eq!(text_bytes(&out.artifact_bytes()), want);
}
