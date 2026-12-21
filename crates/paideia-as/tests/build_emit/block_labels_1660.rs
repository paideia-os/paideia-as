//! paideia-as#1660: a name another unsafe block declares as a label, and no module item shares,
//! is U1610 outside that block; other names stay symbols.

use object::{Object, ObjectSymbol};

use crate::common::fixture::build_emit;
use crate::common::harness::run_build;

#[test]
fn a_jump_to_another_blocks_label_is_u1610() {
    let out = run_build(build_emit("block_labels_1660/foreign_jump.pdx"));
    out.assert_diag("U1610");
    assert!(out.stderr.contains("`out`") && out.stderr.contains("`second`"), "{}", out.stderr);
}

#[test]
fn a_rip_operand_naming_another_blocks_label_is_u1610() {
    let out = run_build(build_emit("block_labels_1660/foreign_rip.pdx"));
    out.assert_diag("U1610");
    assert!(out.stderr.contains("`top`"), "{}", out.stderr);
}

#[test]
fn module_items_qualified_names_and_externs_stay_symbols() {
    let out = run_build(build_emit("block_labels_1660/globals.pdx"));
    out.assert_ok();
    let obj = out.artifact_bytes();
    let file = object::File::parse(&*obj).expect("parse ELF");
    let mut undefined: Vec<String> = file
        .symbols()
        .filter(|s| s.is_undefined())
        .filter_map(|s| s.name().ok().filter(|n| !n.is_empty()).map(str::to_string))
        .collect();
    undefined.sort();
    assert_eq!(undefined, ["far_away", "retry"]);
}
