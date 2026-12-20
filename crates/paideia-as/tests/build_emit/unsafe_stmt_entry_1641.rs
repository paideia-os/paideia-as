//! paideia-as#1641: a function's symbol starts at its first emitted byte whatever
//! statement leads its unsafe body, and a label binds before the statement it precedes.

use crate::common::elf;
use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, EmitFmt, run_build, run_build_with};

// rel32/disp32 fields are relocated, so they read as zero.
const PLAIN_CALL: &[u8] = &[
    0x48, 0x83, 0xEC, 0x08, // sub rsp, 8
    0xE8, 0, 0, 0, 0, // call leaf
    0x48, 0x83, 0xC4, 0x08, // add rsp, 8
];
const MS_CALL: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, // push r15; push r14
    0x48, 0x83, 0xEC, 0x28, // sub rsp, 40
    0x48, 0x89, 0xF9, // mov rcx, rdi
    0xE8, 0, 0, 0, 0, // call ms_leaf
    0x48, 0x83, 0xC4, 0x28, // add rsp, 40
    0x41, 0x5E, 0x41, 0x5F, // pop r14; pop r15
];
const STORE: &[u8] = &[0x48, 0x89, 0x3D, 0, 0, 0, 0]; // mov [rip + cell], rdi
const FIELD_STORE: &[u8] = &[0x89, 0x37]; // mov [rdi], esi
const LABEL: &[u8] = &[0x90]; // the marker a label before a statement binds to
const RET: &[u8] = &[0xC3];

/// `jne` back over `body` and the jump itself.
fn jne_over(body: usize) -> Vec<u8> {
    let disp = -i32::try_from(body + 6).unwrap();
    [&[0x0F, 0x85], disp.to_le_bytes().as_slice()].concat()
}

/// Every function of the fixture in source order, which is `.text` order.
fn expected() -> Vec<(&'static str, Vec<u8>)> {
    let call_loop = jne_over(LABEL.len() + PLAIN_CALL.len());
    let store_loop = jne_over(LABEL.len() + STORE.len());
    vec![
        ("call_first", [PLAIN_CALL, RET].concat()),
        ("ms_call_first", [MS_CALL, RET].concat()),
        ("two_calls_first", [PLAIN_CALL, PLAIN_CALL, RET].concat()),
        ("store_first", [STORE, RET].concat()),
        ("calls_only", [PLAIN_CALL, PLAIN_CALL].concat()),
        ("field_store_only", FIELD_STORE.to_vec()),
        ("label_then_call", [LABEL, PLAIN_CALL, &call_loop, RET].concat()),
        ("label_then_store", [LABEL, STORE, &store_loop, RET].concat()),
        // push rax ... pop rax
        ("label_then_store_mid", [&[0x50], LABEL, STORE, &store_loop, &[0x58], RET].concat()),
        // push rbx; call leaf; pop rbx
        ("raw_first", [&[0x53, 0xE8, 0, 0, 0, 0, 0x5B], RET].concat()),
        ("caller", vec![0xE9, 0, 0, 0, 0]),
        ("leaf", vec![0x48, 0x89, 0xF8, 0xC3]),
        ("ms_leaf", vec![0x48, 0x89, 0xC8, 0xC3]),
    ]
}

#[test]
fn symbols_cover_bodies_that_start_with_a_statement() {
    let out = run_build(build_emit("unsafe_stmt_entry_1641/stmt_entry.pdx"));
    out.assert_ok();
    assert!(!out.stderr_contains("B1704"), "{}", out.stderr);
    let obj = out.artifact_bytes();

    let mut offset = 0;
    for (name, want) in expected() {
        let (_, start) = elf::symbol_section_and_addr(&obj, name).unwrap_or_else(|| panic!("no `{name}`"));
        assert_eq!(start, offset, "`{name}` starts at the wrong offset");
        let got = elf::symbol_bytes(&obj, name).unwrap_or_else(|| panic!("`{name}` has no size"));
        assert_eq!(got, want, "`{name}`: {got:02x?}");
        offset += want.len() as u64;
    }
    assert_eq!(elf::text_bytes(&obj).len() as u64, offset, "bytes outside every symbol");
}

/// The PE writer has no linker behind it: it patches branches from the same entry offsets.
#[test]
fn pe_branch_lands_on_the_leading_statement() {
    let scratch = ScratchDir::new("stmt-entry-pe");
    let opts = BuildOpts::new(build_emit("unsafe_stmt_entry_1641/stmt_entry.pdx"))
        .emit(EmitFmt::PeCoff)
        .output(scratch.artifact("out.efi"));
    let out = run_build_with(opts);
    out.assert_ok();
    let text = elf::text_bytes(&out.artifact_bytes());

    let start_of = |func: &str| -> usize {
        expected().iter().take_while(|(name, _)| *name != func).map(|(_, code)| code.len()).sum()
    };
    let jmp = start_of("caller");
    assert_eq!(text[jmp], 0xE9, "{:02x?}", &text[jmp..jmp + 5]);
    let disp = i32::from_le_bytes(text[jmp + 1..jmp + 5].try_into().unwrap());
    let target = i64::try_from(jmp + 5).unwrap() + i64::from(disp);
    assert_eq!(target, i64::try_from(start_of("ms_call_first")).unwrap());
}

/// One defect per function, each after a leading call statement.
#[test]
fn stack_abi_checks_see_the_leading_statement() {
    let out = run_build(build_emit("unsafe_stmt_entry_1641/checked.pdx"));
    out.assert_ok();
    let warned: Vec<(&str, &str)> = out
        .stderr
        .lines()
        .filter_map(|l| {
            let code = l.strip_prefix("warning[")?.split(']').next()?;
            Some((code, l.split('`').nth(1)?))
        })
        .collect();
    for want in [("B1709", "misaligned"), ("B1710", "unbalanced"), ("B1711", "clobbers")] {
        assert!(warned.contains(&want), "missing {want:?}: {}", out.stderr);
    }
    assert_eq!(warned.len(), 3, "{}", out.stderr);
}
