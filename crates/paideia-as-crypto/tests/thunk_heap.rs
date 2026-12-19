//! paideia-as#1626: the FFI thunks must not grow the satellite runtime's
//! bump pool, which the kernel links too. The test allocator below shadows
//! that pool's cursor (bump, top-only free, 4 MiB cap) over `System`, so a
//! thunk that grows the cursor here grows the pool there.
//!
//! `harness = false`: libtest's own threads would allocate into the shadow.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use paideia_as_crypto::Argon2Block;
use paideia_as_crypto::ffi::{
    AeadParamsC, Argon2idParamsC, HKDF_MODE_EXTRACT_AND_EXPAND, HkdfParamsC, PDX_CRYPTO_ERR_AUTHENTICATION,
    PDX_CRYPTO_ERR_PRIMITIVE, PDX_CRYPTO_OK, PDX_ML_KEM_768_CT_LEN, PDX_ML_KEM_768_DK_LEN, PDX_ML_KEM_768_EK_LEN,
    PDX_ML_KEM_768_SS_LEN, paideia_crypto_argon2id_arena_bytes, paideia_crypto_argon2id_derive,
    paideia_crypto_argon2id_derive_arena, paideia_crypto_chacha20_poly1305_open, paideia_crypto_chacha20_poly1305_seal,
    paideia_crypto_hkdf_sha256, paideia_crypto_ml_kem_768_decaps, paideia_crypto_ml_kem_768_encaps,
    paideia_crypto_ml_kem_768_keygen,
};

unsafe extern "C" {
    fn paideia_crypto_blake3_hash_keyed(key: *const u8, data: *const u8, len: usize, out: *mut u8) -> i64;
    fn paideia_crypto_blake3_derive_key(
        ctx: *const u8,
        ctx_len: usize,
        km: *const u8,
        km_len: usize,
        out: *mut u8,
    ) -> i64;
}

/// `paideia-satellite-runtime`'s `BUMP_POOL_BYTES`.
const POOL_BYTES: usize = 4 * 1024 * 1024;
const BLOCK: usize = 4096;
const TAG: usize = 16;
/// Twice the calls the old per-seal `Vec` needed to exhaust the pool.
const AEAD_ROUNDS: usize = 2 * POOL_BYTES / (BLOCK + TAG);

#[derive(Clone, Copy)]
struct Shadow {
    ptr: usize,
    start: usize,
    end: usize,
}

struct State {
    cursor: usize,
    allocs: usize,
    live: [Shadow; 64],
    depth: usize,
}

struct ShadowPool {
    armed: AtomicBool,
    state: UnsafeCell<State>,
}

// SAFETY: armed only on the single test thread.
unsafe impl Sync for ShadowPool {}

#[global_allocator]
static POOL: ShadowPool = ShadowPool {
    armed: AtomicBool::new(false),
    state: UnsafeCell::new(State {
        cursor: 0,
        allocs: 0,
        live: [Shadow { ptr: 0, start: 0, end: 0 }; 64],
        depth: 0,
    }),
};

unsafe impl GlobalAlloc for ShadowPool {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !self.armed.load(Ordering::Relaxed) {
            return unsafe { System.alloc(layout) };
        }
        let s = unsafe { &mut *self.state.get() };
        let start = s.cursor.next_multiple_of(layout.align());
        let end = start + layout.size();
        if end > POOL_BYTES {
            return ptr::null_mut();
        }
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            assert!(s.depth < s.live.len(), "shadow stack full");
            s.live[s.depth] = Shadow { ptr: p as usize, start, end };
            s.depth += 1;
            s.cursor = end;
            s.allocs += 1;
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let s = unsafe { &mut *self.state.get() };
        if let Some(i) = s.live[..s.depth].iter().rposition(|b| b.ptr == p as usize) {
            // Mirrors the runtime: only a block ending at the cursor is reclaimed.
            if s.live[i].end == s.cursor {
                s.cursor = s.live[i].start;
            }
            s.live.copy_within(i + 1..s.depth, i);
            s.depth -= 1;
        }
        unsafe { System.dealloc(p, layout) };
    }
}

fn arm() -> (usize, usize) {
    POOL.armed.store(true, Ordering::Relaxed);
    let s = unsafe { &*POOL.state.get() };
    (s.cursor, s.allocs)
}

fn disarm() -> (usize, usize) {
    POOL.armed.store(false, Ordering::Relaxed);
    let s = unsafe { &*POOL.state.get() };
    (s.cursor, s.allocs)
}

const KEY: [u8; 32] = [0x42; 32];
const AAD: [u8; 24] = [0x17; 24];

fn aead_params(nonce: &[u8; 12]) -> AeadParamsC {
    AeadParamsC { key_ptr: KEY.as_ptr(), nonce_ptr: nonce.as_ptr(), aad_ptr: AAD.as_ptr(), aad_len: AAD.len() }
}

fn seal(nonce: &[u8; 12], pt: *const u8, pt_len: usize, out: *mut u8, cap: usize) -> (i64, usize) {
    let mut written = 0;
    let rc = unsafe { paideia_crypto_chacha20_poly1305_seal(&aead_params(nonce), pt, pt_len, out, cap, &mut written) };
    (rc, written)
}

fn open(nonce: &[u8; 12], ct: *const u8, ct_len: usize, out: *mut u8, cap: usize) -> (i64, usize) {
    let mut written = 0;
    let rc = unsafe { paideia_crypto_chacha20_poly1305_open(&aead_params(nonce), ct, ct_len, out, cap, &mut written) };
    (rc, written)
}

fn nonce_for(i: usize) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[..8].copy_from_slice(&(i as u64).to_le_bytes());
    n
}

/// The kernel's per-block path: seal, open, re-key, many times over.
fn aead_hkdf_blake3_kem_allocate_nothing() {
    let mut pt = vec![0u8; BLOCK];
    let mut sealed = vec![0u8; BLOCK + TAG];
    let mut back = vec![0u8; BLOCK];
    let mut k_blk = [0u8; 32];
    let mut mac = [0u8; 32];
    let (mut ek, mut dk) = (vec![0u8; PDX_ML_KEM_768_EK_LEN], vec![0u8; PDX_ML_KEM_768_DK_LEN]);
    let mut ct = vec![0u8; PDX_ML_KEM_768_CT_LEN];
    let (mut ss_a, mut ss_b) = ([0u8; PDX_ML_KEM_768_SS_LEN], [0u8; PDX_ML_KEM_768_SS_LEN]);
    let seed = [7u8; 32];
    assert_eq!(
        unsafe { paideia_crypto_ml_kem_768_keygen(seed.as_ptr(), seed.as_ptr(), ek.as_mut_ptr(), dk.as_mut_ptr()) },
        PDX_CRYPTO_OK
    );

    let (cursor0, allocs0) = arm();
    for i in 0..AEAD_ROUNDS {
        pt.iter_mut().enumerate().for_each(|(j, b)| *b = (i ^ j) as u8);
        let nonce = nonce_for(i);
        let (rc, n) = seal(&nonce, pt.as_ptr(), BLOCK, sealed.as_mut_ptr(), sealed.len());
        assert_eq!((rc, n), (PDX_CRYPTO_OK, BLOCK + TAG));
        let (rc, n) = open(&nonce, sealed.as_ptr(), BLOCK + TAG, back.as_mut_ptr(), back.len());
        assert_eq!((rc, n), (PDX_CRYPTO_OK, BLOCK));
        assert!(back == pt, "round {i}: open did not invert seal");

        // In place: plaintext and ciphertext share one buffer.
        sealed[..BLOCK].copy_from_slice(&pt);
        let (rc, _) = seal(&nonce, sealed.as_ptr(), BLOCK, sealed.as_mut_ptr(), sealed.len());
        assert_eq!(rc, PDX_CRYPTO_OK);
        let (rc, _) = open(&nonce, sealed.as_ptr(), BLOCK + TAG, sealed.as_mut_ptr(), sealed.len());
        assert_eq!(rc, PDX_CRYPTO_OK);
        assert!(sealed[..BLOCK] == pt[..], "round {i}: in-place round trip");

        let epoch = (i as u64).to_le_bytes();
        let hp = HkdfParamsC {
            salt_ptr: nonce.as_ptr(),
            salt_len: nonce.len(),
            ikm_ptr: KEY.as_ptr(),
            ikm_len: KEY.len(),
            info_ptr: epoch.as_ptr(),
            info_len: epoch.len(),
        };
        let rc = unsafe { paideia_crypto_hkdf_sha256(&hp, HKDF_MODE_EXTRACT_AND_EXPAND, k_blk.as_mut_ptr(), 32) };
        assert_eq!(rc, PDX_CRYPTO_OK);
        let ctx = b"paideia thunk_heap";
        unsafe {
            assert_eq!(paideia_crypto_blake3_hash_keyed(KEY.as_ptr(), pt.as_ptr(), BLOCK, mac.as_mut_ptr()), 0);
            assert_eq!(paideia_crypto_blake3_derive_key(ctx.as_ptr(), ctx.len(), KEY.as_ptr(), 32, mac.as_mut_ptr()), 0);
        }
        if i % 64 == 0 {
            let seed_m = [i as u8; 32];
            unsafe {
                assert_eq!(paideia_crypto_ml_kem_768_encaps(ek.as_ptr(), seed_m.as_ptr(), ct.as_mut_ptr(), ss_a.as_mut_ptr()), PDX_CRYPTO_OK);
                assert_eq!(paideia_crypto_ml_kem_768_decaps(dk.as_ptr(), ct.as_ptr(), ss_b.as_mut_ptr()), PDX_CRYPTO_OK);
            }
            assert_eq!(ss_a, ss_b);
        }
    }
    let (cursor1, allocs1) = disarm();
    assert_eq!(allocs1 - allocs0, 0, "thunks allocated over {AEAD_ROUNDS} rounds");
    assert_eq!(cursor1, cursor0, "pool cursor grew");
    println!("ok: {AEAD_ROUNDS} seal/open/hkdf/blake3 rounds, 0 allocations");
}

/// A failed open must not hand back unauthenticated plaintext, in place or not.
fn failed_open_zeroes_output() {
    let nonce = nonce_for(9);
    let pt = [0x5Au8; 64];
    let mut sealed = [0u8; 64 + TAG];
    assert_eq!(seal(&nonce, pt.as_ptr(), 64, sealed.as_mut_ptr(), sealed.len()).0, PDX_CRYPTO_OK);
    sealed[64] ^= 1; // corrupt the tag

    let mut out = [0xAAu8; 64];
    let (rc, written) = open(&nonce, sealed.as_ptr(), sealed.len(), out.as_mut_ptr(), out.len());
    assert_eq!((rc, written), (PDX_CRYPTO_ERR_AUTHENTICATION, 0));
    assert_eq!(out, [0u8; 64], "failed open left bytes in out");

    let (rc, _) = open(&nonce, sealed.as_ptr(), sealed.len(), sealed.as_mut_ptr(), sealed.len());
    assert_eq!(rc, PDX_CRYPTO_ERR_AUTHENTICATION);
    assert_eq!(&sealed[..64], &[0u8; 64][..], "failed in-place open left ciphertext in out");
    println!("ok: failed open zeroes out_ptr");
}

static PW: &[u8] = b"correct horse";
static SALT: [u8; 16] = [3; 16];

fn argon2_params(m_cost_kib: u32) -> Argon2idParamsC {
    Argon2idParamsC {
        password_ptr: PW.as_ptr(),
        password_len: PW.len(),
        salt_ptr: SALT.as_ptr(),
        salt_len: SALT.len(),
        secret_ptr: ptr::null(),
        secret_len: 0,
        ad_ptr: ptr::null(),
        ad_len: 0,
        m_cost_kib,
        t_cost: 1,
        p_cost: 1,
        _reserved: 0,
    }
}

fn argon2(m_cost_kib: u32, out: &mut [u8; 32]) -> i64 {
    unsafe { paideia_crypto_argon2id_derive(&argon2_params(m_cost_kib), out.as_mut_ptr(), out.len()) }
}

/// Argon2id needs working memory; it must give all of it back.
fn argon2_returns_its_memory() {
    const M_KIB: u32 = 1024;
    let calls = 2 * POOL_BYTES / (M_KIB as usize * 1024);
    let (mut first, mut out) = ([0u8; 32], [0u8; 32]);
    let (cursor0, allocs0) = arm();
    for i in 0..calls {
        assert_eq!(argon2(M_KIB, &mut out), PDX_CRYPTO_OK, "call {i}");
        if i == 0 {
            first = out;
        }
        assert_eq!(out, first, "call {i}: derivation not deterministic");
    }
    let (cursor1, allocs1) = disarm();
    assert_eq!(cursor1, cursor0, "pool cursor grew across {calls} Argon2id calls");
    assert_eq!(allocs1 - allocs0, calls, "expected one working-memory allocation per call");

    // More memory than the pool holds: an error code, not an abort.
    arm();
    let rc = argon2(8 * 1024, &mut out);
    disarm();
    assert_eq!(rc, PDX_CRYPTO_ERR_PRIMITIVE);
    println!("ok: {calls} Argon2id calls at {M_KIB} KiB, pool cursor unchanged; oversized m_cost refused");
}

/// keyd's path: an arena twice the pool's size, and not one allocation.
fn argon2_arena_allocates_nothing() {
    const M_KIB: u32 = 8 * 1024;
    let bytes = paideia_crypto_argon2id_arena_bytes(M_KIB.into(), 1);
    assert_eq!(bytes, i64::from(M_KIB) * 1024);
    let bytes = bytes as usize;
    let mut arena = vec![Argon2Block::new(); bytes / size_of::<Argon2Block>()];
    let (mut heap_out, mut out) = ([0u8; 32], [0u8; 32]);
    assert_eq!(argon2(M_KIB, &mut heap_out), PDX_CRYPTO_OK, "unarmed heap reference");

    let p = argon2_params(M_KIB);
    let (cursor0, allocs0) = arm();
    let rc = unsafe {
        paideia_crypto_argon2id_derive_arena(&p, out.as_mut_ptr(), out.len(), arena.as_mut_ptr().cast(), bytes)
    };
    let (cursor1, allocs1) = disarm();
    assert_eq!(rc, PDX_CRYPTO_OK);
    assert_eq!(out, heap_out, "arena and heap thunks disagree");
    assert_eq!((allocs1 - allocs0, cursor1), (0, cursor0), "arena thunk allocated");
    assert!(arena.iter().all(|b| b.as_ref().iter().all(|&w| w == 0)), "arena not zeroed");
    println!("ok: {M_KIB} KiB Argon2id in a caller arena, 0 allocations, arena zeroed");
}

fn main() {
    aead_hkdf_blake3_kem_allocate_nothing();
    failed_open_zeroes_output();
    argon2_returns_its_memory();
    argon2_arena_allocates_nothing();
}
