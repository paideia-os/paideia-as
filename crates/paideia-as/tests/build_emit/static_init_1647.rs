//! A module-level `let` gets exact storage or is an error; none disappears from the object.

use object::{Object, ObjectSection, ObjectSymbol};

use crate::common::fixture::{ScratchDir, build_emit};
use crate::common::harness::{BuildOpts, BuildOutcome, run_build, run_build_with};

/// The bytes of data symbol `name`, if the object defines it.
fn storage(out: &BuildOutcome, name: &str) -> Option<Vec<u8>> {
    let bytes = out.artifact_bytes();
    let file = object::File::parse(&*bytes).expect("ELF object");
    let sym = file.symbols().find(|s| s.name() == Ok(name) && s.is_definition())?;
    let section = file.section_by_index(sym.section_index()?).expect("symbol's section");
    let at = sym.address() as usize;
    Some(section.data().expect("section data").get(at..at + sym.size() as usize).expect("in section").to_vec())
}

#[test]
fn constant_expressions_have_exact_bytes() {
    let out = run_build(build_emit("static_init_1647/folded.pdx"));
    out.assert_ok();
    for (name, want) in [
        ("neg", u64::MAX),
        ("inverted", !0xF),
        ("shifted", 1 << 11),
        ("product", 0xC1),
        ("chained", 0x30),
        ("alias", 9),
    ] {
        assert_eq!(storage(&out, name), Some(want.to_le_bytes().to_vec()), "{name}");
    }
    let table: Vec<u8> = [u32::MAX, 0x40, 7, 14].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(storage(&out, "table"), Some(table));
    let mut rec = 0x48u64.to_le_bytes().to_vec();
    rec.extend((-2i32).to_le_bytes());
    rec.extend([0; 4]);
    assert_eq!(storage(&out, "rec"), Some(rec));
    let payload: Vec<u8> = [0u64, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    assert_eq!(storage(&out, "payload"), Some(payload));
    assert_eq!(storage(&out, "nothing"), None, "a unit value has no bytes");
}

#[test]
fn rip_form_is_rejected_with_the_spelling_to_use() {
    let out = run_build(build_emit("static_init_1647/rip_table.pdx"));
    out.assert_diag("error[T0576]");
    assert!(out.stderr_contains("array element 0 (and 1 more) cannot be emitted"), "{}", out.stderr);
    assert!(out.stderr_contains("write `&symbol` for the address"), "{}", out.stderr);
    assert!(out.stderr_contains("rip_table.pdx:6:6"), "{}", out.stderr);
}

const PRELUDE: &str = "
  pub let a : u64 = 1
  pub let mut m : u64 = 2
  let loop_a : u64 = loop_b + 1
  let loop_b : u64 = loop_a + 1
  struct R { x: u64, y: u64 }
  struct N { p: u32, q: u32 }
  enum E { U(u64), P(u64, u64), Z }
  pub let callee : (u64) -> u64 !{} @{} = fn (x: u64) -> x
";

/// Build one `let t` after `PRELUDE` without its cyclic pair, which is an error by itself.
fn probe(scratch: &ScratchDir, binding: &str) -> BuildOutcome {
    let prelude: String = PRELUDE.lines().filter(|l| !l.contains("loop_")).map(|l| format!("{l}\n")).collect();
    let input = scratch.artifact("probe.pdx");
    std::fs::write(&input, format!("module Probe = structure {{{prelude}  {binding}\n}}\n")).expect("write probe");
    run_build_with(BuildOpts::new(input).output(scratch.artifact("probe.o")))
}

#[test]
fn every_initialiser_is_emitted_or_rejected() {
    let forms: [(&str, usize); 7] = [
        ("pub let t : u64 = {}", 8),
        ("let t : u64 = {}", 8),
        ("pub let t : [u64; 1] = [{}]", 8),
        ("pub let t : [u64; 2] = [1, {}]", 16),
        ("pub let t : [u32; 1] = [{}]", 4),
        ("pub let t : R = R { x: 1, y: {} }", 16),
        ("pub let t : N = N { p: 1, q: {} }", 8),
    ];
    let values = [
        "5", "-1", "~5", "true", "a", "a + 1", "1 << 4", "&callee", // emitted wherever they fit
        "&a", "m", "nosuch", "5 as u64", "-8 >> 1", "1 / 0", "1 << 64", "callee(1)", "'c'", "{ 5 }",
        "(rip + a)", "rip + a", "(rip + a + 8)", "(rip + nosuch)", "&a + 8", "E::Z", "E::U(3)", "R { x: 1, y: 2 }",
        "if true { 1 } else { 2 }",
    ];
    let scratch = ScratchDir::new("static-init");
    for (form, size) in forms {
        for value in values {
            let binding = form.replace("{}", value);
            let out = probe(&scratch, &binding);
            if out.status.success() {
                let got = storage(&out, "t").unwrap_or_else(|| panic!("`{binding}` was dropped"));
                // An enum or record value brings its own size to a scalar slot.
                assert!(got.len() == size || value.contains("::") || value.starts_with('R'), "`{binding}`: {got:?}");
            } else {
                assert!(out.stderr_contains("error[T05"), "`{binding}`:\n{}", out.stderr);
            }
        }
    }
}

#[test]
fn unencodable_initialisers_are_named() {
    let scratch = ScratchDir::new("static-init");
    for (binding, code) in [
        ("pub let t : u64 = (rip + a)", "T0582"),
        ("pub let t : u64 = m", "T0582"),
        ("pub let t : u64 = callee(1)", "T0582"),
        ("pub let t : R = R { x: 1, y: (rip + a) }", "T0536"),
        // An 8-byte relocation would spill out of the slot.
        ("pub let t : N = N { p: 1, q: &a }", "T0536"),
        ("pub let t : [u32; 1] = [&a]", "T0576"),
        // Neither payload list fits the one slot the encoder knows; both used to lose bytes.
        ("pub let t : E = E::P(1, 2)", "T0555"),
        ("enum S { V(u64) }\n  pub let t : S = S::V([1, 2])", "T0555"),
    ] {
        probe(&scratch, binding).assert_diag(&format!("error[{code}]"));
    }
}

#[test]
fn constants_defined_by_each_other_are_rejected() {
    let scratch = ScratchDir::new("static-init");
    let input = scratch.artifact("probe.pdx");
    std::fs::write(&input, format!("module Probe = structure {{{PRELUDE}}}\n")).expect("write probe");
    let out = run_build_with(BuildOpts::new(input).output(scratch.artifact("probe.o")));
    out.assert_diag("error[T0582]");
    assert_eq!(out.stderr.matches("error[T0582]").count(), 2, "{}", out.stderr);
}

#[test]
fn each_operator_and_slot_width_folds_to_its_value() {
    let out = run_build(build_emit("static_init_1647/operators.pdx"));
    out.assert_ok();
    for (name, want) in [
        ("sub", 2),
        ("neg", (-5i64) as u64),
        ("not", !5u64),
        ("div", 14),
        ("rem", 2),
        ("shl_top", 1 << 63),
        ("shr", 0x10),
        ("xor", 0b0110),
        // A constant is read at its declared width, so 300 in a `u8` is 44 and `-1` in an `i8` stays -1.
        ("narrow_u8", 44),
        ("narrow_u32", 0xFFFF_FFFF),
        ("narrow_i8", u64::MAX),
        ("after_shadow", 101),
    ] {
        assert_eq!(storage(&out, name), Some(want.to_le_bytes().to_vec()), "{name}");
    }
}

#[test]
fn operands_whose_signed_and_unsigned_readings_differ_are_rejected() {
    let scratch = ScratchDir::new("static-init");
    for value in [
        "1 << 64", "1 << -1", "1 / 0", "1 % 0", "-8 / 2", "-8 % 3", "-8 >> 1", "~0 >> 1", "100 / -2", "1 >> 64",
    ] {
        probe(&scratch, &format!("pub let t : u64 = {value}")).assert_diag("error[T0582]");
    }
}

#[test]
fn a_function_alias_is_rejected() {
    // It had no symbol, so callers of `t` linked to an undefined name.
    probe(&ScratchDir::new("static-init"), "pub let t : (u64) -> u64 !{} @{} = callee").assert_diag("error[T0582]");
}

#[test]
fn a_value_that_does_not_parse_adds_no_t0582() {
    let out = probe(&ScratchDir::new("static-init"), "let t : (u64) -> u8 !{} =\n    handler[e] {\n      op read[_] k -> k(0)\n    }");
    out.assert_diag("error[P0100]");
    assert!(!out.stderr_contains("T0582"), "{}", out.stderr);
}

#[test]
fn a_unit_value_needs_a_unit_slot() {
    let scratch = ScratchDir::new("static-init");
    for ty in ["u64", "[u64; 2]", "R"] {
        probe(&scratch, &format!("pub let t : {ty} = ()")).assert_diag("error[T0582]");
    }
    for binding in ["pub let t : () = ()", "let t = ()"] {
        probe(&scratch, binding).assert_ok();
    }
}
