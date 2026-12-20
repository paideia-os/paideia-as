//! paideia-as#1619: `[rip + label]` names the unsafe block's label, so it is a
//! displacement within `.text`, not a relocation against a global of that name.

use object::{Object, ObjectSection, ObjectSymbol};

use crate::common::elf;
use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, EmitFmt, run_build, run_build_with};

const FIXTURE: &str = "label_address_1619/label_address.pdx";

/// `.text` as GNU as assembles the fixture: `shapes`, then `other`.
const TEXT: &[u8] = &[
    0x48, 0x8D, 0x05, 0x21, 0, 0, 0, // lea rax, [rip + fwd]
    0x48, 0x8D, 0x0D, 0x1C, 0, 0, 0, // lea rcx, [rip + fwd + 2]
    0x48, 0x8B, 0x15, 0x0F, 0, 0, 0, // mov rdx, [rip + top]
    0x48, 0x39, 0x05, 0x0C, 0, 0, 0, // cmp [rip + fwd], rax
    0x48, 0x6B, 0x05, 0x04, 0, 0, 0, 0x05, // imul rax, [rip + fwd], 5
    0x48, 0x83, 0xC0, 0x01, // top: add rax, 1
    0xC3, // fwd: ret
    0x48, 0x8D, 0x05, 0xF9, 0xFF, 0xFF, 0xFF, // other: top: lea rax, [rip + top]
    0xC3, // fwd: ret
];

#[test]
fn label_operands_resolve_in_text_without_relocations() {
    let out = run_build(build_emit(FIXTURE));
    out.assert_ok();
    let obj = out.artifact_bytes();
    assert_eq!(elf::text_bytes(&obj), TEXT, "{:02x?}", elf::text_bytes(&obj));

    let file = object::File::parse(&*obj).expect("parse ELF");
    let text = file.section_by_name(".text").expect(".text");
    assert_eq!(text.relocations().count(), 0, "a label operand left a relocation");
    let undefined: Vec<_> = file.symbols().filter(|s| s.is_undefined() && !s.name().unwrap_or("").is_empty()).collect();
    assert!(undefined.is_empty(), "undefined symbols: {undefined:?}");
}

/// The PE writer resolves the same operands; before, it left them zero.
#[test]
fn pe_resolves_label_operands() {
    let scratch = ScratchDir::new("label-address-pe");
    let opts = BuildOpts::new(build_emit(FIXTURE)).emit(EmitFmt::PeCoff).output(scratch.artifact("out.efi"));
    let out = run_build_with(opts);
    out.assert_ok();
    assert_eq!(&elf::text_bytes(&out.artifact_bytes())[..TEXT.len()], TEXT);
}
