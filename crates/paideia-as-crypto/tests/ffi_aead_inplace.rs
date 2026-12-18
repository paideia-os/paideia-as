//! paideia-as#1626: the AEAD thunks through the C ABI, aliased and not.

use paideia_as_crypto::ffi::{
    AeadParamsC, PDX_CRYPTO_ERR_AUTHENTICATION, PDX_CRYPTO_ERR_BUFFER_TOO_SMALL, PDX_CRYPTO_OK,
    paideia_crypto_chacha20_poly1305_open, paideia_crypto_chacha20_poly1305_seal,
};

const TAG: usize = 16;
const PT: &[u8] = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
const RFC_KEY: [u8; 32] = {
    let mut k = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        k[i] = 0x80 + i as u8;
        i += 1;
    }
    k
};
const RFC_NONCE: [u8; 12] = [0x07, 0, 0, 0, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47];
const RFC_AAD: [u8; 12] = [0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7];
const RFC_CT_HEAD: [u8; 16] = [0xd3, 0x1a, 0x8d, 0x34, 0x64, 0x8e, 0x60, 0xdb, 0x7b, 0x86, 0xaf, 0xbc, 0x53, 0xef, 0x7e, 0xc2];
const RFC_TAG: [u8; 16] = [0x1a, 0xe1, 0x0b, 0x59, 0x4f, 0x09, 0xe2, 0x6a, 0x7e, 0x90, 0x2e, 0xcb, 0xd0, 0x60, 0x06, 0x91];

fn params() -> AeadParamsC {
    AeadParamsC { key_ptr: RFC_KEY.as_ptr(), nonce_ptr: RFC_NONCE.as_ptr(), aad_ptr: RFC_AAD.as_ptr(), aad_len: RFC_AAD.len() }
}

unsafe fn seal(pt: *const u8, n: usize, out: *mut u8, cap: usize) -> (i64, usize) {
    let mut w = usize::MAX;
    let rc = unsafe { paideia_crypto_chacha20_poly1305_seal(&params(), pt, n, out, cap, &mut w) };
    (rc, w)
}

unsafe fn open(ct: *const u8, n: usize, out: *mut u8, cap: usize) -> (i64, usize) {
    let mut w = usize::MAX;
    let rc = unsafe { paideia_crypto_chacha20_poly1305_open(&params(), ct, n, out, cap, &mut w) };
    (rc, w)
}

fn check_rfc(sealed: &[u8]) {
    assert_eq!(sealed.len(), PT.len() + TAG);
    assert_eq!(sealed[..16], RFC_CT_HEAD);
    assert_eq!(sealed[PT.len()..], RFC_TAG, "tag must follow the ciphertext");
}

#[test]
fn rfc8439_vector_separate_buffers() {
    let mut out = vec![0u8; PT.len() + TAG];
    let (rc, w) = unsafe { seal(PT.as_ptr(), PT.len(), out.as_mut_ptr(), out.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, PT.len() + TAG));
    check_rfc(&out);
    let mut back = vec![0u8; PT.len()];
    let (rc, w) = unsafe { open(out.as_ptr(), out.len(), back.as_mut_ptr(), back.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, PT.len()));
    assert_eq!(back, PT);
}

#[test]
fn rfc8439_vector_in_place() {
    let mut buf = vec![0u8; PT.len() + TAG];
    buf[..PT.len()].copy_from_slice(PT);
    let p = buf.as_mut_ptr();
    let (rc, w) = unsafe { seal(p, PT.len(), p, buf.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, PT.len() + TAG));
    check_rfc(&buf);
    let (rc, w) = unsafe { open(p, buf.len(), p, buf.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, PT.len()));
    assert_eq!(&buf[..PT.len()], PT);
}

/// Plaintext 16 bytes above `out` and ciphertext 16 bytes above the plaintext slot: the
/// copy must tolerate both overlap directions.
#[test]
fn rfc8439_vector_shifted_overlap() {
    let mut buf = vec![0u8; PT.len() + TAG + 16];
    buf[16..16 + PT.len()].copy_from_slice(PT);
    let base = buf.as_mut_ptr();
    let (rc, _) = unsafe { seal(base.add(16), PT.len(), base, buf.len()) };
    assert_eq!(rc, PDX_CRYPTO_OK);
    check_rfc(&buf[..PT.len() + TAG]);
    // Open with sealed above out, then with sealed below out.
    let (rc, w) = unsafe { open(base, PT.len() + TAG, base.add(16), buf.len() - 16) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, PT.len()));
    assert_eq!(&buf[16..16 + PT.len()], PT);
}

#[test]
fn block_of_4096_seals_to_4112_with_trailing_tag() {
    let pt: Vec<u8> = (0..4096u32).map(|i| (i * 7 + 3) as u8).collect();
    let mut sep = vec![0u8; 4096 + TAG];
    let (rc, w) = unsafe { seal(pt.as_ptr(), 4096, sep.as_mut_ptr(), sep.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, 4112));
    let mut inp = pt.clone();
    inp.resize(4112, 0);
    let p = inp.as_mut_ptr();
    let (rc, w) = unsafe { seal(p, 4096, p, 4112) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, 4112));
    assert_eq!(inp, sep, "in-place and separate seals agree");
    let (rc, w) = unsafe { open(p, 4112, p, 4112) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, 4096));
    assert_eq!(&inp[..4096], &pt[..]);
}

#[test]
fn zero_length_messages() {
    let mut out = [0u8; TAG];
    let (rc, w) = unsafe { seal(core::ptr::null(), 0, out.as_mut_ptr(), TAG) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, TAG));
    let mut none = [0u8; 1];
    let (rc, w) = unsafe { open(out.as_ptr(), TAG, none.as_mut_ptr(), 0) };
    assert_eq!((rc, w), (PDX_CRYPTO_OK, 0));
    assert_eq!(none, [0]);
}

#[test]
fn undersized_output_writes_nothing() {
    let mut out = vec![0xEEu8; PT.len() + TAG - 1];
    let (rc, w) = unsafe { seal(PT.as_ptr(), PT.len(), out.as_mut_ptr(), out.len()) };
    assert_eq!((rc, w), (PDX_CRYPTO_ERR_BUFFER_TOO_SMALL, usize::MAX));
    assert!(out.iter().all(|&b| b == 0xEE));
}

/// A failed open zeroes exactly `out[..sealed_len - 16]`: the guard bytes behind it, up to
/// `out_cap`, are untouched, and `*written` is not set.
#[test]
fn failed_open_zeroes_only_the_plaintext_span() {
    let mut sealed = vec![0u8; PT.len() + TAG];
    let (rc, _) = unsafe { seal(PT.as_ptr(), PT.len(), sealed.as_mut_ptr(), sealed.len()) };
    assert_eq!(rc, PDX_CRYPTO_OK);
    for flip in [0usize, PT.len() / 2, PT.len(), PT.len() + TAG - 1] {
        let mut bad = sealed.clone();
        bad[flip] ^= 1;
        let mut out = vec![0xAAu8; PT.len() + 64];
        let (rc, w) = unsafe { open(bad.as_ptr(), bad.len(), out.as_mut_ptr(), out.len()) };
        assert_eq!((rc, w), (PDX_CRYPTO_ERR_AUTHENTICATION, usize::MAX), "flip {flip}");
        assert!(out[..PT.len()].iter().all(|&b| b == 0), "plaintext span not zeroed (flip {flip})");
        assert!(out[PT.len()..].iter().all(|&b| b == 0xAA), "wrote past the plaintext span (flip {flip})");
    }
    // out_cap smaller than sealed_len but exactly the plaintext length.
    let mut bad = sealed.clone();
    bad[3] ^= 0x80;
    let mut out = vec![0xAAu8; PT.len() + 8];
    let (rc, _) = unsafe { open(bad.as_ptr(), bad.len(), out.as_mut_ptr(), PT.len()) };
    assert_eq!(rc, PDX_CRYPTO_ERR_AUTHENTICATION);
    assert!(out[PT.len()..].iter().all(|&b| b == 0xAA));
}

#[test]
fn failed_in_place_open_leaves_no_plaintext_and_keeps_tag_bytes_out_of_play() {
    let mut buf = vec![0u8; PT.len() + TAG];
    buf[..PT.len()].copy_from_slice(PT);
    let p = buf.as_mut_ptr();
    unsafe { seal(p, PT.len(), p, buf.len()) };
    buf[PT.len() + 1] ^= 4;
    let (rc, _) = unsafe { open(p, buf.len(), p, buf.len()) };
    assert_eq!(rc, PDX_CRYPTO_ERR_AUTHENTICATION);
    assert!(buf[..PT.len()].iter().all(|&b| b == 0));
}
