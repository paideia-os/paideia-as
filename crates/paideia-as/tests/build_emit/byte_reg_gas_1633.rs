//! paideia-as#1633: `mov_b rsi, [rdx]` encoded `mov dh, [rdx]`. Every form with a
//! byte register operand (mov, cmp, setcc, movzx/movsx), every byte register, and
//! `mov_b`/`mov_w`/`mov_d`/`mov_q` over every GPR spelling encode as GNU `as --64`
//! does. ah..bh with a REX operand is B1705. Skips when `as` is absent.

use std::path::Path;
use std::process::Command;

use crate::common::elf::text_bytes;
use crate::common::fixture::ScratchDir;
use crate::common::harness::run_build;

const R64: [&str; 16] =
    ["rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15"];
const R32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d",
    "r15d",
];
const R16: [&str; 16] = [
    "ax", "cx", "dx", "bx", "sp", "bp", "si", "di", "r8w", "r9w", "r10w", "r11w", "r12w", "r13w", "r14w", "r15w",
];
/// The low byte of each GPR, by the same index.
const R8: [&str; 16] = [
    "al", "cl", "dl", "bl", "spl", "bpl", "sil", "dil", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
];
const HIGH: [&str; 4] = ["ah", "ch", "dh", "bh"];

const MEMS: [&str; 7] =
    ["[rdx]", "[rbp + 8]", "[rsp - 4]", "[rax + rcx*4 + 8]", "[rip - 0x40]", "[r12]", "[r9 + r10*2 - 1]"];

/// Whether an operand names r8..r15 (any width) or spl..dil, so its instruction carries a REX.
fn needs_rex(operand: &str) -> bool {
    operand
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| [&R64[8..], &R32[8..], &R16[8..], &R8[4..]].iter().any(|bank| bank.contains(&w)))
}

/// (paideia-as line, GNU as line) pairs.
fn table() -> Vec<(String, String)> {
    let mut t = Vec::new();
    let mut same = |l: String| t.push((l.clone(), l));
    let bytes: Vec<&str> = R8.iter().chain(&HIGH).copied().collect();
    for r in &bytes {
        let high = HIGH.contains(r);
        let pair_ok = |s: &str| !high || !needs_rex(s);
        for m in MEMS.iter().filter(|m| pair_ok(m)) {
            for l in [format!("mov {r}, {m}"), format!("mov {m}, {r}"), format!("cmp {r}, {m}"), format!("cmp {m}, {r}")] {
                same(l);
            }
        }
        for s in bytes.iter().filter(|s| pair_ok(s) && (!HIGH.contains(s) || !needs_rex(r))) {
            same(format!("mov {r}, {s}"));
            same(format!("cmp {r}, {s}"));
        }
        for l in [format!("mov {r}, 0x5A"), format!("cmp {r}, 0x5A"), format!("cmp {r}, -1"), format!("sete {r}")] {
            same(l);
        }
        if !high {
            same(format!("movzx rax, {r}"));
            same(format!("movzx r9, {r}"));
            same(format!("movsx rax, {r}"));
        }
    }
    // Sized moves name a GPR by any spelling; mov_b means its low byte.
    for (suffix, regs, gas) in [("b", R64, R8), ("b", R32, R8), ("b", R16, R8), ("w", R16, R16), ("d", R32, R32), ("q", R64, R64)] {
        for (r, g) in regs.iter().zip(gas) {
            for m in ["[rdx]", "[rbp + 8]", "[r12 + rcx*2 + 3]", "[rax + r9*8]", "[rip - 0x40]"] {
                t.push((format!("mov_{suffix} {r}, {m}"), format!("mov {g}, {m}")));
                t.push((format!("mov_{suffix} {m}, {r}"), format!("mov {m}, {g}")));
            }
            let partner = gas[2];
            t.push((format!("mov_{suffix} {r}, {partner}"), format!("mov {g}, {partner}")));
            if suffix != "q" {
                t.push((format!("mov_{suffix} {r}, 0x5A"), format!("mov {g}, 0x5A")));
            }
        }
    }
    for r in R8.iter().chain(&HIGH) {
        t.push((format!("mov_b {r}, [rdx]"), format!("mov {r}, [rdx]")));
        t.push((format!("mov_b [rdx], {r}"), format!("mov [rdx], {r}")));
    }
    t
}

fn gas(dir: &Path, lines: &[&str]) -> Option<Vec<u8>> {
    let src = dir.join("gas.s");
    let obj = dir.join("gas.o");
    std::fs::write(&src, format!(".intel_syntax noprefix\n{}\n", lines.join("\n"))).ok()?;
    let ok = Command::new("as").arg("--64").arg(&src).arg("-o").arg(&obj).status().ok()?.success();
    assert!(ok, "GNU as rejected a table line; first lines: {:?}", &lines[..lines.len().min(3)]);
    Some(text_bytes(&std::fs::read(obj).ok()?))
}

fn pdx_source(lines: &[&str]) -> String {
    let body: String = lines.iter().map(|l| format!("        {l};\n")).collect();
    format!(
        "module ByteRegs = structure {{\n  pub let f : () -> u64 !{{}} @{{}} =\n    fn () -> unsafe {{\n      \
         effects: {{}}, capabilities: {{}},\n      justification: \"differential table\",\n      block: {{\n\
         {body}        ret\n      }}\n    }}\n}}\n"
    )
}

#[test]
fn byte_registers_match_gnu_as() {
    let scratch = ScratchDir::new("byte-reg-gas");
    let rows = table();
    let (ours, theirs): (Vec<&str>, Vec<&str>) = rows.iter().map(|(p, g)| (p.as_str(), g.as_str())).unzip();
    let Some(want) = gas(scratch.path(), &theirs) else {
        eprintln!("skipping: GNU as unavailable");
        return;
    };
    let src = scratch.path().join("byte_regs.pdx");
    std::fs::write(&src, pdx_source(&ours)).expect("write pdx");
    let out = run_build(&src);
    out.assert_ok();
    let mut got = text_bytes(&out.artifact_bytes());
    assert_eq!(got.pop(), Some(0xC3), "function must end in ret");
    if got == want {
        eprintln!("byte-register differential: {} instructions, {} bytes", rows.len(), want.len());
        return;
    }
    // Walk GAS's per-line encodings to name the first divergent instruction.
    let mut at = 0;
    for (p, g) in &rows {
        let one = gas(scratch.path(), &[g.as_str()]).expect("as");
        let end = (at + one.len()).min(got.len());
        assert_eq!(got[at..end], one[..], "`{p}` at byte {at}: paideia-as {:02X?}, GNU as {one:02X?}", &got[at..end]);
        at += one.len();
    }
    panic!("streams differ in length: paideia-as {} bytes, GNU as {}", got.len(), want.len());
}

#[test]
fn high_byte_with_a_rex_operand_is_refused() {
    let scratch = ScratchDir::new("byte-reg-high8");
    for line in ["mov ah, [r8]", "mov_b [r9 + rax], bh", "mov ch, sil", "mov_b dh, r12", "cmp dh, r10b", "movzx rax, ah"] {
        let src = scratch.path().join("byte_regs.pdx");
        std::fs::write(&src, pdx_source(&[line])).expect("write pdx");
        let out = run_build(&src);
        out.assert_diag("B1705");
        assert!(out.stderr_contains("ah/ch/dh/bh"), "`{line}`: {}", out.stderr);
    }
}
