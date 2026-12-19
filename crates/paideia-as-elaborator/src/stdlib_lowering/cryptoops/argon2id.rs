//! Lowering recipe for `Argon2id::derive` — paideia-as#1305.
//!
//! Routes the source-level `Argon2id::derive(params, out, out_len)`
//! call to the extern-C thunk `paideia_crypto_argon2id_derive` in
//! `paideia-as-crypto::ffi::argon2id`. Split out of the monolithic
//! `cryptoops.rs` per paideia-as#1354 so parallel authoring of the
//! v0.25-v0.32 crypto waves never collides inside one file.
//!
//! # Register contract (from `emit_call`'s SysV marshaller)
//!
//! * `Argon2id::derive(params_ptr, out_ptr, out_len) -> i64`
//!   * RDI = `params_ptr` (`*const Argon2idParamsC`)
//!   * RSI = `out_ptr`
//!   * RDX = `out_len`
//!   * RAX = return code (0 OK, negative = error)
//! * `Argon2id::derive_arena(params_ptr, out_ptr, out_len, arena_ptr, arena_len) -> i64`
//!   * as `derive`, plus RCX = `arena_ptr`, R8 = `arena_len`
//! * `Argon2id::arena_bytes(m_cost_kib, p_cost) -> i64`
//!   * RDI, RSI; RAX = bytes, or negative = error
//!
//! The `.pdx` trait declaration lives in
//! `crates/paideia-as-stdlib/pdx/crypto/argon2id.pdx`.

use paideia_as_ir::{IrArena, IrNodeId, instruction::InstrMode};

use super::super::{LoweringRecipe, StdlibLoweringError};
use super::extern_recipe;

/// Extern-C symbol for `Argon2id::derive` — must match the
/// `#[unsafe(no_mangle)]` name in `paideia-as-crypto::ffi::argon2id`.
const SYM_ARGON2ID_DERIVE: &str = "paideia_crypto_argon2id_derive";
/// Extern-C symbol for `Argon2id::derive_arena`.
const SYM_ARGON2ID_DERIVE_ARENA: &str = "paideia_crypto_argon2id_derive_arena";
/// Extern-C symbol for `Argon2id::arena_bytes`.
const SYM_ARGON2ID_ARENA_BYTES: &str = "paideia_crypto_argon2id_arena_bytes";

/// Dispatch an `Argon2id::<method_name>` call to its lowering recipe.
///
/// Returns `None` for unknown methods (caller falls through to normal
/// call emission, which then fails T0553 — deliberate: an unknown
/// crypto method must not silently emit a call to a non-existent
/// symbol).
pub(super) fn try_lower(
    method_name: &str,
    _mode: InstrMode,
    _arg_ids: &[IrNodeId],
    _arena: &IrArena,
) -> Option<Result<LoweringRecipe, StdlibLoweringError>> {
    match method_name {
        "derive" => Some(Ok(extern_recipe(SYM_ARGON2ID_DERIVE))),
        "derive_arena" => Some(Ok(extern_recipe(SYM_ARGON2ID_DERIVE_ARENA))),
        "arena_bytes" => Some(Ok(extern_recipe(SYM_ARGON2ID_ARENA_BYTES))),
        _ => None,
    }
}
