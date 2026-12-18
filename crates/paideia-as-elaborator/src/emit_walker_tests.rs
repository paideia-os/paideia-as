//! Test module for `emit_walker`. Split into topic-focused submodules on 2026-07-08.
//!
//! Previously a single 5976-line file. The split preserves every test verbatim;
//! only the top-level `mod tests { … }` frame was broken into four topical
//! submodules for browse ergonomics. Each file duplicates its own set of `use`
//! statements plus the shared `span()` helper.
//!
//! The explicit `#[path]` attributes are load-bearing: the parent inclusion is
//! itself done via `#[cfg(test)] #[path = "emit_walker_tests.rs"] mod tests;`
//! in `emit_walker.rs`, so Rust's default child-module lookup would search
//! under `emit_walker/`, not `emit_walker_tests/`.

#[path = "emit_walker_tests/setup_and_data.rs"]
mod setup_and_data;

#[path = "emit_walker_tests/layouts_calls.rs"]
mod layouts_calls;

#[path = "emit_walker_tests/scratch_and_ops.rs"]
mod scratch_and_ops;

#[path = "emit_walker_tests/match_nested.rs"]
mod match_nested;

#[path = "emit_walker_tests/scope_guard.rs"]
mod scope_guard;

#[path = "emit_walker_tests/closure_primitives.rs"]
mod closure_primitives;

#[path = "emit_walker_tests/frame_prologue.rs"]
mod frame_prologue;

#[path = "emit_walker_tests/interrupt_handler.rs"]
mod interrupt_handler;

#[path = "emit_walker_tests/sret_call_wiring.rs"]
mod sret_call_wiring;

#[path = "emit_walker_tests/sret_slice_c.rs"]
mod sret_slice_c;

#[path = "emit_walker_tests/sret_slice_d.rs"]
mod sret_slice_d;

// paideia-as#1508 (PAS-DEBT-B2-015): elaborator-side `@endian(be|le)`
// byte-swap insertion on scalar loads/stores.
#[path = "emit_walker_tests/endian_byteswap.rs"]
mod endian_byteswap;

/// A frameless caller with nothing pushed enters at rsp % 16 == 8, so its
/// CALL carries the #1625 pair `sub rsp, 8` … `add rsp, 8`. Assert the pair
/// brackets the sequence and drop it, leaving the shape under test.
fn without_align_pad(
    mut insts: Vec<paideia_as_ir::instruction::Instruction>,
) -> Vec<paideia_as_ir::instruction::Instruction> {
    use paideia_as_ir::instruction::{Mnemonic, Operand};
    let rsp_by_8 = |i: &paideia_as_ir::instruction::Instruction, m: Mnemonic| {
        i.mnemonic == m
            && matches!(i.operands.as_slice(), [Operand::Reg(r), Operand::Imm64(8)] if *r == paideia_as_ir::abi::RSP)
    };
    assert!(
        insts.first().is_some_and(|i| rsp_by_8(i, Mnemonic::Sub)),
        "expected `sub rsp, 8` first: {:?}",
        insts.iter().map(|i| i.mnemonic).collect::<Vec<_>>()
    );
    let release = insts
        .iter()
        .rposition(|i| rsp_by_8(i, Mnemonic::Add))
        .expect("`add rsp, 8` releasing the alignment pad");
    let call = insts.iter().rposition(|i| i.mnemonic == Mnemonic::Call).expect("a CALL");
    assert!(release > call, "pad released before the CALL");
    insts.remove(release);
    insts.remove(0);
    insts
}
