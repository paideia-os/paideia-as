//! #1652: an instruction id computed from a node id could equal the id of a node the unsafe walker
//! allocates later, and the walker's instruction replaced the unsafe one. Which ids clash depends
//! on the node count, so this sweeps it; the runtime test `derived_ids_1652_value` runs one clash.

use crate::common::elf;
use crate::common::fixture::ScratchDir;
use crate::common::harness::run_build;

/// `fillers` arithmetic functions, a match function, `after` more, then `sel` with `movs`
/// copies of `mov rax, rdi` before `mov rax, rsi; ret`.
fn module(fillers: usize, after: usize, movs: usize) -> String {
    let filler = |name: &str, i: usize| format!("  let {name}{i} : (u64) -> u64 = fn(x : u64) -> x + {i}\n");
    let mut src = String::from("module Sweep = structure {\n");
    (1..=fillers).for_each(|i| src += &filler("f", i));
    src += "  pub let m : (u64, u64) -> u64 = fn(a : u64, b : u64) -> match a {\n    1u64 => b\n    _ => 0u64\n  }\n";
    (1..=after).for_each(|i| src += &filler("g", i));
    src += "  pub let sel : (u64, u64) -> u64 !{} @{} = fn (a: u64, b: u64) -> unsafe {\n";
    src += "    effects: {}, capabilities: {}, justification: \"returns its second argument\",\n    block: {\n";
    src += &"      mov rax, rdi;\n".repeat(movs);
    src += "      mov rax, rsi;\n      ret\n    }\n  }\n  pub let entry : () -> u64 = fn () -> sel(1, 6)\n}\n";
    src
}

#[test]
fn unsafe_bodies_keep_every_instruction_whatever_the_node_count() {
    let scratch = ScratchDir::new("derived-ids");
    for fillers in 1..=6 {
        for after in 0..=2 {
            for movs in [5, 10, 20] {
                let path = scratch.artifact("sweep.pdx");
                std::fs::write(&path, module(fillers, after, movs)).expect("write sweep.pdx");
                let out = run_build(&path);
                out.assert_ok();
                let mut want = [0x48, 0x89, 0xF8].repeat(movs); // mov rax, rdi
                want.extend([0x48, 0x89, 0xF0, 0xC3]); // mov rax, rsi; ret
                let got = elf::symbol_bytes(&out.artifact_bytes(), "sel").expect("sel");
                assert_eq!(got, want, "fillers={fillers} after={after} movs={movs}");
            }
        }
    }
}
