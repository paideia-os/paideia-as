//! Scratch binding save/restore around an MS-ABI call (#1163, #1192, #1625, #1627).
//!
//! `helper_a` leaves its result in RCX, then the MS call to `helper_ms` clobbers it. RCX is
//! saved below the stack area (shadow space) and restored after it is released, so the
//! callee's home slot for RCX cannot overwrite the save.
//!
//! [call helper_a] [push rcx] [sub rsp, 0x28] [arg MOVs] [call helper_ms] [add rsp, 0x28] [pop rcx]

use crate::common::elf::text_bytes;
use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn two_let_with_ms_call_saves_rcx_assembles() {
    let out = run_build(build_emit("two_let_with_ms_call_saves_rcx.pdx"));
    out.assert_ok();

    let bytes = out.artifact_bytes();
    let text = text_bytes(&bytes);

    // The .text should contain CALL (0xe8) instructions and PUSH/POP RCX (0x51/0x59)
    let call_count = text.iter().filter(|&&b| b == 0xe8).count();
    assert!(
        call_count >= 2,
        ".text must contain at least 2 CALL (0xe8) instructions, found {}",
        call_count
    );

    // Find the CALL instructions
    let mut call_offsets = Vec::new();
    for (i, &b) in text.iter().enumerate() {
        if b == 0xe8 {
            call_offsets.push(i);
        }
    }

    // We expect at least helper_a (first call) and helper_ms (second call)
    // Look for a push rcx that comes after the first call and before the second call
    let mut push_between_calls = None;
    let mut pop_after_second_call = None;

    for (i, &b) in text.iter().enumerate() {
        if b == 0x51 && push_between_calls.is_none() {
            // Check if this push comes after first call and before second call
            if !call_offsets.is_empty() && i > call_offsets[0] && (call_offsets.len() < 2 || i < call_offsets[1]) {
                push_between_calls = Some(i);
            }
        }
    }

    let _push_off = push_between_calls.expect(
        "Must find push rcx (0x51) between first and second CALL instructions"
    );

    // Now find pop rcx after the second call
    if call_offsets.len() >= 2 {
        for (i, &b) in text.iter().enumerate() {
            if b == 0x59 && i > call_offsets[1] {
                pop_after_second_call = Some(i);
                break;
            }
        }
    }

    let pop_off = pop_after_second_call.expect(
        "Must find pop rcx (0x59) after second CALL instruction"
    );

    // Find MS postlude pattern (add rsp, 0x28 = 0x48 0x83 0xc4 0x28)
    let ms_postlude_pattern = [0x48u8, 0x83, 0xc4, 0x28];
    let mut ms_postlude_offset = None;
    for i in 0..text.len().saturating_sub(3) {
        if text[i..i + 4] == ms_postlude_pattern {
            ms_postlude_offset = Some(i);
            break;
        }
    }

    let prelude = [0x48u8, 0x83, 0xec, 0x28];
    let prelude_off = text.windows(4).position(|w| w == prelude).expect("sub rsp, 0x28");
    let postlude_off = ms_postlude_offset.expect("add rsp, 0x28");
    assert!(_push_off < prelude_off, "push rcx ({_push_off}) must precede the shadow-space sub ({prelude_off})");
    assert!(
        postlude_off < pop_off,
        "add rsp ({postlude_off}) must precede pop rcx ({pop_off}): the save sits below the shadow space"
    );
}

#[test]
fn two_let_with_ms_call_saves_rcx_ms_call_is_aligned() {
    let out = run_build(build_emit("two_let_with_ms_call_saves_rcx.pdx"));
    out.assert_ok();
    let bytes = out.artifact_bytes();
    let combo = crate::common::elf::symbol_bytes(&bytes, "combo").expect("combo");
    let offsets = crate::common::rsp_walk::call_offsets(&combo);
    assert_eq!(offsets.len(), 2, "helper_a and helper_ms calls");
    for off in offsets {
        assert_eq!((8 + off) % 16, 0, "CALL with {off} bytes pushed: {combo:02x?}");
    }
    let ms_prelude = [0x48u8, 0x83, 0xec, 0x28];
    assert!(combo.windows(4).any(|w| w == ms_prelude), "expected `sub rsp, 40`: {combo:02x?}");
}
