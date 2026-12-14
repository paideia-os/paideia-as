//! paideia-as#1605: 32-bit register spellings were encoded with REX.W.
//! `mov r32, r32` must emit `89 /r` without REX.W; narrow ALU forms with no
//! single encoding are refused (`narrow_alu_gas` covers the encodable ones).

use object::{Object, ObjectSection};

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn mov_r32_r32_is_not_widened() {
    let out = run_build(build_emit("narrow_reg_1605/mov_r32_r32.pdx"));
    out.assert_ok();
    let bytes = out.artifact_bytes();
    let file = object::File::parse(&*bytes).expect("ELF object");
    let text = file.section_by_name(".text").expect(".text").data().expect("data").to_vec();
    let want: &[u8] = &[
        0x45, 0x89, 0xDB, // mov r11d, r11d
        0x45, 0x89, 0xF8, // mov r8d, r15d
        0x44, 0x89, 0xE7, // mov edi, r12d
        0x89, 0xC8, //       mov eax, ecx
        0x48, 0x31, 0xC0, // xor eax, eax  (zero idiom, encoded at 64 bits)
        0x48, 0xD3, 0xE0, // shl rax, cl   (cl is a count, not a width)
        0xC3,
    ];
    assert!(
        text.windows(want.len()).any(|w| w == want),
        "expected {want:02X?} in .text: {text:02X?}"
    );
}

#[test]
fn mixed_widths_and_byte_imul_are_refused() {
    for f in ["add_mixed", "imul_r8", "mov_mixed"] {
        let out = run_build(build_emit(&format!("narrow_reg_1605/{f}.pdx")));
        out.assert_diag("U1624");
    }
}

#[test]
fn high_byte_register_with_rex_is_refused() {
    let out = run_build(build_emit("narrow_reg_1605/high8_rex.pdx"));
    out.assert_diag("B1705");
    assert!(out.stderr_contains("ah/ch/dh/bh"), "{}", out.stderr);
}
