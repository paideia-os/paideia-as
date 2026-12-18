//! paideia-as#1628: ALU, cmp, test, imul and mov with a `[rip + sym]` operand,
//! and the ALU ops with `[rip + disp]`, encode at every width as GNU `as --64`
//! encodes them: same `.text` bytes and the same PC32 relocations. Narrow `cmp`
//! with base/index memory rides along. Skips when `as` is absent.

use std::path::Path;
use std::process::Command;

use object::{Object, ObjectSection, ObjectSymbol, RelocationFlags, RelocationTarget};

use crate::common::elf::text_bytes;
use crate::common::fixture::ScratchDir;
use crate::common::harness::run_build;

/// (bits, registers): a legacy and an extended register at each width.
const BANKS: [(u32, [&str; 3]); 4] = [
    (64, ["rax", "rcx", "r9"]),
    (32, ["eax", "edx", "r13d"]),
    (16, ["ax", "si", "r10w"]),
    (8, ["al", "ah", "r11b"]),
];

const SYM: &str = "[rip + rip_alu_k]";
const DISP: &str = "[rip - 0x40]";

fn table() -> Vec<String> {
    let mut t = Vec::new();
    for (bits, regs) in BANKS {
        for r in regs {
            for op in ["add", "sub", "and", "or", "xor", "cmp", "test", "mov"] {
                t.push(format!("{op} {r}, {SYM}"));
                t.push(format!("{op} {SYM}, {r}"));
                if op != "mov" {
                    t.push(format!("{op} {r}, {DISP}"));
                    t.push(format!("{op} {DISP}, {r}"));
                }
            }
            if bits != 8 {
                for m in [SYM, DISP] {
                    t.push(format!("imul {r}, {m}"));
                    t.push(format!("imul {r}, {m}, 5"));
                    t.push(format!("imul {r}, {m}, 300"));
                }
            }
            // Width recovered for narrow cmp against base/index memory too.
            if bits != 64 && r != "ah" {
                t.push(format!("cmp {r}, [rbx + 8]"));
                t.push(format!("cmp {r}, [r12 + rcx*4 - 16]"));
                t.push(format!("cmp [r8 + rsi*2 + 1024], {r}"));
            }
        }
    }
    t
}

/// `.text` relocations as (offset, ELF type, symbol, addend).
fn relocs(elf: &[u8]) -> Vec<(u64, u32, String, i64)> {
    let file = object::File::parse(elf).expect("parse ELF");
    let text = file.section_by_name(".text").expect(".text");
    text.relocations()
        .map(|(off, r)| {
            let RelocationFlags::Elf { r_type } = r.flags() else { panic!("non-ELF relocation") };
            let RelocationTarget::Symbol(i) = r.target() else { panic!("relocation without a symbol") };
            let name = file.symbol_by_index(i).and_then(|s| s.name().map(str::to_owned)).expect("symbol name");
            (off, r_type, name, r.addend())
        })
        .collect()
}

fn gas(dir: &Path, lines: &[String]) -> Option<Vec<u8>> {
    let src = dir.join("gas.s");
    let obj = dir.join("gas.o");
    std::fs::write(&src, format!(".intel_syntax noprefix\n{}\n", lines.join("\n"))).ok()?;
    let ok = Command::new("as").arg("--64").arg(&src).arg("-o").arg(&obj).status().ok()?.success();
    assert!(ok, "GNU as rejected a table line; first lines: {:?}", &lines[..lines.len().min(3)]);
    std::fs::read(obj).ok()
}

fn pdx(dir: &Path, lines: &[String]) -> Vec<u8> {
    let src = dir.join("rip_alu.pdx");
    let body: String = lines.iter().map(|l| format!("        {l};\n")).collect();
    std::fs::write(
        &src,
        format!(
            "module RipAlu = structure {{\n  pub let rip_alu_k : u64 = 3u64\n  pub let f : () -> u64 !{{mem}} @{{}} =\n    \
             fn () -> unsafe {{\n      effects: {{mem}}, capabilities: {{}},\n      justification: \"differential table\",\n      \
             block: {{\n{body}        ret\n      }}\n    }}\n}}\n"
        ),
    )
    .expect("write pdx");
    let out = run_build(&src);
    out.assert_ok();
    out.artifact_bytes()
}

#[test]
fn rip_alu_matches_gnu_as() {
    let scratch = ScratchDir::new("rip-alu-gas");
    let lines = table();
    let Some(want) = gas(scratch.path(), &lines) else {
        eprintln!("skipping: GNU as unavailable");
        return;
    };
    let got = pdx(scratch.path(), &lines);
    let (mut got_text, want_text) = (text_bytes(&got), text_bytes(&want));
    assert_eq!(got_text.pop(), Some(0xC3), "function must end in ret");
    if got_text != want_text {
        // Walk GAS's per-line encodings to name the first divergent instruction.
        let mut at = 0;
        for line in &lines {
            let one = text_bytes(&gas(scratch.path(), std::slice::from_ref(line)).expect("as"));
            let end = (at + one.len()).min(got_text.len());
            assert_eq!(got_text[at..end], one[..], "`{line}` at byte {at}: paideia-as {:02X?}, GNU as {one:02X?}", &got_text[at..end]);
            at += one.len();
        }
        panic!("streams differ in length: paideia-as {} bytes, GNU as {}", got_text.len(), want_text.len());
    }
    let want_relocs = relocs(&want);
    assert_eq!(want_relocs.len(), lines.iter().filter(|l| l.contains(SYM)).count(), "one relocation per RIP line");
    assert_eq!(relocs(&got), want_relocs, "PC32 relocations differ");
    eprintln!("RIP-relative ALU differential: {} instructions, {} bytes", lines.len(), want_text.len());
}
