//! A heap-free image must not link the satellite runtime's bump pool (4 MiB of .bss). A
//! runtime count of zero allocations is not enough: `--gc-sections` keeps the pool for any
//! reachable alloc or dealloc, error paths included. So this builds the release staticlib,
//! links a stub calling each thunk set with `--gc-sections`, and reads the image with `nm`.
//!
//! `harness = false`: one nested cargo build, then plain checks.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What keyd and libpdx-volume's block path call.
const KEYD: &[&str] = &[
    "paideia_crypto_argon2id_arena_bytes",
    "paideia_crypto_argon2id_derive_arena",
    "paideia_crypto_chacha20_poly1305_open",
    "paideia_crypto_chacha20_poly1305_seal",
    "paideia_crypto_hkdf_sha256",
];
/// Thunks that allocate by contract.
const HEAP: &[&str] = &["paideia_crypto_argon2id_derive"];

fn has_tool(name: &str) -> bool {
    Command::new(name).arg("--version").output().is_ok_and(|o| o.status.success())
}

fn run(cmd: &mut Command) -> Vec<u8> {
    let out = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    assert!(out.status.success(), "{cmd:?}:\n{}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

/// The archive `tools/build-satellite-runtime.sh` ships, built into a private target dir so
/// this never waits on the outer build's lock.
fn build_archive() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paideia-satellite-runtime/Cargo.toml");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("satellite-runtime");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    run(Command::new(cargo)
        .args(["build", "--release", "--quiet", "--manifest-path"])
        .arg(&manifest)
        .arg("--target-dir")
        .arg(&target));
    target.join("release/libpaideia_satellite_runtime.a")
}

/// Links a stub that calls `syms` and returns the bump-pool symbols the image keeps.
fn pool_symbols(dir: &Path, archive: &Path, tag: &str, syms: &[&str]) -> Vec<String> {
    let mut asm = String::from(".globl _start\n_start:\n");
    for s in syms {
        asm += &format!("  call {s}\n");
    }
    asm += "  hlt\n.section .note.GNU-stack,\"\",@progbits\n";
    let (src, obj, elf) = (dir.join(format!("{tag}.s")), dir.join(format!("{tag}.o")), dir.join(format!("{tag}.elf")));
    fs::write(&src, asm).expect("write stub");
    run(Command::new("as").arg("--64").arg(&src).arg("-o").arg(&obj));
    run(Command::new("ld").args(["--gc-sections", "-e", "_start", "-o"]).arg(&elf).arg(&obj).arg(archive));
    String::from_utf8_lossy(&run(Command::new("nm").arg(&elf)))
        .lines()
        .filter(|l| l.contains("bump") && (l.contains("POOL") || l.contains("NEXT_OFFSET")))
        .map(str::to_owned)
        .collect()
}

/// Every exported thunk: `paideia_crypto_*` and the ML-DSA stubs.
fn exported_thunks(archive: &Path) -> Vec<String> {
    let mut syms: Vec<String> = String::from_utf8_lossy(&run(Command::new("nm").args(["-g", "--defined-only"]).arg(archive)))
        .lines()
        .filter_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
            [_, "T", name] if name.starts_with("paideia_crypto_") || name.starts_with("mldsa65_") => Some(name.to_owned()),
            _ => None,
        })
        .collect();
    syms.sort();
    syms.dedup();
    syms
}

/// keyd's image, exactly.
fn keyd_set_links_without_the_pool(dir: &Path, archive: &Path) {
    let kept = pool_symbols(dir, archive, "keyd", KEYD);
    assert!(kept.is_empty(), "keyd's thunks keep the bump pool:\n{}", kept.join("\n"));
    println!("ok: keyd's {} thunks link without the bump pool", KEYD.len());
}

/// Each thunk alone, so a new one that allocates fails here until it is listed in `HEAP`.
fn every_heap_free_thunk_links_without_the_pool(dir: &Path, archive: &Path, thunks: &[String]) {
    for k in KEYD {
        assert!(thunks.iter().any(|t| t == k), "{k} not exported");
    }
    let mut checked = 0;
    for t in thunks.iter().filter(|t| !HEAP.contains(&t.as_str())) {
        let kept = pool_symbols(dir, archive, t, &[t]);
        assert!(kept.is_empty(), "{t} keeps the bump pool:\n{}", kept.join("\n"));
        checked += 1;
    }
    println!("ok: {checked} heap-free thunks each link without the bump pool");
}

/// The control: without it, a renamed pool would pass the checks above vacuously.
fn heap_thunks_keep_the_pool(dir: &Path, archive: &Path) {
    for h in HEAP {
        assert!(!pool_symbols(dir, archive, h, &[h]).is_empty(), "{h} links without the pool: is the probe stale?");
    }
    println!("ok: the {} heap thunk(s) keep the bump pool", HEAP.len());
}

fn main() {
    if !cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        println!("SKIPPED: the stub is x86_64 ELF");
        return;
    }
    if let Some(t) = ["as", "ld", "nm"].into_iter().find(|t| !has_tool(t)) {
        println!("SKIPPED: `{t}` (GNU binutils) not found");
        return;
    }
    let archive = build_archive();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("thunk_link");
    fs::create_dir_all(&dir).expect("scratch dir");
    let thunks = exported_thunks(&archive);

    keyd_set_links_without_the_pool(&dir, &archive);
    every_heap_free_thunk_links_without_the_pool(&dir, &archive, &thunks);
    heap_thunks_keep_the_pool(&dir, &archive);
}
