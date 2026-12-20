//! paideia-as#1625: every compiler-emitted CALL lands with rsp % 16 == 0 when
//! the function was entered by an aligned caller, whatever its arity, callee
//! ABI, frame shape or call kind.

use std::sync::OnceLock;

use crate::common::elf;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;
use crate::common::rsp_walk::call_offsets;

fn object() -> &'static [u8] {
    static OBJ: OnceLock<Vec<u8>> = OnceLock::new();
    OBJ.get_or_init(|| {
        let out = run_build(build_emit("call_align_1625/call_align.pdx"));
        out.assert_ok();
        out.artifact_bytes()
    })
}

/// The return address leaves rsp at 8 (mod 16) on entry.
fn assert_aligned_calls(func: &str) {
    let code = elf::symbol_bytes(object(), func).unwrap_or_else(|| panic!("no `{func}` in .text"));
    let offsets = call_offsets(&code);
    assert!(!offsets.is_empty(), "`{func}` emits no CALL");
    for off in offsets {
        assert_eq!((8 + off) % 16, 0, "`{func}`: CALL with {off} bytes pushed since entry");
    }
}

macro_rules! aligned {
    ($($test:ident => $func:literal),* $(,)?) => {
        $(#[test] fn $test() { assert_aligned_calls($func); })*
    };
}

aligned! {
    direct_call_0_args => "w0",
    direct_call_1_arg => "w1",
    direct_call_2_args => "w2",
    direct_call_3_args => "w3",
    direct_call_4_args => "w4",
    direct_call_5_args => "w5",
    direct_call_6_args => "w6",
    direct_call_7_args => "w7",
    direct_call_8_args => "w8",
    no_frame_call_1_arg => "nf1",
    no_frame_call_3_args => "nf3",
    intrinsic_call_3_args => "t3",
    intrinsic_call_4_args => "t4",
    intrinsic_call_6_args => "t6",
    direct_call_7_args_live_after => "w7_live",
    intrinsic_call_3_args_live_after => "t3_live",
    ms_bridge_call => "bridge_ms",
    ms_bridge_call_no_frame => "bridge_ms_nf",
    sysv_bridge_call_3_args => "bridge_sysv",
    indirect_call => "indirect",
    indirect_call_no_frame => "indirect_nf",
    closure_call => "closure",
}

/// The 3-arg intrinsic wrapper saves RDX, then pads once (#1627: saves go below the pad).
#[test]
fn intrinsic_wrapper_3_args_pads_after_scratch_save() {
    let code = elf::symbol_bytes(object(), "t3_live").expect("t3_live");
    let want = [0x55, 0x48, 0x89, 0xE5, 0x52, 0x48, 0x83, 0xEC, 0x08, 0xE8];
    assert_eq!(&code[..want.len()], &want, "t3 prologue: {code:02x?}");
}

/// #1627: stack-argument stores land above the scratch saves, not on them. `w7_live` keeps
/// all six parameters live across a 7-argument call.
#[test]
fn stack_args_do_not_overwrite_scratch_saves() {
    let code = elf::symbol_bytes(object(), "w7_live").expect("w7_live");
    // push rbp; mov rbp, rsp; push rcx; push rdx; push rsi; push rdi; push r8; push r9;
    // sub rsp, 16; mov qword [rsp], 7
    let want: [u8; 23] = [
        0x55, 0x48, 0x89, 0xE5, 0x51, 0x52, 0x56, 0x57, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xEC, 0x10, 0x48, 0xC7,
        0x04, 0x24, 0x07, 0x00, 0x00,
    ];
    assert_eq!(&code[..want.len()], &want, "w7_live: {code:02x?}");
    // After the call: add rsp, 16; pop r9; pop r8; pop rdi; pop rsi; pop rdx; pop rcx.
    let tail = [0x48, 0x83, 0xC4, 0x10, 0x41, 0x59, 0x41, 0x58, 0x5F, 0x5E, 0x5A, 0x59];
    assert!(code.windows(tail.len()).any(|w| w == tail), "w7_live epilogue: {code:02x?}");
}
