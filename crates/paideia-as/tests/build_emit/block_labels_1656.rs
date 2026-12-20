//! paideia-as#1656: a label belongs to the unsafe block that declares it, so two
//! functions may declare the same name and each jump reaches its own.

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn each_function_jumps_to_its_own_label() {
    let out = run_build(build_emit("block_labels_1656/shared_label.pdx"));
    out.assert_ok();
    let obj = out.artifact_bytes();
    let first = [
        &[0x48, 0x89, 0xF8][..], // mov rax, rdi
        &[0x48, 0x83, 0xC0, 0x01], // out: add rax, 1
        &[0x48, 0x83, 0xF8, 0x0A], // cmp rax, 10
        &[0x0F, 0x82, 0xF2, 0xFF, 0xFF, 0xFF], // jb out (back 14)
        &[0xC3],
    ]
    .concat();
    let second = [
        &[0x48, 0x89, 0xF8][..], // mov rax, rdi
        &[0x48, 0x83, 0xF8, 0x05], // cmp rax, 5
        &[0x0F, 0x83, 0x03, 0x00, 0x00, 0x00], // jae out (forward 3)
        &[0x48, 0x31, 0xC0], // xor rax, rax
        &[0xC3], // out: ret
    ]
    .concat();
    for (name, want) in [("first", first), ("second", second)] {
        let got = elf::symbol_bytes(&obj, name).unwrap_or_else(|| panic!("no `{name}`"));
        assert_eq!(got, want, "`{name}`: {got:02x?}");
    }
}
