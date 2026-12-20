//! paideia-as#1646: -O1 rewrites follow program order, never delete a
//! function entry or label target and never fuse across one.

use crate::common::elf;
use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, run_build_with};

const CALL_LEAF: [u8; 5] = [0xE8, 0, 0, 0, 0];
const JMP_LEAF: [u8; 5] = [0xE9, 0, 0, 0, 0];

#[test]
fn o1_keeps_brackets_entries_and_label_targets() {
    let scratch = ScratchDir::new("o1");
    let opts = BuildOpts::new(build_emit("optimize_layout_1646/peep.pdx")).extra("-O").extra("1");
    let out = run_build_with(opts.output(scratch.artifact("out.o")));
    out.assert_ok();
    assert!(!out.stderr_contains("B1704"), "a symbol lost its entry:\n{}", out.stderr);
    let obj = out.artifact_bytes();
    let sym = |name: &str| elf::symbol_bytes(&obj, name).unwrap_or_else(|| panic!("no `{name}`"));

    // push rbx; pop rbx; jmp leaf: the push stays, so the pop restores rbx.
    assert_eq!(sym("raw_first"), [&[0x53, 0x5B][..], &JMP_LEAF].concat());
    // mov rax, rax; sub rsp, 8; call leaf; add rsp, 8; ret
    let mov_first = [&[0x48, 0x89, 0xC0, 0x48, 0x83, 0xEC, 0x08][..], &CALL_LEAF, &[0x48, 0x83, 0xC4, 0x08, 0xC3]];
    assert_eq!(sym("mov_first"), mov_first.concat());
    // mov rax, rdi; cmp rax, 1; je +4; add rax, 1; jtn_same: mov rax, rax; ret
    let jump_to_nop = [
        0x48, 0x89, 0xF8, 0x48, 0x83, 0xF8, 0x01, 0x0F, 0x84, 0x04, 0, 0, 0, 0x48, 0x83, 0xC0, 0x01, 0x48, 0x89, 0xC0,
        0xC3,
    ];
    assert_eq!(sym("jump_to_nop"), jump_to_nop);
}
