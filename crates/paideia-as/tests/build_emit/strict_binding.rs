//! Strict binding (#1621, default since v0.43.0): private data binds LOCAL, `pub` data GLOBAL;
//! `--weak-binding` restores all-WEAK data.

use object::elf;
use object::read::elf::{FileHeader, SectionHeader, Sym};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const MIXED: &str = r#"module StrictBind = structure {
  let K_PRIV : u64 = 5
  pub let K_PUB : u64 = 7
  let mut cell_priv : [u64; 8] = uninit @align(8)
  pub let mut cell_pub : u64 = 0

  let helper : () -> u64 !{mem} @{} = fn () -> unsafe {
    effects: {mem}, capabilities: {},
    justification: "Reads the private constant into the private cell.",
    block: {
      lea r10, [rip + cell_priv];
      mov rax, [rip + K_PRIV];
      mov [r10], rax;
      ret
    }
  }

  pub let entry : () -> u64 !{mem} @{} = fn () -> unsafe {
    effects: {mem}, capabilities: {},
    justification: "Reads the public cell.",
    block: {
      mov rax, [rip + cell_pub];
      ret
    }
  }
}
"#;

fn compile(dir: &Path, module: &str, src: &str, strict: bool) -> PathBuf {
    let pdx = dir.join(format!("{module}.pdx"));
    std::fs::write(&pdx, src).expect("write source");
    let obj = dir.join(format!("{module}.{}.o", if strict { "strict" } else { "weak" }));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_paideia-as"));
    cmd.arg("build").arg(&pdx).args(["--emit", "elf64", "-o"]).arg(&obj).env("NO_COLOR", "1");
    if !strict {
        cmd.arg("--weak-binding");
    }
    let out = cmd.output().expect("run paideia-as");
    assert!(out.status.success(), "build failed: {}", String::from_utf8_lossy(&out.stderr));
    obj
}

struct SymInfo {
    bind: u8,
    shndx: u16,
    value: u64,
}

/// Symbols by name (last wins), symtab `sh_info`, and each symbol's index in order.
struct Symtab {
    by_name: HashMap<String, SymInfo>,
    sh_info: u32,
    binds: Vec<u8>,
    names: Vec<String>,
    /// `.rela.text` entries as (offset, symbol index).
    text_relocs: Vec<(u64, usize)>,
}

fn read_symtab(path: &Path) -> Symtab {
    let data = std::fs::read(path).expect("read object");
    let hdr = elf::FileHeader64::<object::Endianness>::parse(&*data).expect("parse ELF");
    let endian = hdr.endian().expect("endian");
    let sections = hdr.sections(endian, &*data).expect("sections");
    let symtab = sections.symbols(endian, &*data, elf::SHT_SYMTAB).expect("symtab");
    let sh_info = sections.section(symtab.section()).expect("symtab header").sh_info(endian);
    let mut by_name = HashMap::new();
    let (mut binds, mut names) = (Vec::new(), Vec::new());
    for sym in symtab.iter() {
        let name = String::from_utf8_lossy(symtab.symbol_name(endian, sym).unwrap_or(b"")).into_owned();
        binds.push(sym.st_bind());
        names.push(name.clone());
        by_name.insert(name, SymInfo { bind: sym.st_bind(), shndx: sym.st_shndx(endian), value: sym.st_value(endian) });
    }
    let mut text_relocs = Vec::new();
    for section in sections.iter() {
        if sections.section_name(endian, section).ok() == Some(&b".rela.text"[..]) {
            let (relas, _) = section.rela(endian, &*data).expect("rela").expect("is rela");
            for r in relas {
                text_relocs.push((r.r_offset.get(endian), r.r_sym(endian, false) as usize));
            }
        }
    }
    Symtab { by_name, sh_info, binds, names, text_relocs }
}

fn bind_of(t: &Symtab, name: &str) -> u8 {
    t.by_name.get(name).unwrap_or_else(|| panic!("symbol `{name}` missing")).bind
}

#[test]
fn weak_binding_binds_all_data_weak() {
    let dir = TempDir::new().unwrap();
    let t = read_symtab(&compile(dir.path(), "StrictBind", MIXED, false));
    for data in ["K_PRIV", "K_PUB", "cell_priv", "cell_pub"] {
        assert_eq!(bind_of(&t, data), elf::STB_WEAK, "{data}");
    }
    assert_eq!(bind_of(&t, "helper"), elf::STB_LOCAL);
    assert_eq!(bind_of(&t, "entry"), elf::STB_GLOBAL);
}

#[test]
fn strict_binds_data_by_visibility() {
    let dir = TempDir::new().unwrap();
    let t = read_symtab(&compile(dir.path(), "StrictBind", MIXED, true));
    for (name, bind) in [
        ("K_PRIV", elf::STB_LOCAL),
        ("cell_priv", elf::STB_LOCAL),
        ("K_PUB", elf::STB_GLOBAL),
        ("cell_pub", elf::STB_GLOBAL),
        ("helper", elf::STB_LOCAL),
        ("entry", elf::STB_GLOBAL),
    ] {
        assert_eq!(bind_of(&t, name), bind, "{name}");
    }

    // ELF requires every LOCAL before the first non-local, which sh_info names.
    let first_nonlocal = t.binds.iter().position(|&b| b != elf::STB_LOCAL).unwrap_or(t.binds.len());
    assert_eq!(t.sh_info as usize, first_nonlocal);
    assert!(t.binds[first_nonlocal..].iter().all(|&b| b != elf::STB_LOCAL), "local after a global");

    // Same-file references relocate against the LOCAL definition, which pins section and offset.
    for target in ["cell_priv", "K_PRIV"] {
        let idx = t.names.iter().position(|n| n == target).unwrap();
        assert!(t.text_relocs.iter().any(|&(_, s)| s == idx), "no .rela.text entry against {target}");
        let sym = &t.by_name[target];
        assert_ne!(sym.shndx, elf::SHN_UNDEF, "{target} must be defined");
        assert_eq!(sym.value, 0, "{target} is first in its section");
    }
}

fn cell_module(module: &str, getter: &str) -> String {
    format!(
        r#"module {module} = structure {{
  let mut cell : u64 = 0
  pub let {getter} : () -> u64 !{{mem}} @{{}} = fn () -> unsafe {{
    effects: {{mem}}, capabilities: {{}},
    justification: "Returns this object's private cell address.",
    block: {{
      lea rax, [rip + cell];
      ret
    }}
  }}
}}
"#
    )
}

/// Link CellA and CellB; return the address each getter's `lea rax, [rip + cell]` resolves to.
fn linked_cell_targets(strict: bool) -> Option<(u64, u64)> {
    if Command::new("ld").arg("--version").output().is_err() {
        eprintln!("skipping: ld not available");
        return None;
    }
    let dir = TempDir::new().unwrap();
    let a = compile(dir.path(), "CellA", &cell_module("CellA", "a_addr"), strict);
    let b = compile(dir.path(), "CellB", &cell_module("CellB", "b_addr"), strict);
    let exe = dir.path().join("linked");
    let out = Command::new("ld").args(["-e", "a_addr", "-o"]).arg(&exe).arg(&a).arg(&b).output().unwrap();
    assert!(out.status.success(), "ld failed: {}", String::from_utf8_lossy(&out.stderr));

    let data = std::fs::read(&exe).unwrap();
    let hdr = elf::FileHeader64::<object::Endianness>::parse(&*data).unwrap();
    let endian = hdr.endian().unwrap();
    let sections = hdr.sections(endian, &*data).unwrap();
    let text = sections.section_by_name(endian, b".text").unwrap().1;
    let (text_addr, text_bytes) = (text.sh_addr(endian), text.data(endian, &*data).unwrap());
    let syms = read_symtab(&exe);
    let target = |getter: &str| {
        let at = syms.by_name[getter].value;
        let off = (at - text_addr) as usize;
        assert_eq!(&text_bytes[off..off + 3], &[0x48, 0x8d, 0x05], "{getter} starts with lea rax, [rip+d32]");
        let disp = i32::from_le_bytes(text_bytes[off + 3..off + 7].try_into().unwrap());
        (at as i64 + 7 + disp as i64) as u64
    };
    Some((target("a_addr"), target("b_addr")))
}

#[test]
fn strict_private_cells_link_to_distinct_addresses() {
    let Some((a, b)) = linked_cell_targets(true) else { return };
    assert_ne!(a, b, "each object's private `cell` must keep its own storage");
}

#[test]
fn weak_private_cells_merge_at_link() {
    let Some((a, b)) = linked_cell_targets(false) else { return };
    assert_eq!(a, b, "WEAK definitions merge (the behaviour strict binding removes)");
}

#[test]
fn strict_binding_flag_is_accepted_and_matches_default() {
    let dir = TempDir::new().unwrap();
    let default = std::fs::read(compile(dir.path(), "StrictBind", MIXED, true)).unwrap();
    let flagged = dir.path().join("StrictBind.flagged.o");
    let out = Command::new(env!("CARGO_BIN_EXE_paideia-as"))
        .arg("build").arg(dir.path().join("StrictBind.pdx")).args(["--emit", "elf64", "-o"]).arg(&flagged)
        .arg("--strict-binding").env("NO_COLOR", "1").output().unwrap();
    assert!(out.status.success(), "build failed: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read(&flagged).unwrap(), default);
}
