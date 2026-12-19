//! paideia-as#1633: `mov_b rsi, [rdx]` loaded into dh, leaving rsi at its old
//! value and clobbering rdx. The fixture loads, stores and sets sil/dil/bpl via
//! `mov_b` and returns 100 only if each lands in the right byte and rdx survives.
use super::harness::{run_and_verify, RetTy, RuntimeCase};

#[test]
fn mov_b_reaches_sil_dil_bpl() {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "movb_low_byte_1633.pdx",
        entry: "entry",
        ret_ty: RetTy::I64,
        poison: &[],
        expected: 100,
    });
}
