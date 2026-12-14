//! Differential test: every narrow (8/16/32-bit) ALU form paideia-as accepts
//! must encode byte-for-byte as GNU `as --64` encodes it. Skips when `as` is absent.

use std::path::Path;
use std::process::Command;

use crate::common::elf::text_bytes;
use crate::common::fixture::ScratchDir;
use crate::common::harness::run_build;

const R32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d",
    "r15d",
];
const R16: [&str; 16] = [
    "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w",
];
/// Low bytes; every pair is encodable.
const R8: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
];
/// High bytes pair only with each other and al..bl.
const R8_HIGH: [&str; 4] = ["ah", "ch", "dh", "bh"];
const R8_LEGACY: [&str; 4] = ["al", "cl", "dl", "bl"];

const MEMS: [&str; 12] = [
    "[rbx]",
    "[rbp]",
    "[rsp]",
    "[r12]",
    "[r13]",
    "[rbx + 8]",
    "[rbx - 128]",
    "[r9 + 1024]",
    "[rax + rcx*4 + 8]",
    "[r8 + r9*8 - 4]",
    "[rsp + rbp*2]",
    "[r13 + r12*1]",
];

const IMMS: [i64; 18] = [
    0, 1, 127, 128, -128, -129, -1, 255, 256, 0x7FFF, 0x8000, 0xFFFF, -32768, -32769, 0x7FFF_FFFF, 0x8000_0000,
    0xFFFF_FFFF, i32::MIN as i64,
];

fn fits(imm: i64, bits: u32) -> bool {
    let lo = -(1i64 << (bits - 1));
    let hi = (1i64 << bits) - 1;
    (lo..=hi).contains(&imm)
}

fn banks() -> Vec<(u32, Vec<&'static str>)> {
    let mut r8: Vec<&str> = R8.to_vec();
    r8.extend(R8_HIGH);
    vec![(32, R32.to_vec()), (16, R16.to_vec()), (8, r8)]
}

/// The pairs of 8-bit registers one instruction can name.
fn pair_ok(bits: u32, a: &str, b: &str) -> bool {
    let high = |r: &str| R8_HIGH.contains(&r);
    let legacy = |r: &str| high(r) || R8_LEGACY.contains(&r);
    bits != 8 || !(high(a) || high(b)) || (legacy(a) && legacy(b))
}

/// Every narrow form the encoder enables, as Intel-syntax lines.
fn table() -> Vec<String> {
    let mut t = Vec::new();
    for (bits, regs) in banks() {
        let high = |r: &str| bits == 8 && R8_HIGH.contains(&r);
        for op in ["add", "sub", "and", "or", "xor", "test"] {
            for d in &regs {
                for s in &regs {
                    // `xor r32, r32` keeps its REX.W bytes (zero idiom), see narrow_reg_1605.
                    if pair_ok(bits, d, s) && !(op == "xor" && bits == 32 && d == s) {
                        t.push(format!("{op} {d}, {s}"));
                    }
                }
                for imm in IMMS.iter().filter(|i| fits(**i, bits)) {
                    t.push(format!("{op} {d}, {imm}"));
                }
            }
            for r in &regs {
                for m in MEMS.iter().filter(|m| !(high(r) && mem_needs_rex(m))) {
                    t.push(format!("{op} {r}, {m}"));
                    t.push(format!("{op} {m}, {r}"));
                }
            }
        }
        if bits != 8 {
            for (i, d) in regs.iter().enumerate() {
                for s in &regs {
                    t.push(format!("imul {d}, {s}"));
                }
                for imm in IMMS.iter().filter(|i| fits(**i, bits)) {
                    t.push(format!("imul {d}, {imm}"));
                    t.push(format!("imul {d}, {}, {imm}", regs[(i * 7 + 3) % regs.len()]));
                }
                for m in MEMS {
                    t.push(format!("imul {d}, {m}"));
                    t.push(format!("imul {d}, {m}, 300"));
                    t.push(format!("imul {d}, {m}, -2"));
                }
            }
        }
        for d in &regs {
            for op in ["inc", "dec", "not"] {
                t.push(format!("{op} {d}"));
            }
            for op in ["shl", "shr", "sar"] {
                for c in [0, 1, 2, 7, 31, 255] {
                    t.push(format!("{op} {d}, {c}"));
                }
                t.push(format!("{op} {d}, cl"));
            }
        }
    }
    // r8w..r15w through the pre-existing sized mov/cmp encoders.
    for r in &R16[8..] {
        t.extend([
            format!("mov {r}, 300"),
            format!("mov {r}, [rbx + 8]"),
            format!("mov [r12], {r}"),
            format!("cmp {r}, 300"),
            format!("cmp {r}, 5"),
            format!("cmp {r}, dx"),
        ]);
    }
    t
}

fn mem_needs_rex(m: &str) -> bool {
    m.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| matches!(w, "r8" | "r9" | "r10" | "r11" | "r12" | "r13" | "r14" | "r15"))
}

fn gas(dir: &Path, lines: &[String]) -> Option<Vec<u8>> {
    let src = dir.join("gas.s");
    let obj = dir.join("gas.o");
    std::fs::write(&src, format!(".intel_syntax noprefix\n{}\n", lines.join("\n"))).ok()?;
    let ok = Command::new("as").arg("--64").arg(&src).arg("-o").arg(&obj).status().ok()?.success();
    assert!(ok, "GNU as rejected a table line; first lines: {:?}", &lines[..lines.len().min(3)]);
    Some(text_bytes(&std::fs::read(obj).ok()?))
}

fn pdx(dir: &Path, lines: &[String]) -> Vec<u8> {
    let src = dir.join("narrow_alu.pdx");
    let body: String = lines.iter().map(|l| format!("        {l};\n")).collect();
    std::fs::write(
        &src,
        format!(
            "module NarrowAlu = structure {{\n  pub let f : () -> u64 !{{}} @{{}} =\n    fn () -> unsafe {{\n      \
             effects: {{}}, capabilities: {{}},\n      justification: \"differential table\",\n      block: {{\n\
             {body}        ret\n      }}\n    }}\n}}\n"
        ),
    )
    .expect("write pdx");
    let out = run_build(&src);
    out.assert_ok();
    let mut text = text_bytes(&out.artifact_bytes());
    assert_eq!(text.pop(), Some(0xC3), "function must end in ret");
    text
}

#[test]
fn narrow_alu_matches_gnu_as() {
    let scratch = ScratchDir::new("narrow-alu-gas");
    let lines = table();
    let Some(want) = gas(scratch.path(), &lines) else {
        eprintln!("skipping: GNU as unavailable");
        return;
    };
    let got = pdx(scratch.path(), &lines);
    if got == want {
        eprintln!("narrow ALU differential: {} instructions, {} bytes", lines.len(), want.len());
        return;
    }
    // Walk GAS's per-line encodings to name the first divergent instruction.
    let mut at = 0;
    for line in &lines {
        let one = gas(scratch.path(), std::slice::from_ref(line)).expect("as");
        let end = (at + one.len()).min(got.len());
        assert_eq!(got[at..end], one[..], "`{line}` at byte {at}: paideia-as {:02X?}, GNU as {one:02X?}", &got[at..end]);
        at += one.len();
    }
    panic!("streams differ in length: paideia-as {} bytes, GNU as {}", got.len(), want.len());
}
