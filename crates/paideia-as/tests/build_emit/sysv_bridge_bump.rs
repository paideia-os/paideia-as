//! #1195 / #1625: a paideia→SysV bridge call lands aligned for any count of
//! live scratch saves. `f` is framed, so `push rbp` plus the two bridge pushes
//! are already even: only an odd scratch count needs `sub rsp, 8`.

use crate::common::elf::symbol_bytes;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;
use crate::common::rsp_walk::call_offsets;

const SUB_RSP_8: [u8; 4] = [0x48, 0x83, 0xEC, 0x08];

/// `f`'s code, after asserting every CALL in it is aligned.
fn aligned_f(fixture: &str) -> Vec<u8> {
    let out = run_build(build_emit(fixture));
    out.assert_ok();
    let f = symbol_bytes(&out.artifact_bytes(), "f").expect("symbol 'f'");
    for off in call_offsets(&f) {
        assert_eq!((8 + off) % 16, 0, "{fixture}: CALL with {off} bytes pushed: {f:02x?}");
    }
    f
}

#[test]
fn n0_case_needs_no_pad() {
    let f = aligned_f("sysv_bridge_bump_zero.pdx");
    assert!(!f.windows(4).any(|w| w == SUB_RSP_8), "N=0: no pad expected: {f:02x?}");
}

#[test]
fn n1_case_pads_by_8() {
    let f = aligned_f("sysv_bridge_bump_one.pdx");
    assert!(f.windows(4).any(|w| w == SUB_RSP_8), "N=1: `sub rsp, 8` expected: {f:02x?}");
}

#[test]
fn n2_case_is_aligned() {
    aligned_f("sysv_bridge_bump_two.pdx");
}
