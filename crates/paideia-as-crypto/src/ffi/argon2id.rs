//! C-ABI thunks over [`crate::kdf::Argon2id`] (RFC 9106).
//!
//! `paideia_crypto_argon2id_derive` allocates its blocks;
//! `paideia_crypto_argon2id_derive_arena` takes them from the caller, sized by
//! `paideia_crypto_argon2id_arena_bytes`. Both read one `#[repr(C)]` `Argon2idParamsC`.
//!
//! Split out of `ffi/mod.rs` per paideia-as#1354 so parallel authoring
//! of the v0.25-v0.32 crypto waves never collides inside the shared
//! module. Behaviour is byte-identical to the pre-split thunk; only the
//! file location changed. Shared error codes (`PDX_CRYPTO_*`) live in
//! `super` and every re-export from `crate::ffi::` continues to name
//! `paideia_crypto_argon2id_derive` at the same path.

// The crate-root `#![deny(unsafe_code)]` lint is lifted here so this
// FFI shim can dereference caller-supplied raw pointers. The `#[unsafe(
// no_mangle)]` attribute on the thunk is a Rust 2024 requirement for
// exported symbols and does not itself unsafe-gate the body.
#![allow(unsafe_code)]

use core::slice;

use crate::kdf::{Argon2Block, Argon2id, Argon2idParams, Kdf, KdfError};

use super::{
    PDX_CRYPTO_ERR_ARENA, PDX_CRYPTO_ERR_INVALID_LENGTH, PDX_CRYPTO_ERR_INVALID_PARAM,
    PDX_CRYPTO_ERR_PRIMITIVE, PDX_CRYPTO_OK,
};

/// C-ABI parameter bundle for [`paideia_crypto_argon2id_derive`].
///
/// A NULL `secret_ptr` (with any `secret_len`) or a NULL `ad_ptr`
/// (with any `ad_len`) is interpreted as "field absent" — this
/// mirrors the `Option<&[u8]>` shape on [`Argon2idParams`].
///
/// The struct is `#[repr(C)]` so its layout is stable across
/// compilation units: the `.pdx` side lays out a matching struct in
/// static data (or on the stack) and hands its address in RDI.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Argon2idParamsC {
    /// Pointer to `password` bytes.
    pub password_ptr: *const u8,
    /// Length of `password`, in bytes.
    pub password_len: usize,
    /// Pointer to `salt` bytes.
    pub salt_ptr: *const u8,
    /// Length of `salt`, in bytes.
    pub salt_len: usize,
    /// Pointer to `secret` bytes, or NULL for "no secret".
    pub secret_ptr: *const u8,
    /// Length of `secret`, in bytes. Ignored when `secret_ptr` is NULL.
    pub secret_len: usize,
    /// Pointer to associated-data bytes, or NULL for "no AD".
    pub ad_ptr: *const u8,
    /// Length of associated data, in bytes. Ignored when `ad_ptr` is NULL.
    pub ad_len: usize,
    /// Memory cost, KiB (RFC 9106 `m`).
    pub m_cost_kib: u32,
    /// Time cost / iterations (RFC 9106 `t`).
    pub t_cost: u32,
    /// Parallelism (RFC 9106 `p`).
    pub p_cost: u32,
    /// Reserved for future use; MUST be zero.
    pub _reserved: u32,
}

/// Derive Argon2id key material into `out_ptr[..out_len]`.
///
/// SysV register mapping (as emitted by `stdlib_lowering::cryptoops`):
///
/// | Register | Meaning                              |
/// |----------|--------------------------------------|
/// | RDI      | `params` — pointer to a valid `Argon2idParamsC` |
/// | RSI      | `out_ptr` — pointer to writable buffer of `out_len` bytes |
/// | RDX      | `out_len` — buffer length in bytes    |
/// | **RAX**  | return code (see `PDX_CRYPTO_*`)     |
///
/// # Safety
///
/// * `params` must point to a live, correctly-initialised
///   [`Argon2idParamsC`] whose pointer fields either satisfy the slice
///   invariants (aligned, valid for reads of the paired length) or are
///   NULL where the field is documented as optional.
/// * `out_ptr` must be non-NULL and valid for writes of `out_len`
///   bytes.
///
/// Returns `PDX_CRYPTO_OK` on success, one of the negative error
/// codes on failure. On failure the output buffer is not written.
///
/// # Panics
///
/// Never panics under valid inputs. UB (not a panic) on precondition
/// violation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn paideia_crypto_argon2id_derive(
    params: *const Argon2idParamsC,
    out_ptr: *mut u8,
    out_len: usize,
) -> i64 {
    if params.is_null() || out_ptr.is_null() {
        return PDX_CRYPTO_ERR_INVALID_PARAM;
    }
    // SAFETY: caller-asserted precondition.
    let p = match unsafe { typed_params(&*params) } {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    // SAFETY: caller-asserted precondition.
    let out = unsafe { slice::from_raw_parts_mut(out_ptr, out_len) };
    status(Argon2id::derive(&p, out))
}

/// [`paideia_crypto_argon2id_derive`] with its blocks in `arena_ptr[..arena_len]` instead
/// of the heap: allocates nothing.
///
/// | Register | Meaning |
/// |----------|---------|
/// | RDI, RSI, RDX | as [`paideia_crypto_argon2id_derive`] |
/// | RCX | `arena_ptr`, [`Argon2idParams::ARENA_ALIGN`]-aligned |
/// | R8  | `arena_len`, at least [`Argon2idParams::arena_bytes`] |
/// | **RAX** | status |
///
/// Once every parameter is valid, a misaligned or short arena is `PDX_CRYPTO_ERR_ARENA`; a NULL
/// one is `PDX_CRYPTO_ERR_INVALID_PARAM`. Every other status is [`paideia_crypto_argon2id_derive`]'s.
/// The thunk writes only the first `arena_bytes` of the arena, and zeroes them before returning.
///
/// # Safety
///
/// [`paideia_crypto_argon2id_derive`]'s preconditions, and `arena_ptr` must be valid for reads
/// and writes of `arena_len` bytes and overlap no other buffer the call reads or writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn paideia_crypto_argon2id_derive_arena(
    params: *const Argon2idParamsC,
    out_ptr: *mut u8,
    out_len: usize,
    arena_ptr: *mut u8,
    arena_len: usize,
) -> i64 {
    if params.is_null() || out_ptr.is_null() || arena_ptr.is_null() {
        return PDX_CRYPTO_ERR_INVALID_PARAM;
    }
    // SAFETY: caller-asserted precondition.
    let p = match unsafe { typed_params(&*params) } {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    // SAFETY: caller-asserted precondition.
    let out = unsafe { slice::from_raw_parts_mut(out_ptr, out_len) };
    // A misaligned arena holds no usable block, since a slice over it would be UB; the
    // size check then refuses it, after the parameters, like a short one.
    let arena: &mut [Argon2Block] = if (arena_ptr as usize).is_multiple_of(Argon2idParams::ARENA_ALIGN) {
        // SAFETY: caller-asserted precondition; aligned, rounded down to whole blocks, and a
        // block is plain `u64`s, valid for any bytes.
        unsafe { slice::from_raw_parts_mut(arena_ptr.cast(), arena_len / size_of::<Argon2Block>()) }
    } else {
        &mut []
    };
    status(Argon2id::derive_in_arena(&p, out, arena))
}

/// [`Argon2idParams::arena_bytes`] for `.pdx` callers: the arena size in bytes, or
/// `PDX_CRYPTO_ERR_INVALID_PARAM` when `m_cost_kib` or `p_cost` is out of range.
/// RDI = `m_cost_kib`, RSI = `p_cost`; both are full registers, so a value past `u32` is refused.
#[unsafe(no_mangle)]
pub extern "C" fn paideia_crypto_argon2id_arena_bytes(m_cost_kib: u64, p_cost: u64) -> i64 {
    let (Ok(m), Ok(p)) = (u32::try_from(m_cost_kib), u32::try_from(p_cost)) else {
        return PDX_CRYPTO_ERR_INVALID_PARAM;
    };
    Argon2idParams::arena_bytes(m, p)
        .and_then(|n| i64::try_from(n).ok())
        .unwrap_or(PDX_CRYPTO_ERR_INVALID_PARAM)
}

/// Borrows the slices `p` names; `Err` is the status for a NULL password or salt.
///
/// # Safety
///
/// `p` must satisfy [`paideia_crypto_argon2id_derive`]'s `params` precondition.
unsafe fn typed_params(p: &Argon2idParamsC) -> Result<Argon2idParams<'_>, i64> {
    if p.password_ptr.is_null() || p.salt_ptr.is_null() {
        return Err(PDX_CRYPTO_ERR_INVALID_PARAM);
    }

    // SAFETY: password/salt/secret/ad pointer + length pairs are the
    // caller's responsibility per the thunk's doc comment.
    let password = unsafe { slice::from_raw_parts(p.password_ptr, p.password_len) };
    let salt = unsafe { slice::from_raw_parts(p.salt_ptr, p.salt_len) };
    let secret = if p.secret_ptr.is_null() {
        None
    } else {
        Some(unsafe { slice::from_raw_parts(p.secret_ptr, p.secret_len) })
    };
    let associated_data = if p.ad_ptr.is_null() {
        None
    } else {
        Some(unsafe { slice::from_raw_parts(p.ad_ptr, p.ad_len) })
    };

    Ok(Argon2idParams {
        password,
        salt,
        secret,
        associated_data,
        m_cost_kib: p.m_cost_kib,
        t_cost: p.t_cost,
        p_cost: p.p_cost,
    })
}

fn status(result: Result<(), KdfError>) -> i64 {
    match result {
        Ok(()) => PDX_CRYPTO_OK,
        Err(KdfError::InvalidParams(_)) => PDX_CRYPTO_ERR_INVALID_PARAM,
        Err(KdfError::InvalidOutputLen(_)) => PDX_CRYPTO_ERR_INVALID_LENGTH,
        Err(KdfError::ArenaTooSmall { .. }) => PDX_CRYPTO_ERR_ARENA,
        Err(KdfError::Primitive(_) | KdfError::OutOfMemory) => PDX_CRYPTO_ERR_PRIMITIVE,
    }
}

#[cfg(test)]
mod tests {
    //! FFI-level Argon2id tests. Re-derive the canonical RFC 9106 §5.3
    //! vector through the extern-C thunk — verifying that the C shim
    //! reproduces the same bytes as the trait-level test in
    //! `kdf::argon2id`, and therefore that the extern-C surface is a
    //! faithful projection of the trait API.

    use super::*;
    use crate::kdf::RFC_9106_ARGON2ID_TAG;
    use alloc::vec;
    use alloc::vec::Vec;
    use core::ptr;

    #[test]
    fn ffi_argon2id_derive_reproduces_rfc_9106_section_5_3() {
        let password = [0x01u8; 32];
        let salt = [0x02u8; 16];
        let secret = [0x03u8; 8];
        let ad = [0x04u8; 12];

        let p = Argon2idParamsC {
            password_ptr: password.as_ptr(),
            password_len: password.len(),
            salt_ptr: salt.as_ptr(),
            salt_len: salt.len(),
            secret_ptr: secret.as_ptr(),
            secret_len: secret.len(),
            ad_ptr: ad.as_ptr(),
            ad_len: ad.len(),
            m_cost_kib: 32,
            t_cost: 3,
            p_cost: 4,
            _reserved: 0,
        };

        let mut out = [0u8; 32];
        let rc = unsafe {
            paideia_crypto_argon2id_derive(&p as *const _, out.as_mut_ptr(), out.len())
        };
        assert_eq!(rc, PDX_CRYPTO_OK);
        assert_eq!(out, RFC_9106_ARGON2ID_TAG);
    }

    #[test]
    fn ffi_argon2id_null_params_returns_invalid_param() {
        let mut out = [0u8; 32];
        let rc = unsafe {
            paideia_crypto_argon2id_derive(core::ptr::null(), out.as_mut_ptr(), out.len())
        };
        assert_eq!(rc, PDX_CRYPTO_ERR_INVALID_PARAM);
    }

    #[test]
    fn ffi_argon2id_short_output_returns_invalid_length() {
        // T < 4 rejected by the trait; the FFI must forward the code.
        let password = [0u8; 8];
        let salt = [0u8; 16];
        let p = Argon2idParamsC {
            password_ptr: password.as_ptr(),
            password_len: password.len(),
            salt_ptr: salt.as_ptr(),
            salt_len: salt.len(),
            secret_ptr: core::ptr::null(),
            secret_len: 0,
            ad_ptr: core::ptr::null(),
            ad_len: 0,
            m_cost_kib: 1 << 16,
            t_cost: 3,
            p_cost: 4,
            _reserved: 0,
        };
        let mut out = [0u8; 3];
        let rc = unsafe {
            paideia_crypto_argon2id_derive(&p as *const _, out.as_mut_ptr(), out.len())
        };
        assert_eq!(rc, PDX_CRYPTO_ERR_INVALID_LENGTH);
    }

    // ---- paideia_crypto_argon2id_derive_arena ----

    static PASSWORD: [u8; 32] = [0x01; 32];
    static SALT: [u8; 16] = [0x02; 16];
    static SECRET: [u8; 8] = [0x03; 8];
    static AD: [u8; 12] = [0x04; 12];
    const BLOCK: usize = size_of::<Argon2Block>();
    /// What a stale arena holds before the call.
    const FILL: u64 = 0xA5A5_A5A5_A5A5_A5A5;

    /// RFC 9106 §5.3 inputs: t = 3, m = 32 KiB, p = 4.
    fn rfc_5_3() -> Argon2idParamsC {
        Argon2idParamsC {
            password_ptr: PASSWORD.as_ptr(),
            password_len: PASSWORD.len(),
            salt_ptr: SALT.as_ptr(),
            salt_len: SALT.len(),
            secret_ptr: SECRET.as_ptr(),
            secret_len: SECRET.len(),
            ad_ptr: AD.as_ptr(),
            ad_len: AD.len(),
            m_cost_kib: 32,
            t_cost: 3,
            p_cost: 4,
            _reserved: 0,
        }
    }

    fn rfc_arena_bytes() -> usize {
        paideia_crypto_argon2id_arena_bytes(32, 4) as usize
    }

    fn filled_arena(blocks: usize) -> Vec<Argon2Block> {
        let mut arena = vec![Argon2Block::new(); blocks];
        arena.iter_mut().for_each(|b| b.as_mut().fill(FILL));
        arena
    }

    fn all(blocks: &[Argon2Block], word: u64) -> bool {
        blocks.iter().all(|b| b.as_ref().iter().all(|&w| w == word))
    }

    fn derive_arena(p: &Argon2idParamsC, out: &mut [u8], arena: *mut u8, arena_len: usize) -> i64 {
        unsafe { paideia_crypto_argon2id_derive_arena(p, out.as_mut_ptr(), out.len(), arena, arena_len) }
    }

    #[test]
    fn ffi_argon2id_derive_arena_reproduces_rfc_9106_section_5_3() {
        let bytes = rfc_arena_bytes();
        let mut arena = vec![Argon2Block::new(); bytes / BLOCK];
        let mut out = [0u8; 32];
        let rc = derive_arena(&rfc_5_3(), &mut out, arena.as_mut_ptr().cast(), bytes);
        assert_eq!(rc, PDX_CRYPTO_OK);
        assert_eq!(out, RFC_9106_ARGON2ID_TAG);
    }

    #[test]
    fn ffi_argon2id_derive_arena_zeroes_what_it_used() {
        let used = rfc_arena_bytes() / BLOCK;
        // A spare block past the required size must be left alone.
        let mut arena = filled_arena(used + 1);
        let mut out = [0u8; 32];
        let rc = derive_arena(&rfc_5_3(), &mut out, arena.as_mut_ptr().cast(), (used + 1) * BLOCK);
        assert_eq!(rc, PDX_CRYPTO_OK);
        assert_eq!(out, RFC_9106_ARGON2ID_TAG);
        assert!(all(&arena[..used], 0), "used blocks not zeroed");
        assert!(all(&arena[used..], FILL), "spare block written");
    }

    #[test]
    fn ffi_argon2id_derive_arena_refuses_short_arena() {
        let bytes = rfc_arena_bytes();
        let mut arena = filled_arena(bytes / BLOCK);
        let mut out = [0u8; 32];
        let rc = derive_arena(&rfc_5_3(), &mut out, arena.as_mut_ptr().cast(), bytes - 1);
        assert_eq!(rc, PDX_CRYPTO_ERR_ARENA);
        assert_eq!(out, [0u8; 32], "out written on refusal");
        assert!(all(&arena, FILL), "arena written on refusal");
    }

    #[test]
    fn ffi_argon2id_derive_arena_refuses_misaligned_arena() {
        let bytes = rfc_arena_bytes();
        let mut arena = filled_arena(bytes / BLOCK + 1);
        let mut out = [0u8; 32];
        let misaligned = unsafe { arena.as_mut_ptr().cast::<u8>().add(8) };
        let rc = derive_arena(&rfc_5_3(), &mut out, misaligned, bytes);
        assert_eq!(rc, PDX_CRYPTO_ERR_ARENA);
        assert_eq!(out, [0u8; 32], "out written on refusal");
        assert!(all(&arena, FILL), "arena written on refusal");
    }

    /// Outside the arena checks, both thunks answer alike, and a refusal writes no block.
    /// Parameters are checked first, so a bad one wins over a misaligned arena.
    #[test]
    fn ffi_argon2id_derive_arena_keeps_heap_thunk_statuses() {
        let bytes = rfc_arena_bytes();
        let mut arena = filled_arena(bytes / BLOCK + 1);
        let ptr = arena.as_mut_ptr().cast::<u8>();
        let misaligned = unsafe { ptr.add(8) };
        let mut out = [0u8; 32];

        assert_eq!(derive_arena(&rfc_5_3(), &mut out, ptr::null_mut(), bytes), PDX_CRYPTO_ERR_INVALID_PARAM);
        let rc = unsafe { paideia_crypto_argon2id_derive_arena(ptr::null(), out.as_mut_ptr(), 32, ptr, bytes) };
        assert_eq!(rc, PDX_CRYPTO_ERR_INVALID_PARAM);

        let bad_memory = Argon2idParamsC { m_cost_kib: 16, ..rfc_5_3() };
        let short_salt = Argon2idParamsC { salt_len: 7, ..rfc_5_3() };
        let no_password = Argon2idParamsC { password_ptr: ptr::null(), ..rfc_5_3() };
        for (p, out_len) in [(bad_memory, 32), (short_salt, 32), (no_password, 32), (rfc_5_3(), 3)] {
            let heap = unsafe { paideia_crypto_argon2id_derive(&p, out.as_mut_ptr(), out_len) };
            assert!(heap < 0);
            assert_eq!(derive_arena(&p, &mut out[..out_len], ptr, bytes), heap);
            assert_eq!(derive_arena(&p, &mut out[..out_len], misaligned, bytes), heap);
        }
        assert!(all(&arena, FILL), "arena written on refusal");
    }

    #[test]
    fn ffi_argon2id_arena_bytes_follows_block_count() {
        assert_eq!(paideia_crypto_argon2id_arena_bytes(65536, 1), 64 << 20);
        assert_eq!(paideia_crypto_argon2id_arena_bytes(32, 4), 32 << 10);
        // m rounds down to whole 4p-block segments.
        assert_eq!(paideia_crypto_argon2id_arena_bytes(35, 1), 32 << 10);
        for (m, p) in [(16, 4), (65536, 0), (1 << 32, 1), (65536, 1 << 32)] {
            assert_eq!(paideia_crypto_argon2id_arena_bytes(m, p), PDX_CRYPTO_ERR_INVALID_PARAM, "m={m} p={p}");
        }
    }
}
