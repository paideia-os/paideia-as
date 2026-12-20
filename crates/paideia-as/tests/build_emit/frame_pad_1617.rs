//! paideia-as#1617: a call lowered inside an unsafe body pads from the rsp depth
//! the hand-written asm holds there, so B1709 no longer fires on it. Calls that
//! were already aligned keep their bytes.

use std::sync::OnceLock;

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;
use crate::common::rsp_walk::call_offsets;

/// (stderr, object bytes)
fn build() -> &'static (String, Vec<u8>) {
    static OUT: OnceLock<(String, Vec<u8>)> = OnceLock::new();
    OUT.get_or_init(|| {
        let out = run_build(build_emit("frame_pad_1617/frame_pad.pdx"));
        out.assert_ok();
        (out.stderr.clone(), out.artifact_bytes())
    })
}

fn code(func: &str) -> Vec<u8> {
    elf::symbol_bytes(&build().1, func).unwrap_or_else(|| panic!("no `{func}` in .text"))
}

/// Each function warned B1709 before the fix; `plain_in_loop` reaches its call through a back edge.
#[test]
fn unsafe_body_calls_no_longer_warn_b1709() {
    let stderr = &build().0;
    for f in ["ms_after_frame", "sysv_after_push", "plain_after_two_pushes", "plain_in_loop", "ms_compensated"] {
        let warned = stderr.lines().any(|l| l.contains("warning[B1709]") && l.contains(&format!("`{f}`")));
        assert!(!warned, "{f}: {stderr}");
    }
}

/// The return address leaves rsp at 8 (mod 16) on entry.
#[test]
fn straight_line_calls_are_aligned() {
    for f in ["ms_after_frame", "sysv_after_push", "plain_after_two_pushes", "ms_compensated"] {
        let code = code(f);
        let offsets = call_offsets(&code);
        assert_eq!(offsets.len(), 1, "{f}: {code:02x?}");
        assert_eq!((8 + offsets[0]) % 16, 0, "{f}: CALL with {} bytes pushed: {code:02x?}", offsets[0]);
    }
}

/// `push rbp; mov rbp, rsp` then the MS bridge: the shadow space alone keeps the parity.
#[test]
fn ms_after_author_frame_drops_the_entry_parity_pad() {
    let code = code("ms_after_frame");
    // push r15; push r14; sub rsp, 32
    let want = [0x41, 0x57, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x20];
    assert!(code.windows(want.len()).any(|w| w == want), "{code:02x?}");
}

/// No double correction: asm that already padded for the old bump keeps `sub rsp, 40`.
#[test]
fn compensated_ms_call_keeps_its_bump() {
    let code = code("ms_compensated");
    let want = [0x53, 0x48, 0x83, 0xEC, 0x08, 0x41, 0x57, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x28];
    assert_eq!(&code[..want.len()], &want, "{code:02x?}");
}
