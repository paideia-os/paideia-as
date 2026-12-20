//! #1652: another function's `lea; ret` replaced two of `sel`'s instructions, so `sel(1, 6)` was 2.
use super::harness::{RetTy, RuntimeCase, run_and_verify};

#[test]
fn unsafe_function_keeps_its_instructions() {
    run_and_verify(&RuntimeCase {
        fixture_pdx: "derived_ids_1652.pdx",
        entry: "entry",
        ret_ty: RetTy::I64,
        poison: &[],
        expected: 6,
    });
}
