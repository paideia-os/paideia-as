# Changelog

## v0.43.14 — 2026-12-21 — array stores index, unsigned compares, enum match bases survive guards

  * `a[i] = v` into a module array stores at `[a + i*w]` with the element width (1, 2, 4 or 8 bytes); it wrote slot 0, as in paideia-os `buddy_init` (#1670). Each store records its l-value form at lowering; `*p = v`, `p[i] = v` for a local `p` and an expression index are T0540.
  * T0584: a literal index not below the array's literal length is refused (#1670). A computed index, or a length given by a named constant, is not checked (#1674).
  * `<` `<=` `>` `>=` compare unsigned unless an operand has a signed type: a suffixed literal, a cast, a call's return type, a record field, or a parameter, `let` or match binder declaration (binders take their payload's type). Every ordering compare was signed, so `1 < 2^63` was false (#1669).
  * T0583: an ordering compare with one signed and one unsigned operand is refused; an unsuffixed literal takes the other side's signedness (#1669).
  * A match on a module enum over 16 bytes keeps its address in a register no binding read from the match on holds, not RDI over the first parameter; each arm after a guarded arm reloads the address and the discriminant, which the guard used as scratch (#1665). A local enum over 16 bytes as a scrutinee is T0540.
  * Tests: runtime `index_store_1670_value`, `unsigned_compare_1669_value`, `binder_sign_1669_value`, `enum_scrutinee_1665_value`, `enum_guard_1665_value`; build_emit `index_store_1670`, `mixed_sign_1669`, `enum_scrutinee_1665`; lowering `compare_sign_1669`.

Closes #1665. Closes #1669. Closes #1670.

## v0.43.13 — 2026-12-20 — if, block tails and match binders lower as written

  * A `jmp`, `call` or `[rip + name]` naming another unsafe block's label is U1610 naming the block, not a silent undefined global (#1660). Module items, `Module::name` and names no block declares stay symbols.
  * An `if` as a function body, block statement or tail, match arm or else-if chain evaluates its condition and returns the taken arm (it emitted no code or tested a stale register); an `if` elsewhere is refused with U1621 (#1661).
  * A match payload binder no longer takes RDX from a live parameter, and a pair-returning `let` call copies its payload out of RDX before restoring a binding saved there (#1662).
  * A block ending in a literal, `~x` or a module constant after a statement call returns that value, not the callee's RAX, in match arms and function bodies (#1663).
  * An `if` whose condition calls a function makes the call and compares its result (it emitted a lone `test rax, rax`); a comparison of two calls is refused with T0540 (#1664).
  * `-O1` no longer deletes `add/sub r, 0` or rewrites `imul r, r, 2^k` to `shl` when a later `jcc` reads their flags; a jump-table default label is tied to an instruction (#1659).
  * Tests: runtime `bare_if_1661_value`, `if_call_1664_value`, `match_binder_1662_value`, `block_tail_1663_value`, `peephole_flags_1659_value`; build_emit `block_labels_1660`, `bare_if_1661`, `if_call_1664`.

Closes #1659. Closes #1660. Closes #1661. Closes #1662. Closes #1663. Closes #1664.

## v0.43.12 — 2026-12-20 — parameters survive calls and lets; labels belong to their block

  * A call saves every caller-saved register whose binding is read after it, match guards included, and only those; a block `let` never takes a live parameter's register (T0527 when none is free). Before, RDI/RSI were lost across calls and a `let` could overwrite a parameter: the kernel's `buddy_init` stored the wrong range base and `idt_word0` built its type byte from address bits (#1653, #1654).
  * Instruction ids derived inside the emit walker no longer collide with the unsafe walker's, which handed one function's instructions to another (#1652).
  * `@abi("ms")` functions read parameters 5 and up; B1708 refuses `@no_frame` with MS stack parameters (#1630).
  * Labels are scoped to their `unsafe` block, so functions may share a label name; the kernel's screen-reader objects jumped into another function (#1656). `[rip + label]` resolves to the block's label without a relocation (#1619).
  * Each ISR's save, body and restore sit inside its own symbol (#1644).
  * -O1 rewrites follow program order and never delete or straddle a function entry or label target; tailcall Pattern E keeps its push, fuse-load-store keeps the load and a store whose address the load overwrote (#1646).
  * The PAX linker rejects a name defined as code and as data (B1712) (#1612).
  * Tests: runtime `derived_ids_1652_value`, `ms_stack_params_1630_value`, `call_liveness_1653_value`; build_emit `block_labels_1656`, `label_address_1619`, `interrupt_layout_1644`, `optimize_layout_1646`, `derived_ids_1652`, `let_pool_spent_t0527`; `binding_liveness`, peephole, tailcall and B1712 units. paideia-os: 7 `src/` objects and 2 satellite objects change.

Closes #1652. Closes #1630. Closes #1653. Closes #1654. Closes #1656. Closes #1619. Closes #1644. Closes #1646. Closes #1612.

## v0.43.11 — 2026-12-20 — reproducible objects, no duplicate names, no silent initialisers

  * Objects that use `match` or `@interrupt` are byte-identical from run to run, and T0557, T0539, S0904 and B1703 report in a fixed order (#1643).
  * M0316: a module-level name bound twice in one structure is an error naming both places; one function name in two nested modules is B1703 instead of a lost function (#1614).
  * Static initialisers fold constant expressions and are emitted exactly or rejected: T0582 for a scalar, T0576 for an array where nothing encodes, T0536 and T0555 for fields and enum payloads; `(rip + sym)` is rejected in favour of `&sym` (#1647).
  * A constant read by another is cut to its declared width; `let t : u64 = ()` is an error.

## v0.43.10 — 2026-12-20 — a pointer call's target is one of its argument moves

  * Indirect and closure calls loaded their target into r11 before the arguments, so an argument held in r11 arrived as the target (#1631). The load now joins the parallel move. `parallel_move::sequence` also orders loads, whose base another move may write. One sequence, `emit_pointer_call`, serves closures, registers, stack parameters, record fields and module objects, with stack arguments; a module object that points at an `@abi("ms")` function is called with the MS convention.
  * Calls to a local closure or function pointer (captured ones excepted) work in every position of a block or match arm, take `let` and pattern bindings as arguments, and keep live registers. Before, they were T0528 or T0553, passed a shadowed parameter, or called a module function with the same name. An argument the path cannot lower is T0521; it was dropped.
  * A stack argument wider than 32 bits is staged through r10, because the encoder's staging overwrites r11.
  * U1673 stays: it reports a pair's `let` that took the register of a parameter used later, which the parallel move cannot repair. Its text now says so. paideia-os `src/` and satellite objects are byte-identical.

Closes #1631.

## v0.43.9 — 2026-12-20 — a function's symbol covers a leading statement

  * An `unsafe` body that starts with a call or store statement kept that statement's code outside its symbol: `{ ms1(a); ret }` was a bare `ret` (#1641). Each unsafe-bodied function's entry is now the first instruction of its finished stream, so the kind of the first statement does not matter. A body of store statements alone no longer gets B1704 and a zero-size symbol. The PE writer uses the same entries.
  * A label before a store statement bound after the store, so a branch back to it skipped the store. The label's marker has its own emission slot.
  * `tools/build-satellite-runtime.sh` also installs the archive at `target/release/`, where paideia-os links it.
  * Tests: `build_emit::unsafe_stmt_entry_1641`. paideia-os `src/` and satellite objects are byte-identical.

Closes #1641.

## v0.43.8 — 2026-12-20 — frame padding counts every prologue push

  * A call lowered inside an `unsafe` body pads from the rsp depth the hand-written asm holds at that statement (#1617). The MS shadow-space and SysV-bridge pads assumed nothing pushed since entry, so `push rbp; push r15; push r14; sub rsp, 40; call` was 8 off; plain calls got no pad. A call that was aligned keeps its bytes; where the depth is unknown the old pad stays.
  * `paideia_as_ir::rsp_flow` holds the rsp dataflow. The B1709–B1711 verifiers and the call emitter share it, so the pad is the one B1709 checks.
  * Tests: `build_emit::frame_pad_1617` (four shapes B1709 flagged, and a pre-padded MS call that keeps `sub rsp, 40`), `rsp_flow` unit tests.
  * paideia-os objects are byte-identical: its B1709 rows are hand-written `call`s.

Closes #1617.

## v0.43.7 — 2026-12-18 — REX for sil/dil/spl/bpl

  * `mov_b rsi, [rdx]` encoded `8a 32`, which is `mov dh, [rdx]`: rsi kept its value and bits 8–15 of rdx were overwritten (#1633). At 8 bits, ids 4–7 now always mean spl/bpl/sil/dil and get an empty REX (`40 8a 32`). ah/ch/dh/bh have their own ids, `RegId::AH`..`RegId::BH` (69–72), and `RegId::byte_reg` reads any id at 8 bits.
  * Fixed the same way: `mov_b` loads and immediates into rsp/rbp/rsi/rdi, `mov [mem], dh` (it stored sil), `movzx`/`movsx r64, dh` (they read sil), `cmp sil, …` (it encoded r11b), and the byte paths of `emit_indexed_load`, the RIP and absolute `mov` helpers and `mov_reg8_imm8`.
  * `MovSized` forms with a register operand, 8-bit `cmp` and `setcc` go through one emitter (`sized_form`). It refuses ah..bh in an instruction that needs a REX (B1705). New forms: `mov` reg, reg at 8/16/64 bits, `mov sil, …`, `movzx`/`movsx` from spl..dil, and `cmp r8, 128..255`.
  * Tests: `build_emit::byte_reg_gas_1633` checks 2440 lines against GNU as: mov, cmp, setcc and movzx/movsx over all 20 byte registers, `mov_b`/`mov_w`/`mov_d`/`mov_q` over every GPR spelling, plus the B1705 refusals. Encoder `byte_reg_rex_1633` decodes every byte form and id with iced. Runtime `movb_low_byte_1633_value`.
  * paideia-os has 59 `mov_b r{sp,bp,si,di}, …` sites. Their bytes change.

Closes #1633.

## v0.43.6 — 2026-12-18 — Argon2id into a caller arena

  * `paideia_crypto_argon2id_derive_arena(params, out_ptr, out_len, arena_ptr, arena_len)` derives with its blocks in a caller arena, such as a demand-zero memory grant, and allocates nothing (#1632). A short or misaligned arena is the new `PDX_CRYPTO_ERR_ARENA` (-7), checked after every parameter; other statuses match `paideia_crypto_argon2id_derive`. The used blocks are zeroed on every exit.
  * `paideia_crypto_argon2id_arena_bytes(m_cost_kib, p_cost)` returns the arena size; the formula is on `Argon2idParams::arena_bytes`. Rust: `Argon2id::derive_in_arena`, `KdfError::ArenaTooSmall`, `Argon2Block`.
  * `.pdx`: `Argon2id::derive_arena` and `Argon2id::arena_bytes` lower to the new thunks; the satellite runtime exports both.
  * argon2 builds with `zeroize`, so it wipes its own H0 and final block. Both thunks refuse a bad salt or password before touching block memory.
  * Heap-free thunks no longer link the satellite runtime's bump pool (4 MiB of .bss) under `--gc-sections`. Dropping the `String` in `KdfError::Primitive` and `AeadError::Primitive` kept the pool's dealloc reachable from `paideia_crypto_argon2id_derive_arena` and `paideia_crypto_chacha20_poly1305_seal`. `Primitive` on `KdfError`, `AeadError` and `KemError` now carries `&'static str`, and argon2 and chacha20poly1305 build without `alloc`. Only `paideia_crypto_argon2id_derive` keeps the pool.
  * Tests: RFC 9106 §5.3 through an exact-size arena, short and misaligned arenas refused with nothing written, arena zeroed after success, `thunk_heap`: an 8 MiB arena derive with no allocation, and `thunk_link`: keyd's thunks, and each heap-free thunk alone, linked against the release staticlib with `--gc-sections` keep no pool symbol. The heap thunk is unchanged.

Closes #1632.

## v0.43.5 — 2026-12-18 — parallel-move argument setup

  * Call arguments are set up as one parallel move (#1629). Moves were emitted in argument order, so one could read a register an earlier one had overwritten: `m5(a, b, c, d, 99)` to an MS callee from a SysV function passed `c = b, d = a`, and every register cycle (`f(b, a)`) passed one value twice. `paideia_as_ir::parallel_move::sequence` orders each call's register moves, stack stores, sret pointer and pos-0 pair, and breaks cycles with `xchg`; an order that is already safe is kept. Direct, bridge, intrinsic, indirect and closure calls all use it. Tests: `parallel_move` unit and property tests, `build_emit::parallel_move_1629`, runtime `parallel_move_call_args_value`. paideia-os objects are byte-identical.
  * `xchg r64, r64` encodes.
  * An indirect or closure call with more than six arguments is T0521; it panicked or dropped arguments. Two arguments in one register (a pos-0 pair and an MS argument in RDX) is U1672.

Closes #1629.

## v0.43.4 — 2026-12-18 — aligned calls, heap-free crypto, RIP-relative ALU

  * Every compiler-emitted CALL lands at rsp % 16 == 0 (#1625). The frame push, sret bump, closure frame and enclosing call sequences are counted. Before, 3- and 5-arg calls in framed functions, framed MS/SysV bridges and `@no_frame` callers were 8 off. Unsafe bodies are unchanged. `abi::call_align_pad` replaces `MS_CALL_STACK_BUMP{,_ODD_PAD}` and `SYSV_CALL_ALIGN_PAD`. Test `build_emit::call_align_1625`. paideia-os changes: 5 kernel modules and `pdxb_crypto` (`pdxb_kek_derive` must drop its compensating misalignment).
  * Scratch saves of a structured call sit below the shadow space and stack arguments, and are restored after they are released (#1627). Before, a 7th SysV argument overwrote the newest save and an MS callee's home slot overlapped it. Tests `call_align_1625::stack_args_do_not_overwrite_scratch_saves`, `two_let_with_ms_call_saves_rcx`.
  * Crypto FFI thunks allocate nothing and wipe their secrets (#1626).
    * ChaCha20-Poly1305 seals and opens in place in `out_ptr`, which may alias the input. HKDF expands into `out_ptr`.
    * HMAC, HKDF, ML-KEM and BLAKE3 scratch is zeroized, and `Sha256Ctx` wipes itself on drop.
    * Argon2id allocates its blocks fallibly (an oversized `m_cost` returns an error instead of aborting) and wipes them.
    * The satellite runtime's bump allocator reclaims the topmost block (`paideia-satellite-runtime/tests/bump.rs`).
    * A failed open now zeroes `out_ptr[..sealed_len-16]`. Symbols and signatures are unchanged. Test `paideia-as-crypto/tests/thunk_heap.rs`.
  * `[rip + sym]` and `[rip + disp]` operands encode for add/sub/and/or/xor/cmp/test/imul at every width, in both directions, and for imul with an immediate (#1628). Fixed silent miscompiles:
    * narrow `mov` with `[rip + sym]`, and narrow `cmp` with any memory operand, were 64-bit; they now keep their width;
    * `[rip + disp]` was parsed as a base register (`cmp [rip], r9w` encoded `[r15]`); it is now RIP-relative.

    `mov r64`/`lea` with `[rip + disp]` is still refused. Test `build_emit::rip_alu_gas_1628`, a GNU as differential over bytes and relocations.

Closes #1625. Closes #1626. Closes #1627. Closes #1628.

## v0.43.3 — 2026-12-18 — bind-and-match codes in range

  * Bind-and-match diagnostics are now T0580 (`x @ Variant(..)` with a payload) and T0581 (`x @ Variant` on an enum over 16 bytes) (#1623). The old T1002/T1003 lie outside Category T's range: T1002 was silently dropped and T1003 panicked the compiler. Catalog entries added; tests `build_emit::bind_match_1623`.
  * `DiagnosticCode::new_const`: a `const fn` constructor, so an out-of-range fixed code fails the build. `Category::range` is `const`.
  * Test `code_ranges` scans the workspace for `DiagnosticCode::new` and single-category helper calls with a literal or `const` number outside the category's range.

## v0.43.2 — 2026-12-18 — rax is a real base

  * Unscaled `[rax + reg (+ disp)]` kept the right register as the base and dropped rax (#1624): `[rax + rdx + 168]` encoded as `[rdx + 168]` with no diagnostic. rax is now the base and the right register the index; `[base - reg]`, which has no encoding, is rejected. Regression test `build_emit::rax_base_unscaled_index_1624`.

## v0.43.1 — 2026-12-18 — workspace tests green

  * `@endian` field diagnostics are now P0121–P0124 and timeline ones P0180–P0183 (#1622). Their old numbers (P0300–P0304) lie in Category M's range, so a malformed `@endian(...)` panicked instead of reporting. Catalog entries added.
  * Lexer: a `//` comment ends before a CRLF's `\r`, so the `\r\n` is one Newline trivium; paideia-fmt no longer keeps `\r` in comment text.
  * paideia-fmt: a doc run inside its owner's span no longer panics while measuring the gap.
  * Tests: insta baselines for timeline/endian reviewed and committed; fmt fixtures fixed (wrong spans, `{}` the parser rejects). `cargo test --workspace` passes. paideia-os output byte-identical.

## v0.43.0 — 2026-12-17 — strict binding by default

  * `build` binds private data `let`s STB_LOCAL and `pub` ones STB_GLOBAL by default (#1621). `--weak-binding` restores all-WEAK data; `--strict-binding` is still accepted and changes nothing.

## v0.42.0 — 2026-12-14 — strict symbol binding

  * `build --strict-binding` (ELF64): private data `let`s bind STB_LOCAL and `pub` ones STB_GLOBAL instead of STB_WEAK (#1621); default output unchanged.

## v0.41.1 — 2026-12-13 — clippy clean

  * `cargo clippy --workspace --all-targets -- -D warnings` passes (#1618). No behaviour change; paideia-os output byte-identical.
  * API: `infer_with_diagnostic` returns `Box<TypeDiagnostic>`; `CapabilitySet` implements `FromIterator<String>`; `Point::to_affine` takes `self`.
  * Dead code removed: `as_field_attr`, `emit_function_call`, `peek_separator`.

## v0.41.0 — 2026-12-13 — callee-saved verifier (B1711)

  * New warning **B1711**: an unsafe-bodied function returns with a callee-saved register (rbx, rbp, r12–r15; also rsi/rdi under `@abi("ms")`) not holding its entry value. Tracks push/pop and `[rsp+d]`/`[rbp+d]` spill slots, copies through other registers, cpuid/rep implicit writes; silent across untrackable stack switches. ISRs, `_start`, and no-`ret` functions are exempt. Bytes unchanged.
  * Instruction excerpts in r11/stack diagnostics use the source spelling of sized forms (`mov bl, 1`, `add r12d, 1`).

## v0.40.0 — 2026-12-13 — narrow ALU, keyword labels

  * Narrow ALU: add/sub/and/or/xor/test, imul, inc/dec/not and shl/shr/sar encode at 8/16/32 bits (`Mnemonic::AluSized { op, width }`) instead of failing with U1624; `test r32, r32` no longer widens silently. Checked against GNU as by `narrow_alu_gas`.
  * U1624 now means mixed operand widths or 8-bit imul; ah..bh with a REX operand is B1705. `xor r32, r32` keeps its REX.W bytes (paideia-os kernel byte-identical). New `r8w`–`r15w`.
  * Unsafe asm: reserved words can name labels (`loop:`, `jnz loop`, `[rip + if]`); `true`/`false`/`null`/`self`/`Self`/`sizeof`/`alignof`/`offsetof` excepted. `record` stays reserved as a binding name.
  * `api_freeze` walks directory modules again (broken since the instruction.rs split); snapshot refreshed.

## v0.39.1 — 2026-12-13 — test suite green; three tool fixes

  * Zero-parameter `@abi("ms")` functions no longer bind a phantom `_param_0` in RCX (a needless `push rcx; pop rcx` around calls). paideia-os kernel bytes unchanged.
  * `#[test]` before `let` / `pub let` parses (it was P0100, so `paideia-as test` could never pass a marked test).
  * `fmt` globs skip dot-directories, as documented (glob's default does not).
  * Tests: stale expectations updated, pa10_007 fixtures rewritten in current syntax, m3_829 sources pinned under `tests/fixtures`. Remaining failures: 18 parser endian/timeline tests (P0302 out of range).

## v0.39.0 — 2026-12-13 — r11 staging: scratch-free mask, liveness error

  * `and r, 0xFFFFFFFF` encodes as `mov r32, r32; test r, r`, so it no longer stages through r11 (paideia-os compositor `selection_owner` lost a live r11 value this way). `and r11, 0xFFFFFFFF` now compiles too, where it used to be U1615.
  * New error **U1617**: an immediate staged through r11 (and/or/xor/add/sub/cmp with an imm that doesn't fit imm32, or `mov [mem], imm64`) while r11 is still live. The encoder and the check share one predicate, `stages_imm_via_r11`. Bytes are otherwise unchanged.

## v0.38.1 — 2026-12-13 — `dev-opt` profile

  * `cargo build --profile dev-opt`: release opt-level without LTO, 16 codegen units, incremental. A one-line edit rebuilds in 3–10 s (release: ~55 s); paideia-os output is byte-identical. Tags still ship `release`.

## v0.38.0 — 2026-12-13 — stack-ABI verifier (phase 1)

  * New warnings **B1709** (call with rsp not 16-byte aligned) and **B1710** (ret with the stack unbalanced) for unsafe-bodied functions. Bytes unchanged.
  * Diagnostics SARIF snapshot regenerated (it predated M0310, M0314, T0578, T0579, Z9000–Z9099).

## v0.37.5 — 2026-12-13 — T0579: string longer than its `[u8; N]`

  * New warning **T0579**: a string initialiser longer than its declared `[u8; N]` is truncated to N bytes. Bytes are unchanged; a later version makes it an error.

## v0.37.4 — 2026-12-13 — unsafe-block operand literals

  * `mov r, -1` (negated literal immediates) and `[r + 0 * 1]` (`lit * lit` folds into the displacement) are accepted.
  * Numeric literals in operands accept `_` separators and integer suffixes (`1_000`, `1000u64`).
  * Silent miscompiles become U1606: an unreadable literal (was 0), a displacement outside i32 (was truncated),
    `[b - i*s]` (was `+ i*s`), a second index register (replaced the first), an unreadable scale (was 1).

## v0.37.3 — 2026-12-13 — `cmp r, [mem]` and `imul r, imm`

  * `cmp r64, [base+disp]` and `cmp r64, [rip+sym]` encode as REX.W 3B /r (were B1705).
  * `imul r64, imm` encodes as `imul r64, r64, imm` (was B1705).
  * imm64_stage module doc: the asm example is a `text` block (it ran as a doctest).

## v0.37.2 — 2026-12-13 — `test` mnemonic accepted

  * `test r64, r64` and `test r64, imm32` resolve (were U1605: missing from
    the unsafe-block mnemonic table; the encoder already supported them).
  * Tests updated to current semantics: `or eax` -> `or rax` (U1624), and/xor
    out-of-i32 immediates stage through r11 (#1548) instead of failing.

## v0.37.1 — 2026-12-13 — narrow register operands no longer widened (#1605)

  * `mov r32, r32` is encoded `89 /r` without REX.W, so it zero-extends.
    It was emitted as `mov r64, r64`, which silently turned the
    clear-upper-32 idiom into a no-op.
  * New **U1624**: a narrow register on add/sub/and/or/xor/imul/inc/dec/
    not, a narrow shl/shr/sar destination, or a mixed-width `mov` is
    refused instead of being run at 64 bits. Exempt: the `xor r32, r32`
    zero idiom and the shift count (`shl rax, cl`).
  * The elaborator unit tests compile again (`{W32}` in two assertion
    messages was read as a format argument).

## v0.37.0 — 2026-10-11 — paideia-as-unicode declared COMPLETE (UNI-16 acceptance)

paideia-as-unicode is now feature-complete against the UNI-0 crate
specification and the UNI-11 public API freeze. The UNI-0..UNI-15
chain delivered the full semantic-shell Unicode substrate: UAX #15
normalization in all four forms (`nfc` + `norm`, with ASCII fast
path), UAX #29 extended-grapheme-cluster segmentation (`grapheme`),
UAX #11 East-Asian width with locale modes (`width`), UAX #14 line
breaking + `wrap_at_width` (`segment`), UAX #44 case folding with
Turkic variant (`case`), UAX #31 identifier predicates + UTS #39
`AllowedChars` profile (`ident`), the UCD General_Category / Script
/ Block adapter (`ucd`), the RFC 3629 streaming decoder (`utf8`), the
LSP position-encoding bridge for UTF-8 ↔ UTF-16 / UTF-32 column
converters plus `stream_is_nfc` (`lsp_bridge`), the fingerprint-golden
harness (`fingerprint`), and the three current consumers
(`paideia-as-shell-lex`, `-ast`, `-completion`) rewired through the
crate root.

  * **UNI-16 acceptance report** at
    `design/toolchain/paideia-as-unicode-acceptance.md` (550 lines) —
    §1 scope + chain-ticket closure matrix (17 tickets), §2 harness
    coverage inventory (24 fingerprint goldens, 21 proptest
    invariants, 19 criterion benches, 4 gated UCD sweeps, 2 fuzz
    targets, 4 drift-gate tests), §3 known-lossy inventory (LSP
    mid-char round-down, forced-break fallback, reserved
    `Confusable` variant, `WidthMode::Auto` planned-additive, UCD
    `Block` taxonomy drift), §4 five follow-ups F1-F5 (UCD 16.0
    upgrade dry-run, `WidthMode::Auto` resolver, `try_wrap_at_width`,
    confusables matrix, streaming NFC normalizer), §5 declaration
    of completion.

  * **17 UNI chain tickets closed** — #1587 UNI-0 (spec) through
    #1603 UNI-16 (acceptance). Issues #1588 UNI-1 (NFD/NFKC/NFKD),
    #1589 UNI-2 (case fold), #1590 UNI-3 (line break),
    #1591 UNI-4 (ident predicates + UTS #39), #1592 UNI-5 (UCD
    adapter), #1593 UNI-6 (fingerprint goldens), #1594 UNI-7 (UCD
    corpus sweep harness, gated), #1595 UNI-8 (criterion benches),
    #1596 UNI-9 (WidthMode locale), #1597 UNI-10 (proptest
    expansion), #1598 UNI-11 (API freeze + `public_api.golden`),
    #1599 UNI-12 (shell consumer wire-up), #1600 UNI-13 (LSP
    bridge), #1601 UNI-14 (`Utf8Decoder` fuzz), #1602 UNI-15
    (README + examples).

  * **Spec header** (`paideia-as-unicode-spec.md`) updated to
    `Status: COMPLETE at UNI-16 v0.37.0`; §Status-change v0.37.0
    block added; §12 change-log row added.

  * **lib.rs module header** updated to `Status: COMPLETE as of
    paideia-as v0.37.0` with pointer to acceptance report.

  * **workspace.version** bumped `0.36.82 → 0.37.0` (minor cadence
    matching the paideia-fmt FMT-17 v0.36.82 precedent).

Closes paideia-as#1603.

Co-Authored-By: Claude Opus 4.7 <noreply@anthropic.com>

## v0.36.82 — 2026-10-10 — Wave 72: paideia-fmt declared COMPLETE (FMT-17 acceptance)

paideia-fmt is now feature-complete. The FMT-0..FMT-16 chain closed
the full pipeline: trivia-preserving CST (`cst.rs`), span-containment
trivia attachment (`attach.rs`), Wadler Doc IR + classic "best"
layout (`doc.rs` + `layout.rs`), AST walker (`walker.rs`), item /
expression / type / pattern / attribute emitters (5 modules, ~4600
LOC combined), doc-comment grouping (`doc_comment.rs`), config
discovery (`config.rs`), corpus harnesses (idempotence,
parser-equivalence, comment-preservation), CLI integration
(`cmd_fmt.rs` with glob + `--list-different` + workspace default),
and the LSP range-formatting path (`range_formatting.rs`).

  * **FMT-17 acceptance report** at
    `design/toolchain/paideia-fmt-acceptance.md` (469 lines) —
    §1 scope, §2 harness coverage, §3 known-lossy inventory
    (lambda param-type side-table re-emission), §4 five
    follow-ups F1-F5 (filed as issues), §5 declaration of
    completion.

  * **lib.rs** module header updated to `Status: COMPLETE as of
    paideia-as v0.36.82`.

  * **Style spec** header (`paideia-fmt-style-spec.md`) updated to
    FROZEN v1.0 referencing this release.

  * **Housekeeping**: `#[warn(unused_imports)]` noise cleared
    (`NodeKind` in ast_eq, `TriviaAttachment` in doc_comment).

Co-Authored-By: Claude Opus 4.7 <noreply@anthropic.com>

## v0.36.81 — 2026-09-29 — Issue #1560 (Wave 57): @endian(be) signed-narrow (i16/i32) recipe; retire T0567 for the signed-narrow case

paideia-as#1560 extends the Wave-56 (#1508 / v0.36.80) `@endian(be)`
byte-swap lowering to signed narrow scalars (i16, i32). Wave 56
landed the swap for u8/u16/u32/u64/i64 and refused i16/i32 with
T0567 to prevent silent miscompile — `bswap r32` after a
`movsxd r64, [mem]` leaves stale sign-extension in the upper 32
bits and mis-reports the value's sign. Wave 57 lands the correct
three-instruction recipe on both sides and retires the
signed-narrow diagnostic.

  * **`emit_field_access.rs::emit_endian_load_swap_if_needed`**:
    after `emit_bswap_low_bits` reverses the low `field_size`
    bytes, the load path now appends a reg-reg `movsx`/`movsxd`
    for `field_signed && size in {2, 4}` — re-derives sign from
    the swapped low half and discards the stale upper bits left
    by the initial `movsx r64, word[mem]` (i16) or
    `movsxd r64, [mem]` (i32). i8 stays a no-op (endianness
    meaningless for a single byte); u8/u16/u32 and u64/i64 keep
    the pre-Wave-57 single-step recipe.

  * **`emit_field_access.rs::emit_movsx_widen_after_swap`** (new
    private helper): emits `movsx r64, r16` (size 2, opcode 0x0F)
    or `movsxd r64, r32` (size 4, opcode 0x63) — reg-reg form.
    Encoding_hint mirrors `emit_field_access_movsx_reg`'s
    convention so the encoder's existing dispatch through
    `encode_movsx → movsx_reg64` handles both.

  * **`emit_field_access.rs::emit_endian_store_swap_if_needed`**:
    the Wave-56 signed-narrow T0567 refusal is removed. The store
    side falls through to the same `mov r11, value_reg;
    swap-low r11; MovSized{width} [mem], r11` shape as u16/u32
    stores — no re-widen is needed because MovSized narrows the
    write to exactly `field_size` bytes and drops the stale
    upper bits left by `rol r16` / `bswap r32` on R11.

  * **`emit_field_access.rs::emit_bswap_low_bits`**: the
    signed-narrow refusal branch is removed. `field_signed` is
    now unconsulted inside the helper (renamed to `_field_signed`
    for clarity) — the byte-reversal itself is identical between
    signed and unsigned for a given width. T0567 remains as a
    defensive arm for truly unsupported widths (anything other
    than 1/2/4/8).

  * **`emit_walker_tests/endian_byteswap.rs`**: four new
    byte-exact tests pin the recipe —
    `i16_be_load_swap_and_sign_extend`,
    `i32_be_load_swap_and_sign_extend`,
    `i16_be_store_truncate_swap_narrow`,
    `i32_be_store_truncate_swap_narrow`. Each asserts the
    mnemonic sequence, every register operand, the ROL
    immediate (8), and — for movsx/movsxd — the encoding_hint's
    opcode and operand_size. All existing Wave-56 tests
    (u8/u16/u32/u64/i64 load and store; `@endian(le)` no-op;
    unannotated regression) remain byte-identical.

## v0.36.80 — 2026-09-28 — Issue #1508 (PAS-DEBT-B2-015): elaborator-side @endian(be|le) byte-swap insertion

paideia-as#1508 closes the deferred elaborator half of
paideia-as#1372 (v0.28-M1-003): `@endian(be|le)` on integral-scalar
struct fields — the parser already accepted the attribute and
stashed it on `StructFieldAttrTable` per field-name NodeId, but
the load/store paths ignored it. Wave 55 wires the annotation
through the struct registry into `EmitPassState` and inserts a
width-appropriate byte-swap:

  * **`StructRegistry`** (`crates/paideia-as-elaborator/src/
    struct_registry.rs`): grows a `field_endian:
    HashMap<RecordTypeId, Vec<Option<Endianness>>>` parallel to
    `fields`; `build_struct_registry` pushes into it at exactly the
    same sites as `field_descriptors`, so the (fields,
    field_type_nodes, field_endian) trio stays index-aligned. The
    existing alignment regression test grows one line asserting the
    third vector. Public `endian_of(type_id, index)` accessor for
    callers that don't need the whole map.

  * **`EmitPassState`** (`crates/paideia-as-elaborator/src/
    emit_pass_state.rs`): new sparse
    `struct_field_endian: HashMap<(RecordTypeId, u32), Endianness>`
    with `insert_field_endian` / `field_endian` accessors. Only
    annotated fields land in the map; the unannotated case is a
    HashMap-miss and adds zero per-field overhead on the hot path.

  * **`walker_pipeline.rs`** (`crates/paideia-as/src/cmd_build/`):
    right after `finalise_record_layouts`, iterates
    `registry.field_endian` and calls `insert_field_endian` for
    every `Some(endian)` entry — one-shot mirror that runs once per
    build.

  * **`emit_field_access.rs`** (`crates/paideia-as-elaborator/src/`):
      * `visit_field_access_with_reg` calls
        `emit_endian_load_swap_if_needed` after
        `emit_widening_load`. When the field carries `@endian(be)`,
        a width-matched byte-reversal is appended in-place on
        `dest_reg`:
          - u16 → `rol r16, 8` (66h; touches only low 2 bytes —
            safe because `movzx` left the high 48 zero).
          - u32 → `bswap r32` (0F C8+rd; zero-extends to r64).
          - u64 → `bswap r64` (REX.W 0F C8+rd).
        `@endian(le)` on the native little-endian x86_64 target
        emits no bswap (no-op preserved as intent annotation and
        as forward-compat for cross-target retargeting).
      * `visit_field_assign` calls
        `emit_endian_store_swap_if_needed` before the
        `mov [base+off], src`. When `@endian(be)`, the value is
        copied into R11 (caller-saved, outside SysV arg
        sequence, canonical scratch across
        `emit_store_record.rs` and `emit_int_match.rs`),
        byte-swapped in place, and the store's source register
        becomes R11. The caller's binding table entry for the
        original value stays intact — subsequent uses of the
        value binding get the pre-swap value unchanged.

  * **Signed-narrow scoping**: i8/i16/i32 with `@endian(be)`
    would need a post-swap `movsx` re-widen because their loads
    go through `movsxd` and their upper bits carry stale
    sign-extension after a `bswap` on the low width. Wave 55
    emits `T0567` and skips the byte-swap on both load and
    store sides so silent miscompile is impossible; a follow-up
    wave can land the three-instruction `mov-low; bswap;
    movsx-widen` recipe. u8/i8 (size 1) is emitted as a plain
    load/store — byte-swap on a single byte is the identity.
    u64/i64 share the same recipe (two's-complement).

  * **Byte-identity on the unannotated hot path.** Every existing
    fixture that touches struct fields keeps the pre-Wave-55
    load/store byte sequence: the two new helpers early-return on
    a HashMap-miss without touching the instruction stream, so
    only sources that literally write `@endian(...)` in the pdx
    change shape.

  * **Seven new tests** (`crates/paideia-as-elaborator/src/
    emit_walker_tests/endian_byteswap.rs`): five load-side
    (u16/u32/u64 Be, u32 Le no-op, unannotated u32 regression)
    and two store-side (u32 Be scratch+bswap+store, u64 Be
    likewise) plus the regression twin for the unannotated
    store. Pins mnemonic + operand shape end-to-end through the
    walker.

  * **Diagnostic code minted**: `T0567` — `@endian(be)` on signed
    narrow scalar (deferred sequencing).

  * **Closes** paideia-as#1508 (PAS-DEBT-B2-015).

## v0.36.79 — 2026-09-28 — Issue #1554 Slice E: recipe callees in return_record_cons_pass

paideia-as#1554 Slice E closes the Wave 54 (v0.36.78) known gap:
`populate_return_record_cons_slots` now folds every
record-returning stdlib recipe from
`enumerate_record_return_recipes()` into its `callee_info` map,
keyed by the trait-qualified spelling `"<trait_name>::<method_name>"`
that `walker_pipeline.rs`'s call-site scan stamps into
`CallMeta.callee_name` for source-level `Trait::method(...)` calls.
Recipe-callee App sites therefore now receive a persistent
caller-frame slot on the same footing as user-Let callees.

  * **`callee_info` recipe-injection loop** (`crates/paideia-as-
    elaborator/src/return_record_cons_pass.rs`): a second loop
    after the existing `layout_entries` walk iterates
    `enumerate_record_return_recipes()` and inserts a `CalleeInfo`
    for each entry. ABI is hard-wired to SysV (the entire recipe
    registry uses SysV today); the existing `classify_sysv` /
    `padded_slot_bytes` helpers are reused unchanged. Recipes with
    `PlacementShapeInner::Absent` (none today, defensive) are
    skipped. The recipe loop runs AFTER the user-Let loop so an
    (impossible in well-formed pdx) name clash resolves
    recipe-wins.

  * **Consequence for `CpuidOps::cpuid_leaf` callers**: an App
    calling the recipe now looks up a slot via
    `arena.caller_sret_slot_table().get(app_id)` in `emit_call.rs`
    and emits a single `lea rdi, [rbp - slot_disp]` (persistent
    slot) instead of the Slice B transient `sub rsp, 16; lea rdi,
    [rsp+0]`. The SysVRegs recipe splice branch's missing
    `add rsp, padded_slot` release (see Wave 54's "Known remaining
    gap" note in `stdlib_lowering/cpuidops.rs`) is now irrelevant:
    the transient bump never fires, so there is nothing to release.
    Caller-side RSP invariance across a record-returning recipe
    call is restored.

  * **User-Let callee behaviour is byte-identical.** No pre-Slice-E
    fixture changes shape: the user-Let population loop runs
    unchanged and the recipe loop only writes new keys (or
    overwrites recipe-shaped keys that user code cannot legally
    produce — `::` is rejected by the identifier lexer for plain
    Let bindings). The `memory_callee_single_call_allocates_one_
    slot`, `intpair_callee_allocates_persistent_slot_in_slice_d`,
    `scalar_returning_callee_produces_no_entries`, and
    `two_memory_calls_pack_non_overlapping_slots` tests all
    continue to pin the historical shape.

  * **Three new tests** (same file): `recipe_callee_cpuid_leaf_
    allocates_persistent_slot` (single recipe App → 16 B slot at
    `[RBP - 16]`, bump = 16); `recipe_callee_two_calls_pack_non_
    overlapping_slots` (two recipe Apps → two distinct slots,
    bump = 32); `mixed_user_let_and_recipe_callees_both_get_slots`
    (mixed caller → both slot kinds packed downward, user-Let
    at `-32`, recipe at `-48`, bump = 48).

  * **Docblock updates**: file-level "Slice E — recipe-callee
    participation" section added summarising the pattern and its
    call-site path via `is_valid_qualified_identifier`. No emit-
    side changes — the arena side-table `caller_sret_slot_table`
    is already the authoritative source for `emit_call.rs`'s
    persistent-vs-transient dispatch (Slice C landed that path;
    Slice E just widens who populates the table).

  * **Closes** the Wave-54 known-gap for issue #1524. Slice E
    unblocks a clean close of that issue: the recipe machinery is
    in place, the layout registry is populated, and the caller
    now allocates the persistent buffer that the recipe's sret
    stores target.

  * **Constraints honoured**: no changes to
    `enumerate_record_return_recipes()` itself, the recipe
    registry, or any pre-existing user-Let path. Classifier arms
    keep their `_ =>` wildcards for the `#[non_exhaustive]`
    `SysvReturnPlacement` / `MsReturnPlacement` enums (debt-
    catalog reminder).

## v0.36.78 — 2026-09-28 — Issue #1524 Wave 54: PAS-DEBT-B4-002 Path A landed — record-returning CpuidOps::cpuid_leaf recipe

paideia-as#1524 Wave 54 consumes the Wave 52 (#1558, v0.36.76 —
RecordCons App/arith field values) and Wave 53 (#1559, v0.36.77 —
`return_record_layout` + `skip_sret_splice` + recipe-registry loop)
plumbing to land the first record-returning stdlib recipe: `CpuidOps::
cpuid_leaf(leaf: u32, subleaf: u32) -> CpuidRegs`. One CPUID
execution now returns all four output registers packed into a
16-byte `CpuidRegs` record, replacing the two-call AD/BC idiom
(which stays registered for backwards compatibility with any
existing caller).

  * **`enumerate_record_return_recipes` populated** (`crates/paideia-
    as-elaborator/src/stdlib_lowering/mod.rs`): the registry now
    carries one entry — `CpuidOps::cpuid_leaf` with the field-exact
    CpuidRegs layout (4 × u32 at offsets 0/4/8/12, total 16 B,
    align 4 B) and `skip_sret_splice = true`. Consumed by
    `populate_return_record_layouts` (Wave 51/53 plumbing) which
    injects a synthetic `Symbol` keyed `"CpuidOps::cpuid_leaf"`
    into `arena.symbols_mut()`. `emit_call.rs`'s Slice B site
    probe reads that Symbol's `return_record_layout` and fires
    the caller-side sret prelude (`sub rsp, 16; lea rdi, [rsp+0]`)
    with args shifted (leaf → RSI, subleaf → RDX).

  * **`CpuidOps::cpuid_leaf` lowering arm** (`crates/paideia-as-
    elaborator/src/stdlib_lowering/cpuidops.rs`): 9-instruction
    recipe emitting `push rbx; mov rax, rsi; mov rcx, rdx; cpuid;
    mov_d [rdi+0..12], eax/ebx/ecx/edx; pop rbx`. RBX is bracket-
    saved (SysV callee-saved, CPUID clobbers EBX). Stores use
    `MovSized{W32}` narrow-width base+disp writes into the caller-
    allocated sret buffer whose pointer sits in RDI. The recipe
    carries `return_record_layout = Some(CpuidRegs)` and
    `skip_sret_splice = true`.

    Byte-exact splice (21 bytes total):
    `53  48 89 F0  48 89 D1  0F A2  89 07  89 5F 04  89 4F 08
    89 57 0C  5B`.

  * **`struct CpuidRegs` declared in the pdx surface** (`crates/
    paideia-as-stdlib/pdx/cpuid.pdx`): four u32 fields matching
    the recipe's registered layout field-exactly. New `cpuid_leaf`
    trait method appended to `trait CpuidOps` alongside the
    retained AD/BC pair. The pdx docblock is updated to describe
    the new preferred idiom while noting the AD/BC deprecation is
    soft (no `#[deprecated]` — pdx has no deprecation attribute
    plumbed to stdlib_lowering surfaces yet, so a `FIXME(deprecate)`
    doc note is the current channel).

  * **Test coverage**: byte-exact assertion for the `cpuid_leaf`
    splice; recipe-registry crosscheck (`cpuid_leaf_recipe_layout_
    matches_registry`) proving both sites publish the same
    `RecordLayout`; regression sanity for `cpuid_leaf_ad` /
    `cpuid_leaf_bc` (length + tail-byte fingerprint). The Wave 51
    `enumerate_record_return_recipes_starts_empty` test is replaced
    by `enumerate_record_return_recipes_registers_cpuid_leaf`
    (identical guard shape, now positive).

  * **Docblock refresh** (`cpuidops.rs`): the "retirement STILL
    DEFERRED" prose from v0.36.75 is retired; the new banner
    documents Path A landed at v0.36.78 with cross-refs to Waves
    46, 51, 52, 53, 54. Legacy Gap A/B/C prose retained as a
    "provenance only" block below the new banner for future
    archaeology.

## Known remaining gap — Slice E follow-up (does NOT block landing)

`populate_return_record_cons_slots` (Slice C) reads
`return_record_layout_table` (keyed by user-code Let IrNodeIds) to
allocate caller-side persistent sret slots. Recipe callees have no
Let, so App sites calling `CpuidOps::cpuid_leaf` fall back to the
Slice B transient path (`sub rsp, 16; lea rdi, [rsp+0]`). But the
SysVRegs recipe splice branch in `emit_call.rs` (line ~1405)
returns after splicing the recipe instructions, skipping the `add
rsp, padded_slot` release at line 1459 that only fires after the
CALL. Net effect: the recipe leaves RSP 16 B low across the splice.

The recipe machinery, tests, pdx surface, and Wave 53 plumbing all
land here so the follow-up (**Slice E**: extend
`populate_return_record_cons_slots` to enumerate recipe callees via
`enumerate_record_return_recipes`, allocating persistent slots for
their App sites) has a concrete first customer to test against.
Until Slice E lands, `CpuidOps::cpuid_leaf` is compile-recognised
but not runtime-safe end-to-end — that gap is a scoped follow-up
tracked in `.plans/scratch/CHANGELOG-1524-b4002-cpuid-retirement.md`.

Issue #1524 CANNOT cleanly close yet — Slice E is a prerequisite.
Wave 54 lands the machinery + tests; Slice E closes the retirement.

## v0.36.77 — 2026-09-28 — Issue #1559 Wave 51: stdlib-recipe return_record_layout participation + per-Symbol Slice C splice opt-out (PAS-DEBT-B4-002-followup Gaps B + C)

paideia-as#1559 Wave 51 lands the two plumbing pieces the Wave 46
blocker enumeration
(`.plans/scratch/CHANGELOG-1524-b4002-cpuid-retirement-attempt.md`)
identified as the joint blocker on any record-returning stdlib
recipe (Gap B = per-Symbol Slice-C splice opt-out; Gap C = recipe
participation in `Symbol::return_record_layout`). No historical
recipe changes byte-shape — the two new fields default to
`None` / `false` and the registry
(`enumerate_record_return_recipes`) starts empty. A follow-up wave
appends the first entry (record-returning `cpuid_leaf`) and
retires PAS-DEBT-B4-002 alongside.

  * **New `Symbol::skip_sret_splice` field** (`crates/paideia-as-ir/
    src/symbol.rs`) — an opt-out gating
    `emit_ret::emit_callee_sret_splice`. `false` on every existing
    constructor preserves the historical splice-on-record-return
    behaviour for every user-code record-returning callee (the
    `RecordCons`-body corpus Slice D folds). Excluded from
    `Hash`/`Eq`/`PartialEq` so an insert-then-populate flow stays
    idempotent, mirroring the `return_record_layout` field. New
    `Symbol::with_skip_sret_splice(bool)` builder plus symmetric
    unit tests (default-false, attaches-and-clears, not-part-of-
    identity, builder-chain composition with
    `with_return_record_layout`).

  * **New `LoweringRecipe::return_record_layout` /
    `LoweringRecipe::skip_sret_splice` fields**
    (`crates/paideia-as-elaborator/src/stdlib_lowering/mod.rs`) —
    recipe-side declaration surface for Gap C. Every existing
    recipe constructor (54 sites across barrierops, bitfieldops,
    bitmapops, bulkmemops, bytesops, checksumops, cpuidops,
    cryptoops, mldsaops, mmioops, msrops, pauseops, percpuops,
    refcountops, testloopops, tlbops) defaults both fields to their
    identity value (`None` / `false`), preserving byte-exact output
    for the historical stdlib corpus. Unit tests pin the invariant
    on a representative sample (rdmsr, cpuid_leaf_ad, spin_hint).

  * **`enumerate_record_return_recipes()` registry**
    (`crates/paideia-as-elaborator/src/stdlib_lowering/mod.rs`) — a
    top-level function returning `Vec<RecipeRecordReturn>` (the
    per-entry `(trait_name, method_name, layout,
    skip_sret_splice)`). Empty today; a future recipe that returns a
    record appends an entry, and no other plumbing changes.

  * **Extended `populate_return_record_layouts`**
    (`crates/paideia-as-elaborator/src/return_record_layout_pass.rs`)
    — after walking item-level Lets, iterates the recipe registry
    and injects a synthetic `Symbol` for each entry into
    `arena.symbols_mut()`, keyed
    `"<trait_name>::<method_name>"` (the exact spelling
    `emit_call.rs::resolve_stdlib_trait_method` produces on the
    caller side). Slice B's site probe — which reads
    `Symbol::return_record_layout` off `lookup_by_name(&target_name)`
    — then sees a recipe callee's record shape the same way it sees
    a user-code Lambda's. Sentinel `ir_node = u32::MAX` keeps
    `lookup_by_ir_node` scans safe (no real Lambda reaches
    2^32 - 1). Unit tests pin (a) no-op when the registry is empty
    and (b) the synthetic Symbol shape matches what
    `lookup_by_name` returns for the injected key.

  * **Slice-C gate in `emit_ret::emit_callee_sret_splice`**
    (`crates/paideia-as-elaborator/src/emit_walker/emit_core.rs`) —
    added a single `if sym.skip_sret_splice { return; }` check
    right after the `return_record_layout` early-return. When
    `false` (default), the splice fires as before — every existing
    Slice C / D fixture stays byte-identical. When `true`, the
    enclosing Lambda's body owns the return-value packing (a hand-
    written `unsafe { block: { ... } }` raw-asm body, or a
    recipe-synthetic Symbol whose caller-inlined instructions did
    the packing directly). Two new emit-walker tests exercise the
    gate: (a) a Memory-placed callee with the flag emits no
    `sub rsp, 32` / `mov rax, rdi`, (b) the gate is per-Symbol —
    two callees walked in the same session diverge based on their
    own flag setting.

  * **Cross-carry in `resolve_names`** (`crates/paideia-as/src/
    cmd_build/resolve_names.rs`) — the rename pass now carries the
    Slice-C splice-suppression flag across, mirroring the
    `return_record_layout` carry landed in Slice A. Without this a
    recipe-synthetic Symbol renamed by `resolve_names` would
    silently lose its opt-out on any Lambda-emission path.

  * **B4-002 (cpuid_leaf) retirement — now unblocked pending a
    single implementation wave.** The two plumbing gaps this issue
    landed close the machinery half of the Wave 46 blocker
    enumeration. A follow-up wave that (i) drops a
    `RecipeRecordReturn` entry for
    `CpuidOps::cpuid_leaf(l:u32, s:u32) -> CpuidRegs` into the
    registry, (ii) authors the SysVRegs recipe whose instructions
    write the CPUID output directly into `[RDI + 0/4/8/12]` (the
    caller-side sret pointer, per Slice B's arg-shift), and (iii)
    stamps `skip_sret_splice = true` on the recipe metadata,
    retires PAS-DEBT-B4-002. No further elaborator surgery is
    required — Slice B's caller-side probe picks up the layout via
    the synthetic Symbol, and Slice C's gate suppresses the
    duplicate callee-side splice.

  * Tests: 10 new (4 in `paideia-as-ir/src/symbol.rs`, 2 in
    `paideia-as-elaborator/src/stdlib_lowering/mod.rs`, 2 in
    `paideia-as-elaborator/src/return_record_layout_pass.rs`, 2 in
    `paideia-as-elaborator/src/emit_walker_tests/sret_slice_c.rs`).

Cross-refs:
`.plans/scratch/CHANGELOG-1559-stdlib-recipe-return-layout.md`,
`.plans/scratch/CHANGELOG-1524-b4002-cpuid-retirement-attempt.md`
(Wave 46 Gap B/C enumeration; both now landed).

## v0.36.76 — 2026-09-27 — Issue #1558 Wave 50: RecordCons field-value arm extension (PAS-DEBT-B4-002-alt)

paideia-as#1558 Wave 50 extends
`emit_record_cons_field_stores_into_sret_buffer`
(`crates/paideia-as-elaborator/src/emit_walker/emit_core.rs`) so a
record-returning callee whose body has field values richer than a
bare `Literal` or `Var` still populates the callee-local sret
source buffer correctly, instead of silently skipping the field
and leaving whatever the raw stack held. This is Gap A from the
Wave 46 blocker enumeration
(`.plans/scratch/CHANGELOG-1524-b4002-cpuid-retirement-attempt.md`)
and the local half of the two-track cpuid_leaf-retirement plan
(the "PAS-DEBT-B4-002-alt" branch, addressing App / arithmetic
field values without touching stdlib-recipe layout participation).

  * **New field-value arms** in the Slice D helper:
    - `IrKind::App` with a bit-arithmetic operator (`&` / `|` /
      `<<` / `>>`; discriminated via the shared
      `operator_lexeme_of` lookup) emits
      `mov rax, arg0; op rax, arg1; mov [rsp+offset], rax`. Only
      flat `Var` / `Literal` operands are in scope — nested App
      (App-inside-App) hits T0578, since the single-instruction
      seam clobbers RAX with no spill discipline.
    - `IrKind::App` as a function call routes through the existing
      `emit_call_expr` (the same expression-position path
      `visit_lambda` uses), landing the SysV/MS integer return in
      RAX; the arm then splices `mov [rsp+offset], rax`. Suitable
      only for scalar-returning callees for now — a record-
      returning callee lowers its own caller-side sret prelude and
      lands the record in a distinct frame slot rather than in
      RAX (Gap A residue).
    - `IrKind::FieldAccess` routes through
      `visit_field_access_with_reg(dest=RAX)` so the existing
      width-dispatch helper drives the load, then splices the
      sret-slot store. Handles the `FieldAccess(Deref(Var))`
      shape; other receiver shapes (`FieldAccess(App)`,
      `FieldAccess(FieldAccess)` — the nested `cpuid_leaf_ad(l,s).ad`
      chain) still fire T0578 pending a caller-slot spill for the
      intermediate record.

  * **T0578 diagnostic minted** in
    `crates/paideia-as-diagnostics/catalog.toml`. Fired by the
    same helper on any field value whose `IrKind` is outside the
    recognised set, or on a supported kind whose sub-shape is not
    yet lowered (bit-arith on nested App, App-call with no
    call_sites metadata, non-flat operator operands). Every fire
    names the offending IrKind + field index + offset so a
    downstream fix knows exactly which shape to teach the arm
    about. Promotes the previously-silent gap from "slot reads
    back as uninitialised stack" to a build-halting error. The
    Slice D docblock's original "T0522" placeholder is retired —
    that code was already assigned to the non-exhaustive-match
    diagnostic; T0578 is the next available slot.

  * **Slice D docblock rewritten** on
    `emit_record_cons_field_stores_into_sret_buffer` to enumerate
    the Wave 50 arm set and the T0578 fallback, replacing the
    original "any other kind is silently skipped" note. The
    Literal / Var arms remain byte-identical for byte-shape
    regression parity with the pre-Wave-50 fixture surface.

  * **4 new tests** in
    `crates/paideia-as-elaborator/src/emit_walker_tests/sret_slice_d.rs`:
    - `record_cons_body_populates_from_bit_and_of_literals` —
      pins the `mov rax, imm; and rax, imm; mov [rsp+0], rax`
      sequence for a `(0xdead & 0xff)` field followed by a bare
      Literal store, proving the App-operator arm advances the
      emission cursor cleanly and the Literal-arm regression
      holds.
    - `record_cons_body_populates_from_bit_shr_of_var_and_literal`
      — pins the Var-operand path (SysV param 0 → RDI) through
      the same arm plus a Var-field-value regression via
      `local_bindings` shared lookup.
    - `record_cons_body_populates_from_field_access_deref_var` —
      pins the FieldAccess arm's width-dispatch load + sret store
      pair, using a source RecordLayout registered on the walker
      and `mark_field_access_handled` to keep the flat walker
      from double-emitting.
    - `record_cons_body_unsupported_field_value_shape_fires_t0578`
      — asserts T0578 fires with the offending IrKind (`Cast`)
      named in its message AND that a neighbouring Literal field
      still emits its store, so a single unsupported field does
      not abort the whole loop.

  * **cpuid_leaf composition status**: PARTIAL. The bit-arithmetic
    and FieldAccess arms cover a `.pdx` wrapper like
    `Pair { a: x & 0xff, b: p.f }` where each field value is a
    single flat operation on locals. The exact cpuid_leaf shape
    (`(cpuid_leaf_ad(leaf, sub) & 0xffffffff) as u32`) still hits
    T0578 on two counts: the outer `... as u32` is an
    `IrKind::Cast` (Wave 50 out-of-scope), and the arithmetic
    argument is itself an App (`cpuid_leaf_ad(...)` — a nested
    App inside a bit-arith App, which the flat-operand classifier
    refuses). A follow-up that lifts either (a) intermediate
    `let`-binding to hoist the App result into a bare Var, or (b)
    the Cast-and-nested-App-lowering into the arm set,
    unblocks the retirement.

  * **Constraints observed**:
    - Slice D interface signature (`emit_record_cons_field_stores_into_sret_buffer`
      arguments) unchanged.
    - Literal / Var arms emit byte-identical instruction streams
      to pre-Wave-50 output (existing Slice D tests untouched).
    - SysV/MS ABI split preserved — new arms use the same
      `RSP`-relative disp shape the sret helpers on both sides
      read from.
    - Non-exhaustive `IrKind` wildcard preserved through the
      `other =>` arm.
    - Encoder pitfalls dodged: no `test rN,rN`, no `and r11,
      imm64`, no reserved-label collisions.

  * **Files touched**:
    - `Cargo.toml` — workspace.version 0.36.75 → 0.36.76.
    - `CHANGELOG.md` — this entry.
    - `crates/paideia-as-elaborator/src/emit_walker/emit_core.rs`
      — App / FieldAccess arms, T0578 helper, 4 private helper
      functions (`emit_bit_arith_field_value_into_rsp_slot`,
      `emit_call_field_value_into_rsp_slot`,
      `emit_field_access_field_value_into_rsp_slot`,
      `emit_sret_slot_store_from_rax`, `classify_flat_operand`)
      + `FlatOperand` sum type, docblock rewrite.
    - `crates/paideia-as-elaborator/src/emit_walker_tests/sret_slice_d.rs`
      — 4 new tests + `FieldAccessInfo` / `RecordTypeId` imports.
    - `crates/paideia-as-diagnostics/catalog.toml` — T0578 entry.
    - `.plans/scratch/CHANGELOG-1558-recordcons-arith-values.md`
      — scratch changelog.

## v0.36.75 — 2026-09-27 — Issue #1524 Wave 46: cpuid_leaf retirement re-attempt (PAS-DEBT-B4-002)

paideia-as#1524 Wave 46 re-attempts `cpuid_leaf_ad`/`cpuid_leaf_bc`
retirement now that #1554 Slices A-D (v0.36.68..v0.36.71) have
landed the reference record-return machinery. **Verdict:
RETIREMENT STILL DEFERRED** — three specific gaps between Slice A-D
and the composition shape `cpuid_leaf` needs. Doc-only landing;
no behavioural change; recipe pair unchanged.

  * **cpuidops.rs docblock** — Retirement-status section rewritten
    against v0.36.75 reality. Blockers 1-5 from the Wave 35 gap
    enumeration are now resolved by Slice A-D; Blocker 6 (register-
    pair unpack) is partially resolved via Slice C's persistent
    caller frame slot + Slice D's post-CALL RAX/RDX spill. Three
    NEW gaps identified:
    - **Gap A**: Slice D's `emit_record_cons_field_stores_into_sret_buffer`
      supports only `IrKind::Literal` + `IrKind::Var` field values;
      `cpuid_leaf`'s field values are `App` (call to
      `cpuid_leaf_ad`/`bc`) plus arithmetic (shift + mask + `as u32`
      cast), which the arm silently skips.
    - **Gap B**: A raw-asm body (`unsafe { block: { cpuid; mov
      [rdi+…], … } }`) is clobbered by Slice C's unconditional
      `emit_callee_sret_splice`, which appends copies from an
      uninitialised source buffer over the hand-written stores.
      The `@no_frame` opt-out is a semantic overload here.
    - **Gap C**: `stdlib_lowering` recipes do not participate in
      `Symbol::return_record_layout` — trait-method resolution
      does not run `populate_return_record_layouts` for the
      substituted callee, so any sret-shaped recipe lacks the
      side-table entry `emit_call.rs`'s Slice B probe reads.

  * **B4-003 status noted** — `MlDsa65::sign` (paideia-as#1525) is
    NOT similarly retirable: it already uses Choice A (caller-
    allocated 3309-byte output buffer + `i64` status return in RAX),
    the intended extern-C ABI shape shared by every crypto FFI
    thunk. Not a record-return workaround.

  * **Follow-up ticket sketches**:
    - **PAS-DEBT-B4-002-followup** — stdlib-recipe participation in
      `return_record_layout` side-table + per-recipe Slice C splice
      opt-out (Gaps B + C).
    - **PAS-DEBT-B4-002-alt** — extend Slice D's RecordCons body
      arm to handle App / arithmetic field values (Gap A).
    Either one alone unblocks the record-returning `cpuid_leaf`.

  * **Cargo.toml** — workspace.version 0.36.74 → 0.36.75.

  * **No source-of-truth code changes.** `cpuidops.rs` recipes
    (`cpuid_leaf_ad`/`cpuid_leaf_bc`) unchanged; test surface
    unchanged. paideia-os callers already use raw `cpuid` inside
    `unsafe { block: { … } }` (`src/kernel/core/smp/topology.pdx`),
    not the typed AD/BC intrinsics — no callsite churn needed.

  * Scratch changelog: `.plans/scratch/CHANGELOG-1524-b4002-cpuid-retirement-attempt.md`.

## v0.36.74 — 2026-09-27 — Issue #1556: `@macro_expand` compile-time driver (PAS-DEBT-B7-001-b)

paideia-as#1556 lands the compile-time `@macro_expand([<macro>, "<input>"])`
top-level directive so cmd_build can exercise `expand_macro` and
`match_structured` end-to-end ahead of R221.M4's user-facing
`foo!(...)` invocation syntax. Unblocks paideia-as#1529 (B7-001
codes-corpus) and paideia-as#1530 (B7-002 reflection-corpus M-code
half).

  * **paideia-as-ast** — New `macro_expand_directive` module: sparse
    `MacroExpandDirectiveTable` on `AstArena` holds an ordered
    `Vec<MacroExpandDirective>` populated at parse time. Accessors
    `macro_expand_directives()` / `_mut()` mirror the existing
    `functor_attr` / `struct_attr` side-table shape.

  * **paideia-as-parser** — New `parse_macro_expand_directive` module
    hooks a `TokenKind::At` arm into `parse_item`. Recognises
    `@macro_expand([<Ident>, "<StringLit>"])` (optionally followed by
    `;`), strips the string literal's surrounding quotes, and pushes
    one entry into the arena's directive table. Returns a
    `NodeKind::Placeholder` NodeId so the source-file loop's
    per-iteration item invariant holds. Recovery lists in
    `parse_source_file` gain `TokenKind::At` as a recognised item
    start-point. Diagnostics: P0100 for unknown top-level `@` name,
    missing `(` / `[` / `,` / `]` / `)`, or non-ident / non-string
    argument.

  * **paideia-as-elaborator** — New `macro_expand_pass` module:
    `run_macro_expand_directives(arena, source, root, sink)` walks the
    directive table, resolves each entry's macro name against
    top-level MacroDecls (recursing through Module / Structure /
    Functor bodies), invokes `match_structured` on the pattern-elems
    of each rule, and — on the first successful match — hands the
    bindings to `expand_macro`. Every diagnostic (M0308 no-match,
    M0309 unbound meta, M0310 rep-count mismatch, M0311 recursion
    limit, M0314 template rep misuse) routes into the caller's
    DiagnosticSink. Introduces a new M0315
    (`M_MACRO_NOT_FOUND`) for the "referenced macro not in scope"
    case — slots into the existing M0308..M0315 macro range.

  * **paideia-as/src/cmd_build/mod.rs** — Calls
    `run_macro_expand_directives` immediately after
    `validate_file_module_mapping` and before the effect-cap coupling
    check; gated on `!parse_errored && !lex_errored` so a broken tree
    does not add cascade noise on top of parse failures.

  * **INTERNAL-ONLY.** The `@macro_expand` annotation is a
    compile-time driver hook, not a user surface. Once R221.M4 lands
    user-facing macro invocation syntax the directive can retire
    (Slice D of B7-001).

  * **Tests.** Elaborator's `macro_expand_pass` module test suite
    covers identity, missing macro name (M0315), unmatched arity
    (M0308), the empty-table no-op, and the nested-module resolver
    path. Parser's `parse_macro_expand_directive` module test suite
    covers happy-path recording, multi-directive ordering, and P0100
    on both unknown attribute name and missing bracket.

## v0.36.73 — 2026-09-27 — Issue #1553: retire unreachable fixup-pass U1610 (closes #1488)

paideia-as#1553 retires the user-facing U1610 (`unresolved-label`)
emission in `crates/paideia-as/src/cmd_build/fixup.rs`. Wave 28
(paideia-as#1488) attempted a `.pdx` fixture that would reach this arm
and could not author one: `parse_operand_from_ast`
(`crates/paideia-as-elaborator/src/unsafe_walker/operand.rs:93,125,182`)
only produces `Operand::LabelRef` when the identifier is already
registered in the per-block `labels` map, and otherwise falls through
to `Operand::SymbolRef` (link-time resolution). The elaborator's own
U1610 guard at
`crates/paideia-as-elaborator/src/unsafe_walker/process_stmt.rs:215-232`
therefore catches every user-authored unresolved label before encoding
begins — reaching the fixup arm requires an `emit_*` site that
synthesised a `LabelRef { name }` without a paired
`insert_label(name, ...)`, which is an elaborator invariant violation,
not a user diagnostic.

  * **fixup.rs** — `patch_label_fixups` no longer takes `strict_mode`,
    `sink`, `arena`, `instructions`, or `file`. The `None` arm now
    `panic!`s with a bug-report message naming the missing label, the
    `.text` offset, and the instruction size. Users cannot reach this
    branch; the panic is the ICE story if an elaborator regression
    ever wires up a stray `LabelRef`.

  * **elf.rs / pe.rs** — Both call sites dropped the four extra args
    and the `let strict_mode = true;` scaffolding. The elaborator's
    diagnostic sink is still threaded through the emitters for
    encoder/emitter diagnostics (B1703/B1704/B1705/B1706); only the
    fixup pass no longer takes it.

  * **diagnostics.rs** — Removed the `unresolved_label` U1610 builder
    and the `node_for_fixup` reverse-lookup helper (with its unit
    test), and dropped the `paideia_as_encoder::LabelFixup` import.
    `span_of`, `find_failing_instruction`, `encoder_error`,
    `encoder_warn`, `symbol_layout_invalid`, and
    `function_symbol_no_offset` are preserved — they cover the
    encoder/emitter diagnostics still routed through the sink.

  * **typed_encoder_diagnostics.rs** — Deleted the ignored placeholder
    `unresolved_label_typed_diagnostic_in_sarif` test that Wave 28
    (paideia-as#1488) left behind, since no fixture can reach the
    retired code path. Elaborator-side U1610 regression coverage
    already lives in
    `paideia-as-elaborator/tests/unsafe_walker/top_level.rs` around
    lines 1433 / 1463. Closes paideia-as#1488.

  * **label_patches.rs** — Header updated to reflect the retirement
    (integration behaviour is unchanged; the U1610 sentence was
    stale).

The `U1610` diagnostic code itself is unaffected — the elaborator's
`unsafe_walker/diag.rs` remains the canonical (and only) emitter, and
the catalog registration in the elaborator crate stays intact.

## v0.36.72 — 2026-09-27 — Issue #1555: TCO Shape E' (3-inst trailing pop-bracket, upstream Push)

paideia-as#1555 adds Shape E' to `crates/paideia-as-ir/src/opt/tailcall.rs`
— the 3-inst tailcall window `[Call SymbolRef; Pop r; Ret]` whose
matching `Push r` lives upstream in the function prologue rather than
adjacent to the Call. Motivating sites: `nvme_log_smart_fetch` and
`nvme_log_error_info_fetch` in
`paideia-os/src/kernel/core/cap/nvme_admin_events.pdx`, where
`push rbx` sits 10+ instructions before `call nvme_get_log_page` and
Wave 35's Shape E (4-inst adjacent window) does not fire.

  * **Matcher** — inserted between Shape E and Shape A in
    `TailCallPass::apply`. Structural check: `ids[i]=Call sym`,
    `ids[i+1]=Pop r`, `ids[i+2]=Ret`. Owner-required (empty owner
    aborts), consistent with Shape C. Backward walk through `ids`
    from position `i-1`, bounded by the enclosing function's
    `instr_owner` span, refuses on any intervening branch
    (`Jmp` / `Jcc(_)` / `Call` / `FarJmp`) — leaf-ish assumption.
    Stack-shape safety: the first Push encountered walking backward
    MUST be the matching one (same reg as the trailing Pop); a
    mismatched Push or any intervening Pop refuses silently to
    avoid rewriting unbalanced brackets.

  * **Rewrite** — `ids[i]` (was Call) is mutated to `Pop r`
    (mnemonic + operands replaced); `ids[i+1]` (was Pop r) is
    mutated to `Jmp SymbolRef(target_sym)`; `ids[i+2]` (Ret) is
    removed. The upstream Push is deliberately preserved — it
    belongs to the function's prologue and other code (register
    spills, later Pop, callee-save discipline through the body)
    may depend on it. Result window: `[..., Push r, ..., Pop r,
    Jmp sym]` — the Pop runs before the branch, restoring the
    callee-save value; the Jmp reuses the caller's return
    context, keeping the stack balanced. Success diagnostic
    `O1524`; refusals reuse `O1516` with a distinct shape name
    "direct trailing pop-bracket".

  * **Safety guard extension** — `tco_arena_blocker_with_earlier`
    wraps the existing `tco_arena_blocker` without touching its
    internal logic (per PAS-DEBT-B3-002 preservation directive).
    New signature adds `earlier_span_start: Option<IrNodeId>`.
    When `None`, behaves exactly like `tco_arena_blocker` —
    backward-compatible for Shapes A/D/E/B/C which do not call it.
    When `Some(push_id)`, additionally scans `[push_id, call_id)`
    for `IrKind::Handle` / `IrKind::HandlerValue` nodes and for
    `HandlerSideTable` entries whose Handle-id or op-body-id lands
    in that upstream range. A handler installed between the
    prologue Push and the Call would corrupt the callee-save
    restore (the Pop would read a value from before the handler
    frame's teardown). Capability-boundary checks stay attached to
    the call site itself (already handled by the base blocker) —
    the earlier span is straight-line code in the same enclosing
    function, so its declared caps match by construction.

  * **Tests** — four new tests in
    `crates/paideia-as-ir/src/opt/tailcall.rs`:
    `wave27_shape_e_prime_rewrites_trailing_pop_bracket_with_upstream_push`
    (positive: `push rbx; mov; mov; call sym; pop rbx; ret` →
    `push rbx; mov; mov; pop rbx; jmp sym`; asserts O1524 message
    and prologue-push ID);
    `wave27_shape_e_prime_refuses_when_branch_intervenes_between_push_and_call`
    (negative: intra-function Jmp between Push and Call → O1516
    refusal with "branch between prologue push and call" reason);
    `wave27_shape_e_prime_refuses_when_handler_installed_before_call`
    (negative: `IrKind::Handle` node between Push and Call → O1516
    with "handler-install boundary" reason; a Mov between Push and
    Call defeats Shape E's 4-inst adjacent window so the 3-inst
    matcher is what actually fires);
    `wave27_widened_blocker_matches_base_when_earlier_span_none`
    (guard-helper: `None` earlier_span → base behaviour; `Some`
    with Handle in range → EffectHandlerInstalling).

  * **Motivating-site fit** — the 2 fetchers in
    `nvme_admin_events.pdx` present exactly the physical shape
    Shape E' matches: a single `push rbx` in the prologue, a
    straight-line body (no branches, no nested pushes), a
    `call nvme_get_log_page`, and a trailing `pop rbx; ret`.
    Both fire Shape E' after this wave and gain the direct tail
    branch, closing the last gap Wave 35 left open.

  * **Version** — workspace.package.version bumped 0.36.71 →
    0.36.72. Scratch changelog at
    `.plans/scratch/CHANGELOG-1555-tailcall-shape-e-prime.md`.

## v0.36.71 — 2026-09-27 — Issue #1554 Slice D: RecordCons emit arm + pair-unpack gate lift

PAS-DEBT-B4-002 (paideia-as#1554) Slice D closes the record-return
loop end-to-end. Slice A landed the parser + `return_record_layout`
side-table (v0.36.68); Slice B landed the caller-side sret
prelude/postlude in `emit_call.rs` (v0.36.69); Slice C landed the
callee-side sret splice + persistent caller frame slot (v0.36.70)
but flagged that the callee's sret source buffer was allocated but
never populated — the `-> 0` scaffolding fixtures returned
uninitialised bytes. Slice D:

  * **Piece 1 (RecordCons emit arm)** — `emit_visit_lambda.rs`
    grew an `IrKind::RecordCons` body arm that arms the pending
    first-instruction shim, marks the RecordCons handled (so the
    flat pass at `walk.rs` doesn't re-dispatch to the cap-mint
    `visit_record_cons` and fire T0518), and calls `emit_ret`. The
    actual field stores land in
    `emit_walker/emit_core.rs::emit_record_cons_field_stores_into_sret_buffer`,
    a new helper spliced into `emit_callee_sret_splice` right
    after its `sub rsp, padded_size` and before the aggregate-
    return helper's copy/load sequence. The helper walks the
    RecordCons children (canonical `[type_name, values...]` per
    `lower/record_cons.rs`) in step with the callee's
    `return_record_layout.fields`, emitting `mov [rsp + offset],
    value` for each — Literal → imm32-sign-extended mov, Var →
    `local_bindings` lookup → mov reg. Non-record-cons bodies
    (`-> 0` scaffolding, nested-call bodies) leave the buffer
    unpopulated exactly as Slice C did — a follow-up T0522
    diagnoses unsupported field-value shapes once fixture pressure
    demands it.

  * **Piece 2 (caller-side pair-unpack gate lifted)** — the
    Memory-only slot-allocation gate in
    `return_record_cons_pass::populate_return_record_cons_slots`
    is lifted (was `matches!(info.shape, PlacementShapeInner::Memory)`;
    now `!matches!(info.shape, PlacementShapeInner::Absent)`).
    Register-return placements (IntSingle, SseSingle, IntPair,
    IntSse, SseInt, SsePair, XmmSingle) now allocate a persistent
    `[RBP + disp]` destination slot so the post-CALL splice in
    `emit_call.rs::emit_call_args_and_call` writes RAX / RDX /
    XMM0 / XMM1 into a durable buffer the caller can read from.

  * **`@no_frame` fallback** — a caller marked `@no_frame` has no
    RBP anchor, so the persistent slot's `[RBP + disp]` addressing
    is invalid. Slice D adds two guards to preserve Slice B byte
    identity for those callers:
    - `emit_call.rs`'s `is_caller_no_frame` computes
      `self.state.is_lambda_no_frame(lambda_node_id.get())` and
      clears `persistent_slot` when true → the caller-side path
      falls back to Slice B (transient `sub/lea/add` for Memory;
      scalar-shape for register-return, no post-CALL unpack).
    - `emit_visit_lambda.rs`'s sret prologue-bump block is wrapped
      in `if !is_no_frame { ... }` so the `sub rsp, N` never fires
      for a frameless caller. The pass still writes an entry into
      `caller_sret_frame_bump_table`, but the emit path discards
      it.

    The `sysv_intpair_16b_leaves_call_emission_byte_identical_to_scalar`
    test in `sret_call_wiring.rs` (which marks its caller `@no_frame`
    via `state.mark_lambda_no_frame`) still passes byte-identically.

### Non-exhaustive-match hygiene

`SysvReturnPlacement`, `MsReturnPlacement` and `AggregateClass`
remain `#[non_exhaustive]`; every classifier in this slice
(`PlacementShapeInner::from_sysv/ms`) carries the required wildcard
arm. `emit_record_cons_field_stores_into_sret_buffer`'s value-kind
match uses `_ => { /* deferred T0522 */ }` for the same reason.

### Encoder pitfalls avoided

  * Field stores use `Operand::MemSib { base: RSP, index: None,
    scale: X1, disp }` + `Operand::Imm64(literal)` — encoder
    narrows to `48 C7 <ModRM> <SIB> <disp8|disp32> <imm32>` (the
    generic Mov `[Mem, Imm]` arm; not the `and r11, imm64` shape
    called out in the encoder-pitfalls memory).
  * `test rN, rN` is not emitted in any of Slice D's new paths.
  * All labels are synthetic ids from `alloc_synthetic_id` — no
    reserved-keyword collision on `loop` / `if` / `let`.

### Pieces 3-5 status

  * **Piece 3 (Symbol return_record_layout for record-literal
    returns)**: already covered by Slice A's
    `populate_return_record_layouts` — it walks every item-level
    Let with a `TypeFnPtr` annotation whose `ret` is a record type,
    which is exactly the fixture shape (`fn (..) -> record { ... }
    = fn (..) -> RecName { .. }`). No new code needed; Slice D's
    unit tests instantiate the same arena state the pass would
    produce.
  * **Piece 4 (end-to-end fixture test)**: two `.pdx` fixtures land
    under `tests/data/sret_slice_d/` —
    `sret_16b_pair_recordcons.pdx` (IntPair register return with
    parameter forwarding) and `sret_24b_memory_recordcons.pdx`
    (Memory placement with literal field values). The four
    `sret_slice_d.rs` unit tests exercise the byte-shape at the
    walker level (arena-driven, no compiler-driver dependency).
    Runtime execution of the `.pdx` fixtures in a stub environment
    is left to a follow-up when the `paideia-os` side picks up the
    end-to-end pipeline.
  * **Piece 5 (B4-002 / B4-003 retirements — cpuid_leaf,
    mldsa65_sign)**: deferred to their own tickets. The
    `stdlib_lowering/cpuidops.rs` retirement requires an
    `ArgConvention::SysVRegs`-shaped recipe rewrite where the
    recipe's "returns a u64 via RAX" contract flips to "returns
    `CpuidRegs { eax, ebx, ecx, edx }` via IntPair pair-unpack" —
    a substantial recipe-framework revision (see
    `stdlib_lowering/mod.rs`'s ArgConvention docblock). Similarly
    `mldsa65_sign` needs `ReturnConvention` sensing at the recipe
    level plus a change to caller-side arg counting (the 3309-byte
    output-buffer parameter goes away). Both are tracked
    separately in paideia-as#1524 and paideia-as#1525 — Slice D
    unblocks them at the machinery level; the callee-side recipe
    conversions land as their own PRs.

### Version + files

- `Cargo.toml` `workspace.package.version` → `0.36.71`.
- `crates/paideia-as-elaborator/src/emit_walker/emit_core.rs`:
  new `emit_record_cons_field_stores_into_sret_buffer` helper +
  splice call in `emit_callee_sret_splice`. Docblocks on
  `emit_ret` and `emit_callee_sret_splice` refreshed to reflect
  the Slice D contract.
- `crates/paideia-as-elaborator/src/emit_visit_lambda.rs`:
  `IrKind::RecordCons` body arm added; sret prologue-bump block
  wrapped in `if !is_no_frame`.
- `crates/paideia-as-elaborator/src/emit_call.rs`:
  `is_caller_no_frame` guard on `persistent_slot`; Piece-4
  splice narrative updated ("dormant" → "active"); dead-code
  allow retired.
- `crates/paideia-as-elaborator/src/return_record_cons_pass.rs`:
  Memory-only gate lifted; `PlacementShapeInner::Register`
  `#[allow(dead_code)]` retired; `intpair_callee_does_not_allocate_slot`
  test renamed and inverted to
  `intpair_callee_allocates_persistent_slot_in_slice_d`; module
  docblock refreshed.
- `crates/paideia-as-elaborator/src/emit_walker/walk.rs`:
  pre-pass gate added for `Lambda → RecordCons` bodies — mirrors
  the sibling `Lambda → EnumCons` pre-mark (#1224) so the
  id-preorder flat pass at line 624 does NOT re-dispatch to the
  cap-mint `visit_record_cons` (which would fire T0518 on Slice D
  fixture shapes with field-count ≠ 4).
- `crates/paideia-as-elaborator/src/emit_walker_tests.rs`:
  `#[path]` module declaration for `sret_slice_d`.
- `crates/paideia-as-elaborator/src/emit_walker_tests/sret_slice_d.rs`
  (new): five tests covering RecordCons-body population (Memory
  and IntPair), non-RecordCons body no-op, IntPair caller with
  frame emits persistent slot + pair-unpack, and `@no_frame`
  fallback byte identity.
- `tests/data/sret_slice_d/sret_16b_pair_recordcons.pdx` (new):
  parameter-forwarding IntPair fixture.
- `tests/data/sret_slice_d/sret_24b_memory_recordcons.pdx` (new):
  literal-populated Memory fixture.

### Scratch changelog

Full narrative + Piece-5 deferral rationale in
`.plans/scratch/CHANGELOG-1554-sliceD-recordcons-emit.md`.

## v0.36.70 — 2026-09-27 — Issue #1554 Slice C: callee-side sret splice + persistent caller slot

PAS-DEBT-B4-002 (paideia-as#1554) Slice C completes the record-return
machinery. Slice A wired the parser + `return_record_layout` side-
table (v0.36.68); Slice B wired the caller-side sret prelude/postlude
in `emit_call.rs` with a transient stack slot released around the
CALL (v0.36.69). Slice C:

  * Adds two side-tables in `paideia-as-ir`: `CallerSretSlotTable`
    keyed by App IrNodeId → `CallerSretSlot { rbp_disp, padded_size }`,
    and `CallerSretFrameBumpTable` keyed by caller Lambda IrNodeId →
    total sret bump bytes. See `sret_frame_slots.rs`.
  * Adds `return_record_cons_pass::populate_return_record_cons_slots`
    in the elaborator: walks every Lambda's descendant App nodes,
    for each App whose callee has a `Memory`-classified
    `return_record_layout` allocates a non-overlapping caller-owned
    slot in the enclosing Lambda's frame. Runs inside
    `walker_pipeline::run_walker_pipeline` between `call_sites`
    population and `emit_walker.walk`.
  * **emit_call.rs (Piece 3 — persistent caller slot)**: when the
    call site's App id names an entry in `CallerSretSlotTable`,
    emits only `lea rdi, [rbp - disp]` (or `lea rcx, ...` for MS)
    in place of Slice B's transient `sub rsp, N; lea rdi, [rsp]`;
    the matching post-CALL `add rsp, N` is skipped. Slot lives in
    the caller's frame across the CALL, released by `mov rsp, rbp`
    at RET time. Absent-entry callers fall back to Slice B behavior
    (byte-identical for the pre-Slice-C corpus, including Slice B's
    own fixtures).
  * **emit_visit_lambda.rs**: reserves the caller's sret area with a
    `sub rsp, N` right after the frame-pointer prologue. N is the
    per-caller total from `CallerSretFrameBumpTable`, padded to a
    16-byte multiple. No matching `add rsp` — `mov rsp, rbp` in
    `emit_ret` releases the whole area.
  * **emit_ret (Piece 2 — callee-side splice)**: looks up the
    current function's `Symbol::return_record_layout`; if present,
    classifies the SysV/MS placement and splices the appropriate
    aggregate-return helper (`sysv_callee_sret_store` for Memory
    placement, `sysv_callee_load_return_pair` for register
    placements; MS analogues for MS callees). Preceded by an inline
    `sub rsp, padded_size` that allocates the callee-local source
    buffer — Slice C's scaffolding placeholder; the buffer's
    contents come from whatever body-shape arm already emitted
    (uninitialised for the `-> 0` fixture bodies). See "Piece 1
    deferred to Slice D" below.
  * **emit_call.rs (Piece 4 — caller-side pair-unpack)**: when the
    call site has a persistent slot AND the callee returns via
    register placement (IntPair/etc), splices
    `sysv_caller_read_return_pair` / `ms_caller_read_return_reg`
    after the CALL to write RAX/RDX/XMM0/XMM1 into the caller's
    slot. Dormant in this wave because the pass gates slot
    allocation on Memory-only; Slice D lifts that gate.

### Piece 1 (return-position record-cons body) deferred to Slice D

Materialising the return-record from a source-level `record { … }`
expression requires an emit_visit_lambda arm for `IrKind::RecordCons`
bodies (the parser already accepts them — see
`parse_lambda.rs::fn_arrow_then_record_constructor_unchanged`; the
emit path does not). Slice C ships without that arm — the
`-> 0`-bodied fixtures Slice B introduced remain semantically
placeholder at runtime (their sret buffer is uninitialised), but
their emit-time byte shape now includes the Slice C callee-side
splice + persistent caller-side slot. Slice D lands the arm and a
matching `ReturnRecordConsTable` side-table that pairs each Lambda's
body-side record-cons materialisation with the sret splice's source
buffer.

### Non-exhaustive-match hygiene

`SysvReturnPlacement` and `MsReturnPlacement` are `#[non_exhaustive]`;
every `match` on them in `return_record_cons_pass.rs` and
`emit_walker/emit_core.rs::emit_callee_sret_splice` carries the
required wildcard arm.

### Version + files

- `Cargo.toml` `workspace.package.version` → `0.36.70`.
- `crates/paideia-as-ir/src/sret_frame_slots.rs` (new): the two
  new side-tables + inline unit tests.
- `crates/paideia-as-ir/src/arena.rs`: fields + accessors for the
  two new tables.
- `crates/paideia-as-ir/src/symbol.rs`: `lookup_by_ir_node`
  (O(n)-but-called-once-per-RET; small n justified in the docblock).
- `crates/paideia-as-elaborator/src/return_record_cons_pass.rs`
  (new): the pass + 4 unit tests (Memory single call, IntPair no
  slot, scalar-return regression, two-call packing).
- `crates/paideia-as-elaborator/src/emit_walker/emit_core.rs`:
  `emit_callee_sret_splice` (new method) + `emit_ret` docblock
  refresh.
- `crates/paideia-as-elaborator/src/emit_call.rs`:
  `emit_function_call_with_app` (new entry point that carries the
  App id); persistent-slot branch in the caller-side sret block;
  post-CALL `add rsp` skipped when persistent-slot is in play;
  Piece 4 caller-side pair-unpack splice.
- `crates/paideia-as-elaborator/src/emit_visit_lambda.rs`:
  caller-side sret frame bump prologue + `emit_function_call` →
  `emit_function_call_with_app(Some(body_id))` in the tail-call arm.
- `crates/paideia-as/src/cmd_build/walker_pipeline.rs`: calls
  `populate_return_record_cons_slots` right before `emit_walker.walk`.

### Scratch changelog

Full narrative + retirement-mapping in
`.plans/scratch/CHANGELOG-1554-sliceC-record-cons.md`.

## v0.36.69 — 2026-09-27 — Issue #1554 Slice B: emit-call sret wiring + arg-shift

PAS-DEBT-B4-002 (paideia-as#1554) Slice B consumes the Slice A record-
return infrastructure at the emit sites. When a callee's Symbol carries
a `return_record_layout`, `emit_call.rs`'s new branch probes it,
resolves an aggregate-return placement via
`abi::sysv_return_placement_from_layout` /
`abi::ms_return_placement_from_layout`, and:

  * **On `Memory` placement** (SysV > 16 B or MS ∉ {1, 2, 4, 8}
    non-scalar-float): reserves a caller-owned stack slot (padded to a
    16-byte multiple so the sub/add pair preserves the SysV
    `rsp mod 16 == 0 at CALL` invariant), splices the caller sret
    prelude (`lea rdi, [rsp]` for SysV, `lea rcx, [rsp]` for MS),
    shifts real arg registers right by one (SysV RDI→RSI→RDX→RCX→R8→R9;
    MS RCX→RDX→R8→R9), then releases the slot with `add rsp, N`
    immediately after the CALL. Slice C will replace the immediate
    release with a persistent frame slot when the caller-side pair-
    unpack / record consumer reads the sret buffer past the CALL.
  * **On register-return placement** (`IntSingle`, `SseSingle`,
    `IntPair`, `IntSse`, `SseInt`, `SsePair`, `XmmSingle`): leaves
    the CALL emission byte-identical to the scalar path. Slice C
    wires the caller-side pair-unpack when it has a real destination
    buffer to name.
  * **On absent / scalar / `None` placement**: the entire scalar
    path stays byte-identical. Two regression tests pin this.

### ArgConvention design decision — path (b)

The Slice A report offered two paths for exposing sret to the emit
pipeline: (a) new `ArgConvention::SysVSret` / `MsSret` variants
threaded through the stdlib recipe surface, or (b) a layout-driven
probe of `Symbol::return_record_layout` at every emit-call site.

Slice B lands (b). Rationale:

  * `ArgConvention` is the stdlib-recipe input contract — aggregate
    return is a property of the callee's declared type, not of the
    recipe author. Threading it through the recipe convention forces
    every recipe author to opt in per-function; the layout-driven
    probe picks up any function whose declared return type is a
    record.
  * The existing `SysVRegs` recipe treatment (extern-thunk rewrites,
    scratch-save composition, MS shadow-space alignment) is
    orthogonal to the sret decision — one call can be both
    "recipe-driven" and "sret-shaped". Keeping the two decisions
    separate composes cleanly; a shared enum would force one to
    dominate.
  * Every emit-call path already reaches
    `arena.symbols().lookup_by_name(&target_name)`, so the probe
    slots in without new pipeline wiring.

Documented in the `emit_call.rs` module docstring.

### Callee-side deferred to Slice C

The callee-side wiring (splicing `sysv_callee_sret_store` /
`ms_callee_sret_store` for Memory placement before the frame-pointer
teardown, or `sysv_callee_load_return_pair` /
`ms_callee_load_return_reg` for register placement) needs a
callee-local source buffer with a known offset from RBP, which the
record-cons codepath for return-position record materialisation does
not yet produce. Slice C lands that upstream materialisation and then
wires `emit_walker/emit_core.rs::emit_ret` to consume it. The
byte-exact helper composition itself is already pinned by
`aggregate_return.rs`'s own test module.

### Files changed

- `crates/paideia-as-ir/src/abi.rs` — added
  `sysv_return_placement_from_layout` (mirrors
  `ms_return_placement_from_layout`) so both ABIs offer a single-call
  layout-driven placement helper. Handles the zero-size aggregate
  case as `SysvReturnPlacement::None`. Module docstring updated with
  a `DONE(PAS-DEBT-B4-002 Slice B / paideia-as#1554)` line.
- `crates/paideia-as-elaborator/src/emit_call.rs` — new
  `AggregateReturnShape` enum (`Absent` / `SysvSret { padded_slot }`
  / `MsSret { padded_slot }`), `sret_padded_slot_bytes` helper, and
  the caller-side sret branch spliced into
  `emit_call_args_and_call` after scratch-save pushes and before
  arg-marshalling. Arg-register indexing shifts right by
  `sret_shift ∈ {0, 1}` uniformly. Post-CALL sret slot release
  fires before scratch-pop so the pop reads the right offsets.
  Diagnoses sret-shape calls with real arg spillover past the
  shifted register pool via T0521 (Slice C revisit if a fixture
  demands it). Module docstring updated with the ArgConvention path
  (b) rationale.
- `crates/paideia-as-elaborator/src/emit_walker/emit_core.rs` —
  docstring note on `emit_ret` marking the callee-side aggregate-
  return wiring as intentionally deferred to Slice C, with the
  exact helper names and reasoning inline.
- `crates/paideia-as-elaborator/src/emit_walker_tests/sret_call_wiring.rs`
  — new topic file (5 tests). Byte-shape assertions on the caller-
  side emission stream for the SysV Memory (24 B), MS Memory (16 B),
  and SysV IntPair register-return (16 B) shapes; a scalar-return
  regression that pins no sret triplet is emitted when
  `return_record_layout` is absent; a direct unit test for the new
  `sysv_return_placement_from_layout` composition.
- `crates/paideia-as-elaborator/src/emit_walker_tests.rs` — registers
  the new test module.
- `tests/data/sret_slice_b/sret_16b_pair.pdx`,
  `tests/data/sret_slice_b/sret_24b_memory.pdx`,
  `tests/data/sret_slice_b/sret_ms_16b_memory.pdx` — new `.pdx`
  fixtures for the three ABI-shape cases named in Slice B scope.
  These parse against Slice A's parser support and their symbols
  carry the finalised layouts through `populate_return_record_
  layouts` — the byte-shape assertions live alongside in the emitter
  test module above.

### Version bump

- `Cargo.toml` `workspace.package.version` → `0.36.69`.

### What's left for Slice C

Just the callee-side pair-unpack and record subsystem consumer wiring:

  * Add a return-position record-cons materialisation pass so a
    `-> record { ... }` body knows where its aggregate lives on the
    callee's own frame at RET time.
  * In `emit_walker/emit_core.rs::emit_ret`, look up the current
    function's `return_record_layout`, and for Memory placement
    splice `sysv_callee_sret_store(layout.size, RBP, src_disp)` /
    `ms_callee_sret_store(...)` BEFORE the frame-pointer teardown;
    for register placement splice `sysv_callee_load_return_pair` /
    `ms_callee_load_return_reg` at the same site.
  * Replace the immediate `add rsp, N` sret slot release in
    `emit_call.rs` with a persistent frame slot so the caller can
    read fields at `[RBP + slot_disp + field_offset]` after the
    CALL — this is what enables the caller-side pair-unpack /
    field access on a returned record.
  * Emit the caller-side pair-unpack for register-return placements
    (`sysv_caller_read_return_pair` / `ms_caller_read_return_reg`)
    once a destination local binding exists to name.

## v0.36.68 — 2026-09-27 — Issue #1554 Slice A: record-return type plumbing (Symbol + side-table)

PAS-DEBT-B4-002 (paideia-as#1554) Slice A wires the first two of the
six pieces of demand-side machinery flagged in
`.plans/scratch/CHANGELOG-1524-b4002-cpuid-sret.md`: parser support for
record types at fn return position (lock-in tests only; the parser
already accepted the shape via `parse_type_paren` → `parse_type` →
`parse_type_record`) and a `Symbol::return_record_layout` side-table
field populated by a new elaborator pass.

Slice B (emit_call.rs aggregate-return branch + emit_ret sret store +
`ArgConvention::SysVSret` / `MsSret` variants) and Slice C (record
subsystem pair-unpack for register-return placements) are separate
waves. This wave lands purely the plumbing that Slice B / C consumers
will read from.

- `crates/paideia-as-ir/src/symbol.rs` — added
  `Symbol::return_record_layout: Option<RecordLayout>`; the three
  constructors (`new`, `new_with_visibility`, `new_with_abi`) all
  default it to `None`, plus a new
  `with_return_record_layout` builder. Symbol identity (`Eq` / `Hash`)
  intentionally excludes the layout so an insert-then-populate flow
  still replaces in place inside `SymbolTable::insert`.
- `crates/paideia-as-ir/src/return_record_layout.rs` — new
  `ReturnRecordLayoutTable` side-table keyed by the item-level Let's
  `IrNodeId` (not the inner Lambda's). Empty on symbols whose return
  type is not a record or whose layout the pass could not fold.
- `crates/paideia-as-ir/src/arena.rs` +
  `crates/paideia-as-ir/src/lib.rs` — arena field, accessors,
  re-export.
- `crates/paideia-as-elaborator/src/return_record_layout_pass.rs` —
  new `populate_return_record_layouts` pass. Walks item-level Lets
  where the RHS is a Lambda and the annotation is a
  `TypeFnPtr { ret, .. }`; when `ret` is either an inline
  `TypeData::Record` or a `TypeData::Name` present in the
  `StructRegistry`, computes a byte-exact `RecordLayout` using the
  same natural-alignment rules as
  `emit_pass_state::finalise_record_layouts` (u8/u16/u32/u64 + `*T` at
  8 B; struct align = max field align; tail-padded to that align).
- `crates/paideia-as-elaborator/src/lib.rs` — module + re-export.
- `crates/paideia-as-elaborator/src/emit_walker/walk.rs` — Symbol
  construction inside `walk_inner` now reads
  `arena.return_record_layout_table().get(node_id).cloned()` and
  stamps it onto `sym.return_record_layout` before insertion. Keyed
  by `node_id` (the outer Let's IR id) not `symbol_ir_node` (which is
  the Lambda's id for function symbols).
- `crates/paideia-as/src/cmd_build/mod.rs` — invokes
  `populate_return_record_layouts` between
  `populate_lambda_param_enum_types` and the walker pipeline.
- `crates/paideia-as-parser/src/parse_type/tests.rs` — 4 new lock-in
  parser tests: `parse_fn_ptr_return_inline_record_cpuid_shape` (the
  4×u32 CpuidRegs shape), `parse_fn_ptr_return_named_struct` (`(u32)
  -> CpuidRegs`), `parse_fn_ptr_return_empty_record` (`() -> record
  {}`), `parse_fn_ptr_return_record_with_effects` (record return
  composed with an effect row).
- `crates/paideia-as-ir/src/symbol.rs` (tests module) — 3 new tests
  for the field + builder + identity semantics.
- `crates/paideia-as-ir/src/return_record_layout.rs` (tests module) —
  4 tests for the side-table CRUD shape.
- `crates/paideia-as-elaborator/src/return_record_layout_pass.rs`
  (tests module) — 5 unit tests for the layout helpers plus 2
  integration tests that hand-build a minimal AST + IR + registry and
  verify the pass populates the side-table for named-struct returns
  and skips non-Lambda RHS bindings.
- `Cargo.toml` (line 86): `workspace.package.version` 0.36.67 →
  0.36.68.

Follow-up (deferred to Slice B / C waves per the same issue body):
`emit_call.rs` aggregate-return branch, `emit_ret` sret store /
pair-load branch, `ArgConvention::SysVSret` + `MsSret` variants, and
the record subsystem's pair-unpack lowering.

## v0.36.67 — 2026-09-27 — Issue #1557: parser-reject corpus harness

New sibling test crate `tests/parser-reject-corpus/`
(`paideia-parser-reject-corpus`) validating **P-category** parser
diagnostics on stderr, mirroring the shape of `tests/reflection-corpus/`
(which validates M-category reflection diagnostics). The two harnesses
share the same shell-out-to-`paideia-as build --emit placeholder <file>`
plumbing and `.pdx` + `.expect` sidecar convention; the only
structural difference is the stderr regex (`/P\d{4}/` vs `/M\d{4}/`).

Rationale: Waves 31 and 38 diagnosed four fixtures in
`tests/reflection-corpus/corpus/reject/` as misfiled — their `.expect`
sidecars target P-codes (P0110, P0162, P0170, P0171) that the parser
already emits end-to-end, but the reflection-corpus comparator only
captures M-codes, so those fixtures could never pass there. This wave
relocates the four fixtures, repairs the two whose `.pdx` bodies did
not actually trigger the claimed P-code, and adds accept fixtures.

- `tests/parser-reject-corpus/Cargo.toml` — new workspace member,
  no dependencies (test harness only).
- `tests/parser-reject-corpus/src/lib.rs` — `p_codes_for(path)`
  comparator: shells out to `paideia-as build --emit placeholder`,
  scrapes stderr for `/P\d{4}/`, returns a `BTreeSet<String>`. Also
  exports `parse_expect_file` for sidecar parsing.
- `tests/parser-reject-corpus/tests/runner.rs` — two integration
  tests: `accept_corpus_emits_no_parser_codes` (active) and
  `reject_corpus_emits_expected_p_codes` (`#[ignore]`'d pending CI
  warm-up story; run with `--include-ignored` locally).
- `tests/parser-reject-corpus/README.md` — layout, run commands,
  sidecar convention, per-fixture P-code table.
- `tests/parser-reject-corpus/corpus/reject/` — 4 fixtures relocated
  from `tests/reflection-corpus/corpus/reject/` via `git mv`:
  - `r_antiquote_outside_quote.pdx` — P0170; body unchanged (`~(v)`
    at let-binding scope, outside any `quote { ... }`).
  - `r_finally_not_last.pdx` — P0162; body **repaired** (was
    `let m = ~(1)`, which triggered P0170 not P0162; now
    `let m = with h handle e { finally => i; x }`).
  - `r_malformed_quote.pdx` — P0171; body unchanged (unterminated
    `quote { 1 + 2`).
  - `r_unknown_fragment_kind.pdx` — P0110; body **repaired** (was
    placeholder `let m = 1` with no macro decl; now
    `macro foo($x:wat) => { simple_form($x) }`, mirroring the
    parser unit test at parse_macro.rs ~line 959).
  All four `.expect` sidecars rewritten from the verbose
  "misfiled" narrative form to the clean one-code-per-line
  convention documented in the README.
- `tests/parser-reject-corpus/corpus/accept/` — 3 new fixtures:
  `basic_module.pdx`, `valid_macro_decl.pdx` (mirrors the
  `single_rule_macro_parses` parser unit test),
  `valid_quote_with_antiquote.pdx` (proves `~(v)` inside
  `quote { ... }` emits no P0170/P0171).
- `Cargo.toml` — added `tests/parser-reject-corpus` to workspace
  members list.

Reflection-corpus is untouched beyond the four file relocations: its
runner, accept fixtures, and remaining 4 reject fixtures (which
target M-codes and stay blocked on the R221.M4 invocation lexer plus
`cmd_build` expander wiring per PAS-DEBT-B7-002 / #1530) are
unchanged.

Files changed:

- `Cargo.toml` — workspace member added; workspace.version bump.
- `CHANGELOG.md` — this entry.
- `tests/parser-reject-corpus/Cargo.toml` — new.
- `tests/parser-reject-corpus/README.md` — new.
- `tests/parser-reject-corpus/src/lib.rs` — new.
- `tests/parser-reject-corpus/tests/runner.rs` — new.
- `tests/parser-reject-corpus/corpus/accept/basic_module.{pdx,expect}` — new.
- `tests/parser-reject-corpus/corpus/accept/valid_macro_decl.{pdx,expect}` — new.
- `tests/parser-reject-corpus/corpus/accept/valid_quote_with_antiquote.{pdx,expect}` — new.
- `tests/parser-reject-corpus/corpus/reject/r_antiquote_outside_quote.{pdx,expect}` — relocated (`.expect` rewritten).
- `tests/parser-reject-corpus/corpus/reject/r_finally_not_last.{pdx,expect}` — relocated, `.pdx` repaired, `.expect` rewritten.
- `tests/parser-reject-corpus/corpus/reject/r_malformed_quote.{pdx,expect}` — relocated (`.expect` rewritten).
- `tests/parser-reject-corpus/corpus/reject/r_unknown_fragment_kind.{pdx,expect}` — relocated, `.pdx` repaired, `.expect` rewritten.

## v0.36.66 — 2026-09-27 — Wave 37: B2-010c Slice C — macro repetition + hygiene

**PAS-DEBT-B2-010c** (issue #1542) — Slice C of the macro grammar
work. Caps the macro subsystem with `$( ... )*` / `$( ... )+`
repetition on both pattern and template sides, and a soft-hygiene
alpha-rename pass over template-literal identifier tokens keyed on a
per-invocation `paideia_as_reflection::MacroScopeId`.

Shape shipped by Slice C:

- `MacroPatternElem::Repetition { inner, separator, min, span }`
  and `MacroTemplateElem::Repetition { inner, separator, span }` —
  new variants on the two macro-grammar enums. Both enums are now
  `#[non_exhaustive]` so future capping can layer on without
  breaking cross-crate match sites.
- `RepMin::{Zero, One}` — enum in `paideia-as-ast::macros` naming
  the multiplicity of a repetition group (Zero for `*`, One for `+`).
- Parser (`parse_macro.rs`) recognises `$(`, recurses into the inner
  element sequence, and reads the optional single-char separator
  followed by the required `*` / `+` terminator. Nested repetitions
  round-trip. Two new helpers (`scan_raw_pattern_elems` /
  `scan_raw_template_elems`) build a byte-offset intermediate; the
  arena-materialising phase converts them and emits P0110 on
  unknown fragment kinds (unchanged from Slice A/B).
- Matcher (`macro_match.rs`) grows a `MatchBinding::reps:
  Option<Vec<String>>` field alongside the phase-1 `captured` view;
  `MatchBinding::single` / `MatchBinding::repeated` are the
  constructors, and the struct is `#[non_exhaustive]`. A new
  structured `match_structured(&[MacroPatternElem], pattern_source,
  call_text, call_span) -> StructuredMatch` walks the AST-shaped
  pattern, iterating a repetition group until failure and folding
  the per-iteration captures into a repeated binding. Emits M0310
  (`M_REP_COUNT_MISMATCH`) on inconsistent iteration counts and
  fails cleanly on `+` with zero iterations.
- Expander (`macro_expand.rs`)'s `expand_macro` gains a
  `hygiene_scope: Option<MacroScopeId>` parameter and a
  `MacroTemplateElem::Repetition` arm. Rep-bound fragment refs
  outside a template `$( )*` group, and template groups that
  reference no rep-bound fragment, emit M0314
  (`M_TEMPLATE_REP_MISUSE`); M0313 is already allocated
  (file-module), so Slice C picks M0314 as the next free slot in
  the macro range and documents the deviation from the task text.
  With `hygiene_scope = Some(_)`, `rewrite_ident_tokens_hygienic`
  appends a `_h<scope_id>` suffix to every identifier token
  emitted from template literals; fragment substitutions are
  verbatim.
- Diagnostics catalog: `M0310` (repetition count mismatch) and
  `M0314` (template repetition misuse) added.

Hygiene scope: this ships a *soft* rename — every ASCII identifier
in a template literal segment picks up the suffix, keywords
included. Full name-resolver-aware hygiene per Ullrich 2020 §3
(with the reflection `HygieneCache` bridge already used by
`expand_reflective_hygienic` for typed macros) needs a structured
Syntax view over the string-substitution path, which today is not
produced by phase-1 composition. That bridge is Slice D's concern
and is documented explicitly in `macros.rs` and `macro_expand.rs`
doc comments.

Files changed:

- `crates/paideia-as-ast/src/macros.rs` — added `RepMin`;
  `Repetition` variants on both enums; marked both enums
  `#[non_exhaustive]`.
- `crates/paideia-as-ast/src/lib.rs` — re-exported `RepMin`.
- `crates/paideia-as-parser/src/parse_macro.rs` — replaced the
  linear pattern / template scanners with recursive byte-cursor
  scanners that recognise `$( )*` / `$( )+` groups; added
  materialise helpers for the arena-alloc phase; four new tests.
- `crates/paideia-as-parser/tests/macro_fragment_kinds.rs` —
  wildcard `_` arm on the `MacroPatternElem` exhaustive match
  (required now that the enum is `#[non_exhaustive]`).
- `crates/paideia-as-elaborator/src/macro_match.rs` — added
  `reps` field + constructors; `#[non_exhaustive]` on
  `MatchBinding`; new `match_structured` + `StructuredMatch`;
  `M_REP_COUNT_MISMATCH` constant; four Slice C tests.
- `crates/paideia-as-elaborator/src/macro_expand.rs` — added
  `hygiene_scope` param on `expand_macro`; new
  `expand_template_elems` recursive walker; new
  `collect_template_fragment_names` helper; new
  `rewrite_ident_tokens_hygienic` renamer;
  `M_TEMPLATE_REP_MISUSE` constant; updated the 6 existing test
  call sites with `None`; added 5 Slice C tests.
- `crates/paideia-as-elaborator/src/lib.rs` — re-exported
  `expand_macro`, `MacroExpansion`, `FragmentName`,
  `bindings_by_name`, `M_TEMPLATE_REP_MISUSE`,
  `M_REP_COUNT_MISMATCH`, `StructuredMatch`, `match_structured`.
- `crates/paideia-as-diagnostics/catalog.toml` — added M0310 +
  M0314 entries.
- `STATUS.md` — added M0310 / M0314 rows to the M-code table.
- `tests/end-to-end/codes/m2_macro_star_repetition.{pdx,expect}` —
  new fixture (star repetition with separator).
- `tests/end-to-end/codes/m2_macro_plus_repetition.{pdx,expect}` —
  new fixture (`+` repetition).
- `tests/end-to-end/codes/m2_macro_repetition_no_sep.{pdx,expect}`
  — new fixture (unseparated `*` repetition).

Kept intact (regression surface):

- Slice A / Slice B tests all pass unchanged; new `_` wildcard
  arms on cross-crate matches keep future capping cheap.
- `expand_template` phase-1 path is preserved.
- The reflective-macro hygiene path
  (`expand_reflective_hygienic`, R220.M2, #1416) is not touched;
  Slice C's soft rename is an additive parallel for pattern
  macros only.

## v0.36.65 — 2026-09-27 — Wave 36: B2-010b Slice B — macro template expansion (structured)

**PAS-DEBT-B2-010b** (issue #1541) — Slice B of the macro grammar work.
Templates now parse to a structured `Vec<MacroTemplateElem>` sitting on
a `NodeKind::MacroTemplate` arena node (previously a bare
`Placeholder`), and the elaborator gains a real `expand_macro` that
walks the structured template + rule bindings and returns a re-lexed
`Vec<Token>` ready for the next parse pass.

Shape shipped by Slice B:

- `MacroTemplateElem::{ Fragment { name: NodeId, span: Span } |
  Literal { span: Span } }` — mirrors `MacroPatternElem` on the
  template side. No `:kind` on template fragments: the kind lives on
  the matching pattern-side `MacroPatternElem::Fragment` and is
  recovered through the binding lookup.
- `NodeKind::MacroTemplate` — new arena-node variant labelling the
  template's identity + span.
- `MacroRule::template_elems: Vec<MacroTemplateElem>` — populated by
  `parse_macro.rs`'s new `extract_macro_template` char-scan pass;
  interleaves literal source spans with `$name` fragment references
  in source order.
- `expand_macro(pattern_elems, template_elems, bindings,
  template_source, file, invocation_span) -> MacroExpansion` in
  `paideia-as-elaborator::macro_expand` — composes literal spans +
  fragment substitutions, re-lexes the composed source under `file`,
  and returns `{ source, tokens, diagnostics }`. Unbound `$name`
  references emit exactly one `M0309` per unique name and leave the
  literal `$name` in the emitted source so the re-lexer surfaces a
  useful location downstream.
- `FragmentName` type alias — the ident spelling used as the
  `BTreeMap` key type in `bindings_by_name` and `expand_macro`.
- `bindings_by_name(&[MatchBinding]) -> BTreeMap<FragmentName,
  MatchBinding>` helper — bridges the phase-1 matcher's flat output
  shape to the map required by `expand_macro`. First-write wins on
  duplicate pattern names, matching Rust `macro_rules!` semantics.

Files changed:

- `crates/paideia-as-ast/src/macros.rs` — added `MacroTemplateElem`
  enum; extended `MacroRule` with `template_elems: Vec<MacroTemplateElem>`;
  updated module docstring to describe Slice B alongside Slice A.
- `crates/paideia-as-ast/src/arena.rs` — added `NodeKind::MacroTemplate`
  variant beside `MacroPattern` (safe: `NodeKind` is `#[repr(u32)]` +
  `#[non_exhaustive]`; the `NodeData` size const_assert is unchanged).
- `crates/paideia-as-ast/src/lib.rs` — re-exported `MacroTemplateElem`.
- `crates/paideia-as-parser/src/parse_macro.rs` — allocated the
  template node as `NodeKind::MacroTemplate` (was `Placeholder`);
  added `extract_macro_template` that scans template bytes for
  `$name` references and returns the interleaved
  `Vec<MacroTemplateElem>`; wired the new field into every `MacroRule`
  construction site.
- `crates/paideia-as-elaborator/src/macro_expand.rs` — added
  `FragmentName`, `MacroExpansion`, `bindings_by_name`, and the new
  `expand_macro` function. `expand_template` (phase-1 string-based
  path) is retained unchanged as a fallback.
- `crates/paideia-as-elaborator/src/macro_match.rs` — updated the
  test-only `MacroRule` literal to include `template_elems: Vec::new()`
  so the new field construction does not break existing matcher tests.

Test coverage added (all in-crate; no build/test runs from this ticket):

- `paideia-as-elaborator::macro_expand::tests` — 6 new tests:
  - `expand_macro_identity_round_trip` — trivial identity template.
  - `expand_macro_swap_round_trip` — 2-fragment, each ref appearing
    twice in template.
  - `expand_macro_multi_fragment_round_trip` — 3 fragments of 3
    different kinds (ident + literal + expr).
  - `expand_macro_unbound_metavariable_emits_m0309` — single M0309
    for one unbound ref.
  - `expand_macro_unbound_reported_once_per_unique_name` — three
    duplicate unbound refs → still one M0309.
  - `bindings_by_name_first_wins` — duplicate-name bindings retain
    the first entry.
  - `expand_macro_pattern_elems_parameter_reserved_no_panic` —
    documents that `pattern_elems` is reserved for Slice C.
- `paideia-as-parser/tests/macro_fragment_kinds.rs` — 4 new tests:
  - `slice_b_template_node_is_macrotemplate_not_placeholder`
  - `slice_b_template_with_no_refs_is_all_literal`
  - `slice_b_template_multiple_refs_preserved_in_order`
  - `slice_b_template_lone_dollar_stays_literal`

Corpus fixtures created:

- `tests/end-to-end/codes/m2_macro_identity.pdx` + `.expect`
- `tests/end-to-end/codes/m2_macro_swap_args.pdx` + `.expect`
- `tests/end-to-end/codes/m2_macro_multi_fragment.pdx` + `.expect`

The corpus runner for these fixtures (`codes_corpus_matches_expect_files`)
remains `#[ignore]`-gated in `tests/end-to-end/tests/runner.rs` per the
B7-001 blocker list; the fixtures ship today so the parser + expand_macro
round trip has a stable source, and the runner reactivation is one
`#[ignore]` deletion once the macro driver is wired (still gated on
issue #1529's structured-IR payload emission plus #1542 for repetition
+ hygiene).

Scope kept out (Slice C follow-ups, ticket #1542):

- Repetition groups (`$( ... )*`) — parser still scans the interior as
  ordinary text; `expand_macro`'s wildcard-arm `MacroTemplateElem`
  match leaves room for the new variants without a signature break.
- Hygiene — no scope tagging on the composed tokens today; Slice C
  will layer `hygiene::MacroId` tagging over `expand_macro`'s output.
- Pattern-side validation of template `$name` refs against
  `pattern_elems` — the parameter is passed through today but not
  consumed; the M0309 fallback is sufficient for the Slice B
  contract.

Version bump: 0.36.64 → 0.36.65.

## v0.36.64 — 2026-09-27 — Wave 35: B4-002 cpuid_leaf retirement — BLOCKED on call-site wiring

**PAS-DEBT-B4-002** (issue #1524) — Retirement of the `cpuid_leaf`
hand-rolled scalar-pair workaround (`cpuid_leaf_ad` + `cpuid_leaf_bc`
run CPUID twice to fetch all four output regs) via the aggregate-return
helpers landed in v0.36.62 (SysV, #1544) and v0.36.63 (MS x64, #1543).

**Verdict: RETIREMENT BLOCKED.** The supply side is landed — byte-exact
helpers for both SysV `IntPair` (RAX+RDX, since 4×u32=16 B all-INTEGER)
and MS `Memory` (>8 B → sret via RCX) are ready in
`crates/paideia-as-elaborator/src/aggregate_return.rs`. The demand side
requires machinery that has not landed and cannot be introduced within
this ticket's scope without crossing into the language-level
record-return work that #1544's "Not done" section already flagged:

1. `CpuidRegs {eax,ebx,ecx,edx}` record type is not declared in
   `crates/paideia-as-stdlib/pdx/cpuid.pdx`, and record types are
   unparseable at `fn` return position today (no AST syntax).
2. `Symbol` has no return-record-layout side-table.
3. `emit_call.rs` has no branch that classifies the return-type layout
   via `sysv_return_placement_from_layout` /
   `ms_return_placement_from_layout`, allocates a caller-owned buffer
   slot, splices the sret prelude, and shifts SysV/MS argument
   registers right by one when placement is `Memory`.
4. `emit_ret` in `emit_walker/emit_core.rs` has no branch that reads
   the return-type side-table and splices `sysv_callee_load_return_pair`
   / `sysv_callee_sret_store` (or the MS mirrors) before the
   frame-pointer epilogue + RET.
5. `ArgConvention` has no `SysVSret` / `MsSret` variant. The current
   `SysVRegs` convention hard-wires arg[0] to RDI, which conflicts with
   using RDI as the SysV sret hidden pointer.
6. For the SysV register-return alternative (Option B of
   `design/stdlib/cpuid-record-return.md` §2), the record subsystem
   has no lowering that consumes a register-pair return and
   materialises it as a field-addressable temporary; without that,
   `r.eax` / `r.ebx` / `r.ecx` / `r.edx` accesses have nowhere to
   lower from.

Files changed (documentation-only):
- `crates/paideia-as-elaborator/src/stdlib_lowering/cpuidops.rs` —
  module docblock extended with a "PAS-DEBT-B4-002 retirement status"
  section: enumerates the six DEMAND-side blockers, cites the four
  landed SUPPLY-side helper names on each side of both ABIs, and
  points at the follow-up ticket sketch.
- `design/paideia-as-debt-catalog.md` §5.2 — B4-002 row updated:
  replaces "deferred to a separate design pass" with the precise
  blocker list above, cross-references the landed helpers, and cites
  the follow-up ticket sketch by name.
- `.plans/scratch/CHANGELOG-1524-b4002-cpuid-sret.md` — full ticket
  analysis with the follow-up ticket sketch ready for `gh issue create`.

The scalar-pair `cpuid_leaf_ad` / `cpuid_leaf_bc` recipes remain the
useful surface until the six DEMAND-side blockers land. Per
`design/stdlib/cpuid-record-return.md` §1: "Consumers written against
the AD/BC pair keep working after that migration; they just stop
paying the second CPUID execution." No downstream consumer breakage
from leaving the workaround in place.

**Follow-up ticket sketch: PAS-DEBT-B3-007c-followup** — record-return
type plumbing + call-site wiring for SysV/MS aggregate returns.
Blocks B4-002 (this ticket) and B4-003 (`mldsa65_sign` sret).

## v0.36.63 — 2026-09-27 — Wave 34: B3-007b MS x64 aggregate return placement + non-exhaustive-match fix

**PAS-DEBT-B3-007b** (closes #1543) — Microsoft x64 ABI aggregate return
placement (RCX hidden-pointer sret + IntSingle/XmmSingle scalar paths).

**Also fixes:** wildcard arms added to all 4 `match placement` sites in
`aggregate_return.rs` for both `SysvReturnPlacement` and `MsReturnPlacement`
enums. Both are `#[non_exhaustive]`; matches from the `paideia-as-elaborator`
crate against these `paideia-as-ir` enums without a wildcard hard-fail
compilation with E0004. The SysV side (v0.36.62 Wave 33) shipped with the
same defect — undetected because "exit 0" from a background `bash ...;
echo EXIT=$?` pipeline reflects the trailing echo, not cargo. Debugger
caught it during Wave 34 verification.

**PAS-DEBT-B3-007b** (closes #1543) — Microsoft x64 ABI aggregate
return-value classification + hidden-RCX sret sequences, completing the
x86-64 ABI trilogy alongside SysV's B3-007a (classifier) and B3-007c
(SysV placement + sequences).

- `crates/paideia-as-ir/src/abi.rs`: new MS x64 classification API —
  `MsAggregateClass` (2 variants: `Register(MsRegClass)`, `Memory`),
  `MsRegClass` (2 variants: `Int`, `Xmm`), `classify_ms_aggregate` +
  `MsReturnPlacement` (4 variants: `None`, `IntSingle`, `XmmSingle`,
  `Memory`), `ms_return_placement` + `ms_return_placement_from_layout`
  (layout-driven entry point that handles zero-size → None), plus
  `needs_hidden_sret()` / `uses_xmm()` predicates on
  `MsReturnPlacement`. Module docblock's TODO/DONE map updated
  (B3-007b → DONE). 15 new unit tests pin every classification path,
  every placement, and both predicates.
- `crates/paideia-as-elaborator/src/aggregate_return.rs`: extended
  in-place (SysV helpers unchanged) with 4 public MS free functions —
  `ms_caller_sret_prelude` (LEA into RCX), `ms_caller_read_return_reg`
  (post-CALL RAX/XMM0 → memory writeback), `ms_callee_load_return_reg`
  (pre-RET memory → RAX/XMM0 load), `ms_callee_sret_store` (bulk qword
  copy to `[RCX]` + `mov rax, rcx`), plus two `_with_ret` composition
  shims mirroring the SysV convenience layer. Reuses the existing
  `SSE_SCRATCH_GPR` (R10) shim and low-level primitives —
  `mov_reg_from_mem`, `mov_mem_from_reg`, `mov_reg_from_reg`,
  `lea_reg_from_mem`, `load_xmm_from_mem`, `store_xmm_to_mem` —
  without duplication. 10 new byte-exact tests pin every emitted
  sequence.
- `Cargo.toml`: workspace.package.version 0.36.62 → 0.36.63.

SysV path is byte-identical (no touches to SysV helpers, primitives, or
tests). Call-site wiring gates on the same upstream
return-record-layout side-table both B3-007c and this ticket wait on.

Scratch changelog: `.plans/scratch/CHANGELOG-1543-b3007b-ms-return.md`.

## v0.36.62 — 2026-09-27 — Wave 33: B3-007c SysV aggregate return placement

**PAS-DEBT-B3-007c** (closes #1544) — SysV AMD64 psABI §3.2.3 aggregate
return-value register-pair placement consumer, built on the Slice 1
classifier (`AggregateClass` / `classify_sysv_aggregate`, v0.36.53).

- `crates/paideia-as-ir/src/abi.rs`: new `SysvReturnPlacement` enum
  (8 variants: `None`, `IntSingle`, `SseSingle`, `IntPair`, `IntSse`,
  `SseInt`, `SsePair`, `Memory`) + `sysv_return_placement(&[AggregateClass])`
  reducer + `needs_hidden_sret()` / `uses_xmm()` predicates. Module
  docblock's TODO/DONE map updated (B3-007c → DONE, B3-007b (#1543)
  still TODO). 10 new unit tests pin every placement + predicate +
  classifier composition.
- `crates/paideia-as-elaborator/src/aggregate_return.rs`: new module
  with 4 public free functions returning `Vec<Instruction>`:
  `sysv_caller_sret_prelude` (LEA into RDI), `sysv_caller_read_return_pair`
  (post-CALL register-to-memory writeback), `sysv_callee_load_return_pair`
  (pre-RET memory-to-register loads), `sysv_callee_sret_store` (bulk sret
  qword copy + `mov rax, rdi`). Byte-exact tests via
  `paideia_as_encoder::encode_instruction` cover: caller-side sret prelude,
  IntPair (RDX:RAX) callee+caller, SsePair (XMM0:XMM1) callee+caller,
  24-byte Memory-sret callee epilogue, IntSingle/SseSingle scalar-return
  byte-identity, IntSse/SseInt operand-level shape, panic guards on
  sret precondition, None/Memory inertness, end-to-end classifier chain.
- SSE eightbytes round-trip through R10 via `MovqBitcast` (memory-form
  scalar SSE moves are deferred in this encoder; the shim is
  byte-identical to a memory-form `movsd` — both write only the low
  eightbyte).
- **Deferred as follow-up (no ticket filed yet)**: end-to-end wiring at
  `emit_call.rs` (caller-side classify + splice + arg-reg shift for
  Memory placements) and `emit_walker/emit_core.rs::emit_ret`
  (callee-side classify + splice before frame-pointer epilogue).
  Gates on an upstream return-record-layout side-table on `Symbol` +
  AST/parser support for record return types on `fn` bindings; neither
  is in scope here.
- **Sibling B3-007b (paideia-as#1543)** — MS x64 hidden-pointer sret —
  remains open. Independent of this ticket.

Workspace `workspace.version` 0.36.61 → 0.36.62.

## v0.36.61 — 2026-09-27 — Wave 32: B7-005 + B7-006 + B7-007 reactivation

- #1533 (B7-005 opt-regression encode-tight): missing dev-dep on
  `paideia-as-emitter-elf` was the harness gap, not a pass gap.
  `EncodeTightPass` has always emitted O1506 would-fire. Added dev-dep,
  replaced 1 `#[ignore]`d placeholder with 2 active tests
  (`encode_tight_pass_registered`, `encode_tight_apply_emits_o1506_would_fire`).
- #1534 (B7-006 uefi-smoke): both blockers landed (m6-008 structural PE +
  pa-r19-013 paideia-as-compiled hello.efi). Removed `#[ignore]` from
  `boot_and_print_under_ovmf` + `boot_and_print_paideia_compiled`; layered
  skip pattern (UefiEnv::probe → require_tool mkfs.vfat → mcopy → run).
- #1535 (B7-007 lsp-harness latency): catalog was stale — test was never
  `#[ignore]`d. Added `cfg!(debug_assertions)` early-return so debug runs
  skip cleanly with a documented invocation for release-profile lane.
- #1532 (B7-004 linearity-regression): NOT reactivated. Compound-blocked
  (BorrowWalker not wired into walker_pipeline.rs + LinearityWalker
  payload starved by lower.rs::type_kind + S0906/S0907 spec collision).
  Sharpened `#[ignore]` reason, expanded doc comment enumerating S-codes /
  fixture inventory / spec collision / 5-step reactivation sequence.

Workspace `cargo check --tests` verified.

## v0.36.60 — 2026-09-26 — Wave 29: B1-002 + B1-003 readelf-gate wiring

- #1486 (B1-002) + #1487 (B1-003): removed `#[ignore]` from
  `test_data_symbol_uses_binding_name` (L89) and
  `test_cross_file_data_relocation_resolves` (L122) in
  `pa10_007_data_symbol_names.rs`. Added local `require_tool(&str)` runtime
  gate that skips the test when `readelf` (or `ld` for the linker test) is
  absent from `$PATH`, per project rule against GitHub-Actions-style CI.
- `cargo check --tests -p paideia-as` verified. Full test run deferred (host
  memory pressure — swap saturated during this session).

## v0.36.59 — 2026-09-26 — Wave 28: B1-006 + B1-007 SARIF-fixture reactivation

- #1489 (B1-006 duplicate-symbol): new `tests/build-emit/duplicate_symbol.pdx`
  fixture with two `@fingerprint("dup_tag")` markers; test
  `symbol_layout_invalid_typed_diagnostic_in_sarif` un-ignored, asserts B1703
  ruleId + exit code 2.
- #1537 (B1-007 lambda-no-offset): reused existing `pa8_add_imm_out_of_range.pdx`
  (already triggers B1704 via out-of-range imm skipping `record_lambda_entry`);
  test `lambda_no_offset_typed_diagnostic_in_sarif` un-ignored, asserts B1704
  warning + exit code 0.
- #1488 (B1-005 unresolved-label): SCOPE-BLOCKED. Softarch discovered
  `parse_operand_from_ast` falls back to SymbolRef for unknown identifiers,
  so `.pdx` fixture cannot reach fixup-pass U1610. Test kept #[ignore]d;
  follow-up filed as #1553 with 3 options (unit driver / retire fixup U1610 /
  relax operand parsing).

## v0.36.58 — 2026-09-26 — Wave 18: true-imm64 auto-staging for arithmetic

- #1548 (B4-005): extend imm64 auto-staging from `mov [mem]` to
  `cmp/and/xor/or/sub/add r64, imm64`. Uses r11 scratch with collision guard.
  Shared helper `imm64_stage::stage_imm64_r11` emits `movabs r11, imm64` and
  returns `Reg64::R11` for the caller's existing reg-reg encoder; if the
  operand register IS r11 the lowering is refused with a mnemonic-specific
  `EncodeError::Unsupported` (silent-miscompile guard mirroring #1526).
  Unblocks paideia-os#2509 (~30 hand-rolled staging sites can be dropped:
  cmp ~25, and ~5, xor 2, or 4 IST-field, sub/add 7 aspace_map).

## v0.36.57 — 2026-09-26 — Wave 17: tailcall pass on by default

- #1549: Add `"tailcall"` to default `requested_passes` in `cmd_build/mod.rs` alongside `"peephole"`. Unblocks paideia-os#2512.

## 0.36.56 — 2026-09-26 — Wave 16 paideia-os prereqs: indirect tail-call widening

**Indirect tail-call widening** (closes paideia-as#1547) — Unblocks paideia-os#2512 fully:

- `opt::tailcall::apply` now recognises three shapes in order:
  1. **Pattern A** (new, O1518): `Pop Reg(r); Call Reg(rT); Pop
     Reg(r); Ret` → `Pop Reg(r); Jmp Reg(rT)`. Reversal-invariant —
     the pre- and post-call pops must name the same register.
     Matches the paideia-os `nvme_admin_events.pdx` shape.
  2. **Pattern B** (new, O1518): `Call Reg(r); Ret` → `Jmp Reg(r)`.
     Simple indirect self- or non-self tail-call. No owner-name gate
     needed. Depends on Wave 15's `jmp reg64` encoder.
  3. **Pattern C** (unchanged, O1514): direct self-recursion `Call
     SymbolRef(f); Ret` where owner==f.
- B3-002's `tco_arena_blocker` (handler-install + capability
  disagreement) applies uniformly to all three shapes.
- Renamed test: `tco_preserves_indirect_call` →
  `tco_rewrites_indirect_call_to_jmp_reg` with assertion flipped.
  4 new tests for the two new patterns (positive rewrite, asymmetric
  pop preservation, handler blocker on indirect, cap-mismatch
  blocker on indirect).
- **Main-side compile fix**: softarch used `Option<&str>::cloned()`
  which doesn't exist (`cloned()` requires `Option<&T> where T:
  Sized + Clone`; `str` is unsized). Replaced with `.map(std::string
  ::ToString::to_string)` at two sites.

Workspace + SYSTEM_VERSION 0.36.55 → 0.36.56.

## 0.36.55 — 2026-09-26 — Wave 15 paideia-os prereqs: BLAKE3 hook + jmp reg64 encoder

Two paideia-os retire-workaround blockers landed as parallel paideia-as
primitives so the paideia-os cascade (Phase C) can proceed with all
prereqs met.

**BLAKE3 stdlib_lowering hook** (closes #1545) — Unblocks paideia-os#2508:

- New `crates/paideia-as-elaborator/src/stdlib_lowering/cryptoops/blake3.rs`
  (~70 LOC) — 3 recipes: `Blake3::hash` / `hash_keyed` / `derive_key`
  → `call paideia_crypto_blake3_*` FFI thunks (SysV
  RDI/RSI/RDX/RCX/R8 marshalling). Fronts the FFI-thunk table already
  present in `paideia-as-crypto::blake3` — no new runtime code needed.
- Trait dispatch entry in `stdlib_lowering::mod` matches `Blake3 =>`
  arm.
- 4 unit tests pin extern_target strings + reject unknown methods.
- **Correction from the sibling FFI signature**: `hash_keyed` is 4-arg
  `(key_ptr, data_ptr, data_len, out_ptr)` because the key is
  fixed-length 32B — recipe matches the real FFI signature to avoid
  runtime-broken links.

**Encoder jmp reg64** (closes #1546) — Unblocks paideia-os#2512 + paideia-as#1547:

- New `jmp_reg64(buf, reg)` in `encode/cmp_jmp.rs` mirrors
  `system::call_reg64` byte-for-byte, differing only in the ModR/M
  `reg` field (`/4` vs `/2`). Emits `FF (E0|rrr)` for r0-r7, `41 FF
  (E0|(rrr&7))` for r8-r15 (REX.B only; REX.W implicit in 64-bit).
- New `[Operand::Reg(r)]` arm in `encode_instruction/branch.rs::
  encode_jmp` between the existing `MemDispIndexed` arm and the
  terminal catchall.
- 6 tests: 5 byte-exact fixtures (rax=`FF E0`, rdi=`FF E7`, r8=`41
  FF E0`, r11=`41 FF E3`, r15=`41 FF E7`) + one iced-x86 round-trip.
  The rdi/r8 pair pins the REX.B on/off 2↔3-byte transition.
- Non-goals: `jmp m64` (out of scope), IBT prefixing (callee's job).

Workspace + SYSTEM_VERSION 0.36.54 → 0.36.55.

## 0.36.54 — 2026-09-26 — Wave 14 debt-catalog: B6-002 (satellite runtime split)

**Milestone**: `cargo build --workspace` succeeds for the first time
since v0.36.35 (silent break) or earlier. The E0152 `panic_impl`
collision is gone. Verified by main-side `cargo build --workspace` =
exit 0.

**PAS-DEBT-B6-002** (closes #1528) — Satellite runtime split into
nested workspace:

- **Path taken**: (iii) from the v0.36.41 CHANGELOG recovery menu.
  `paideia-satellite-runtime` promoted to its own nested cargo
  workspace root. Parent-workspace feature unification no longer
  applies to it, so `paideia-as-crypto = { default-features = false }`
  is finally honoured and `crypto-common` stays `no_std`.
- Path (i) `[workspace.exclude]` and path (ii) `[patch.crates-io]`
  rejected in favor of (iii) — cleanest surgical shape; nothing else
  in the workspace depends on `paideia-satellite-runtime`.
- **Manifest changes**:
  - `Cargo.toml` (parent): removed `crates/paideia-satellite-runtime`
    from `[workspace] members`.
  - `crates/paideia-satellite-runtime/Cargo.toml`: prepended
    `[workspace]` + `[workspace.package]` (explicit version/edition/
    etc., no cross-workspace inheritance) + `[profile.release]` +
    `[profile.dev]` with `panic = "abort"` (sub-workspace profiles
    don't inherit from parent).
- **Build tooling**:
  - NEW `tools/build-satellite-runtime.sh`: runs the sub-workspace
    build with `cargo build --release --manifest-path
    crates/paideia-satellite-runtime/Cargo.toml`.
  - `tools/paideia-as-pre-push.sh`: added `[2/6]` gate invoking the
    new script.
- **Downstream fixups**:
  - `tests/hw-smoke-crypto/src/lib.rs`: switched from `cargo build -p
    paideia-satellite-runtime` (no longer resolves at parent root) to
    `--manifest-path` form; updated archive path to nested
    `target/release/`.
  - `tests/hw-smoke-crypto/README.md`: recipe updated.
  - `.gitignore`: added `crates/paideia-satellite-runtime/target/`.
- **Source unchanged**: no changes to `src/{lib.rs,crypto_shim.rs}`.
  Fix is entirely at the manifest / workspace-topology layer — the
  whole point of path (iii).
- **Cost**: a second `Cargo.lock` for the sub-workspace (bounded and
  intentional). Design catalog §7.3 rewritten to document the
  rationale.

Workspace + SYSTEM_VERSION 0.36.53 → 0.36.54.

## 0.36.53 — 2026-09-26 — Wave 13 debt-catalog: B3-007 Slice 1 (SysV aggregate classifier)

Wave 13 is a dedicated L-sized wave — one primitive on the ABI classifier.
Sub-items 2 (MS x64 hidden-ptr sret) and 3 (SysV RDX:RAX 128-bit return)
are deferred to explicit follow-ups; both are prerequisites for the P1
downstream B4-002/B4-003.

**PAS-DEBT-B3-007 Slice 1** (closes #1520) — SysV aggregate classifier:

- `crates/paideia-as-ir/src/abi.rs`: new `AggregateClass` enum
  (`Nothing | Integer | SSE | ComplexX87 | Memory`) with
  `#[non_exhaustive]`. New `classify_sysv_aggregate(layout:
  &RecordLayout) -> Vec<AggregateClass>` implementing the SysV AMD64
  psABI §3.2.3 classification: > 16-byte → `[Memory]`; per-eightbyte
  class merge (`Memory > Integer > SSE`); straddling fields →
  `[Memory]`; post-merge Memory promotion; zero-size → empty vec.
- `crates/paideia-as-ir/src/record_layout.rs`: `FieldLayout` gains
  `is_float: bool` for the classifier's Integer-vs-SSE decision. Field
  is `#[serde(default, skip_serializing_if = "std::ops::Not::not")]` so
  integer-only layouts (historical common case) keep byte-identical
  `.paideia` note-section payloads (backwards-compat with pre-0.36.53
  fixtures).
- 107 pre-existing `FieldLayout { ... }` struct-literal sites across 9
  files mechanically extended with `is_float: false` (all are
  integer/pointer only per pre-fix schema).
- 9 tests covering the required scenarios + straddling + zero-size +
  exactly-16-byte + mixed `[Integer, SSE]`.
- **Deferred as B3-007b (#1543)**: MS x64 hidden-pointer aggregate
  sret (RCX).
- **Deferred as B3-007c (#1544)**: SysV RDX:RAX 128-bit aggregate
  return pair.
- Both follow-ups gate the same P1 downstream (B4-002 cpuid_leaf,
  B4-003 mldsa65_sign sret return).

**Pre-existing test failure noted** (not from Wave 13):
`boot::paideia_os_m3_829_byte_snapshot::paideia_os_m3_four_file_
text_byte_snapshot` fails with `.text` byte-diff on `kernel_main`
(+834 bytes) and `exceptions` (+46 bytes). Verified pre-existing via
`git stash` — identical failure on the pre-Wave-13 tree. Likely
regressed at one of the encoder-touching landings (Waves 2, 7, or 8).
Filed as follow-up debt tracking; not fixed in this wave.

Workspace + SYSTEM_VERSION 0.36.52 → 0.36.53.

## 0.36.52 — 2026-09-26 — Wave 12 debt-catalog: B2-010 Slice A (macro fragment-kind grammar)

Wave 12 is a dedicated L-sized wave — one primitive, scoped down to
Slice A of B2-010 to keep the landing focused. Template expansion +
repetition + hygiene deferred to explicit follow-ups.

**PAS-DEBT-B2-010 Slice A** (closes #1503) — Structured macro pattern elements:

- New AST surface `MacroPatternElem { Fragment { name, kind, span } |
  Literal { span } }` interleaves fragment metavariables with literal
  token spans in source order. `MacroRule` gains
  `pattern_elems: Vec<MacroPatternElem>` alongside the existing
  `fragments: Vec<MacroFragment>` projection (kept in sync so the
  elaborator's `macro_match` phase-1 text-walking matcher continues
  to compile unchanged).
- New `NodeKind::MacroPattern` (enum is `#[non_exhaustive]`; additive).
  Parser now allocates a real MacroPattern node — the span-only
  `Placeholder` cited by the debt catalog is gone.
- `extract_macro_fragments` → `extract_macro_pattern`: two-pass source-
  byte scan produces both the structured element list and the
  fragment projection. `P0110` on unknown fragment kinds collapses
  the offending site to a `Literal` element so the pattern stays
  structurally complete (no holes).
- 8 new fixtures at `tests/macro_fragment_kinds.rs`: six positive
  (one per fragment kind: `expr`, `ident`, `type`, `pat`, `stmt`,
  `block`), one P0110 negative (`$x:wat` collapses to Literal, no
  Fragment), one interleaving-order test.
- **Main-side borrow fix**: the softarch's initial diff had two E0502
  errors (immutable-borrow-of-`self.source()` conflicting with the
  second pass's `self.arena_mut()` / `self.emit_diagnostic()` calls).
  Fixed by cloning `pattern_text` as an owned `String` in an inner
  block so the source borrow ends before the mutable-borrow site.
  Pattern texts are small; clone cost is negligible.

**Deferred to follow-up issues (filed at wave close)**:

- **B2-010b (#1541)** — template expansion with substitution.
  `expand_macro(pattern_elems, template_elems, input_tokens) ->
  Vec<Token>` that substitutes fragment bindings into a real
  (non-Placeholder) template.
- **B2-010c (#1542)** — repetition (`$( ... )*`) + hygiene
  (identifier freshening across expansion boundaries).

Workspace + SYSTEM_VERSION 0.36.51 → 0.36.52.

## 0.36.51 — 2026-09-25 — Wave 11 debt-catalog: B1-004 + B1-008 + B2-003

Wave 11 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. All three landed as lean fixes — one pure documentation
debt (stale ignore-note), one one-line parser swap, one small AST plumb.

**PAS-DEBT-B1-004** (closes #1536) — bridge_thunk MS x64 stale ignore:

- **Pure documentation debt**: the U1620 narrowing that motivated the
  `#[ignore]` was already fully relaxed by v0.21-001 (#1277).
  `validate_ms_x64_emit_anchor` is now a no-op anchor, and every
  previously-U1620'd shape (including MS x64 lambdas whose body is an
  `App`/`Call`) routes through the ABI-aware lowering in
  `emit_call.rs`. The ignore note was stale; no elaborator or emitter
  change was required.
- `tests/build_emit/bridge_thunk.rs`: dropped `#[ignore]` on
  `ms_caller_to_ms_callee_no_bridge`. MS→MS caller/callee correctly
  emits shadow bump + arg reshuffle without a paideia bridge save
  (no push r15/r14). Full 8-test bridge_thunk suite passes green.

**PAS-DEBT-B1-008** (closes #1490) — bss array-length const-expr:

- **One-line parser swap**: `parse_type_array` used `parse_primary()`
  (single primary token) instead of `parse_expr()` (full expression),
  so `[u64; MAX_PIDS * SLOT_QWORDS]` and any other const-expression
  in array-length position was rejected by the parser with `P0100:
  expected ']', found '*'` — pre-empting the elaborator's `T0577`
  diagnostic that owns which array-length shapes fold.
- Elaborator's `compute_bss_size_from_type` already handles all three
  cases correctly (integer literal → sized; single-ident ExprPath →
  const-fold via `resolve_module_const_u64`; anything else → T0577
  via `UnresolvedArrayLength`). No elaborator change needed.
- Non-fold shapes (binary expressions, mutable bindings, unresolved
  paths) still emit T0577 — the parser change just gets them past
  parse.
- 2 new parser tests: `parse_array_length_ident` and
  `parse_array_length_binary_expr`.

**PAS-DEBT-B2-003** (closes #1497) — Trait-impl trait_args extraction:

- `parse_item/trait_impl.rs::parse_impl_decl`: replaced `trait_args =
  Vec::new()` stub with an arena lookup that clones
  `TypeData::Name.args` from the parsed trait `TypeName`. Non-
  `TypeName` trait positions collapse to an empty `Vec` (conservative
  default matching pre-fix behavior).
- Syntax note: paideia-as uses `Trait(T, U)` paren-form (not
  `Trait<T, U>` angle-bracket) — the issue text used the Rust
  shorthand.
- 4-fixture test corpus at `tests/impl_trait_args.rs` (single-arg,
  two-arg with mirror-invariant, no-args regression, inherent-impl
  regression).

**build_emit test-count delta**: 447 passed / 1 failed / 7 ignored
(baseline) → **450 passed / 0 failed / 5 ignored**. B1-008 closes the
one pre-existing failure (bss_array_length_const::expression_array_
length_is_rejected_with_t0577); B1-004 un-ignores one more test.

Workspace + SYSTEM_VERSION 0.36.50 → 0.36.51.

## 0.36.50 — 2026-09-25 — Wave 10 debt-catalog: B3-002 + B3-005 + B2-002

Wave 10 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. All three unblocked by Wave 7 / Wave 8 / Wave 9 landings.

**PAS-DEBT-B3-002** (closes #1515) — Tail-call cap/handler boundary:

- New arena-aware `tco_arena_blocker(arena, call_id, ret_id,
  owner_name)` complements the B3-001 self-recursion gate:
  - **Handler-install boundary**: any `IrKind::Handle` or
    `IrKind::HandlerValue` node whose IrNodeId lies strictly between
    `call_id` and `ret_id`, and any populated `HandlerSideTable`
    entry whose Handle id or op-body id lands in that range.
  - **Capability boundary**: `FnDeclaredCapsTable` (owner-symbol
    keyed) disagrees with `CallSiteRequiredCapsTable` (Call-id
    keyed) via `BTreeSet` equality.
- **HandlerSideTable moved into IrArena** so the tail-call pass can
  query without a cross-crate elaborator handle. Elaborator handover
  (moving the walker's populated table into the arena) tracked as
  B3-002b.
- Two new IR side-tables: `FnDeclaredCapsTable`, `CallSiteRequiredCapsTable`.
  Both use `BTreeSet<String>` payloads for order-stable equality.
- Conservative-symmetric: cap check only fires when BOTH tables carry
  entries. Half-evidence stays silent (avoid false positives in
  cap-untyped code).
- Old `tco_blocker` kept as advisory adapter for its legacy test.
- New O1516 diagnostic. 6 new tests.

**PAS-DEBT-B3-005** (closes #1518) — Schedule pass arena application:

- `InstructionSchedulingPass::apply` no longer discards the
  permutation. Sorts by `(emission_order, node_id)` (encoder's actual
  key), computes permutation via `schedule_block`, rewrites
  `emission_order` values within the permuted window so the encoder
  emits the new order. Retires `TODO(phase-3-m3-follow-up)`.
- **Diagnostic fix**: replaced stale `O1503` (already claimed by
  peephole compare-to-test) with new `O1517`.
- 3 tests: identity permutation (unchanged, no diag), swap-across-
  same-class barrier (emission-order swap), barrier blocks hoist
  (unchanged).

**PAS-DEBT-B2-002** (closes #1496) — Assoc-type projection extraction:

- **Real root cause found**: pre-fix `self.at(TokenKind::Eq)` — `Eq`
  is `==`, but `=` is `Assign`. The extraction branch never fired
  because it tested for the wrong token. Marker-Ident hack + depth-
  tracked skip removed.
- `paideia-as-ast/src/exprs.rs`: new `TraitBound { path,
  projections: Vec<(NodeId, NodeId)> }`; `GenericParam::Type::bounds`
  changed from `Vec<NodeId>` to `Vec<TraitBound>` so projections
  survive alongside the trait path.
- `paideia-as-ast/src/pretty.rs`: `format_generic_param` now surfaces
  `T: Path<Name=Ty, ...>` so a silent-arm-miss on the new shape
  trips.
- Elaborator-side validation against the trait's assoc-type set is
  deferred (requires trait-registry access).
- 4-test corpus at `tests/assoc_projection.rs`. Note: fixtures use
  `> >` (space) because the lexer collapses `>>` into `Shr`; a
  `Gt/Gt` splitter is out of scope.

Workspace + SYSTEM_VERSION 0.36.49 → 0.36.50.

## 0.36.49 — 2026-09-25 — Wave 9 debt-catalog: B3-003 + B3-009 + B2-001

Wave 9 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. All three previously unblocked by Wave 7 / Wave 8 landings.

**PAS-DEBT-B3-003** (closes #1516) — Unroll body-duplication + remainder:

- Retired both `TODO: actual body-duplication` markers in
  `opt::unroll`. When a Loop node has a compile-time-known trip count,
  the pass duplicates the body child `factor` times (default 4),
  reduces main-loop trip to `N / factor`, and allocates a fresh
  `IrKind::Loop` remainder node carrying `N % factor` iterations when
  the division is not exact.
- **Two new IR side-tables**:
  - `TripCountTable` (sparse `HashMap<IrNodeId, u32>`, Loop id → trip
    count).
  - `UnrollInfoTable` (post-rewrite metadata: factor, main iters,
    remainder). Downstream stages read the unrolled shape without
    re-inferring.
- Safety gate preserves the pre-existing `Call` / `RepMovsb` /
  `RepStosb` / `RepMovsq` blockers.
- New O1515 diagnostic names factor + trip + main-iters + remainder.
  Falls back to O1511 recognition line when trip absent or trip <
  factor.
- 5 new tests (divisible trip=8/k=4, indivisible trip=10/k=4, missing
  trip count, trip<factor, unsafe Loop with Call).
- **Deferred as B3-003b**: deep-clone of body subtree (duplicated
  body children currently alias the original body's IrNodeId — safe
  pre-emission since the encoder does not yet iterate a Loop's
  children per iteration, but a deep-clone utility must materialise
  distinct instruction ids per copy once emission grows unroll-aware).
- **Deferred as B3-003c**: elaborator hook to populate
  `TripCountTable` from `for i in 0..N` range-bound recognition.

**PAS-DEBT-B3-009** (closes #1522) — IrKind::HandlerValue:

- `crates/paideia-as-ir/src/node.rs`: new `IrKind::HandlerValue`
  variant. `IrKind` is already `#[non_exhaustive]` so downstream
  match sites (all carry `_` arms) are source-compatible.
- `crates/paideia-as-elaborator/src/lower/kind_map.rs`:
  `NodeKind::ExprHandlerValue → IrKind::HandlerValue` (was
  `IrKind::Action`). Retires the phase-1 ride-along.
- Enabled by B3-008 landing HandlerSideTable in Wave 8.
- New `lower_handler_value_produces_handler_value_kind` test asserts
  the lowered kind is neither `Action` nor `Placeholder`.
- `check_linearity` intentionally not touched — HandlerValue arms
  don't participate in outer linearity scope in phase-1; follow-up
  when arm bodies get validated.

**PAS-DEBT-B2-001** (closes #1538) — For-loop pattern:

- `parse_loop_for` now routes through the general `Parser::parse_pattern`
  (made `pub` by Wave 7 B2-013) instead of the private Ident-only
  helper. `parse_for_pattern` deleted (net -22 LOC in parse_control.rs).
- All pattern shapes the pattern-parser accepts — wildcard, tuple,
  reference, slice/rest (from B2-013), struct, enum-variant, or,
  binding, range — are now valid `for`-loop binders. Previously any
  non-Ident header silently returned `ParseError` with no diagnostic.
- `ExprData::For.pattern` was already a general `NodeId`; no AST
  change required.
- Feeds PAS-DEBT-B1-004 (MS x64 bridge_thunk lambda walker widening).
- 5-fixture corpus at `tests/for_pattern_extensions.rs`.

Workspace + SYSTEM_VERSION 0.36.48 → 0.36.49.

## 0.36.48 — 2026-09-25 — Wave 8 debt-catalog: B3-001 + B3-008 + B2-009

Wave 8 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. Two of three previously unblocked by Wave 7 landings
(B3-006 for B3-001; the fresh instruction-owner side-table for both).

**PAS-DEBT-B3-001** (closes #1514) — Tail-call self-recursion:

- **Correctness note**: pre-fix, `opt::tailcall::apply` rewrote every
  `Call + Ret` pair with no gate on target identity — a bug that
  stayed dormant only because the pass is opt-in (annotation-driven,
  no real callers). Post-fix, the pass rewrites only `Call
  SymbolRef{name}; Ret` where `name` == the enclosing function's
  symbol. Mutual recursion, indirect calls, non-tail self-calls are
  left alone.
- **New IR side-table** `crates/paideia-as-ir/src/instr_owner.rs` —
  `InstrOwnerTable` (sparse `HashMap<IrNodeId, String>`, instruction
  id → owning function symbol). Same shape as `BindingNameTable`.
  `IrArena` gains `instr_owner_table` + `instr_owner()` /
  `instr_owner_mut()` accessors.
- New O1514 diagnostic. 7 tests replacing the 4 old ones (positive
  self-recursion rewrite, negatives for mutual/indirect/non-tail/no-
  evidence, bulk two-pairs, retained blocker + empty-arena).
- **Deferred as B3-001b**: elaborator population of `InstrOwnerTable`
  from `instr_to_lambda` + `SymbolTable` reverse lookup. The pass
  stays dormant in real builds (evidence absent = conservative skip);
  file a follow-up when a real user-facing pipeline requests it.

**PAS-DEBT-B3-008** (closes #1521) — Effect-walker handler save/record:

- `EffectRowWalker` now owns a `HandlerSideTable` and populates one
  `HandlerInfo` entry per `Handle` node on post-visit, drawing
  effect-id from `handle_effects` and the op list from injected
  `handler_impls`.
- New injection API `inject_handler_op_bodies(handle_id,
  Vec<IrNodeId>)` — zips positionally with `handler_impls[handle_id]`
  so `HandlerInfo.ops` carries per-op lambda ids; absent bodies fall
  back to the Handle id (phase-3 will embed real ids).
- New accessor `handler_side_table() -> &HandlerSideTable`.
- `enter_handler_clause` / `exit_handler_clause` upgraded from TODO
  stubs to documented no-ops explaining the primary save/record now
  happens at Handle post-visit; per-op row snapshots remain deferred
  pending `paideia-as-ir::walk` invoking these hooks (separate
  follow-up in `walker.rs:293`).
- 2 tests (single-op round trip, three-op distinct bodies).

**PAS-DEBT-B2-009** (closes #1502) — Fn-type param names:

- `TypeData::FnPtr` extended with `param_names: Vec<Option<NodeId>>`
  so `(bar: MmioRegion, off: u32) -> u32` round-trips through the AST
  instead of being silently discarded. Backwards-compat shorthand:
  empty `param_names` means "all params unnamed", so `(u64) -> u64`
  is untouched.
- `parse_type_or_named_param` returns `(NodeId, Option<NodeId>)` and
  allocates a fresh `NodeKind::Ident` at the name span. `parse_type_
  paren` threads names in parallel with param types into all three
  FnPtr construction paths.
- Defensive coverage per Waves 3-5 lesson: `reflect::children` emits
  Some-name Idents ahead of param types, `pretty::print_type`
  surfaces `param_names`, `lower_type_ast` destructure uses `..` (elab
  ignores names — phase-1 typing is name-agnostic).
- 8-fixture test corpus at `tests/fn_type_param_names.rs` (registered
  in `tests/integration.rs`).

Workspace + SYSTEM_VERSION 0.36.47 → 0.36.48.

## 0.36.47 — 2026-09-25 — Wave 7 debt-catalog: B3-004 + B3-006 + B2-013

Wave 7 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. Two of three included catalog reframes.

**PAS-DEBT-B3-004** (closes #1517) — Peephole strength-reduce + push/pop combine:

- **Audit reframe**: the stub comments claimed `Mul/Shl/Div/Shr/Push/
  Pop` were missing from `Mnemonic`. Not true — all six are already
  in `paideia_as_runtime::instruction::Mnemonic` and re-exported
  through `paideia_as_ir::instruction::Mnemonic`. The rewrites were
  unimplemented peephole logic, not a missing enum.
- **strength-reduce-mul** — `Imul r, r, imm_pow2` → `Shl r,
  log2(imm)`. Fires only on 3-operand `imul` when `dst == src`, `imm
  > 0`, `imm` is a power of two, and `log2(imm) ∈ 1..=63` (fits in
  `shl r64, imm8`). Skips `dst != src` (required `mov dst, src`
  prefix erodes the gain).
- **combine-push-pop** — `Push X; Pop X` → eliminate both; `Push X;
  Pop Y` (X ≠ Y, neither is RSP) → mutate `Push` to `Mov Y, X`, drop
  `Pop`. Skips non-Reg push targets.
- **Deferred as B3-004-b** (with negative-test pins to guard against
  spurious future firings): strength-reduce-div (needs data-flow
  across the div triple to prove the divisor is a compile-time
  pow-2; signed div can't map to shr at all — arithmetic-shift
  rounding differs), collapse-jump-to-next (needs a label-position
  side-table the peephole doesn't own).
- 22 test functions (6 mul, 5 push/pop, 2 deferred-firing pins, plus
  the pre-existing coverage kept green).
- **O-code fix (debugger review)**: the softarch initially reused
  O1504 (already macro_fusion) and O1505 (already dse, with a live
  DSE test that filters by `.contains("O1505")`). Renumbered to
  O1512 / O1513 (next free slots after tailcall O1510 + unroll
  O1511).

**PAS-DEBT-B3-006** (closes #1519) — LocalBindingTable threading:

- **Discovery**: threading was simpler than the catalog implied.
  `LocalBindingTable` was already on `self.state.local_bindings`
  (`pub(crate)` field). The fix reduced to (a) resolving the base
  register at the visitor entry via `arena.binding_names().get(ptr_id)
  → state.local_bindings.get(name)`, and (b) letting it flow through
  4 helper signatures that had hardcoded `abi::RDI`.
- `emit_widening_load` gains `base_reg: RegId` (position 3), forwarded
  to `emit_field_access_mov_sized_reg` / `_movzx_reg` / `_movsx_reg`.
- Fallback to `abi::RDI` so bare-Var receivers without a binding name
  keep the historical arg0-only encoding.
- Un-`unimplemented!()` `field_access_var_receiver_base_rcx_offset_8`:
  seeds `local_bindings["p"] = RCX`, asserts emit is `48 8B 41 08`
  (`mov rax, [rcx + 8]`).
- **Silent-wrong-code guard (debugger review)**: the initial fallback
  `unwrap_or(abi::RDI)` collapsed three distinct cases into one silent
  default — no-binding-name (legitimate RDI shape), Reg-bound (use
  that reg), and non-Reg-bound (Stack / Env / Closure / RegPair,
  which would generate wrong code). Split into a three-arm dispatch:
  the non-Reg case now emits U1648 and refuses rather than encoding
  through RDI. Uses `LocalBindingTable::get_home()` (already public)
  to distinguish "name absent" from "name bound to non-register
  home".

**PAS-DEBT-B2-013** (closes #1506) — Pattern parser extensions:

- **Audit reframe**: catalog listed 4 rejected shapes; or-pipe
  (`p1 | p2 | ...`) already worked via `parse_pattern_or`. Real gaps:
  Range, Reference, Slice.
- **Landed**: 3 new pattern shapes plumbed through AST → parser →
  visitor → pretty → refutability check.
  - `Range` — `a..b` / `..b` / `a..` (mirrors `ExprData::Range`;
    no `..=` since lexer emits no `DotDotEq`).
  - `Reference` — `&p` and `&mut p`.
  - `Slice` — `[a, b, c]`, `[a, .., last]`, `[..tail]` (with an
    inner `Rest` pattern; at most one per slice, `P0104`).
- New AST: `PatternData::{Range, Reference, Slice, Rest}` +
  `NodeKind::{PatRange, PatReference, PatSlice, PatRest}`. Defensive
  coverage across `pretty::print_pattern_internal`,
  `visit::walk_pattern`, `check_pattern::is_irrefutable`, and
  `lower::kind_map` (explicit list, not just wildcard).
- **Deferred as B2-013-b**: `parse_match.rs::parse_pattern_match_atom`
  still has its own atom parser; needs a broadening pass once the
  elaborator learns the new shapes.
- **Refutability soundness fix (debugger review)**: `is_irrefutable`
  for `PatternData::Reference` initially returned unconditional
  `true` — the wrong direction for a "conservative default" (should
  require proof, not be the safe default). `&0`, `&Some(x)`,
  `&(1..10)` are all refutable. Flipped to `false` (assume
  refutable) so an eventual let-binding refutability caller doesn't
  silently pass a refutable pattern. Inner-pattern recursion for a
  precise verdict is a follow-up.
- 9-fixture corpus at `tests/pattern_extensions.rs`.

Workspace + SYSTEM_VERSION 0.36.46 → 0.36.47.

## 0.36.46 — 2026-09-25 — Wave 6 debt-catalog: B2-006 + B2-017 + B2-011

Wave 6 of the paideia-as debt catalog. Three parallel primitives; three
issues closed. Two of three included a reframe on the catalog claim.

**PAS-DEBT-B2-006** (closes #1499) — Parser stmt separators (§9.2, §9.3):

- **Audit reframe**: the deferral note at `parse_stmt.rs:6-13` was
  wrong. §9.2 (multi-line expressions) has always worked — newlines
  are `TriviaKind::Newline` and never reach the parser. §9.3
  (newline-as-separator) already works at block level via existing
  `parse_block_kind` (`parse_control.rs:365`) and `parse_handler_body`
  (`parse_handler.rs:114`), which wrap a non-`;`-terminated expression
  as `StmtExpr` when the next token isn't the block closer — SY-D3
  rule under a different name.
- **Landed**: 10-fixture pinning corpus at `tests/stmt_multiline.rs`
  (5 §9.2, 5 §9.3) + module-doc rewrite reflecting actual state.
- **Deferred as B2-006-b**: adjacent-line ambiguous-token pairs
  (`ident\nident`, trailing binop) still require `;` — needs the
  `lexer-context-add` refactor. Too invasive for one primitive
  alongside two parallel siblings; deferral note names the follow-up.

**PAS-DEBT-B2-011** (closes #1504) — FunctorDecl NodeId + attribute keying:

- **Root cause**: v0.32-M1-003's standalone `parse_functor_with_attrs`
  returned a bare struct with no arena identity. `FunctorAttrTable`
  was already ready to receive entries keyed by `NodeId`, but the
  parser had no id to hand it, so `@retain` / `@immediate` parsed
  cleanly then dropped silently.
- `paideia-as-ast`: `NodeKind::FunctorDecl` (distinct from
  `NodeKind::Functor`, which is the module-parameterised form), new
  `ItemData::FunctorDecl { name, param_name, param_sig, return_sig,
  session_var, doc }` variant, `TermHead::FunctorDecl`,
  `visit_functor_decl` dispatch, exhaustive `pretty` arm.
- `paideia-as-parser`: new public
  `parse_functor_with_attrs_into_arena(tokens, source, file, arena,
  sink) -> (NodeId, Vec<FunctorAttr>, FunctorDecl)` that runs the
  existing recogniser, allocates a `NodeKind::FunctorDecl` node with
  per-field `Ident` children, and pushes each parsed attribute into
  `arena.functor_attr_mut()`. Slice-only `parse_functor_with_attrs`
  retained as an additive shim.
- 8-fixture pinning corpus at `tests/functor_attr_binding.rs`
  (round-trip retain + immediate, bare-no-entry, kind/payload
  identity, session-binding, `Term::head`, `walk_item`, pretty).
- Elaborator lowering deferred (same shape as B2-008 forall) — a
  session-typed lowering pass requires M1-004 item integration.

**PAS-DEBT-B2-017** (closes #1510) — Shell parser `>(cmd)` process substitution:

- `paideia-as-shell-ast`: `parse_redirect_stage` in
  `parser/pipeline.rs` now dispatches on `LParen` after `>` / `>>` to
  a new `parse_proc_subst_target` helper. Target is the inner
  `Cmd`/`Pipe` directly per the `RedirectKind` doc contract at
  `ast.rs:37-40` (no `Group` wrap — parens are proc-subst syntax, not
  plain grouping). R222 evaluator will add semantics only.
- Unclosed proc-subst reports `` `)` to close process substitution ``
  via the existing `err_expected` idiom — never-panic fuzz invariant
  preserved.
- Pretty-printer wraps non-file-shaped, non-self-delimiting targets in
  `(...)` so `pretty_print(parse(src))` round-trips proc-subst inputs
  byte-identically (R221.M7 contract). `is_proc_subst_target` excludes
  file-shaped leaves (Ident/LitStr/LitInt/LitBool/FieldAccess) AND
  self-delimiting non-file targets (`DatalogBlock`, `Lambda`) — the
  latter two were pre-existing bare-redirect grammar shapes that would
  have been double-braced without the exclusion. Added on debugger-
  driven review.
- 8-fixture corpus at `tests/pipeline_parse.rs`: regression file-path
  redirect, single-command proc-subst, pipeline inside proc-subst,
  `>>` append-mode proc-subst, unclosed reject, and 3 round-trip
  pretty-print fixtures.

Workspace + SYSTEM_VERSION 0.36.45 → 0.36.46.

## 0.36.45 — 2026-09-25 — Wave 5 debt-catalog: B2-008 + B2-012 + B2-019

Wave 5 of the paideia-as debt catalog. Three parallel primitives; three
issues closed.

**PAS-DEBT-B2-008** (closes #1501) — Parser `forall v. T` bound-var preservation:

- `paideia-as-ast`: new `TypeData::Forall { bound: Vec<NodeId>, body:
  NodeId }` variant + `NodeKind::TypeForall` + `TermHead::TypeForall`.
  Multi-bound supported (`forall a b. T`); invariant `bound.len() >= 1`
  (parser rejects `forall .` with P0100). Each bound entry is an Ident
  node with its own span for per-var diagnostics.
  `pretty::print_type_internal`, `reflect::Term::head/children`,
  `visit::walk_type` + `TypeVisitor::visit_type_forall` all get the arm
  (defensive coverage against the Wave-3 wildcard hazards).
- `parse_type::parse_type`: previously stubbed forall arm no longer
  consumes and drops the Ident. Now loops on `expect(Ident)` until
  `Dot`, then recurses via `parse_type` (not `..._unquantified`) so
  `forall a. forall b. T` composes right-associatively as
  `Forall{a, Forall{b, T}}`.
- **Compile-fix (added on main verification)**: `endian_attr.rs`'s
  `describe_type_kind` exhaustive `match` grew a `TypeData::Forall`
  arm ("a universally quantified type") — the softarch missed this
  match site.
- 6-fixture test corpus at `tests/type_forall.rs`, registered as
  `mod type_forall;` in `tests/integration.rs`. Fixtures: single-bound
  TypeName body; single-bound TypeFnPtr body; two-bound; nested
  foralls; zero-binder P0100 rejection; pretty-print round-trip.
- Elaborator: `lower_type_ast` still returns T0570 via wildcard for
  `TypeForall` — a dedicated forall lowering rule belongs with
  rank-restricted HM (`design/toolchain/rank-restricted-hm.md` §5),
  out of scope for this parser-only close.

**PAS-DEBT-B2-012** (closes #1505) — Handler-body unit-synth carve-out:

- `parse_handler.rs`: handler bodies now match if/loop-body semantics
  — a trailing `;` synthesises a unit literal `()` as the block tail
  instead of emitting P0158. So `with h handle e { i; }` parses
  cleanly with a `()`-typed tail. Pattern is `recovery-rule` (a
  diagnostic path turned into successful synthesis); the block
  grammar itself is unchanged.
- Removed the `m3-003` handler-body carve-out note; deferral closed.
- In-file unit test
  `handler_body_trailing_semicolon_synthesises_unit_tail`.

**PAS-DEBT-B2-019** (closes #1512) — Shell lexer `@` sigil:

- `paideia-as-shell-lex/src/token.rs`: new `TokenKind::At` variant
  (mirrors `paideia_as_lexer::TokenKind::At` on the assembly surface,
  so `@fingerprint("...")` reads the same shape on both front-ends).
- `paideia-as-shell-lex/src/lexer.rs`: single-char punctuation dispatch
  now emits `TokenKind::At` for `@` (was `LexErrorKind::UnexpectedChar`).
  `@` is standalone; `@fingerprint("x")` → `At Ident LParen Str RParen`.
- **Reframe**: `#` was NOT actually broken (already handled as
  line-comment trivia at `lexer.rs:314-323`); the catalog note was
  stale for the `#` half. Only `@` was mishandled. No `Hash` variant
  added — shell convention (`# comment`) wins over `.pdx`-style
  `#[attribute]`, which the shell surface does not use.
- 7-fixture corpus at `tests/attr_macro_fixtures.rs`
  (`pas-debt-b2-019-01..07`) including bare `@foo`, `@fingerprint(...)`,
  `@include_str(...)`, `@tag` inside a lambda body (context-stack
  regression), trailing bare `@`, `# comment` regression, and a
  whole-iterator all-`Ok` assertion.

Workspace + SYSTEM_VERSION 0.36.44 → 0.36.45.

## 0.36.44 — 2026-09-25 — Wave 4 debt-catalog: B1-001 + B2-007 + B2-020

Wave 4 of the paideia-as debt catalog. Three parallel primitives; three
issues closed.

**PAS-DEBT-B1-001** (closes #1485) — Un-`#[ignore]` `field_access_cap_set_rights`:

- `crates/paideia-as/tests/build_emit/field_read.rs`: renamed to
  `field_access_cap_set_rights_emits_mov_qword_rdi_plus_16_rsi`,
  dropped `#[ignore]`, and replaced its vacuous `cargo_run(_output)`
  body with a real build_emit assertion in the shape of
  `field_read_u32` / `unsafe_field_write_no_redundant_load`: builds
  `cap_set_rights.pdx` to ELF64, parses the object, asserts `.text` is
  exactly `48 89 77 10` (`mov [rdi + 16], rsi`, 4-byte disp8 store),
  and confirms `fn_set_rights` symbol presence.
- **No walker/elaborator/encoder change was required**. B2-004
  (v0.36.43) landed the `struct` type-def parser gate that had been
  blocking the fixture, and the fixture uses direct assembly (`mov
  [rdi + 16], rsi`), not semantic `(*p).rights = v`. Pure test-hygiene
  close, as the debt catalog's dependency-edge framing anticipated.

**PAS-DEBT-B2-007** (closes #1500) — Parser tuple expressions:

- `paideia-as-ast`: new `ExprData::Tuple { elements: Vec<NodeId> }` +
  `NodeKind::ExprTuple` + `TermHead::Tuple`. Mirrors B2-005's Range
  dispatch: `pretty::print_expr_internal`, `reflect::Term::head`,
  `reflect::Term::children`, `visit::walk_expr`, and
  `ExprVisitor::visit_expr_tuple` all get the arm (defensive coverage
  against the two wildcards the Wave-3 debugger flagged as silent-miss
  hazards).
- `paideia-as-parser::parse_primary::collection`: the previously
  stubbed tuple arm no longer walks elements into `let _elements` +
  discards + returns `Placeholder`. Now allocates
  `alloc_expr(NodeKind::ExprTuple, span, ExprData::Tuple { elements })`.
  Comma handling and `P0101` mismatched-delimiter path unchanged.
- **Disambiguation** (matches Rust/Python and preserves the existing
  unit-vs-tuple distinction):
  - `()` → `ExprLiteral { lit: Placeholder }` (unit; never 0-tuple)
  - `(x)` → inner expression (grouping)
  - `(x,)` → 1-tuple
  - `(x, y)` / `(x, y, z)` / `(x, y, z,)` → N-tuple
- 7-fixture test corpus at `crates/paideia-as-parser/tests/tuple_expr.rs`,
  registered in `tests/integration.rs`. The crate uses `autotests =
  false` + a consolidated integration binary, so `mod tuple_expr;`
  MUST be added or the file is orphaned (fixed on the debugger's
  Wave-4 review — pre-fix, the 7 tests never executed and cargo
  reported success on a filter-match-nothing).
- **Elaborator wiring** (added on debugger review, closes the same
  scope gap Wave 3's B2-005 also had): `lower/kind_map.rs` maps
  `NodeKind::ExprTuple` and `NodeKind::ExprRange` to `IrKind::ArrayLit`
  and `IrKind::App` respectively; `lower/children.rs` returns the
  tuple's elements + the range's present endpoints (either side may
  be absent for `a..`, `..b`, `..`). Without this, tuple/range AST
  nodes would lower to zero-child IR nodes — same net effect as the
  pre-B2-007 Placeholder shape, but silent. Dedicated `IrKind::Tuple`
  / `IrKind::Range` are future refinements when downstream
  desugaring / type-driven codegen demand a distinct shape.

**PAS-DEBT-B2-020** (closes #1513) — Lexer nested block comments:

- `crates/paideia-as-lexer/src/scan_comment.rs`: rewrote
  `scan_block_comment` from a first-`*/` scan to a depth-tracking walk
  (`/*` +1, `*/` -1, close at 0). Matches Rust. Pre-fix, `/* outer /*
  inner */ still outer */` spuriously re-tokenized after the inner
  `*/`, dropping `still outer */` into the token stream as garbage.
- Unterminated-comment path unchanged in shape: on EOF with depth > 0,
  one E0004 diagnostic per outer opener with a full-range span.
- Doc-block (`/** ... */`) detection still triggers on the outermost
  opener only; nesting doesn't affect `is_doc`.
- 4 unit tests + 4 real-Lexer integration tests (routed through
  `Lexer::collect_tokens`, not hand-built): two-deep + three-deep
  nesting, trailing-bytes bound, unterminated-nested single-diag,
  flat-comment regression.

Workspace + SYSTEM_VERSION 0.36.43 → 0.36.44.

## 0.36.43 — 2026-09-25 — Wave 3 debt-catalog: B2-005 + B4-001 + B2-004

Wave 3 of the paideia-as debt catalog. Three parallel primitives; four
issues closed (B4-001 also closes companion #1392).

**PAS-DEBT-B2-005** (closes #1498) — Parser range operator `..` production:

- `paideia-as-ast`: new `ExprData::Range { start: Option<NodeId>, end:
  Option<NodeId> }` + `NodeKind::ExprRange` + `TermHead::Range`. Single
  node covers all four shapes (`a..b`, `a..`, `..b`, `..`); endpoint-
  absence lives in the `Option`, not a variant explosion.
  `pretty::print_expr_internal`, `reflect::Term::head`,
  `reflect::Term::children`, and `visit::walk_expr` +
  `ExprVisitor::visit_expr_range` all updated (defensive coverage —
  the debugger flagged the visit.rs + reflect.rs head() wildcards as
  silent-miss hazards even though currently dormant).
- **Companion lexer fix**: `crates/paideia-as-lexer/src/scan_number.rs`
  was greedily lexing `1..2` as `FloatLit("1.")` + `Dot` + `IntLit(2)`
  (never checked whether a digit followed the `.`), so B2-005's
  headline syntax was silently broken through the real Lexer even
  though the parser corpus passed (fixtures hand-built `Vec<Token>`,
  bypassing the lexer). Fixed: `.` only opens a float when the next
  byte is an ASCII digit; matches Rust's tokenizer. Three real-Lexer
  regression pins added to `tests/lex_driver.rs`:
  `lex_int_dotdot_int_regression_1498`,
  `lex_int_dot_digit_still_float_regression_1498`,
  `lex_int_dotdot_ident_regression_1498`.
- `paideia-as-parser::precedence`: `pub const RANGE_BP: u8 = 55` —
  between comparison-right (51) and bit-or-left (60), matching Rust's
  precedence table. `..` intentionally NOT returned by `infix_bp`:
  Pratt cannot express an optional right operand, so range dispatches
  out-of-band.
- `parse_expr`: two dispatch sites — Step 0.5 prefix (`..b` / `..`
  when the very first token is `..`) and in-loop infix (before the
  postfix/infix bp checks). Endpoint helper returns `None` at
  expression terminators (`)`, `]`, `,`, `;`, `..`, `:`, `=>`, EOF)
  and otherwise parses at `RANGE_BP + 1` so inner `..` cannot silently
  attach.
- Chaining `a..b..c` rejected with `P0103` at the second `..`.
- Companion to B2-021 which landed the `DotDot` lexer terminal in
  v0.36.42.
- 8-fixture test corpus at `crates/paideia-as-parser/tests/range_expr.rs`.

**PAS-DEBT-B4-001** (closes #1523, closes #1392) — BLAKE3 for string-intern hash:

- `paideia-as-elaborator::string_intern`: swap FNV-1a-64 for BLAKE3-
  truncated-to-u64 (`blake3::hash(bytes).as_bytes()[..8]` LE-u64).
  Cryptographic collision resistance for the content-addressed keying
  that `libpdx-schema-registry` will consume.
- **Public rename** `fnv1a_64` → `symbol_hash` (keeping the old name
  while switching algorithms would be actively deceptive). Two intra-
  repo call sites migrated (`data_encoder.rs`, one codegen test).
  `StringInternTable` API (`intern`, `intern_with_hash`, `get`, `len`,
  `is_empty`, `iter`) is byte-identical.
- BLAKE3 dep was already at `crates/paideia-as-elaborator/Cargo.toml`
  (workspace pin `blake3 = "1"`).
- Doc cites Aumasson, Neves, Wilcox-O'Hearn & Winnerlein (2020).
- Tests pin BLAKE3-empty-string truncation
  (`0xa6a1_f9f5_b949_13af`), determinism, and non-collision on similar
  inputs (case, off-by-one, prefix).

**PAS-DEBT-B2-004** (closes #1539) — parser struct type-def surface (documentation debt, no code gap):

- **Discovery reframe**: parser already carried `parse_struct_decl`
  (`parse_item/struct_enum.rs`) with generics, empty bodies, and full
  dispatch from both file scope and `module M = structure { ... }`.
  B2-004's actual gap was (a) the fixture `cap_set_rights.pdx` never
  contained the `struct Capability` decl its own header comment
  described; (b) stale docs claimed struct syntax was unsupported.
- `tests/build-emit/cap_set_rights.pdx`: added the `struct Capability
  { kind, target, rights, generation: u64 }` decl the file comment
  always described (rights at offset 16 matches the `mov [rdi + 16],
  rsi` in the unsafe block). Fixture now parses.
- New pinning corpus at `crates/paideia-as-parser/tests/struct_type_
  def.rs` (5 fixtures) — struct-in-file-scope, generic struct, empty
  struct, struct-in-`structure`, and a verbatim mini-parse of the
  updated fixture. A regression here fires before the workspace build
  ever compiles B1-001.
- `crates/paideia-as/tests/build_emit/field_read.rs`: rewrote the
  stale "unsupported" note. Test stays `#[ignore]`d — un-ignoring
  belongs to B1-001 per the catalog dependency edge.

Workspace + SYSTEM_VERSION 0.36.42 → 0.36.43.

Wave 3 verification (corrected after debugger cross-check):
- `paideia-as-ast`: 128 tests + 6 doc/test-bin = all green.
- `paideia-as-lexer`: 149 + 2 + 16 + 1 = 168 tests, all green
  (previous baseline 165; +3 for the new `1..2` lexer regression
  pins).
- `paideia-as-parser` lib: 458 passed / 9 failed — the 9 failures
  (`endian_attr::tests` × 4 diagnostic-code-range issue, `timeline::
  tests` × 5 snapshot drift) all confirmed **pre-existing** via
  `git stash` baseline check.
- `paideia-as-parser` integration bin: 89 passed / 9 failed
  (`endian_attr_snapshots` cluster, also **pre-existing**).
- `paideia-as-elaborator`: 1045 passed / 2 failed
  (`emit_walker_m3_004_cap_mint_4_stores_from_arg_regs` `left:31
  right:32`, `emit_walker_ms_five_arg_call_emits_t0521` T0521 non-
  emission) — both confirmed **pre-existing** on baseline. Not from
  B4-001's BLAKE3 hash change (baseline had identical numbers).

Total 20 pre-existing failures across 3 crates carried forward; none
introduced by Wave 3. Should be filed as follow-up catalog entries
(not this wave's scope).

## 0.36.42 — 2026-09-25 — Wave 2 debt-catalog: B2-021 + B4-004 + B1-009/010 + B1-011/012/013

Wave 2 of the paideia-as debt catalog. Four parallel primitives; six issues
closed (three pairs share root causes).

**PAS-DEBT-B2-021** (closes #1540) — Lexer: `DotDot` terminal for range operator:

- `TokenKind::DotDot` variant added (position: after `Dot`).
- `scan_op::two_char_ascii` recognizes `..`; `.` remains `Dot`; `...`
  tokenizes greedy 2+1 (`DotDot` then `Dot`, mirroring Rust). No
  `DotDotDot` in phase 1.
- Unit tests + integration tests for `a..b`, `a.b` (regression),
  `a...b`.
- Parser wiring for range expressions deferred to B2-005 (blocked-by
  relation preserved).

**PAS-DEBT-B4-004** (closes #1526) — `encode_mov [MemSib, Imm64]` true-imm64 lowering:

- Both `[MemSib, Imm64]` arms in `encode_mov` (index None + index Some)
  now lower true imm64 (out of `i32` sign-ext range) to `movabs r11,
  imm64` + `mov [mem], r11` (SDM Vol 2A `REX.W B8+rd io` then `REX.W
  89 /r`). Compact `C7 /0 id` form kept for i32-fits case.
- **R11 collision guard** (added on debugger-driven review): both new
  arms reject with `EncodeError::Unsupported` when the destination
  address itself uses R11 as base or index, because the lowering
  writes imm into R11 before dereferencing the address regs — without
  the guard, `mov [r11+8], 0x1_0000_0000` would silently store the
  wrong value at the wrong address. Mirrors the existing
  `imm64_expand.rs` / U1615 pattern for the analogous register-dest
  case. Surfaces as B1705 through the standard encoder-error pipe.
- `emit_store_record.rs` record-field zero-store retires the direct-
  insert + `estimated_offset += 8` workaround; now routes through
  `emit_inst` which bumps offset via the real encoder's
  `estimated_bytes`.
- **Behaviour change**: previously-rejected `mov [mem], imm64` with
  imm out of i32 sign-ext range now succeeds via the two-instruction
  lowering. The pre-existing test `mov_mem_imm_overflow_diag`
  (renamed to `..._overflow_now_supported_1526`) has been flipped to
  assert success, and a new test `mov_mem_imm_r11_clobber_1526_diag`
  covers the R11-guard reject path.
- New encoder tests `mov_mem_true_imm64_1526.rs` — byte-exact pins for
  the 14-byte base+disp8, the 18-byte SIB-indexed sibling, the 8-byte
  i32-fits compact regression guard, and an `estimated_bytes` vs
  `encode_instruction` cross-check.

**PAS-DEBT-B1-009 + B1-010** (closes #1491, closes #1492) — effect-row author-fix for fixtures:

- `tests/build-emit/control_flow/jz_backward_local.pdx`: lambda `poll`
  type widened from `!{} @{}` to `!{PortIo} @{paideia.port_io}` —
  body performs `in_al` inside `unsafe {}`, which C1301
  (`effect_cap_coupling::check_fn_shape`, #1312) requires the declared
  row to name.
- `tests/build-emit/pa10_006l_inout.pdx`: same fix for `_start` (body
  performs `in_al` + `out_al`).
- **Root-cause reframing** (correcting the debt-catalog conjecture):
  the elaborator does NOT auto-widen the declared row (that would
  defeat R29 structural-witness — a driver's effect row is the
  authored contract, checked at both elaboration and link time). The
  two failing fixtures were authored before #1312's usage-driven
  port-I/O check landed; pure author bugs. Confirmed by two positive
  unit tests that pin the intended contract:
  `reject_in_al_usage_without_effect_or_cap_emits_c1301` and
  `accept_port_io_usage_with_effect_and_cap_emits_nothing`. Inner
  `unsafe { effects: {}, capabilities: {} }` kept empty in both
  fixtures, matching the golden reference `boot_observable.pdx`.
- No elaborator code changed.

**PAS-DEBT-B1-011 + B1-012 + B1-013** (closes #1493, closes #1494, closes #1495) — encoder-diagnostic pipe restored:

- `tests/build-emit/encoder_strict_unsupported.pdx`: retire the
  `jmp does_not_exist_label` body — after #900/#1319,
  `parse_operand_from_ast` routes unresolved identifiers through the
  SymbolRef + PLT32 reloc fallback, so `encode_jmp` succeeds and no
  B1705 fires. Replaced with `imul rax, rax, 4294967296`, which
  `encode_imul` rejects as `EncodeError::Unsupported("imul r64, r64,
  imm64: immediate out of range for 32-bit sign extension")`;
  `cmd_build/elf.rs` surfaces this as B1705 (default → exit 2) or
  B1706 (`--encoder-warn` → exit 0), the exact shape the
  `typed_encoder_diagnostics` corpus was written for.
- `cmd_build/elf.rs`: gate the m1-003 advisory tracker's `eprintln!`
  behind `PAIDEIA_TRACE_ENCODER=1` (was `cfg!(debug_assertions)`).
  The tracker's own message admits divergence is "expected for advisory
  tracker" (walker's `estimated_offset` is not authoritative;
  `InstructionSideTable::byte_offset_in_text` is), so unconditionally
  pumping the divergence to stderr on every debug build was pure noise
  — and specifically polluted the stderr the tests grep for B1706.
- **Root-cause reframing**: the debt-catalog conjecture ("m1-003
  tracker panics and shortcircuits") was outdated — the tracker was
  already downgraded to `eprintln!`, so no shortcircuit. The real bug
  was the fixture no longer triggering the encoder-error path at all.
- Three previously-failing tests now pass:
  `encoder_failure_typed_diagnostic_in_sarif`,
  `encoder_warn_typed_diagnostic_in_sarif`,
  `encoder_warn_diagnostic_appears_in_stderr_when_no_sarif`.

Workspace + SYSTEM_VERSION 0.36.41 → 0.36.42.

## 0.36.41 — 2026-09-25 — PAS-DEBT-B6-001 crypto_shim split + B6-002 ml-dsa no_std unblock

Wave 1 of the paideia-as debt catalog (#1396) landing. Both P0
satellite-runtime items in a single release.

**PAS-DEBT-B6-001** (closes #1527) — crypto_shim.rs module split:

- **New** `crates/paideia-satellite-runtime/src/crypto_shim.rs` (174
  LOC): houses every `pub use paideia_as_crypto::ffi::*` re-export
  (argon2id, ChaCha20-Poly1305 seal/open, ML-KEM-768
  keygen/encaps/decaps, HKDF-SHA256, Ed25519-verify) plus the
  fail-closed `PDX_MLDSA_ERR_NO_SIGNER` sentinel and the
  `mldsa65_{sign,verify}_runtime_entry` stubs (each retains
  `#[unsafe(no_mangle)]` so `ld` resolves them by C name).
- **`lib.rs` shrinks 640 → 462 LOC**. `pub mod crypto_shim; pub use
  crypto_shim::*;` preserves every previously-linked symbol path
  (`paideia_satellite_runtime::mldsa65_sign_runtime_entry`, etc.);
  link-time surface unchanged.
- Design intent: `design/paideia-as-debt-catalog.md` §7,
  v0.33-M1-005.

**PAS-DEBT-B6-002** (#1528 — RE-OPENED, misdiagnosed):

- `crates/paideia-satellite-runtime/src/lib.rs`: replaced the
  multi-line "Attempted to `pub use paideia_as_crypto::ffi::mldsa65_*`"
  commentary with a terse `PAS-DEBT-B6-002` marker. **Cosmetic only.**
- **The E0152 `panic_impl` collision is NOT resolved by this landing.**
  Main verified against v0.36.41 with `cargo build --workspace` and
  the collision persists at `src/lib.rs:336` (the crate's own
  `#[panic_handler] fn on_panic`). The `pub use ...mldsa65_*` block
  that B6-002 removed was inert commentary about a previous attempt —
  it wasn't the source of the `std` transitive pull.
- **Real root cause** (verified by `cargo tree -p
  paideia-satellite-runtime -i crypto-common`): `crypto-common` is
  pulled by `digest` (via argon2 → blake2, ml-kem → sha3),
  `chacha20poly1305 → aead`, and `chacha20 → cipher`. These crates
  enable the `default` feature of `crypto-common` which transitively
  enables `std`. Workspace feature unification defeats
  `paideia-satellite-runtime`'s `default-features = false` on
  `paideia-as-crypto` because at least one other workspace consumer
  keeps defaults on.
- **Path forward** (deferred to a follow-up issue against #1528):
  (i) exclude `paideia-satellite-runtime` from `cargo build
      --workspace` via `[workspace.exclude]` — clean but changes the
      workspace shape (many touching scripts assume all-in);
  (ii) `[patch.crates-io]` `crypto-common` / `digest` to `no_std`
       variants — deep but restores workspace correctness;
  (iii) split the satellite crate into a separate cargo workspace
        under `crates/satellite/` — most surgical, matches the
        crate's staticlib-only nature (nothing else depends on it).
  The project has historically accepted the per-crate build
  discipline (paideia-as-pre-push.sh uses `cargo check -p ...`); this
  entry stays in the catalog until path (i) / (ii) / (iii) lands.

Workspace + SYSTEM_VERSION 0.36.40 → 0.36.41 (justified by B6-001
crypto_shim split alone).

## 0.36.40 — 2026-09-25 — R225.M9 HM property harness + R228.M8 completion arg-position

**R225.M9** — Deterministic property-test harness for the HM inference
layer (generators + algebraic-law checkers, no external crates):

- **New module** `crates/paideia-as-shell-hm/src/property.rs`:
  - `random_expr(depth, seed) -> Expr` — LCG-driven (Knuth MMIX 64-bit
    constants); depth-0 = `Lit`; depth-N picks from `{Lam, App, Let,
    Var}` by `seed % 4` with distinct LCG-advanced seeds for siblings.
  - `random_mono(depth, seed) -> MonoType` — depth-0 = `Var`/`Con`;
    depth-N picks from `{Var, Con, Arrow, Record}` by `seed % 4`.
  - `check_infer_terminates(&Expr) -> bool` — wraps `infer` in
    `panic::catch_unwind`; `Ok`/`Err` both count as terminated.
  - `check_unify_symmetric(&MonoType, &MonoType) -> bool` — both dirs
    fail, or both succeed with alpha-equivalent refined principal types.
  - `check_generalize_instantiate_roundtrip(&TypeEnv, &MonoType) -> bool`
    — advances `FreshVarGen` past every var free in `mono`/`env` to
    avoid id-collision aliasing, then checks alpha-equivalence.
  - Alpha-equivalence via `normalize`: canonical first-appearance
    variable renumbering across Var/Con/Arrow/Record/EffectRow/Typed.
- **Re-exports** in `src/lib.rs`: `random_expr`, `random_mono`, plus
  the three `check_*` functions.
- **9-fixture corpus** `tests/property.rs` (`r225m9-prop-01..09`):
  determinism, depth-0 termination sweep, depth-3 infer termination,
  unify symmetry, generalize/instantiate roundtrip, 100-seed
  termination sweep, depth-0 leaf shape, depth-5 App/Lam
  non-triviality, and an open-tail-record symmetry regression pin
  (prop-09; see hardening note below).
- Pure std, no `proptest`/`quickcheck` dep — matches M1-M8 posture.
- **Hardening (debugger-driven, in-band)**: `check_unify_symmetric`
  now uses `unify_with_fresh` with a shared `FreshVarGen` advanced past
  every var free in `a` or `b`, mirroring
  `check_generalize_instantiate_roundtrip`. The prior implementation
  called the bare `unify()` wrapper, which allocates
  `FreshVarGen::new()` (id 0) per call; on the Rémy `(open, open)`
  record branch that would mint a row-tail witness aliased to any
  hand-authored `TypeVar(0)` in the input, silently corrupting
  downstream applies. Not fixture-breaking on the M9 corpus
  (`random_mono` only emits closed rows), but the public API is now
  honest for any caller including future generators that emit open
  rows. `r225m9-prop-09` locks the fix in.

**R228.M8** — Walk-back-N-tokens argument-position classifier for the
completion engine:

- **New pub `ArgPosition { command: String, arg_index: usize }`** in
  `crates/paideia-as-shell-completion/src/lib.rs`.
- **New pub `arg_position_at(source, cursor) -> Option<ArgPosition>`**:
  NFC-normalizes and tokenizes `source[..cursor]`; walks back to the
  start of the current pipeline stage (after the last `Pipe` / `Semi` /
  `Newline`); finds the first `Ident` at command position; counts
  subsequent `Ident` / `Str` tokens whose span ends before the cursor.
  Returns `None` for empty source, no command found, or cursor still
  inside the command token.
- **`complete` argument-fallback**: when the None-active `!at_cmd_pos`
  branch OR an unclaimed token-dispatch arm (Ident+Pipeline+!cmd_pos,
  or `_` default) would previously return `empty_at`, the engine now
  consults `arg_position_at` and emits one `CandidateKind::Argument`
  placeholder labeled `<command> arg #<index>`. Flag / field / path
  branches still early-return, so a dash-in-progress, `Record.<cursor>`
  or `/`-anchored shape wins over the fallback.
- **`argument_placeholder` helper** builds the M8 baseline candidate
  (`snippet: None`, `type_hint: None`, `score: 0`); R228.M9 will
  replace the placeholder with per-arg-position typed candidates.
- **M1 test literal**: `r228m1-cmp-03` retitled and updated — the
  fixture that asserted the M1-era empty response for `"ls "` cursor 3
  now asserts the M8 placeholder shape under the same fingerprint.
- **8-fixture corpus** `tests/completion_m8.rs` (`r228m8-cmp-01..08`):
  trailing-whitespace slot count, in-command-name None, bare-space
  slot 0, empty-source None, post-pipe command resolution, multi-stage
  pipeline, `complete` placeholder emission, flag-branch precedence
  over the fallback.

SYSTEM_VERSION const bumped 0.36.39 → 0.36.40.

Closes paideia-as#1483. Closes paideia-as#1484.

## 0.36.39 — 2026-09-25 — R225.M8 LSP hover + R228.M7 completion snippets

**R225.M8** — Hover query surface for LSP integration:

- **New module** `crates/paideia-as-shell-hm/src/hover.rs`:
  - `HoverEntry { span: TypeSpan, mono: MonoType, label: String }`.
  - `TypeCache { entries: Vec<HoverEntry> }` with `new`, `push`, `len`, `is_empty`.
  - `hover_at(cache, pos) -> Option<&HoverEntry>` — smallest-enclosing
    under half-open `start <= pos < end`, deterministic tie-break via
    `Iterator::min_by_key` stability.
  - `render_hover(entry) -> String` — `"label: mono"` via existing
    MonoType Display.
- Semantics follow `TypeSpan`/`Range<usize>` (half-open); O(n) filter+
  min_by_key. M1-M6 modules untouched.
- 8-test corpus `r225m8-hov-01`..`r225m8-hov-08` (96 shell-hm total).

**R228.M7** — LSP-style snippet insertions for completion candidates:

- **Candidate.snippet: Option<String>** field. None = insert `text`
  literally.
- **Flag snippet lookup**: `flag_candidates` reads
  `descriptions.get(&format!("{name}__snippet"))` per emitted flag and
  sets `snippet: Some(...)` when present, else None. `__snippet` suffix
  convention keeps snippet and description keys disjoint.
- All Candidate constructions across `command_candidates`,
  `var_candidates`, `keyword_candidates`, `field_candidates`,
  `try_path_completion` explicitly set `snippet: None`.
- M1 test literals (r228m1-cmp-04, r228m1-cmp-05) updated with
  `snippet: None`.
- 8-test corpus `r228m7-cmp-01`..`r228m7-cmp-08` (56 shell-completion total).

SYSTEM_VERSION const bumped 0.36.38 → 0.36.39.

Closes paideia-as#1481. Closes paideia-as#1482.

## 0.36.38 — 2026-09-25 — R225.M7 HM diagnostic surface + R228.M6 path completion

**R225.M7** — Rich HM error reporting with span attribution + context:

- **New module** `crates/paideia-as-shell-hm/src/diagnostic.rs` —
  `TypeSpan { start, end }`, `TypeDiagnostic { error: InferError, span:
  Option<TypeSpan>, context: String }`, `render_diagnostic(&diag)`.
- **Render grammar** (4 cases): span+ctx → `"at S..E: CTX: ERR"`;
  span-only → `"at S..E: ERR"`; ctx-only → `"CTX: ERR"`; neither → `"ERR"`.
- **Adapter** `infer_with_diagnostic(env, expr, gen, span, context)`
  wraps `infer` and pins caller-supplied span/context onto failures.
- Strictly additive M7 layer over M1-M6 algebra — no existing module
  touched; 78 pre-existing tests remain valid unmodified.
- 8-test corpus `r225m7-diag-01`..`r225m7-diag-08` (+2 supporting) —
  88 shell-hm total.

**R228.M6** — Filesystem-shaped Path completion:

- **New module** `src/path.rs` — `PathProvider { entries: HashMap<String,
  Vec<String>> }` with `new()`, `insert(dir, children)`, `list(dir)`.
- **CompletionEngine.path_provider: PathProvider** field; new builder
  `with_path_provider(p)`.
- **New `try_path_completion`** branch, inserted between
  `try_flag_completion` and `try_field_completion`.
- **Detection**: raw-byte scan back from cursor over path-legal char set
  (`/ . - _ ~ 0-9 A-Z a-z`) — robust to future tokenizer segmentation
  changes (lexer currently splits `/usr/local` into four `Op("/")` +
  `Ident(...)` tokens).
- **Directory-key normalization**: root is `"/"`; every other dir drops
  trailing slash (matches `std::fs::canonicalize` output for future
  live-walker migration).
- **Missing-directory policy**: claims the request with 0 candidates
  (mirrors R228.M5's flag "claim on missing catalogue" discipline).
- **Recency boost** keyed on bare child name (matches R228.M5 parity).
- 8-test corpus `r228m6-cmp-01`..`r228m6-cmp-08` (48 shell-completion total).

SYSTEM_VERSION const bumped 0.36.37 → 0.36.38.

Closes paideia-as#1479. Closes paideia-as#1480.

## 0.36.37 — 2026-09-25 — R225.M6 effect-row pipeline composition + R228.M5 flag completion

**R225.M6** — Effect-row propagation through pipeline stages:

- **New in typed_value.rs**:
  - `union_effect_rows(a, b)` — merge presents (LEFT wins on collisions);
    tail is `a.tail.or(b.tail)` (LEFT's tail wins if Some, else RIGHT).
  - `compose_pipeline_effects(rows)` — left-associative fold of union
    across all rows. Deterministic via BTreeMap.
  - `typed_value_pipe(stages)` — value_row = last stage's; effect_row =
    compose_pipeline_effects across all stages. Empty → TypedValue::empty();
    single-stage → clone.
- Union (not unification) — no fresh vars, no Substitution. Pipeline
  composition is set-union of effect signatures. Non-commutative
  (pipelines are ordered).
- 8-test corpus `r225m6-piped-01`..`r225m6-piped-08` (78 shell-hm total).

**R228.M5** — Multi-token flag completion:

- **New module** `src/flags.rs` — `CommandFlags { short, long, descriptions }`
  with `new`/`with_short`/`with_long` builders.
- **CandidateKind::Flag** variant.
- **CompletionEngine.command_flags: HashMap<String, CommandFlags>** field;
  new builder `with_command_flags(m)`.
- **New `try_flag_completion`** branch in `complete()` — runs before
  `try_field_completion`. Detects `-`/`--`/`-<partial>`/`--<partial>`
  patterns, walks back to first Ident in Pipeline context to find command
  name, looks up flags, emits Flag candidates.
- Bare names in catalogue; dashes reintroduced at emit time so ranker
  scores against the bare letters.
- Two-`Op("-")` handling — matches shell-lex's actual emission (no
  glued `--` token). `is_dash_op` predicate hides this behind one site.
- **Claim policy**: missing per-command entry claims (empty response) so
  future arg-position branches aren't misrouted; missing command name
  no-claims to preserve future arithmetic subtraction fallthrough.
- 8-test corpus `r228m5-cmp-01`..`r228m5-cmp-08` (40 shell-completion total).

SYSTEM_VERSION const bumped 0.36.36 → 0.36.37.

Closes paideia-as#1477. Closes paideia-as#1478.

## 0.36.36 — 2026-09-25 — R229.M9 turn history + replay + R225.M5 cross-context TypedValue

**R229.M9** — Persist last N ReplTurn results + replay:

- **New module** `paideia-as-shell-repl/src/turn_history.rs` —
  `TurnHistory { entries: VecDeque<ReplTurn>, capacity }` with
  `record`, `get`, `latest`, `len`, `is_empty`, `capacity`; `Default =
  new(1000)`. `while` loop in `record` keeps `TurnHistory::new(0)` legal.
- **ReplState.history: TurnHistory** field (pub, matching other REPL
  state fields — drivers can `state.history = TurnHistory::new(N)` for
  a custom window before the first turn).
- **eval_turn** refactored into `stages()` helper + single build-and-record
  footer so every attempted turn records (parse-error and type-error
  early-returns now flow through the same recorder as happy-path).
- **New surface fn** `replay_turn(&mut ReplState, usize) -> Option<ReplTurn>`
  — clones `history.get(index)?.source` and re-drives through eval_turn.
  Replay re-drives under current session state (not a snapshot restore);
  a follow-on milestone can layer deterministic restore on top.
- 8-test corpus `r229m9-hist-01`..`r229m9-hist-08` (90 shell-repl total).

**R225.M5** — Cross-context type flow via `TypedValue`:

- **New module** `crates/paideia-as-shell-hm/src/typed_value.rs` —
  `TypedValue { value_row: RowType, effect_row: EffectRow }` with
  constructors `empty()`, `of_row(row)`, `with_effect(row, eff)`;
  `unify_typed_values(a, b)` M1-style + `unify_typed_values_with_fresh`
  M2-style. Algorithm: unify value rows → on success, apply subst_v to
  both effect rows before unifying → compose; on value failure, still
  attempt effect-side so both diagnostics can surface in one pass. Both
  failure modes wrap into `UnifyError::TypedValueMismatch { value_err,
  effect_err }`.
- **MonoType::Typed(Box<TypedValue>)** variant wired through:
  - `collect_free_vars` (union of both rows).
  - Display as `{fields ! effects}`.
  - `apply_subst` (walks both via existing apply_row / apply_effect_row).
  - `unify` `(Typed, Typed)` → `unify_typed_values_with_fresh`.
  - Cross-variant `(Row, Typed)`/`(EffectRow, Typed)` fall through to
    plain `Mismatch` (never row-family error) — matches M3's disjoint-
    namespace rule.
  - `occurs_check` `Typed` arm.
  - `infer::collect_free_in_order` — value-row first, then effect
    payloads in BTreeMap order, then effect tail (reproducible
    generalisation).
- **UnifyError::TypedValueMismatch** variant. `unify_rows` promoted
  `fn` → `pub(crate) fn` for typed_value dispatch.
- 10-test corpus `r225m5-typed-01`..`r225m5-typed-10` (70 shell-hm total).

SYSTEM_VERSION const bumped 0.36.35 → 0.36.36.

Closes paideia-as#1475. Closes paideia-as#1476.

## 0.36.35 — 2026-09-25 — R229.M8 typed command Values + R228.M4 recency-aware ranking

**R229.M8** — Migrate `execute_cmd` from String to typed Value return:

- **cmd_dispatch.rs**:
  - `execute_cmd` return: `Result<String, CmdError>` → `Result<Value, CmdError>`.
  - Demonstrator commands: `count` → `Value::Int(args.len())`; `echo` →
    `Value::Str(args.join(" "))`; all others → generic `Value::Str("cmd: NAME ok (K args)")`.
  - Argparse still runs first; special-case is a payload choice, not a sig bypass.
- **pipeline.rs** — dispatch loop takes typed Value from execute_cmd
  directly, derives `rendered = render_value(&v)`, pushes both into
  parallel `stage_values`/`stage_outputs` vectors. The M7
  `Value::Str(rendered)` lift is retired.
- **turn.rs** — `render_value` promoted `fn` → `pub(crate) fn` so
  pipeline.rs reuses the same match (avoids drift on future Value
  variants). `execute_cmd_node` Ok arm renders via `render_value`.
- 8-test corpus `r229m8-cmd-01`..`r229m8-cmd-08` (82 shell-repl total).
- No prior-test impact — no test called `execute_cmd` directly; M3/M4/M7
  fixtures use non-demonstrator names so generic path renders identically.

**R228.M4** — Recency-aware completion ranking:

- **New module** `src/history.rs` — `UsageHistory { entries: VecDeque, capacity }`:
  - `record(text)` — remove existing dup, push to front, trim to capacity.
  - `recency_boost(text)` — returns `2000 - position * 100` if found
    (position 0 = most recent → 2000), else 0. Unclamped so positions
    ≥21 produce non-positive values (aged-out taper preserves monotonic
    tie-break).
  - `Default::default() = new(64)`.
- **CompletionEngine** gained `pub history: UsageHistory` field, initialised
  via `Default` in `empty()` and `with_lists()`. New builder
  `with_history_capacity(cap)`.
- **complete()** — all four candidate helpers (Command/Var/Field/Keyword)
  now compose `score = base_score + engine.history.recency_boost(text)`.
- Free-fn `record_selection(&mut engine, text)` delegates to
  `history.record`; mirrors `complete(&engine, &req)` free-fn shape.
- 8-test corpus `r228m4-cmp-01`..`r228m4-cmp-08` (32 shell-completion total).
- No prior-test impact — M1/M2/M3 use `empty()`/`with_lists()` builders;
  empty history contributes recency_boost=0.

SYSTEM_VERSION const bumped 0.36.34 → 0.36.35.

Closes paideia-as#1473. Closes paideia-as#1474.

## 0.36.34 — 2026-09-25 — R229.M7 typed pipeline Value threading + R228.M3 completion ranking

**R229.M7** — Extend R229.M4's pipe stage-to-stage String hand-off with
typed `Value` threading:

- **PipelineResult** gained `stage_values: Vec<Value>` field parallel to
  `stage_outputs: Vec<String>` (lockstep invariant).
- Dropped `Eq` derive on `PipelineResult` (Value carries HashMap-backed
  closure env; `PartialEq` is enough).
- **execute_pipeline** now threads `prior_value: Option<Value>` internally;
  new `value_to_arg_string` helper for the argv-boundary projection
  (`Value::Str` → s, `Value::Int` → to_string, `Value::Bool` → to_string,
  `Value::Fn` → `<closure>`, `Value::Unit` → `()`).
- Under M7 baseline each stage output lifts to `Value::Str(rendered)`; a
  future milestone will let commands return typed Values directly.
- **turn.rs Pipe arm** renders `pipe[N]: <final>` via
  `render_value(res.stage_values.last())` (R229.M6 helper) instead of the
  raw `PipelineResult.final_value` String.
- 8-test corpus `r229m7-piped-01`..`r229m7-piped-08` (74 shell-repl total).
- M4 corpus stays green — `stage_outputs`/`final_value`/`halted_at`/
  `halt_reason` unmodified; substring pins hold because
  `render_value(&Value::Str(s))` reduces to `s.clone()`.

**R228.M3** — Completion candidate ranking + fuzzy (subsequence)
matching:

- **Candidate** gained `pub score: i32` field.
- **New module** `src/matching.rs` — `score_match(prefix, candidate)`
  with 4-tier scoring:
  - Empty prefix: `1000 - candidate.char_len`.
  - Exact case-sensitive prefix: `1000 - candidate.char_len`.
  - Case-insensitive prefix: `500 - candidate.char_len`.
  - Subsequence (greedy left-to-right, gaps allowed):
    `100 - gap_count - candidate.char_len`.
  - No match → None.
- Character-length-based (not byte-length) so accented candidates aren't
  double-penalized.
- **complete()** — all candidate branches (Command, Var, Field, Keyword)
  filter/score via `score_match`; centralized `sort_by_score_then_text`
  helper sorts by `(score desc, text asc)` at every candidate boundary.
- Tier scores don't overlap under realistic name lengths so the ranker
  never confuses tiers.
- 8-test corpus `r228m3-cmp-01`..`r228m3-cmp-08` (24 shell-completion
  total). Prior M1 fixtures 04/05/08 updated with `score:` field.

SYSTEM_VERSION const bumped 0.36.33 → 0.36.34.

Closes paideia-as#1471. Closes paideia-as#1472.

## 0.36.33 — 2026-09-25 — R229.M6 persistent let-bindings + R228.M2 Field completion + type_hint enrichment

**R229.M6** — Persistent top-level let-bindings mutate `state.value_env`
across turns:

- **New in turn.rs**:
  - `execute_let(state, name, value_node) -> Result<Value, LambdaError>` —
    mutates both `state.value_env` and `state.type_env` on success
    (installs a maximally-permissive `∀α. α` scheme for the type binding
    since R225.M4 HM doesn't model BinOp/UnaryOp/LitBool yet; a follow-on
    milestone will swap `wildcard_scheme` for real `generalize`).
  - `eval_let_binding(state, name, value) -> TurnResult` — public entry
    point; bumps turn_counter and renders via shared `render_value`.
  - Shared `render_value` helper centralises Lambda + Let rendering.
- **Path B**: the R221.M5 parser does not emit top-level `SyntaxNode::Let`
  (the shell-lex layer doesn't recognise `=` as an operator, and there's
  no `let ident = expr` production at pipeline top). M6 lands the
  state-mutation substrate only; a follow-on parser milestone will wire
  it to real source. The `SyntaxNode::Let` executor arm exists in
  `execute()` future-proof, so no second touch is needed once the parser
  catches up.
- 8-test corpus `r229m6-let-01`..`r229m6-let-08` uses `eval_let_binding`
  directly.

**R228.M2** — completion enrichment + 1-level Field candidates:

- **Candidate** gained `type_hint: Option<String>`.
- **CompletionEngine** gained `commands_with_types: HashMap<String, String>`
  and `records: HashMap<String, Vec<String>>`; new builders
  `with_command_types(m)` and `with_records(r)`.
- **complete()** — `try_field_completion` short-circuits before the M1
  (kind, context) dispatch:
  - `Ident Dot ^` → insertion at cursor, all fields.
  - `Ident Dot Ident^` → overwrite trailing ident, filter by starts_with.
  - Nested (`Ident Dot Ident Dot ...`) claimed with empty response to
    prevent wrong-branch fallthrough (R228.M4).
- Command candidates now carry `type_hint` from `commands_with_types`.
- 8-test corpus `r228m2-cmp-01`..`r228m2-cmp-08` (16 total).
- M1 tests updated: two Candidate struct literals gained
  `type_hint: None`.

SYSTEM_VERSION const bumped 0.36.32 → 0.36.33.

Closes paideia-as#1469. Closes paideia-as#1470.

## 0.36.32 — 2026-09-25 — R229.M5 lambda evaluation + R228.M1 tab-completion substrate

**R229.M5** — Replace the M1/M2/M3/M4 Lambda stub in `eval_turn` with a
real tree-walking interpreter:

- **New module** `paideia-as-shell-repl/src/lambda_eval.rs` —
  `Value { Int(i64), Str(String), Bool(bool), Unit, Fn(Closure) }`,
  `Closure { params, body, captured }`, `LambdaError { UnboundVar,
  ArityMismatch, TypeError, NotSupported }`, `eval_lambda(node, env)`.
- Walk supports LitInt/LitStr/LitBool/Var/Ident, Group, BinOp
  (`+ - * / == != < <= > >=` for Int and String; `+` for Str concat),
  UnaryOp (`-` for Int, `not` for Bool), Lambda → Closure, Cmd/App as
  application (arity checked, captured extended with params), Let bind.
- Empty-params Lambda auto-forces the body ({ 42 } thunk pattern).
- Wrapping arithmetic + explicit division-by-zero guard.
- **ReplState.value_env: HashMap<String, Value>** field.
- **turn.rs** Lambda arm renders Int/Str/Bool/Unit/Fn as string /
  literal / `<closure>` / `()`, errors as `lambda: <err>`.
- 8-test corpus `r229m5-lam-01`..`r229m5-lam-08`.
- Prior Lambda stubs updated: `r229m1-turn-05`, `r229m2-turn-07`,
  `r229m3-cmd-05` now assert `<closure>`.

**R228.M1** — New workspace crate `paideia-as-shell-completion` — tab
completion substrate:

- `CompletionRequest { source, cursor_byte }`,
  `CompletionResponse { candidates, prefix_start, prefix_end }`,
  `Candidate { text, kind, display }`,
  `CandidateKind { Command, Var, Field, Keyword, Path, Argument }`,
  `CompletionEngine { commands, known_vars }`,
  `complete(engine, req)`.
- Algorithm: NFC-normalize source[..cursor], tokenize via
  shell-lex, find active token, dispatch on (TokenKind, Context):
  Pipeline+Ident+command-position → Command; Lambda+Ident → Var;
  Datalog+Ident → Keyword (`not`, `?`, `$`); insertion at cursor for
  post-`|` command position.
- Case-sensitive `starts_with` matching.
- No dep on shell-cmd/shell-repl (engine takes Vec<String>).
- 8-test corpus `r228m1-cmp-01`..`r228m1-cmp-08`.

SYSTEM_VERSION const bumped 0.36.31 → 0.36.32.

Closes paideia-as#1467. Closes paideia-as#1468.

## 0.36.31 — 2026-09-25 — R229.M4 pipeline value threading + R225.M4 per-turn HM typecheck

**R229.M4** — Real value threading through pipe stages, replacing the M3
`pipe: N stages` stub:

- **CmdError::PipelineHalted { stage_idx, reason }** — new variant on
  the `cmd_dispatch::CmdError` surface, wrapping halt diagnostics.
- **New module** `paideia-as-shell-repl/src/pipeline.rs` —
  `PipelineResult { stage_outputs, final_value, halted_at, halt_reason }`
  and `execute_pipeline(&ReplState, &[SyntaxNode]) -> Result<PipelineResult, CmdError>`:
  each stage `i >= 1` gets the prior stage's rendered output prepended
  as an implicit first positional arg; execution halt keeps partial
  state in `Ok(PipelineResult { halted_at: Some(i), .. })`; structural
  halt (non-Cmd stage, non-name head) surfaces as `Err`.
- **turn.rs** — Pipe branch calls `flatten_pipe_stages` + `execute_pipeline`,
  renders `pipe[N]: <final>` on success, `pipe: pipeline halted at
  stage i (reason)` on execution halt.
- `cmd_head_name` and `arg_to_string` helpers promoted to `pub(crate)`
  so pipeline.rs reuses M3's head/arg rules.
- 8-test corpus `r229m4-pipe-01`..`r229m4-pipe-08`.
- Fingerprints preserved on updated tests (`r229m1-turn-04`,
  `r229m2-turn-06`, `r229m3-cmd-04`) — the property under test (Pipe
  routes through pipe arm with `pipe:` tag) is unchanged; only the
  halt-render form updated.

**R225.M4** — Real HM Algorithm-W typecheck at REPL stage 2:

- **New module** `paideia-as-shell-repl/src/type_stage.rs` —
  `TypeStageError { UnifyFailed, UnboundVar, UnsupportedNode }` and
  `type_check(node, env)`. Walks the M4 subset of SyntaxNode
  (LitInt, LitStr, Var, Ident, Lambda right-fold curry, App left-fold,
  Let, FieldAccess, RecordExpr, Group pass-through, nullary Cmd
  pass-through) into a shell-hm `Expr`, then calls
  `paideia_as_shell_hm::infer(env, &expr, &mut fresh)`.
- **ReplState.type_env: TypeEnv** field.
- **ReplTurn.inferred_type: Option<MonoType>** field.
- Stage 2 wiring: `Err(UnsupportedNode)` → `inferred_type: None`,
  continue (preserves M1-M4 pipeline sub-language contracts, whose own
  checkers run in stage 4). `Err(UnboundVar | UnifyFailed)` → early
  return `TurnResult::Error("type: ...")`.
- 8-test corpus `r225m4-typed-01`..`r225m4-typed-08`.

**Design deviations** (documented in CHANGELOG fragments):
- `LitBool` maps to UnsupportedNode (shell-hm has no `Lit::Bool` at
  R225.M3); test 3 covers the deferred-to-cmd-dispatch path.
- Bare `"foo"` parses as `Cmd { name: Ident("foo"), args: [] }` at
  pipeline top-level; type_check defers Ident-headed nullary Cmd to
  cmd dispatch. Test 4 exercises unbound-var via a real lambda
  (`{|x| y}`).

**Post-land fix**: `FreshVarGen` binding renamed `gen` → `fresh`
(Rust 2024 reserved keyword).

SYSTEM_VERSION const bumped 0.36.30 → 0.36.31.

Closes paideia-as#1465. Closes paideia-as#1466.

## 0.36.30 — 2026-09-25 — R229.M3 REPL Cmd/Pipe dispatch + R225.M3 effect-row unification

**R229.M3** — Replaces the M1/M2 Cmd/Pipe stub in `eval_turn` with real
dispatch through `paideia-as-shell-cmd`:

- **New module** `paideia-as-shell-repl/src/cmd_dispatch.rs` —
  `CmdDispatchRegistry { entries: HashMap<String, CommandSig> }` with
  `new()`, `register(name, sig)`, `lookup(name)`. `CmdError` variants:
  `UnknownCommand(String)`, `ArgParseFailed(String)`, `NotImplemented`.
  `execute_cmd(reg, name, args)` — looks up sig, runs argparse for argv
  typecheck, returns `cmd: {name} ok ({n} args)` (real invocation is
  R229.M4/M5 once the pipeline value-threading substrate lands).
- **ReplState** — added `cmd_registry: CmdDispatchRegistry` field with
  builder `with_command(name, sig)`.
- **turn.rs** — `Cmd { name, args }` executor extracts head Var/Ident,
  collects args from Var/LitStr/LitInt/LitBool, dispatches. `Pipe`
  executor renders `pipe: N stages` (was `<not yet implemented>`).
- **shell-cmd** dependency added; no changes required to shell-cmd
  itself (CommandSig fields already pub).
- 8-test corpus `r229m3-cmd-01`..`r229m3-cmd-08`; two prior tests
  (`r229m1-turn-04`, `r229m2-turn-06`) updated to accept the new
  `pipe:` prefix.

**R225.M3** — Effect-row unification via Rémy-style row polymorphism in
`paideia-as-shell-hm`, parallel to M2's record rows:

- **New module** `crates/paideia-as-shell-hm/src/effect_row.rs` —
  `EffectRow { present: BTreeMap<String, MonoType>, tail: Option<TypeVar> }`
  with `empty()`, `from_labels(&[&str])`. `unify_effect_rows(&a, &b)` —
  subtract common labels, pointwise unify inner types, wire remaining
  labels through fresh tails.
- **MonoType::EffectRow** variant wired through `apply_subst` (via
  `apply_effect_row` in subst.rs), `collect_free_vars` (in ty.rs +
  `collect_free_in_order` in infer.rs), `unify` dispatch, and Display
  as `!{io, fs | ρ}`.
- **UnifyError::EffectRowMismatch { missing, extra }** — left-perspective:
  `missing` = labels the left lacks that right has, `extra` = labels
  left has that right lacks.
- Cross-variant Record ~ EffectRow falls through to plain `Mismatch`
  (never row-mismatch), preserving M2's cleanly separated record surface.
- `occurs_check_effect_row` extends the M1 occurs-check to walk effect
  rows.
- 10-test corpus `r225m3-eff-01`..`r225m3-eff-10`.

Design note: spec used `TypeError::EffectRowMismatch` but crate error
type is `UnifyError`, so the variant landed there (mirrors M2's
`RowMismatch`).

SYSTEM_VERSION const bumped 0.36.29 → 0.36.30.

Closes paideia-as#1463. Closes paideia-as#1464.

## 0.36.29 — 2026-09-25 — R229.M2 REPL turn: AST → datalog Program lowering + R226.M9 typecheck wiring

**R229.M2** — Replaces M1's re-tokenize-then-parse_block bridge with a proper
AST → shell-datalog `Program` walk, and routes the typed evaluator through it:

- **New module** `paideia-as-shell-repl/src/lower.rs` —
  `lower_datalog(&SyntaxNode) -> Result<Program, LowerError>`. Walks a
  `SyntaxNode::DatalogBlock`. Term dictionary: `QVar/Var → Term::Var`,
  `Ident → Term::Const(Value::Ident)`, `LitStr → Term::Const(Value::Str)`,
  `LitInt → Term::Const(Value::Num)`, `InterpVar → Term::Bound`. Clause
  dictionary: `Atom → fact`, `Rule → Rule` (body `Atom → Positive`,
  `NotAtom(Atom) → Negative`), top-level `NotAtom → MalformedRule`.
  `LowerError` variants: `UnsupportedNode { kind }`, `IdentExpected { got }`,
  `EmptyDatalogBlock` (reserved), `MalformedRule { reason }`.
- **turn.rs** — `execute_datalog` now calls `lower_datalog` then
  `Evaluator::run_query_typed(&program, &Query{goals:vec![]}, &SchemaRegistry::new())`.
  Renders: `dlg: N facts` on typecheck success, `typecheck: K error(s)` on
  `EvalError::TypeCheckErrors`, `run: <err>` on other evaluator failures,
  `lower: <LowerError>` on lowering failure. Dropped the now-dead `source: &str`
  parameter from `execute`.
- **lib.rs** — `pub mod lower;` + `pub use lower::{lower_datalog, LowerError};`.
- **Cargo.toml** — dropped `paideia-as-shell-lex` and `paideia-as-unicode`; the
  M2 branch no longer re-tokenizes.
- 8-test corpus (`r229m2-turn-01`..`r229m2-turn-08`): two-fact lowering + empty-
  registry typecheck error, rule lowering + head/body shapes, negated-body-goal
  round-trip, non-`DatalogBlock` root rejection, end-to-end `eval_turn` typecheck
  render, pipeline stub untouched, lambda stub untouched, ten-turn state stress.

**M1 test adjustments** (necessary consequence of the M2 render change):
- `r229m1_turn_02_datalog_block` — expects `TurnResult::Error` prefixed `typecheck:`
  (was: `Value` containing `dlg: … facts loaded`). Empty `SchemaRegistry` rejects
  every user-declared predicate as `UnknownPredicate` under R226.M9's typed path.
- `r229m1_turn_09_session_edb_preserved` — turn 1 (empty block) still checks
  `dlg: 0 facts`; turn 2 (`q(b)`) now checks `typecheck:` error; the field-
  survival invariant (`state.session_edb.total_tuple_count()` unchanged across
  a datalog turn) is pinned separately.

A later milestone will re-wire the session-EDB overlay through the typed surface
(`run_query_typed` does not accept a `SessionEdb` yet).

SYSTEM_VERSION const bumped 0.36.28 → 0.36.29.

Closes paideia-as#1462.

## 0.36.28 — 2026-09-25 — R229.M1 REPL evaluator loop skeleton (new crate `paideia-as-shell-repl`)

**R229.M1** — First R229 milestone. The `{parse → typecheck → elaborate → execute}`
pipeline for one REPL turn:

- **New workspace crate** `paideia-as-shell-repl/`. Deps: `paideia-as-shell-ast`,
  `paideia-as-shell-datalog`, `paideia-as-shell-lex`, `paideia-as-unicode`.
- `ReplState { turn_counter, session_edb }` — persists across turns.
- `ReplTurn { source, result: TurnResult, fingerprint }`, `TurnResult { Value, Error }`.
- `eval_turn(state, source)` — five-stage pipeline (parse via shell-ast → typecheck stub
  → elaborate identity → execute dispatch on SyntaxNode variant → render).
- **Fingerprint**: `format!("repl.turn.{:016x}", pre_increment_id)` — matches R220.M10
  intrinsic pattern.
- **DatalogBlock** executor: retokenizes source with NFC + filters to `Context::Datalog`,
  runs via `Evaluator::run_stratified_with_session`, reports total_tuple_count.
- **Cmd/Pipe/Lambda** executors: stubs returning `<not yet implemented>` — R229.M2+
  wire real dispatch.
- 10-test corpus (`r229m1-turn-01`..`r229m1-turn-10`): empty input, datalog block,
  parse error, pipeline stub, lambda stub, turn_counter increments, fingerprint format,
  sequential turns, session_edb survives, 10-turn state integrity.

**Design adaptations from spec**:
- Used `run_stratified_with_session` (returns Database → total_tuple_count) instead of
  `run_query_with_session` (returns Vec<Binding>) — the format string in the spec
  called for a fact count, and stratified is the API that produces one.
- Datalog executor re-tokenizes source since `parse_block` takes `&[Token]` not `&str` —
  R229.M2's typed elaborator will replace this double-parse with proper AST→Program
  lowering.
- `TurnResult`/`ReplTurn` derive `PartialEq + Eq` beyond the spec's `Debug + Clone`
  for ergonomic test pattern-matching.

SYSTEM_VERSION const bumped 0.36.27 → 0.36.28.

Closes paideia-as#1461.

## 0.36.27 — 2026-09-25 — R225.M2 row types + R226.M6-float aggregation

**R225.M2** — Pipeline-record row types (Rémy-style) in `paideia-as-shell-hm`:
- New `RowType { Empty, RowVar(TypeVar), Extend { field, ty, rest } }`; canonical
  `to_map/from_map` (name-sorted).
- `MonoType::Record(RowType)` variant. Display renders `{}`, `{a: T}`, or `{a: T | rowVar}`.
- `Substitution::apply_row` walks Extend and follows RowVar substitutions.
- `unify_with_fresh(a, b, fresh)` — new M2 API; original `unify(a, b)` preserved as
  M1-compatible wrapper.
- Rémy row unification with fresh witness for both-tails case.
- `UnifyError::{MissingField { field, side }, RowMismatch { reason }}` new variants.
- `Expr` grew `RecordLit(HashMap<String, Expr>)` and `Field(Box<Expr>, String)` +
  builders `record()` / `field()`.
- `infer` handles RecordLit (sorted-name inference under running subst) and Field
  (row-polymorphic projection via unify against `Record({name: fresh | fresh_tail})`).
- `generalize` recurses into rows so tail row-vars become quantifiable.
- 20-test corpus (`r225m2-row-01`..`r225m2-row-20`) covering empty/single/multi
  literals, order-invariant unification, missing-field, row-polymorphism, let-poly
  across shapes, nested records, Rémy witness verification.

**R226.M6-followup** — Float support for sum/avg aggregation in `paideia-as-shell-datalog`:
- `Value::Float(f64)` variant with bit-pattern `PartialEq`/`Eq`/`Hash` (NaN + signed-zero
  caveats documented).
- Parser splits `Number(raw)` token: `Float` for float-shaped, `Num(i64)` otherwise
  (lexer emits `3.14` as one Number token — no lex change needed).
- `AggregateResult::{SumF(f64), AvgF(f64)}` companion variants.
- `sum_reduce`/`avg_reduce` refactored around `NumericKind::{Empty, Int, Float}` pin
  driven by first observation.
- `AggregationError::NonHomogeneousNumeric { first_type, got }` for mixed Int+Float
  in same group.
- `compare_values` extended for Float via `f64::partial_cmp` with `Ordering::Equal`
  NaN fallback. Total order: `Float < Num < Str < Ident`.
- `type_check::ValueType::Float` companion variant.
- 10-test corpus (`r226m6f-01`..`r226m6f-10`).

Closes paideia-as#1459 (R225.M2). Closes paideia-as#1460 (R226.M6-followup).

## 0.36.26 — 2026-09-25 — R222.M5 registry client + R227.M5 script functor + R225.M1 HM Algorithm W

Three parallel-safe milestones landed together, including a new workspace crate.

**R222.M5** — Command registry TOML client + supervisor RPC seam (`paideia-as-shell-cmd`):
- New `registry_client` module with serde-derived `CommandsToml` + `CommandTomlEntry` shape.
- `RegistryClient { system_toml, user_toml }` data-only handle.
- `load_from(system, user_path)` — reads TOML, deserializes to `CommandSig`, user shadows
  system entries by name; rejects duplicates within one file.
- `seed_registry(&[CommandSig], &mut CommandRegistry) -> usize`.
- `RegistryLoadError::{IoError, TomlParse { path }, DuplicateInSameFile { name, path }}`.
- `CommandRegistry` grew a parallel `sigs: HashMap<String, CommandSig>` table alongside
  its existing `functors` (a bare `fn` `CommandFunctor` cannot capture a heap-loaded sig).
- Weight defaults to `Light` if TOML omits or supplies unknown value.
- Merge preserves system-manifest declaration order (in-place replacement, appending new
  user entries).
- Added `serde`, `toml`, `tempfile` deps.
- 10-test corpus (`r222m5-reg-01`..`r222m5-reg-10`) using tempfile::TempDir.

**R227.M5** — Functor-typed .pds script modules (`paideia-as-shell-pds`):
- New `script_functor` module: `CapParam { name, cap_ident }` (positional local
  bindings `p0..pN` → `#capability` string), `ScriptFunctor { params, body, source_path }`,
  `FunctorApplication { functor, bindings }`.
- `make_functor(header, body, source_path)` — turns header.capabilities into cap-param list.
- `apply(functor, resolved_caps)` — positional binding + arity check only. cap_ident
  cross-check deferred to R227.M6 arbitration.
- `ApplyError::{ArityMismatch { expected, got }, MissingCap { name (reserved) }}`.
- 8-test corpus (`r227m5-func-01`..`r227m5-func-08`).

**R225.M1** — Hindley-Milner Algorithm W core (new workspace crate `paideia-as-shell-hm`):
- Pure-std, zero-dep implementation of Damas-Milner 1982.
- `MonoType { Var, Con, Arrow }` + `TypeVar(u32)` (fresh via monotonic counter) +
  `TypeScheme { quantified, body }`. Display, free_vars.
- `Substitution` (finite map) with `apply/apply_scheme/apply_env/compose`. Compose is
  `self ∘ other`: apply self to other's rhs, then union (self wins on collision).
- Robinson `unify(a, b)` with occurs-check; `UnifyError::{Mismatch, OccursCheck}`.
- `Expr { Var, Lit(Int|Str), Lam, App, Let }` — pure lambda subset with helper builders.
- `TypeEnv`, `FreshVarGen`, `instantiate`, `generalize` (deterministic left-to-right
  walk over monotype so quantified list is reproducible).
- `infer(env, expr, fresh) -> Result<(Substitution, MonoType), InferError>` — Algorithm W.
- `InferError::{UnboundVar, UnifyError}` with `From<UnifyError>`.
- 30-test corpus (`r225m1-w-01`..`r225m1-w-30`): identity, K/S/I/B combinators, let-poly
  instantiation, occurs-check, mismatch, currying, alpha-renaming, deep unification chains.
- Rank-1 by construction; R225.M6 rank-restriction check has substrate for follow-on.
- `paideia-as-elaborator` deliberately untouched — R225.M2+ decides the bridge.

Closes paideia-as#1456 (R222.M5). Closes paideia-as#1457 (R227.M5). Closes paideia-as#1458 (R225.M1).

## 0.36.25 — 2026-09-25 — R227.M7 .pds script cache + R222.M6 light/heavy dispatch

**R227.M7** — `.pds` script-body binary cache in `paideia-as-shell-pds`:
- New `script_cache` module: `CacheEntry { source_hash, deps_hash, cached_bytes, cached_at }` +
  `ScriptCache { root, in_memory: HashMap<u64, CacheEntry> }`.
- `ScriptCache::store(source, deps, cached_bytes) -> u64` writes to
  `<root>/<hash:016x>.pdc` + populates in-memory map.
- `ScriptCache::lookup(source, deps) -> Option<&Vec<u8>>` — hit requires both
  source_hash AND deps_hash match.
- `ScriptCache::invalidate(source_hash) -> bool` — removes in-memory + disk.
- Deps-hash fold: order-sensitive `acc.wrapping_add(fnv1a_64(dep))` — chosen over
  XOR (would collapse duplicated deps) and concat-then-hash (would allocate).
- Cache-is-hint discipline: I/O errors on store are swallowed; in-memory always
  populated. Disk-read warm-up deferred to R227.M9+.
- Lifted `fnv1a_64` to `pub(crate)` in `load_fingerprint.rs` for reuse.
- 8-test corpus (`r227m7-cache-01`..`r227m7-cache-08`) using tempfile::TempDir.

**R222.M6** — Light vs heavy command dispatch decision in `paideia-as-shell-cmd`:
- New `CommandWeight { Light, Heavy }` enum (Copy + Default=Light).
- `CommandSig` grew `weight: CommandWeight` field.
- New `dispatch_decision` module: `DispatchTarget { InProcess { functor_id },
  Spawn { binary_path, argv } }` + `decide_dispatch(sig) -> DispatchTarget`.
- Light → `InProcess { functor_id: fnv1a_64(name) }`; Heavy →
  `Spawn { binary_path: "/bin/<name>", argv: [name] }` (stub — real path lookup
  in R222.M6-followup).
- 5 reference commands wired: `find` = Heavy, `where`/`sort`/`head`/`count` = Light.
- `wire.rs` from_wire fills `weight: Light` as safe default. Wire v1 does NOT
  carry the weight byte; v2 lands with R222.M9 or follow-up.
- 10-test corpus (`r222m6-disp-01`..`r222m6-disp-10`).

Closes paideia-as#1454 (R227.M7). Closes paideia-as#1455 (R222.M6).

## 0.36.24 — 2026-09-25 — R227.M3 .pds import resolution + R226.M7 Datalog TypedGraph

**R227.M3** — `.pds` import resolution + module dependency graph:
- New `import_resolve` module in `paideia-as-shell-pds`.
- `ImportContext { project_root, system_paths }` + `ResolvedImport { path, alias }`.
- `resolve_imports(header, ctx)` — project-first fallback to system_paths; first
  existing wins; NotFound returns full `tried` list.
- `ModuleGraph { edges, resolved }` + `build_from_root<F>(root, ctx, parser)`
  monomorphised DFS with visited-set + cycle detection via DFS stack.
- All-or-nothing semantics: single miss aborts + discards resolved prefix.
- `PdsHeader::imports_resolved(&ctx)` convenience.
- `ImportError::{NotFound, Cycle, ParseError, IoError}` (IoError reserved).
- Added `tempfile` dev-dep for synthetic project/system trees in tests.
- 12-test corpus (`r227m3-imp-01`..`r227m3-imp-12`) using TempDir.

**R226.M7** — Datalog TypedGraph traversal (synthetic substrate):
- New `typed_graph` module in `paideia-as-shell-datalog`.
- `TypedGraph { nodes: HashMap<String, GraphNode>, edges: HashMap<String, Vec<Edge>> }`.
- `Evaluator::register_graph_predicate(name, Arc<TypedGraph>, edge_label)` +
  `run_query_with_graph(program, query)`.
- **Design**: pre-seed, not per-atom dispatch. `run_query_with_graph` projects
  matching edges into a synthesized `SessionEdb` and delegates to
  `run_query_with_session`. Zero touch to `derive_round`/stratification/
  fingerprint/progress paths — additive only.
- Cycle safety free: pre-seed enumerates *edges* (finite), not *walks*; Datalog
  fixpoint's HashSet dedup handles closure.
- Real FS TypedGraph swap-in point at `add_*`/`children_of` surface without
  touching Evaluator API.
- 10-test corpus (`r226m7-graph-01`..`r226m7-graph-10`) + 4 in-crate unit tests.

Closes paideia-as#1452 (R227.M3). Closes paideia-as#1453 (R226.M7).

## 0.36.23 — 2026-09-25 — R226.M9 Datalog type-check + R227.M8 .pds load fingerprint

**R226.M9** — Query-time type check for Datalog goals:
- New `type_check` module: `ValueType { Ident, Str, Num, Any }`, `PredicateSignature`,
  `SchemaRegistry { HashMap<(String, usize), PredicateSignature> }`.
- `check_program(program, registry) -> Result<(), Vec<TypeCheckError>>` walks each
  rule (head + positive body goals) + each fact; accumulates all errors.
- `Evaluator::run_query_typed(program, query, registry)` type-checks first
  (program + query goals in one error vector), then dispatches to `run_query`.
  Fingerprint + progress emission unchanged on the type-clean path.
- `TypeCheckError::{UnknownPredicate, ArityMismatch, TypeMismatch { position }}`
  (E1020-family diagnostics). `EvalError::TypeCheckErrors(Vec<TypeCheckError>)`
  new variant.
- **Design note**: `Any` is a constraint (only appears on expected side), never a
  classification. `UnknownPredicate` covers arity mismatch because lookup keys on
  `(name, arity)`. Var/Bound terms always pass (types set by fixpoint unification).
- 15-test corpus (`r226m9-tc-01`..`r226m9-tc-15`) + 7 in-crate unit tests.

**R227.M8** — `.pds` script load fingerprint:
- New `load_fingerprint` module in `paideia-as-shell-pds`.
- `LoadSink` trait + `NullLoadSink` + `CollectingLoadSink { collected: Mutex<Vec<String>> }`.
- `emit_load(sink, script_bytes)` computes FNV-1a-64 hash and emits
  `pds.load.{fnv1a_64:016x}`.
- Fixtures assert shape (`pds.load.` + 16 lower-case hex), determinism, dispersion,
  per-sink isolation — not a hard-coded FNV output (future BLAKE3-64 swap won't
  touch corpus).
- 5-test corpus (`r227m8-load-01`..`r227m8-load-05`).

Closes paideia-as#1450 (R226.M9). Closes paideia-as#1451 (R227.M8).

## 0.36.22 — 2026-09-25 — R226.M10 progress emission for long Datalog queries

**R226.M10** — per-iteration progress emission in `paideia-as-shell-datalog`:
- New `progress` module (separate from `fingerprint` per R226.M11 pattern):
  `ProgressSink { fn tick(iteration, delta_tuples, total_tuples) }` trait +
  `NullProgressSink` (default no-op) + `CollectingProgressSink` (test observer).
- Evaluator grew `progress_sink: Box<dyn ProgressSink + Send + Sync>` field +
  `with_progress_sink(sink)` builder.
- Progress threaded through `evaluate_stratified`, `evaluate_stratified_with_session`,
  `seminaive_fixpoint`. `Database::from_program` uses `&NullProgressSink` (no
  behavior change for non-Evaluator callers).
- Tick fires after each seminaïve iteration merges its delta; `total_tuples` is
  post-merge. Iteration counter is 1-based, monotonic within one stratum;
  multi-stratum restarts per stratum. Terminating round (Δ=0) still ticks.
- **Emission contract for edge cases**: rules-free + facts → single seed tick
  `(1, 0, |facts|)`; rules-free + no-facts → 0 ticks (empty programs never enter
  the fixpoint loop).
- 6-test corpus (`r226m10-prog-01`..`r226m10-prog-06`): facts-only, 4-hop
  transitive-closure, empty program, evaluator isolation, progress+fingerprint
  co-firing, monotonic iteration counts.
- 3 new in-crate unit tests + all 99 prior datalog tests still green.

**Bug fixed during landing**: the prior rate-limited partial dispatch had inlined
progress additions into `fingerprint.rs` and left a broken reference to a
nonexistent `evaluate_stratified_with_progress` in `eval.rs`. Both fixed:
progress moved to its own module, eval.rs helper naming reconciled.

Closes paideia-as#1448.

## 0.36.21 — 2026-09-25 — R227.M6 .pds version pragma resolution

**R227.M6** — resolve `#requires-paideia >= X.Y.Z` against the running system:
- New `version_check` module in `paideia-as-shell-pds`.
- `SYSTEM_VERSION = Version { major: 0, minor: 36, patch: 21 }` (hand-maintained
  against workspace.version; doc'd as a release-checklist item).
- `check_requires_paideia(header)` — Ok if header has no pin OR if the pinned
  version ≤ SYSTEM_VERSION; else `VersionCheckError::VersionTooLow { required, actual }`.
- `Version::is_at_least(&other)` explicit tuple compare (future-proof against
  a pre-release field breaking a derived PartialOrd).
- `PdsHeader::check_version()` convenience.
- 8-test corpus (`r227m6-ver-01`..`r227m6-ver-08`): no-pin, exact match, lower
  minor/patch (all Ok), higher major/minor/patch (all TooLow), end-to-end
  parse_header → check_version.
- All 28 prior R227 tests still green (15 header-parse + 13 cap-check).

Note: R226.M10 (progress emission) hit rate-limit mid-landing; re-dispatch pending.

Closes paideia-as#1449.

## 0.36.20 — 2026-09-24 — R226.M11 query fingerprint + R227.M2 capability checker

**R226.M11** — Per-query fingerprint emission in `paideia-as-shell-datalog`:
- New `fingerprint` module: `FingerprintSink` trait, `NullSink` (default, no-op),
  `CollectingSink { collected: Mutex<Vec<String>> }` for tests, `QueryId(u64)` newtype.
- `Evaluator` grew `next_query_id: AtomicU64` + `fingerprint_sink: Box<dyn FingerprintSink + Send + Sync>` fields; manual `Default` + `Debug` impls (no longer `Copy`/`Clone` — `Box<dyn>` non-Copy).
- New builder-style `with_fingerprint_sink(sink)`; accessor `next_query_id()`; private `emit_fingerprint(id, count)` helper.
- All 7 query methods (`run_query`, `run_query_via_magic_sets`, `run_stratified`,
  `run_aggregate_query`, `run_query_with_session`, `run_stratified_with_session`,
  `run_aggregate_query_with_session`) mint an id + emit `dlg.{:016x}.<count>` after
  successful completion. Error paths do NOT emit.
- Result-count scalar per path: substitution count for query paths; group cardinality
  for aggregates; `db.total_tuple_count()` for stratified `Database`-returning paths.
- 8-test corpus (`r226m11-fp-01`..`r226m11-fp-08`) + 4 in-crate unit tests.

**R227.M2** — Capability-declaration checker in `paideia-as-shell-pds`:
- New `cap_check` module: `CapabilitySet(HashSet<String>)` newtype with
  `new/from_iter/insert/contains/len/is_empty`; `check_subset(&declared, &invoker)`;
  `CapCheckError::MissingCapabilities { missing: Vec<String> }`.
- Extends `PdsHeader` with `check_against(invoker)` convenience.
- Missing caps preserved in declaration order for LSP diagnostic anchoring.
- Byte-exact case-sensitive match (case-normalization deferred to R227.M4+).
- 12-test corpus (`r227m2-cap-01`..`r227m2-cap-12`) + 1 integration test running
  `parse_header` → `check_against` end-to-end for both pass and fail paths.

Closes paideia-as#1446 (R226.M11). Closes paideia-as#1447 (R227.M2).

## 0.36.19 — 2026-09-24 — R226.M8 session EDB + R227.M1 .pds header parser

**R226.M8** — Session-local EDB (extensional database) in `paideia-as-shell-datalog`:
- New `session_edb` module with `SessionEdb { facts: HashMap<(String, usize),
  HashSet<Vec<Value>>> }`.
- API: `new`, `assert`, `retract`, `clear`, `is_empty`, `total_tuple_count`,
  `snapshot -> Database`, `merge_into(&base) -> Database`.
- `AssertResult { Added, AlreadyPresent }` / `RetractResult { Removed, NotFound }`.
- Three new Evaluator methods: `run_query_with_session`,
  `run_stratified_with_session`, `run_aggregate_query_with_session`. Session
  tuples merge into initial Database before fixpoint runs.
- 10-test corpus (`r226m8-edb-01`..`r226m8-edb-10`): assert/retract/clear,
  assert-then-query, retract-then-query, cross-turn survival, duplicate assert,
  retract-nonexistent, program+EDB additive, EDB isolation.
- Parser scope narrowed: top-level `assert p(a,b,c).` REPL utterances belong to
  `paideia-as-shell-cmd` (R222), not the datalog parser. Programmatic
  `SessionEdb::assert()` / `.retract()` are the API.

**R227.M1** — `.pds` script header pragma parser (new workspace crate
`paideia-as-shell-pds`):
- Zero-dep, pure-std parser for the 5 header pragmas:
  - `#capability "cap.name"` (accumulates)
  - `#requires-paideia >= X.Y.Z` (last-wins)
  - `#import "path" as name` (accumulates)
  - `#schema "SchemaName@version"` or `#schema "Name"` — refused on duplicate name
  - `#ascii` (flag)
- Shebang `#!/usr/bin/env pds` skipped as first line.
- `PdsHeader { capabilities, requires_paideia, imports, schemas, ascii, body_offset }`.
- `PdsHeaderError` — UnknownPragma / MalformedVersion / MalformedImport /
  MalformedCapability / MalformedSchema / DuplicateSchema.
- 15-test corpus (`r227m1-header-01`..`r227m1-header-15`): per-pragma valid +
  invalid, shebang skip, full-shape header, empty script, header-only script.
- Deliberately no dep on `paideia-as-shell-lex` — header pragmas are ASCII-only;
  the NFC pass would sit on every `.pds` load's hot path.

Closes paideia-as#1444 (R226.M8). Closes paideia-as#1445 (R227.M1).

## 0.36.18 — 2026-09-24 — R226.M6 aggregation library (closes DLG-O1)

Extends the Datalog evaluator with aggregation queries.

**R226.M6** — Aggregation library:
- **AST** (`src/ast.rs`): `Aggregate { Count, Sum, Min, Max, Avg }` + `AggregateQuery { agg, target_var, goals, group_by }`.
- **Parser** (`src/parser.rs`): `parse_aggregate_query` grammar
  `agg_name '(' ?var ')' [ 'group' 'by' ?var (',' ?var)* ] 'where' body_goal (',' body_goal)*`.
  Uses `where` as body separator — the lexer has no `:` token; `=>` stays reserved for rules.
- **New module** `src/aggregation.rs`:
  - `AggregateResult { Count(u64), Sum(i64), Min(Value), Max(Value), Avg(f64), Empty }`.
  - `AggregationError::NonNumericTarget { got }` for sum/avg on non-numeric.
  - Pure `evaluate(agg, target, group_by, substitutions)` reducer with total-order min/max
    (`Num < Str < Ident`) and saturating-sum.
- **Evaluator** (`src/eval.rs`):
  - `Evaluator::run_aggregate_query(program, query) -> Result<HashMap<Vec<Value>, AggregateResult>, EvalError>`.
  - Runs stratified fixpoint (transparent negation support), collects satisfying
    substitutions, delegates to `aggregation::evaluate`.
  - `EvalError::AggregationError(AggregationError)` wraps aggregation-specific errors.
  - `pub(crate) fn enumerate_body` refactored out of `derive_round` so aggregation +
    derivation share body semantics.
- **Test corpus** `tests/aggregation_fixtures.rs` — 20 tests fingerprinted
  `r226m6-agg-01`..`r226m6-agg-20`: 5 count + 4 sum + 4 min + 4 max + 3 avg.
  Cover ungrouped + grouped (1-var + 2-var), empty-input contracts (count/sum→0;
  min/max/avg→Empty), non-numeric rejection.
- All prior 57 datalog tests still green.

**Empty-input contract**: ungrouped `Count`/`Sum` return identity (0);
`Min`/`Max`/`Avg` return `AggregateResult::Empty` sentinel. Grouped queries never
emit `Empty` values (a group is only present when a substitution lands in it).

Closes DLG-O1. Closes paideia-as#1443.

## 0.36.17 — 2026-09-24 — R226.M5 stratified negation

Extends the Datalog evaluator with stratified negation per Abiteboul-Hull-Vianu §15.

**R226.M5** — Stratified negation:
- **AST extension** (`src/ast.rs`): new `BodyGoal { Positive(Atom), Negative(Atom) }`;
  `Rule::body` widened from `Vec<Atom>` to `Vec<BodyGoal>`.
- **Parser extension** (`src/parser.rs`): `parse_body_goal()` accepts optional `not`
  prefix; `not not atom` rejected.
- **New module** `src/stratification.rs`:
  - Iterative Tarjan SCC + topological stratum lift.
  - `compute_strata(program) -> Result<HashMap<PredicateName, usize>, StratificationError>`.
  - `StratificationError::CycleThroughNegation { cycle }` when any SCC contains an
    edge marked Negated.
- **Evaluator** (`src/eval.rs`):
  - `Evaluator::run_stratified(program) -> Result<Database, EvalError>` — evaluates
    strata in ascending order; negative goals resolve against the accumulated
    lower-stratum database.
  - `Database::from_program` refactored to delegate through shared
    `evaluate_stratified` pipeline.
  - `derive_round` uses only positive body atoms as seminaïve pivots; negated
    conjuncts applied as post-extension filters via `negation_matches`.
  - `EvalError::UnstratifiedNegation { cycle }` new variant.
- **Magic-set adjustment** (`src/magic_sets.rs`): SIP + supplementary magic rules
  skip negated conjuncts (they cannot adorn); guarded rewrites keep negation intact.
- **Test corpus** (`tests/stratified_negation.rs`) — 16 tests fingerprinted
  `r226m5-strat-01`..`r226m5-strat-15` + regression smoke:
  - 8 stratifiable acceptors (transitive closure with negation, shared/orphaned,
    two-level negation, chain-of-4 layered, reachability-with-exclusion, positive-
    stratum-0, subset via `not excluded`, mutual-non-negation with recursion).
  - 7 unstratifiable rejectors (`p :- not p`, mutual `p/q` negation cycle,
    recursion-through-negation, 3-way + 4-way nested cycles, back-into-lower-
    stratum, all-negated cycle).
  - Rejectors verify no tuples are derived before `UnstratifiedNegation` fires.
- All prior 41 datalog tests still green (10 parser + 10 eval + 21 magic-set).

Closes paideia-as#1442.

## 0.36.16 — 2026-09-24 — R222.M4 argparse + R222.M8 wire-format + R226.M4 magic-sets

Three parallel-safe semantic-shell milestones landed together on top of v0.36.15.

**R222.M4** — ArgSpec + FlagSpec HM typing (`paideia-as-shell-cmd`):
- New crate dep on `paideia-as-types` for real HM `Type` (not just `String` type_name).
- `argparse.rs` with `Value { Int, Str, Bool }`, `ArgParseError`, `FlagParseError`,
  `ArgSpec::parse_from`, `FlagSpec::parse_from`, `parse_argv`, `parse_flags`.
- Long `--flag=value` + separated `--flag value` + `-x=value` + bare Bool switch.
- 20-test corpus (`r222m4-argspec-01`..`r222m4-argspec-20`): 10 accept + 10 reject
  covering missing required, extra positional, type mismatch, unknown flag, malformed int.
- Adaptation: brief said `TypeScheme`/`MonoType` — actual `paideia-as-types` public
  surface is `Type`; ArgSpec slots are always monomorphic so `Type` fits; widening
  to `TypeScheme` deferred to R225.M4 when it publishes that shape.

**R222.M8** — CommandSig wire-format (`paideia-as-shell-cmd::wire`):
- Little-endian byte format: `u16 magic=0xCC01` + `u16 version=1` + length-prefixed name +
  SchemaRefs + Option-tagged ArgSpec/FlagSpec arrays + EffectRow/CapSpec arrays.
- Option tags are explicit `u8` (0/1) — distinguishes `None` from `Some("")` per acceptance criterion.
- `execute` fn-ptr never serialized; `from_wire` plants a panicking `placeholder_execute`.
- `CommandRegistry::describe(name) -> Option<Vec<u8>>` — the REPL builtin's data source.
- 8-test corpus (`r222m8-wire-01`..`r222m8-wire-08`): 5 per-command round-trips +
  describe smoke + BadMagic reject + ShortRead reject.

**R226.M4** — Magic-set rewriting per Beeri-Ramakrishnan 1991 (`paideia-as-shell-datalog::magic_sets`):
- Stub replaced with full §4.3 supplementary-magic implementation (~350 lines).
- Adornment BFS from query root, SIP left-to-right propagation, guarded rules + supplementary magic rules + query seed.
- `Evaluator` façade with `run_query` and `run_query_via_magic_sets`.
- `Database::total_tuple_count()` + `Database::predicate_keys()` helpers.
- 20-test corpus (`r226m4-magic-01`..`r226m4-magic-20`) + 1 regression smoke.
  Covers: classic transitive closure, same-generation, mixed bound/free, all-bound
  membership, all-free no-op, cycles, deep recursion, empty answer, structural checks.
- 5 parity fixtures (magic-set answer == naive answer) + 2 speedup fixtures
  (numerically assert magic-set intermediate tuple count < naive count).

**Fixes uncovered**: none. All three landed clean.

Closes paideia-as#1439 (R222.M4). Closes paideia-as#1440 (R226.M4). Closes paideia-as#1441 (R222.M8).

## 0.36.15 — 2026-09-24 — R221.M5-M7 AST + R222.M1-M3 CommandSig + R226.M1-M2 Datalog eval

Massive semantic-shell surface bundle: three new workspace crates
(`paideia-as-shell-ast`, `paideia-as-shell-cmd`, `paideia-as-shell-datalog`)
land together with 146 tests across seven milestones.

**R221.M5** — Unified `SyntaxNode` AST + recursive-descent parser
(new crate `paideia-as-shell-ast`):
- 24-variant `SyntaxNode` enum covering Pipeline / Datalog / Lambda /
  shared productions.
- Hand-rolled recursive-descent parser dispatching on the
  `paideia-as-shell-lex` context tag (Pipeline / Datalog / Lambda).
- Precedence chain in lambda sub-parser: comparison < additive <
  multiplicative < unary < postfix < atom. Right-associative `Pipe`.
- `MAX_NESTING_DEPTH = 256` soft cap keeps R221.M7 adversarial-nesting
  input from blowing the stack.
- `ParseError` / `ParseErrorKind` carry both `original_span` and
  `nfc_span` per Q-A5.

**R221.M6** — Source-span provenance across NFC (`NfcMap` + `NodeSpan`):
- Every `SyntaxNode` carries `NodeSpan { original, nfc, context }`.
- Identity fast path for pure-ASCII input.
- Non-ASCII path records checkpoints at canonical-starter boundaries
  via `canonical_combining_class` lookup; intra-segment ranges snap
  outward — a conservative never-narrower behaviour so LSP underlines
  never miss part of the user's typed text.

**R221.M7** — Fuzz corpus (`tests/parser_fuzz_proptest.rs`):
- Six proptest properties, ~1500 fuzz iterations per `cargo test`.
- Asserts the never-panic invariant, NFC idempotence, grapheme
  monotonicity, parser determinism, nesting-cap protection, and the
  `str_width == Σ grapheme_width` cursor invariant.

**R222.M1** — `SchemasSig` (new crate `paideia-as-shell-cmd`):
- `SchemaFingerprint(u64)`, `SchemaRef`, `SchemasSig { input, output,
  extras }`. FNV-1a-64 fingerprint per `schema-registry.md` §3.
- `SchemasSig::r220_seed()` seeds `FileSchema@0.1` +
  `RawByteChunk@0.1`.
- 5-fixture test corpus (`r222-m1-schema-NN`).

**R222.M2** — `CommandSig` reference implementations:
- `CommandSig { name, input_schema, output_schema, arguments, flags,
  effects, required_capabilities, execute }` per
  `design/terminal/semantic-shell.md` §6.1.
- 5 reference functor modules (`find`, `where`, `sort`, `head`,
  `count`). Effects and caps filled per SH-D6.
- `fn` pointer for R220.M7 fat-pointer compatibility.

**R222.M3** — Functor instantiation at REPL prompt:
- `CommandRegistry` wrapping `HashMap<String, CommandFunctor>`.
- `with_light_commands()` seeds the 5 R222 functors.
- Dispatch + roundtrip tested end-to-end.

**R226.M1** — Datalog AST + parser (new crate `paideia-as-shell-datalog`):
- Four-node AST: `Value`, `Term { Var, Const, Bound }`, `Atom`, `Rule`.
- Grammar: `clause := atom '.' | atom '=>' body '.'` (shell dialect
  spells `=>` not `:-` — no `:` token at the lex layer).
- Non-ground fact + zero-arity atom rejections at parse time.

**R226.M2** — Seminaïve fixpoint evaluator per Abiteboul-Hull-Vianu §13:
- `Database` — `HashMap<(PredicateName, arity), HashSet<Vec<Value>>>`.
- Bottom-up fixpoint with delta-based incremental derivation.
- Guarded by `Bound` term rejection (pipeline resolution deferred to
  R229).

**Bugs uncovered in R221.M5 landing** (three parser bugs, all fixed):

1. `Parser::skip_pipeline_separators` did not skip `Semi` — the pipeline
   `parse_cmd` breaks on `Semi`, but `parse_program`'s separator skip
   only handled `Newline`, so `ls | wc; cd home` failed at the `;`.
2. Lambda `parse_atom` rejected `DatalogKw` — a lambda body could not
   contain `datalog { ... }` as an expression, blocking
   `each | { |x| datalog { pred($it, ?y) } }`.
3. Lambda `parse_postfix` did not accept `{...}` as an applied arg —
   `outer { |x| inner { |y| x + y } }` failed on the nested
   `inner { ... }` because the lambda's expression grammar did not
   recognize shell-command-shape application inside a body.

All three fixed inline: `skip_pipeline_separators` now skips `Semi`
too; lambda `parse_atom` dispatches to `datalog::parse_datalog_block`
on `DatalogKw`; lambda `parse_postfix` accepts trailing `{...}` and
`datalog { ... }` after a `Var` and wraps into `Cmd`. All 106 tests
green after the fixes (0+9+15+15+10+6+15+26+10 across the 10
`paideia-as-shell-ast` binaries).

Closes paideia-as#1431 (R222.M1), #1432 (R222.M2), #1433 (R222.M3),
#1434 (R226.M1), #1435 (R226.M2), #1436 (R221.M5), #1437 (R221.M6),
#1438 (R221.M7).

## 0.36.14 — 2026-09-24 — R221.M3 (TR#11 width) + R221.M4 (context lexer)

Next two semantic-shell surface milestones landed.

**R221.M3** — TR#11 East-Asian width in `paideia-as-unicode::width`:
- Dep `unicode-width = "0.1"` (Servo, MIT/Apache, UCD 15.1)
- `width(c) -> Width { Zero, Narrow, Ambiguous, Wide }`
- `str_width(s)` / `grapheme_width(g)` for cursor advance
- 30 UAX#11 conformance tests; ANSI escapes count 0 cols, emoji sequences,
  combining marks, RTL, Greek ambiguous, RI flag pairs

**R221.M4** — Context-tracking lexer in new crate `paideia-as-shell-lex`:
- `Context = { Pipeline, Datalog, Lambda }` + Vec-backed stack (nesting depth 1..=3+)
- `Lexer` reads `Utf8Decoder` output; emits `Token { kind, span, context }`
- Sigil-prefixed vars `?VAR` (QVar) and `$VAR` (InterpVar)
- Two-char operators `=>`, `->`, `<=`, `>=`, `==`, `!=`
- `datalog { ... }` opens Datalog context; `{ |args| body }` opens Lambda
- 40 fixture tests across Pipeline/Datalog/Lambda/mixed (10 each)

**Bug fixed in landing**: `Lexer::peek2()` in `paideia-as-shell-lex/src/lexer.rs`
was treating `Utf8Decoder::position()` (relative to a sub-slice) as an absolute
source offset. All `=>`/`->`/etc. two-char lookups silently failed as
`UnexpectedChar`. Fixed by adding `self.pos + first_end_rel` translation.
Documents an anti-fabrication class win: the softarch's design was right; the
test-observed failure surfaced a real bug that only lit up under adversarial
Datalog/Lambda fixtures.

Closes paideia-as#1429 (R221.M3), paideia-as#1430 (R221.M4).

## 0.36.13 — 2026-09-24 — Semantic-shell Unicode substrate (R221.M1 + M2)

**First semantic-shell surface milestone shipped** — R221 begins the language surface
that R220 substrate hosts. Two milestones landed together (paideia-as#1427, #1428).

- **New crate `paideia-as-unicode`** — single crate covering both UAX#15 NFC + UAX#29
  grapheme cluster boundaries. Riding on `unicode-normalization = "0.1"` and
  `unicode-segmentation = "1"` from crates.io (both ~250 KiB static UCD tables total).
- `src/utf8.rs` — hand-rolled `Utf8Decoder` (streaming, RFC 3629 subrange logic inlined
  for lead-bytes 0xE0/0xED/0xF0/0xF4 to reject overlongs + surrogates + >U+10FFFF).
  Not `core::str::from_utf8` because R221.M4 lexer wants per-char `Result` + resync.
- `src/nfc.rs` — `nfc_normalize(&str) -> String` per UAX#15. ASCII fast-path skips
  tables (matters for the ≤50µs R222.M5 command-lookup budget).
- `src/grapheme.rs` — `GraphemeBoundaries` iterator + `grapheme_advance`/`retreat`
  per UAX#29. Cursor math rounds mid-cluster down (SH-D9 "REPL never crashes on
  cursor" contract).
- 80 tests pass: 30 UAX#15 NFC vectors + 15 RFC 3629 UTF-8 vectors + 30 UAX#29
  grapheme vectors + 5 property/invariant tests. Fingerprint tags `r221m<N>-<component>-NN`
  per anti-fabrication convention.
- Adversarial coverage: overlongs, surrogates as bytes, out-of-range, truncation,
  resync-past-error, family-emoji ZWJ, skin-tone modifiers, RI flag odd-index rules.

**Ownership boundary**: paideia-as-unicode does NOT rewire Str::eq/Str::hash to call
nfc_normalize — that follow-on wire-up is scoped to a future round. R220.M4 NFC path
keeps working unchanged.

Closes paideia-as#1427 (R221.M1), paideia-as#1428 (R221.M2). Unblocks R221.M3
(width table for renderer), R221.M4 (context-switch lexer), R222 (functor surface),
R228 (tab completion grapheme cursor math).

## R220 substrate — round close-out map (M1..M12)

Quick reference for future readers.  Every R220 milestone landed with its
own paideia-as issue, workspace-version bump, and CHANGELOG entry.

| Milestone | Version   | Issue | Subject                                          |
|-----------|-----------|-------|--------------------------------------------------|
| R220.M1   | 0.36.8    | #1415 | Elaborator reflection surface (`paideia-as-reflection`) |
| R220.M2   | 0.36.9    | #1416 | Hygiene (Ullrich 2020) exposed to reflected macros |
| R220.M3   | 0.36.10   | #1417 | `@dsl_parser("<name>")` attachment point         |
| R220.M4   | 0.36.4    | #1418 | `Str::eq` stdlib primitive                       |
| R220.M5   | 0.36.4    | #1419 | `Str::hash` FNV-1a-64 stdlib primitive           |
| R220.M6   | 0.36.5    | #1420 | HashMap<Str, u64> two-tier resize                |
| R220.M7   | 0.36.7    | #1421 | HashMap<Str, ClosureFatPtr>                      |
| R220.M8   | 0.36.6    | #1422 | Effect-row inference at call sites (closes #1356) |
| R220.M9   | 0.36.10   | #1423 | LSP-embed API for hosted DSLs                    |
| R220.M10  | 0.36.11   | #1424 | `@fingerprint` intrinsic                         |
| R220.M11  | 0.36.9    | #1425 | Rank-restricted let-polymorphism (Odersky-Läufer) |
| R220.M12  | 0.36.12   | #1426 | Wire-up + close-out (this entry)                 |

## 0.36.12 — 2026-09-24 — R220 substrate close-out (R220.M12)

Closes the R220 substrate round.  Lands the three wire-ups R220.M9
explicitly deferred, bumps the workspace, and consolidates the
per-primitive scratch CHANGELOGs into this file.

### Wire-up 1 — router relocation (paideia-as-reflection)

R220.M9 landed `DslDiagnosticHandle` + the process-wide handle slot in
`paideia_lsp::dsl_embed`, and *deferred* the elaborator-side dispatcher
bridge because the elaborator cannot depend on `paideia-lsp` (paideia-lsp
depends on the elaborator — a cycle).  R220.M12 breaks the stalemate by
relocating the router API to `paideia-as-reflection`, the substrate
crate both the elaborator and paideia-lsp already depend on.

- **`crates/paideia-as-reflection/src/dsl_diag.rs`** (NEW ~200L):
  `DslDiagnosticHandle` + hosted-code minters (`hosted_error_code` /
  `hosted_warn_code` / `hosted_note_code` — Z9000..=Z9099 window) +
  process-wide `install_router_handle` + `current_handle` +
  `with_current_handle` (RAII scoped override).
- **`crates/paideia-lsp/src/dsl_embed.rs`** (SHRUNK): now re-exports the
  reflection-side API for source-compat with the M9 landing, and keeps
  only the two LSP-shaped helpers — `to_lsp_diagnostics` (drains a
  handle through `to_lsp_diagnostic`) and `interleave_by_span` (stable
  merge by primary-span byte-start).
- **`crates/paideia-lsp/src/lib.rs`**: re-export surface unchanged for
  callers (`paideia_lsp::install_router_handle(...)` still works).

### Wire-up 2 — elaborator dispatcher bridge

- **`crates/paideia-as-elaborator/src/term_eval/call.rs`**: added
  builtin dispatch arms `5` (`Elab.elab_error`) and `6` (`Elab.elab_warn`)
  next to the existing `kind/children/span/splice/elab` arms.  Each arm
  reads `paideia_as_reflection::current_handle()`; when present the arm
  forwards an `ElabError` / `ElabWarn` payload with hosted code
  `Z9001` (default DSL slot); when absent the arm surfaces a native
  F1200 diagnostic so hosted-DSL errors are never silently dropped.
  `Elab.elab_error` returns an `Err` (models the surface `Never`
  return type); `Elab.elab_warn` returns `Value::Unit`.
- **FIXME(hosted-str-value)**: `Value` in the term evaluator does not
  yet carry `Str` or `Span` variants, so the dispatcher builds a
  synthetic message from the arg-Term's span + a fixed string.  Full
  hosted-DSL usability at the source-language surface waits on R229's
  Value-expansion — the wiring here is enough for end-to-end dispatch
  testing today.

### Wire-up 3 — server-side install + drain + interleave

- **`crates/paideia-as/src/cmd_check.rs`**: calls
  `install_router_handle(DslDiagnosticHandle::new())` at `run()` start;
  after lowering, drains the router and merges hosted diagnostics with
  the native `VecSink` sorted by primary-span byte-start before the
  human/SARIF renderers run.  Hosted DSLs share the presentation
  pipeline native passes use (per DI-D1).
- **`crates/paideia-lsp/src/main.rs`**: server startup calls
  `install_router_handle` once; `Backend::did_open` / `did_change`
  additionally guard against the test-harness path.
- **`crates/paideia-lsp/src/server.rs`**: new `merge_hosted` helper
  drains the router after `diagnose_document_with_cache` and folds the
  hosted stream into the LSP diagnostic vector before
  `publish_diagnostics`.  FIXME(per-doc-scope) documents the R229
  per-document `with_current_handle` scoping upgrade.

### Wire-up 4 — hosted-code catalog stub

- **`crates/paideia-as-diagnostics/catalog.toml`**: three anchor
  entries — `Z9000` (band-start reservation), `Z9001` (default error
  slot; the elaborator dispatcher emits at this code), `Z9099`
  (band-end reservation).  A per-DSL catalog lands in R229 alongside
  the semantic-shell shell binding; today's stub keeps SARIF
  `tool.driver.rules` self-describing for the current dispatcher.

### Version + scratch consolidation

- Workspace bumped `0.36.11` → `0.36.12`.
- 11 per-primitive scratch CHANGELOGs under `.plans/scratch/` folded
  into this file and removed:
  `CHANGELOG-{dsl-parser,effect-row,elab-reflection,fingerprint-intrinsic,hashmap-closure,hashmap,hygiene,lsp-embed,rank-restricted-hm,str-eq,str-hash}.md`
  plus `CHANGELOG-wave-upsilon.md`.

### Remaining follow-ups (all cited above by FIXME(...) marker)

- **FIXME(nfc)** — `Str::hash` uses FNV-1a-64 on raw bytes; Unicode NFC
  normalization intrinsic is not exposed to `.pdx` yet.  R221.M1 gate.
- **FIXME(blake3)** — schema-registry.md §3 upgrade window from FNV to
  BLAKE3 for key hashing; BLAKE3 is in-workspace but not stdlib-exposed.
- **FIXME(closure-invoke)** — `HashMapStrClosure::get` returns a
  `ClosureFatPtr`; end-to-end call-through-fat-pointer is blocked on
  paideia-as#995 encoder lowering.  R229 promotion.
- **FIXME(hosted-str-value)** — `Value::Str` / `Value::Span` variants
  needed for full hosted-DSL usability at the source-language surface.
  R229 scope.
- **FIXME(per-doc-scope)** — LSP `merge_hosted` uses the process-wide
  router slot; R229 introduces per-document `with_current_handle`
  scoping so concurrent editors of different `.pdx` files can't observe
  each other's hosted output.

Closes paideia-as#1426 (R220.M12).  Formally closes the R220 substrate
round.  Unblocks R221 (semantic-shell surface language), R229
(semantic-shell shell binding — session-scoped bindings + per-DSL
catalog + closure-invoke promotion).

## 0.36.11 — 2026-09-24 — @fingerprint intrinsic (R220.M10)

Elaborator API a hosted DSL uses to stamp a per-turn wire fingerprint (anti-fabrication
pattern kernel-side per `feedback_workerbee_verify_claims.md`).

- **Parser** (`crates/paideia-as-parser/src/parse_item/let_item/`): accepts
  `@fingerprint("<name>")` as a trailing symbol attribute on `pub let` bindings. Alphabet
  `[A-Za-z0-9._-]`, 1..=128 bytes, 7-bit ASCII. Diagnostics **P0297** (malformed),
  **P0298** (invalid name).
- **AST side-table** (`crates/paideia-as-ast/src/item_fingerprint.rs`): sparse
  `ItemFingerprintTable` mirrors R220.M3 pattern.
- **IR** (`crates/paideia-as-ir/src/arena.rs`): `fingerprint_entries: Vec<DataEntry>` +
  accessors.
- **Elaborator pass** (`crates/paideia-as-elaborator/src/fingerprint_emit.rs`):
  `populate_fingerprints` after `populate_data_table`; produces rodata `fp_<name>` symbols
  with byte payload = `<name>` + NUL (`name.len()+1` bytes exact, alignment 1). Matches
  kernel-side `klog/keys.pdx` C-string shape.
- **cmd_build/elf.rs + pe.rs**: rodata bytes + `fp_<name>` symbol emission (ELF and PE).
- Canary `crates/paideia-as/tests/data/fingerprint_intrinsic.pdx` — two `pub let X : u64
  = N @fingerprint("...")` bindings with dotted (`test.turn.001`) and dashed
  (`r220m10-fp-01`) tags. E2E tests parse the resulting `.o`, assert tags in rodata +
  `fp_<name>` symbols defined + control build with no `fp_*` symbols (regression guard).
- 19/19 tests pass (5 side-table + 8 parser + 3 elaborator + 3 e2e codegen).

Closes paideia-as#1424 (R220.M10). Unblocks every semantic-shell round's fingerprint
acceptance criterion once REPL emits (R229).

## 0.36.10 — 2026-09-24 — @dsl_parser (R220.M3) + LSP-embed API (R220.M9)

Two R220 landings in parallel.

### R220.M3: @dsl_parser("<name>") attachment point

Elaborator-side registration + parser attribute + AST side-table + canary + 19 tests.

- **`crates/paideia-as-ast/src/item_dsl_parser.rs`** (NEW): `ItemDslParserTable` sparse
  side-table (mirrors `ItemAtomicTable` / `StructAttrTable`) — avoids touching dozens of
  construction/destructuring sites. 5 unit tests.
- **`crates/paideia-as-parser/src/parse_item/let_item/`**: extended `LetSymbolAttrs` with
  `dsl_parser: Option<String>`; new `parse_dsl_parser_attr` (P0295 malformed, P0296 invalid
  name); 6 tests `r220m3-dsl-07..12`.
- **`crates/paideia-as-elaborator/src/dsl_parser_registry.rs`** (NEW ~500L):
  `DslParserRegistry` + `DslParserEntry { let_node, lambda_body, arg_name }` (rejected
  `Box<dyn Fn(...)>` — arena-resident NodeIds + `expand_reflective_hygienic` avoid double-
  storage). `build_from_arena` structural validation (lambda shape + arity=1) with
  first-wins on duplicates. `dispatch<'a>` takes `Vec<Value<'a>>` from caller (R220.M2
  borrow-check constraint documented).
- Diagnostics: **P0295** (malformed attr), **P0296** (invalid DSL name), **M0320**
  (duplicate reg), **M0321** (unknown DSL), **M0322** (non-lambda RHS), **M0323** (arity
  ≠ 1), M0324 reserved for R221.M4 invocation-site path.
- Canary `crates/paideia-as-stdlib/pdx/r220m3_dsl_parser_canary.pdx` — two `pub let parse
  = fn(x) -> x @dsl_parser("num"|"sh")` bindings. Types are `(u64) -> u64` because source-
  language `Syntax` isn't a real type until R221.M5; canary proves elaborator-side
  attachment lands green.
- 19/19 tests pass (5 side-table + 6 parser + 8 registry).

Closes paideia-as#1417 (R220.M3). Unblocks semantic-shell R221, R226, R227.

### R220.M9: LSP-embed API for hosted DSLs

- **`crates/paideia-lsp/src/dsl_embed.rs`** (NEW ~370L): `DslDiagnosticHandle` (cloneable
  Send+Sync, `Arc<Mutex<VecSink>>`); emit_elab_error/warn, hosted code minters
  `hosted_{error,warn,note}_code(n)` in category `Z` range 9000-9099; router registration
  via `install_router_handle` (idempotent `OnceLock`) + `with_current_handle(handle, f)`
  Drop-restored thread-local override; `interleave_by_span(native, hosted)` stable merge
  by primary-span byte-start.
- Dep: paideia-lsp → paideia-as-reflection added.
- SARIF integration: hosted diagnostics differ from native only in `code().category() ==
  Z`; `SarifEmitter::emit` called verbatim on mixed vectors — no schema fork. Task's
  E9001/W9001/N9001 render as Z9001 with distinct severities (severity is metadata per
  DI-D1).
- 9/9 tests pass (5 unit + 4 integration: SARIF round-trip, severity variants, batch of
  10 preserves order, native/hosted interleave sorts correctly).

**Deferred to R220.M12 close-out** (per softarch's "don't touch elaborator/reflection"
caps): server-side `install_router_handle` at Backend::new, elaborator `Elab.elab_error`
bridge reading `paideia_lsp::current_handle()`, hosted-code catalog manifest in
`tool.driver.rules`.

Closes paideia-as#1423 (R220.M9). Unblocks semantic-shell R225, R228.

## 0.36.9 — 2026-09-23 — Hygiene (R220.M2) + rank-restricted HM (R220.M11)

Two parallel R220 landings.

### R220.M2: hygiene (Ullrich 2020) exposed to reflected macros

- **`crates/paideia-as-reflection/src/hygiene.rs`** (EDIT): `MacroScopeId` (NonZeroU32
  process-monotonic counter) + `HygienicId::{for_macro_scope, is_macro_scope, macro_scope}`
  + `hygienic_rename` + `HygienicRenameMap`. Encoding: `0x1` untagged, `0x2..=0x7FFF_FFFF`
  unscoped fresh, `0x8000_0000..=0xFFFF_FFFF` scope-derived (low 31 bits = MacroScopeId).
- **`crates/paideia-as-elaborator/src/macro_expand.rs`** (EDIT): new
  `expand_reflective_hygienic` fn returning `(NodeId, MacroScopeId, HygieneCache)`;
  bridges to existing `MacroId` via `MacroId::from_macro_scope`.
- 20 hand-authored capture forms + 3 proptest properties × 10 000 cases each = ~30 039
  assertion runs per test invocation. All pass.

Closes paideia-as#1416 (R220.M2). Unblocks R220.M3, semantic-shell R221, R227.

### R220.M11: rank-restricted let-polymorphism spec + implementation

- **`tools/paideia-as/design/toolchain/rank-restricted-hm.md`** (NEW ~330L): formal spec
  covering rank definition, semi-decidability rationale, subset (maxRank: Pipeline=Datalog=1,
  Lambda=1 or 2 iff annotated), `@annotate_type_boundary` escape hatch, 60-test corpus map,
  9 sections. References Damas-Milner 1982, Odersky-Läufer 1996, Wells 1999, Peyton Jones
  et al. 2007, FPH 2008, Kfoury-Wells 1994, Leijen 2005.
- **`crates/paideia-as-elaborator/src/rank_restrict.rs`** (NEW ~330L): `SubLanguage`,
  `TypeShape`, `T_RANK_VIOLATION = 700`, `max_rank`, `contains_forall`, `rank_of`,
  `is_prenex`, `check_rank_restricted`. Diagnostic code **T0700** (new family with headroom,
  avoids T500..T599 identifier-class collisions).
- **`crates/paideia-as-elaborator/tests/rank_restricted_hm.rs`** (NEW ~600L): 60 tests
  (30 accept + 30 reject) with fingerprint tags `r220m11-rank-01..60`. All 60 pass.
- **Sub-language composition edge cases** verified: prenex-completeness re-check deferred
  to R225.M6 shell-side; rank-2 Lambda islands cannot leak into Pipeline/Datalog; rank-3+
  always banned; tuple/record components count as argument-like positions; effect rows
  orthogonal to type rank (M8's Substitution runs independently).

Closes paideia-as#1425 (R220.M11). Unblocks semantic-shell R225 (unified HM checker).

## 0.36.8 — 2026-09-23 — Elaborator reflection surface (R220.M1, supersedes MP-D5 DEFERRED)

New crate `paideia-as-reflection` lands the typed reflection substrate (Q-A4) that the
semantic-shell hosting strategy requires. Follows Christiansen & Brady 2016 for shape.

- **`paideia-as-reflection` crate (NEW)** with 5 modules: `syntax.rs`, `hygiene.rs`,
  `walker.rs`, `elab_effect.rs`, `lib.rs`. Deps: `paideia-as-ast`, `paideia-as-diagnostics`,
  `paideia-as-effects` — deliberately NOT `paideia-as-elaborator` (keeps R220.M3's
  `@dsl_parser` hook cycle-free).
- **`Syntax`** — opaque wrapper over AST nodes; 6 constructors (`literal`, `var`, `app`,
  `let_`, `lambda`, `match_`) + 2 arena wrappers + 5 accessors + free `quote_depth`.
- **`HygienicId`** — newtype ready for R220.M2's Ullrich 2020 alpha-rename wiring;
  `HYGIENIC_ID_UNTAGGED` const + `fresh_hygienic_id`.
- **Walker** — `WalkAction { Descend | Skip | Replace(NodeId) }` + `SyntaxWalker` trait +
  `walk_syntax(...)` free fn. Replace records intent (main splice deferred to R220.M3).
- **`Elab` effect** — `ElabOpKind::{GetExpectedType, GetExpectedEffects, ElabError, ElabWarn}`
  with op-signature registry + F1200/F1201/F1202 diagnostic codes.
- **Parser P0172** — MAX_QUOTE_DEPTH=3 guardrail (rejects `quote { ... }` at depth ≥ 4).
  Existing 3-level nested tests still pass.
- **Canary fixture** `r220m1_reflection_canary.pdx` — parse-only shape record with tag
  `r220m1-refl-01`; the emit-check clause of the acceptance criterion waits on R220.M3.
- 27 unit tests pass (walker semantics doc-note: `Syntax::var`/`literal` allocate
  wrapper+child, so a "call(callee, arg1, arg2)" walk visits 7 nodes not 4).

**Kept `quote { ... }` / `~(...)` surface** (the alt `` `(…) `` / `${…}` spelling fights
`$` = LinearMark in the lexer — FIXME deferred). Other FIXMEs: `WalkAction::Replace`
in-place splice (R220.M3), Type/EffectRow quote/antiquote, structural `as_lambda()`
accessors, sentinel SignatureIds (R220.M3 wires real ones).

Closes MP-D5 DEFERRED gate. Closes paideia-as#1415 (R220.M1).
Unblocks R220.M2, M3, M9, M10; semantic-shell R221, R222, R225, R226, R227.

## 0.36.7 — 2026-09-23 — HashMap<Str, ClosureFatPtr> (R220.M7)

Third HashMap monomorphization for the semantic-shell SH-D5 command-name → closure
dispatch surface. Two-tier SoA (state/kptr/klen/code_ptr/env_ptr, 5 words per slot);
one-shot resize on `len > 96`; local hash + eq helpers inlined per R220.M6 pattern.

- **`crates/paideia-as-stdlib/pdx/hashmap_str_closure.pdx`** (NEW): `HashMapStrClosure`
  with `put(k, fat_ptr)` / `get(k, *out) -> u64` (out-param ABI). ClosureFatPtr = 16 B
  (code_ptr + env_ptr).
- Fixtures `hashmap_str_closure_fill_30.pdx` (plan-acceptance canary) +
  `hashmap_str_closure_fill_100.pdx` (large-tier regression). 14/14 tests pass.
- **Simulation caveat**: fixture reference-impl stores `code_ptr = handler_id`,
  `env_ptr = 0`; dispatch = HashMap lookup + switch on returned code_ptr (which IS
  the exit code). End-to-end call-through-fat-pointer is blocked on paideia-as#995
  encoder lowering. `FIXME(closure-invoke)` in module header; promotion scoped to R229.
- ABI notes: 2-arg `put` (stdlib has no 3-arg landed shapes yet), out-pointer `get`
  (native pair-ABI closure-fat-ptr return needs 3 result regs, not proven).
- `hashmap.pdx` index promotes `#996c` DEFERRED → LANDED; third monomorph struct
  and `ClosureFatPtr` shared type added.

Closes #996c. Closes paideia-as#1421 (R220.M7).
Unblocks semantic-shell R222.M6 (light-vs-heavy dispatch), R229 (session-scoped bindings).

## 0.36.6 — 2026-09-23 — Effect-row inference at call sites (R220.M8, closes #1356)

Closes the long-open half of v0.25-session-functors. The two half-solutions
(`effect_infer::infer_or_check_call_row` widening, `effect_unify::call_site_instantiate_and_unify`
running the row unifier) were joined by adding the missing algebraic primitive:
`Substitution::apply` (row-var chain walker with occurs-check) + `Substitution::compose`.

- **`crates/paideia-as-effects/src/unify.rs`** (EDIT): `Substitution::apply(&EffectRow) -> EffectRow`
  and `Substitution::compose(&Substitution) -> Substitution`.
- **`crates/paideia-as-elaborator/src/effect_infer.rs`** (EDIT): new
  `infer_call_row_polymorphic(caller_explicit, callee_decl, caller_current, interner, span) -> RowOutcome`.
  Explicit callers keep pre-M8 subsumption; implicit callers get fresh-tail instantiation →
  scaffolding-tail-on-caller if closed → real `unify_call_row` → `compose_rows` fold →
  `Substitution::apply` → scaffolding strip.
- **`crates/paideia-as-elaborator/src/lib.rs`** (EDIT): re-exported the new function +
  `call_site_instantiate_and_unify` (previously private-by-omission).
- **`crates/paideia-as-elaborator/tests/effect_row_inference.rs`** (NEW, 620L, 40 tests):
  narrower/wider/row-poly/transitive/direct-recursion/mutual-recursion/subsumption cases per
  the plan corpus. Fingerprint tags `r220m8-eff-NN` in docstring + test-fn name.

Diagnostic codes reused: F1105 (declared-vs-inferred row mismatch), F1107 (fixed-point
iteration exceeded pass cap).

40/40 M8 tests + 1 doctest pass. No regression in effects crate.

**Non-goals deferred:** walker-side wiring of `infer_call_row_polymorphic` into
`effect_walker.rs`'s App-node handler (one-line swap once the walker's injection table
carries `EffectInterner`); tail-aware subsumption on explicit-caller path (R220.M11 tightens).

Closes #1356. Closes paideia-as#1422 (R220.M8). Unblocks semantic-shell R224/R225.

## 0.36.5 — 2026-09-23 — HashMap<Str, u64> two-tier resize (R220.M6)

- **`crates/paideia-as-stdlib/pdx/hashmap_str_u64.pdx`** (NEW ~460L): Str-keyed HashMap monomorphization for semantic-shell R222 command-name dispatch.
  Two-tier .bss layout: small = 128 × 3-word slots, large = 512 × 3-word slots. Load-factor
  gate `len > 96` (128 × 0.75) triggers one-shot `hashmap_str_resize`. Linear probing,
  wrap via `and 0x7F` / `and 0x1FF`. Pair-ABI `OptionU64` return per #997.
  Hash + eq inlined from R220.M5/M4 (cross-module `.pdx` call not proven end-to-end yet).
- **`crates/paideia-as-stdlib/pdx/hashmap.pdx`** (EDIT): trait/monomorph index updated to
  list both `HashMap<u64,u64>` (#1003 canary retained) and `HashMap<Str,u64>` (LANDED).
- **`hashmap_str_shape.pdx`** (EDIT): promoted from #996b DEFERRED to landed trait signature.
- 5 fixtures (`hashmap_str_fill_{20,40,60,80,100}.pdx`) — cross-checked against
  `RefHashMapStrU64` byte-for-byte reference impl in `tests/parse_pdx.rs`.
- Boundary regression test: `r220m6_resize_triggers_at_97_not_96` locks the load-factor gate.
- 16/16 tests pass (9 Rust algorithm + 7 fixture parse-checks).
- FIXME(nfc), FIXME(resize-uncapped), FIXME(remove) markers cite follow-on scope.

Closes paideia-as#1420 (R220.M6). Closes paideia-as#996b (v0.18 deferral).
Unblocks R220.M7 (closure-typed value slot) + semantic-shell R222/R227/R228/R229.

## 0.36.4 — 2026-09-23 — Str::eq + Str::hash (R220.M4+M5)

Substrate for semantic-shell R220 (paideia-as substrate for hosted DSLs).

- **`crates/paideia-as-stdlib/pdx/str_eq.pdx`** (NEW): `Str::eq : (*Str, *Str) -> u64 !{RawMem} @{paideia.raw_mem}`
  — byte-equal predicate on the canonical `Str { ptr: *u8, len: u64 }`.
  Length short-circuit; two empty strings equal. Inline x86_64 with `#1248`
  mitigation (`xor rax, rax; mov_b rax, [ptr]`). Closes paideia-as#998b, #1418.
- **`crates/paideia-as-stdlib/pdx/str_hash.pdx`** (NEW): `Str::hash : (*Str) -> u64 !{RawMem} @{paideia.raw_mem}`
  — FNV-1a-64 per `design/terminal/schema-registry.md` §3 constants
  (offset basis 0xCBF29CE484222325, prime 0x100000001B3). Closes
  paideia-as#998c, #1419.
- Companion fixtures: 15 Str::eq scenarios + 5 Str::hash vector fixtures,
  all with per-test fingerprint tags (`r220m4-eq-NN`, `r220m5-hash-NN`).
- Rust-side algorithm tests: FNV constants vs schema-registry doc, empty
  → basis identity, 5 fixture cross-checks, 100-random-string collision
  property. 32/32 tests pass.
- **NFC deferred**: no Unicode NFC intrinsic exposed to `.pdx` stdlib surface today;
  both modules carry `FIXME(nfc)` markers referencing R221.M1 upgrade path.
- **BLAKE3 deferred**: BLAKE3 in workspace but not stdlib-exposed; FIXME
  markers reference the schema-registry.md §3 upgrade window.

Gates: semantic-shell R222 (command-name dispatch), R226 (predicate name
hashing), R228 (tab completion).

## 0.36.3 — 2026-09-14 — Hkdf / Ed25519 stdlib-lowering dispatch (Wave γ)

- **paideia-as-elaborator**: `stdlib_lowering::cryptoops` gains two new
  dispatch arms — `Hkdf::sha256` -> `paideia_crypto_hkdf_sha256` and
  `Ed25519::verify` -> `paideia_crypto_ed25519_verify` — in new files
  `cryptoops/hkdf.rs` / `cryptoops/ed25519.rs`, wired into
  `stdlib_lowering::mod.rs`'s `match trait_name`. Without this, the
  0.36.2 FFI thunks landed but were unreachable from `.pdx` source: the
  elaborator's `(trait_name, method_name)` dispatch is a closed,
  hardcoded match (confirmed by reading `lower_stdlib_method` and
  `emit_call_expr`'s T0553 fallback) with no naming-convention or
  attribute-driven escape hatch, so a `.pdx` `trait Hkdf { … }` /
  `trait Ed25519 { … }` redeclaration would otherwise fail to
  elaborate rather than link — exactly the "not linkable" finding
  `libpdx-net`'s own net_tls_key_schedule.pdx / net_tls_verify.pdx
  scaffolds had already documented. Both new arms follow the
  `ChaCha20Poly1305` / `MlKem768` shape exactly: zero preamble
  instructions, `SysVRegs` argument convention, `extern_target` names
  the FFI symbol; `emit_call`'s generic SysV marshaller does the rest.
  Eight new unit tests in `stdlib_lowering/mod.rs` (recipe-shape +
  unknown-method-returns-`None` for each of the two new traits) mirror
  the existing `Argon2id` / `ChaCha20Poly1305` / `MlKem768` coverage.
- Workspace version bumped 0.36.2 → 0.36.3.

## 0.36.2 — 2026-09-14 — HKDF-SHA256 + Ed25519-verify FFI thunks (Wave γ, γ-01/γ-02)

- **paideia-as-crypto**: new `ffi::hkdf` module exporting
  `paideia_crypto_hkdf_sha256(params: *const HkdfParamsC, mode, out_ptr,
  out_len) -> i64` — a single C-ABI symbol covering extract-only,
  expand-only, and full extract-then-expand HKDF-SHA256 (RFC 5869),
  wired directly onto the existing `kdf::hkdf::{hkdf_extract,
  hkdf_expand}` reference implementations. The three-mode shape (rather
  than a bare RFC-5869-only combined call) is what `libpdx-net`'s TLS
  1.3 key schedule (RFC 8446 §7.1) needs: raw `HKDF-Extract` output
  chains forward as the next stage's salt, while `HKDF-Expand-Label` /
  `Derive-Secret` route through expand-only with the label structure
  built into `info` by the caller. RFC 5869 §A.1-§A.3 vectors re-proven
  through the FFI layer.
- **paideia-as-crypto**: new `ffi::ed25519` module exporting
  `paideia_crypto_ed25519_verify(pk_ptr, sig_ptr, msg_ptr, msg_len) ->
  i32` (`1` = valid, `0` = invalid, `-1` = invalid parameter), wired
  onto the existing `curve::ed25519::ed25519_verify` (RFC 8032 §5.1.7).
  Intended consumer: `libpdx-net`'s `CertificateVerify` transcript check
  against a `KIND_TLS_TRUST`-pinned key (γ-04). RFC 8032 §7.1 TEST 1
  re-proven through the FFI layer.
- **paideia-satellite-runtime**: re-exports both new symbols alongside
  the existing crypto trio/KEM re-exports so satellite `ld -nostdlib`
  link lines (e.g. `libpdx-net`) resolve them unconditionally.
- Workspace version bumped 0.36.1 → 0.36.2 for this crate-surface
  addition (no other crate's public API changed).

## 0.36.1 — 2026-09-11 — GNU-stack ELF note + build-exit-code correctness (#1414, #1413)

- **#1414 emitter-elf**: `paideia-as build --emit elf64` now always emits
  a zero-length `.note.GNU-stack` marker section (SHT_PROGBITS,
  `sh_flags = 0`) in every relocatable object. Without it, GNU/BSD
  linkers on x86_64 Linux fall back to "assume executable stack", and
  `ld --warn-common --fatal-warnings` (the satellite-build convention
  across paideia-os) promoted that fallback to a fatal link error —
  which satellites had been papering over with `-z noexecstack`. The
  fix lives upstream in the encoder so every downstream consumer picks
  it up automatically; the satellite `-z noexecstack` workarounds can
  now be retired at leisure. Added constant `GNU_STACK_SECTION`, two
  unit tests in `writer.rs` (`emitted_elf_contains_gnu_stack_section`,
  `gnu_stack_section_has_correct_shape`) and an integration test
  (`tests/gnu_stack_note.rs`) that round-trips a real emission and
  pins size, `sh_flags` and `sh_type`.

- **#1413 cmd_build**: `paideia-as build` now returns a nonzero exit code
  whenever any `Severity::Error` diagnostic reached the sink — including
  P0154 (missing `capabilities:` field on an `unsafe { }` block) and any
  other parse/lower error that a downstream emit stage failed to
  propagate as an `Err`. Prior behaviour let such errors print through
  the human/SARIF renderer but exit 0, silently fooling grep-based gates
  in `tools/build.sh` and pre-push hooks (paideia-os/line#3 landed 8
  P0154 errors as green under this bug). Defensive check lives at the
  cmd_build seam (`cmd_build/mod.rs`) as a belt-and-suspenders over the
  existing per-emit-path checks, so any future lower-layer pipeline that
  fails to bubble up still forces exit 1 (the codebase convention:
  1 = diagnostic error, 2 = I/O or CLI-argument error). Added
  `tests/build_emit/parse_error_exit_nonzero.rs` with a P0154 fixture
  (`tests/build-emit/parse_error_p0154_exit_nonzero.pdx`) covering both
  the elf64 and placeholder emit paths.

## 0.36.0 — 2026-09-07 — god-file refactor phase 2 (#1405 umbrella)

Second god-file wave following v0.35.0. Seven more files decomposed
into per-concern mod dirs. Zero behavior change, zero public-path
change. Every previously-`pub` item remains reachable at the same path
via `pub use` re-exports.

- **#1406 encode** (paideia-as-encoder): 8,050 LOC → 14 files under
  `encode/` grouped by opcode family (mov_arith, bit_ops,
  shift_logical, unary_special, cache_widen, mem_moves, lock_arith,
  cmp_jmp, abs_disp32, cond_call, system) + types + tests. Two
  functions promoted private → pub(crate) (`rex`, `rex_w`) for sibling
  visibility only; no external surface change.
- **#1407 parse_primary** (paideia-as-parser): 2,281 LOC in mod.rs →
  181 (orchestrator) + 5 sibling files (literal, path, collection,
  effect, directive) + tests. embed.rs pre-existing sibling untouched.
  All 68 tests preserved verbatim.
- **#1408 let_item** (paideia-as-parser): 1,621 LOC → 4-file mod dir
  (mod + attrs_layout + attrs_semantics + tests). 27 tests preserved.
- **#1409 emit_enum_match** (paideia-as-elaborator): 2,821 LOC → 9-file
  mod dir (mod + diagnostics + scrutinee + enum_cons + pattern_lower +
  match_jump_table + match_dispatch + arm_body + tests).
- **#1410 emit_block_body** (paideia-as-elaborator): 1,707 LOC → 7-file
  mod dir (mod + diagnostics + store_dispatch + block_body +
  block_body_arm + tail_expr + action_stmt). TailContext preserved at
  `crate::emit_block_body::TailContext`.
- **#1411 emit_walker** (paideia-as-elaborator): 1,697 LOC → 7-file mod
  dir (mod + state + emit_core + emit_interrupt + walk + pending_unsafe
  + closure_prepass). EmitWalker struct preserved at
  `crate::emit_walker::EmitWalker`; 25+ sibling importers unaffected.
  #[cfg(test)] path-based test-glob preserved.
- **#1412 term_eval** (paideia-as-elaborator): 1,745 LOC → 12-file mod
  dir (mod + value + diag + literal + arith + control + match_arm +
  call) + 4 test files. 21 tests preserved.

Verified: `cargo build` (workspace) clean after each step.

workspace.version 0.35.0 -> 0.36.0 (minor — pure refactor).

Closes #1405. Closes #1406. Closes #1407. Closes #1408. Closes #1409.
Closes #1410. Closes #1411. Closes #1412.

## 0.35.0 — 2026-09-07 — god-file refactor batch (#1399 umbrella)

Decompose 5 god files into per-concern mod dirs. Zero behavior change,
zero public-path change. Every previously-`pub` item remains reachable
at the same path via `pub use` re-exports; downstream (paideia-os,
paideia-satellite-runtime) requires no updates.

- **#1400 encode_instruction** (paideia-as-encoder): 11,420 LOC →
  28 files under `encode_instruction/` grouped by mnemonic family
  (mov, arith, atomic_lock, bit_scan/test, cmp_test, branch, string_ops,
  lea, system_flags, io_ports, msr, interrupt, descriptor, tlb, avx,
  sse, shifts, stack, mov_ext, mov_special, simple_alu, system_cache) +
  types + common + tests + jcc_tests.
- **#1401 cmd_build** (paideia-as): 2,466 LOC → mod dir with populate,
  walker_pipeline, resolve_names, validate, addr_of_pass, data_pass.
  11 pre-existing helper files untouched. Fixup: extracted addr_of_pass
  needed correct crate roots (paideia_as_types, paideia_as_effects) for
  the 3 interner types.
- **#1402 instruction** (paideia-as-runtime): 1,816 LOC → 6-file mod dir
  (mnemonic + mnemonic_tables + operand + types + cpu_feature).
- **#1403 unsafe_walker** (paideia-as-elaborator): 2,448 LOC → 7-file
  mod dir (walker + process_stmt + mnemonic_table + operand + diag +
  immediate/memory/register/symbol_ref preserved).
- **#1404 emit_lambda** (paideia-as-elaborator): 1,114 LOC → 5-file
  mod dir (special_shape + indirect_call + closure_call + closure_cons).

Verified: `cargo build` (workspace) clean; `cargo test -p paideia-as
-p paideia-as-encoder -p paideia-as-runtime` shows same pass/fail as
pre-refactor baseline (2 pre-existing boot integration failures
unrelated to this work).

workspace.version 0.34.0 -> 0.35.0 (minor — pure refactor, additive
tests-file re-org, no breaking changes).

Closes #1399. Closes #1400. Closes #1401. Closes #1402. Closes #1403.
Closes #1404.

## 0.33.2 — 2026-09-07 — unsigned wide-multiply mnemonic `mul r64` (#1398)

Adds the unsigned full 128-bit multiply mnemonic. Rounds out the F7-opcode
family alongside the existing `imul` (signed low-64) and `div`/`idiv`
(unsigned/signed 128÷64) — completes the arithmetic substrate wide-integer
software emulation needs.

- **paideia-as#1398 `mul r64`** — encoder + elaborator mnemonic table +
  IR schedule classification. Encoding: `REX.W F7 /4` (opcode extension /4
  distinguishes it from `/6` div and `/7` idiv in the same opcode). One
  operand (register); implicit multiplicand in rax; 128-bit product lands
  in rdx:rax. Byte sequences: `mul rax → 48 F7 E0`, `mul rcx → 48 F7 E1`,
  `mul r8 → 49 F7 E0`, `mul r15 → 49 F7 E7`. Six encoder unit tests
  (byte-exact + iced-x86 round-trip on rcx and r8 + operand-shape
  rejection). Unblocks **postui#43** (Fixed64 32×32-split multiply now has
  a real unsigned wide-multiply primitive instead of open-coded shifts).

workspace.version 0.33.1 -> 0.33.2 (patch — additive mnemonic, no
breaking changes).

Closes #1398.

## v0.25-session-functors retrospective — 2026-09-05 — partial bundle close-out (#1359)

Retrospective release notes for the `v0.25-session-functors` milestone bundle. Three of
four M1 rows shipped, split across two later `workspace.version` tags (`v0.31.0`, `v0.32.0`)
per Wave 0's dependency-resolution dispatch order — `v0.25.0` itself had already been
consumed by unrelated crypto work (SHA-256 typed intrinsic, #1338). The fourth row remains
unimplemented. See RELEASE-NOTES-v0.25.md for the full writeup.

- **v0.25-M1-001 session-typed functor signatures** (#1355, CLOSED). `functor F(In) -> Out
  with S: session { ... }` parser + Vasconcelos-style session-type ADT. Landed tag
  `v0.31.0`, commit `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.
- **v0.25-M1-003 linear-cap consumption verifier for unsafe blocks** (#1357, CLOSED).
  `verify_unsafe_block` in `paideia-as-linear`. Landed tag `v0.32.0`, commit
  `5a27a99532dd1551d9b2a64b28981ec829a55bc5`.
- **v0.25-M1-004 `@derive(base, refinement)` macro expansion** (#1358, CLOSED).
  `expand_derive_refinement` in `paideia-as-macro`. Landed tag `v0.32.0`, same commit as
  M1-003.

Known gap: **v0.25-M1-002 effect-row inference at call sites** (#1356) remains **OPEN and
unimplemented** — no commit touches `crates/paideia-as-types/src/effect_row.rs` named in its
scope. A related but distinct row-polymorphic-effects primitive (#1375, `row_poly.rs`,
separate `v0.29-compositor-substrate` bundle) does not substitute for it. The
`v0.25-session-functors` milestone stays open until #1356 lands; not addressed by this entry.

Closes #1359.

## v0.33 — post-quantum crypto substrate retrospective — 2026-09-05 — bundle close-out (#1353)

Retrospective release notes for the `v0.33 — post-quantum crypto substrate` milestone
bundle. Unlike the other bundles in this series, `v0.33` is the live `workspace.version` tag
itself (current tip `v0.33.1`) rather than a milestone-slug/tag mismatch. Two of the three
named primitives (Argon2id, ChaCha20-Poly1305) were already implemented under earlier,
differently-numbered issues before their `v0.33-001`/`v0.33-002` tracking issues existed, so
those closed as duplicates with no new code; only ML-KEM-768 was genuinely new work under
this bundle's own numbering. Tags `v0.33.0`/`v0.33.1` also carried substantial unrelated
content (v0.26-aml-substrate, v0.30-vulkan-spirv, BLAKE3, the debt catalog). See
RELEASE-NOTES-v0.33.md for the full writeup.

- **v0.33-001 Argon2id KDF** (#1350, CLOSED as duplicate). Trait + RFC 9106 vectors at
  #1302 (commit `b7c56bd`), FFI thunk at #1305 (commit `5647d21`), integration suite at
  #1306 (commit `e1a05de`) — all untagged `0.29.x`, 2026-08-22.
- **v0.33-002 ChaCha20-Poly1305 AEAD** (#1351, CLOSED as duplicate). Same landing commits
  as Argon2id above (RFC 8439 §2.8.2).
- **v0.33-003 ML-KEM-768 KEM** (#1352, CLOSED — genuinely new). FIPS 203 KeyGen/Encaps/
  Decaps against 3 NIST ACVP vectors. Landed tag `v0.30.0`, commit
  `05af83f3299b74fc526a0240b38a5c7575a29748`.
- **Bundle close-out companions** (M1-005/007/009: #1391, #1393, #1395, all CLOSED). Landed
  tag `v0.33.1`, commit `e06452cda24a313498e8465620013c02bda5de0e`.
- **KAT boot-smoke harness follow-on** (#1394 doc consumer; commit `ead392a`, 2026-09-05,
  post-tag). `tests/hw-smoke-crypto/` exercises all six operations through the real `.pdx`
  → extern-C FFI boundary.

Known gap: **#1348** and **#1349** remain **OPEN on GitHub** despite their work landing at
`v0.33.1` — the closing commit wrote `Closes #1391, #1348` / `Closes #1393, #1349`
(comma-joined), and GitHub's parser only honors the first reference per `Closes` keyword.
Not closed by this entry; recommended as a follow-up housekeeping commit.

Closes #1353.

## v0.26-aml-substrate retrospective — 2026-09-05 — bundle close-out (#1364)

Retrospective release notes for the `v0.26-aml-substrate` milestone bundle. All four
M1 rows shipped, but under `workspace.version 0.33.0` (tag `v0.33.0`, commit
`6596f208014e23deb1df281ecdd102fc51a6cd12`) rather than a `0.26.x` tag — `v0.26.0` had
already been consumed by unrelated crypto work (HMAC-SHA256 + HKDF-Extract/Expand), and
Wave 0's parallel dispatch later bumped `workspace.version` in dependency-resolution
order, not bundle order. See RELEASE-NOTES-v0.26.md for the full writeup.

- **v0.26-M1-001 recursive-descent parser combinators** (#1360). `crates/paideia-as-stdlib/src/parsers.rs`.
- **v0.26-M1-002 arbitrary-precision integer intrinsics `@mulu64`/`@divu64`** (#1361).
  `crates/paideia-as-intrinsic/src/wide_int.rs`.
- **v0.26-M1-003 string interning** (#1362). `crates/paideia-as-stdlib/src/intern.rs`.
- **v0.26-M1-004 stable `Result<T,E>` idiom** (#1363). `crates/paideia-as-stdlib/src/result.rs`.

Known gap: #1360, #1361, #1362, #1363 remain open on GitHub — the landing commit
referenced each row by number but did not carry `Closes #NNNN` trailers, so auto-close
never fired despite the code shipping. Not closed by this entry; recommended as a
follow-up housekeeping commit (alongside the same gap already noted for #1379-#1381).

Closes #1364.

## v0.27-dma-timeline retrospective — 2026-09-05 — bundle close-out (#1369)

Retrospective release notes for the `v0.27-dma-timeline` milestone bundle. All four
M1 rows are closed on GitHub already, split across two `workspace.version` tags
(`v0.31.0`, `v0.32.0`) per Wave 0's dependency-resolution dispatch order — `v0.27.0`
through `v0.27.4` had already been consumed by unrelated crypto and point-fix work.
See RELEASE-NOTES-v0.27.md for the full writeup.

- **v0.27-M1-001 `@dma_buffer(size, alignment, coherency)` intrinsic** (#1365, CLOSED).
  `crates/paideia-as-intrinsic/src/dma_buffer.rs`. Landed tag `v0.32.0`, commit
  `5a27a99532dd1551d9b2a64b28981ec829a55bc5`.
- **v0.27-M1-002 `@timeline_wait`/`@timeline_signal` syntax** (#1366, CLOSED).
  `crates/paideia-as-parser/src/timeline.rs`. Landed tag `v0.31.0`, commit
  `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.
- **v0.27-M1-003 128-bit atomic CAS intrinsic** (#1367, CLOSED).
  `crates/paideia-as-intrinsic/src/atomic128.rs`. Landed tag `v0.32.0`, same commit
  as M1-001.
- **v0.27-M1-004 `@include_bytes_signed(path, keyring)` for firmware blobs** (#1368, CLOSED).
  `crates/paideia-as-intrinsic/src/include_signed.rs`. Landed tag `v0.32.0`, same commit
  as M1-001.

Closes #1369.

## v0.28-gpu-submit retrospective — 2026-09-05 — bundle close-out (#1374)

Retrospective release notes for the `v0.28-gpu-submit` milestone bundle. All four M1 rows
are closed on GitHub already, all landing together at a single `workspace.version` tag
(`v0.31.0`) per Wave 0's dependency-resolution dispatch order — `v0.28.0` and `v0.28.1`
had already been consumed by unrelated crypto work (Ed25519 sign+verify, SHA-512, an
ML-DSA-65 verify intrinsic). See RELEASE-NOTES-v0.28.md for the full writeup.

- **v0.28-M1-001 `@gpu_context(engine) { stmts }` block scope** (#1370, CLOSED).
  `crates/paideia-as-parser/src/gpu_context.rs`.
- **v0.28-M1-002 `vec<T, N>` type parameterization** (#1371, CLOSED).
  `crates/paideia-as-types/src/vec_typaram.rs`.
- **v0.28-M1-003 `@endian(be|le)` on struct fields** (#1372, CLOSED).
  `crates/paideia-as-parser/src/endian_attr.rs`.
- **v0.28-M1-004 `@packed_struct` full support** (#1373, CLOSED).
  `crates/paideia-as-parser/src/packed_struct.rs`.

All four rows landed at tag `v0.31.0`, commit `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.

Closes #1374.

## v0.29-compositor-substrate retrospective — 2026-09-05 — bundle close-out (#1378)

Retrospective release notes for the `v0.29-compositor-substrate` milestone bundle. All
three M1 rows are closed on GitHub already, split across two `workspace.version` tags
(`v0.31.0`, `v0.32.0`) per Wave 0's dependency-resolution dispatch order. Unlike the
other three bundles in this batch, no `v0.29.0` tag exists at all — `workspace.version`
went straight from `0.28.1` to two untagged, unrelated `0.29.x` satellite-runtime commits
before reaching `v0.30.0`. See RELEASE-NOTES-v0.29.md for the full writeup.

- **v0.29-M1-001 row-polymorphic effects** (#1375, CLOSED).
  `crates/paideia-as-types/src/row_poly.rs`. Landed tag `v0.31.0`, commit
  `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.
- **v0.29-M1-002 handler composition (`handle E1 then handle E2`)** (#1376, CLOSED).
  `crates/paideia-as-types/src/handler_compose.rs`. Landed tag `v0.31.0`, same commit
  as M1-001.
- **v0.29-M1-003 session-type recursion with well-founded induction** (#1377, CLOSED).
  `crates/paideia-as-types/src/session_rec.rs`. Landed tag `v0.32.0`, commit
  `5a27a99532dd1551d9b2a64b28981ec829a55bc5`.

Closes #1378.

## v0.30-vulkan-spirv retrospective — 2026-09-05 — bundle close-out (#1382)

Retrospective release notes for the `v0.30-vulkan-spirv` milestone bundle. All three
M1 rows shipped, but under `workspace.version 0.33.0` (tag `v0.33.0`, commit
`6596f208014e23deb1df281ecdd102fc51a6cd12`) rather than a `0.30.x` tag — Wave 0's
parallel dispatch bumped `workspace.version` in dependency-resolution order, not
bundle order, and `v0.30.0`/`v0.30.1` had already been consumed by unrelated crypto
work (ML-KEM-768 KEM, then a crypto-FFI refactor). See RELEASE-NOTES-v0.30.md for
the full writeup.

- **v0.30-M1-001 `@spirv_module(path)`** (#1379). Compile-time SPIR-V import as a
  `KIND_MEMORY` symbol; LE magic-word validation; `.rodata.spirv` section.
- **v0.30-M1-002 `@wgsl_module(path)`** (#1380). Vello WGSL compute-shader import;
  UTF-8/BOM/NUL/1-MiB gates; `.rodata.wgsl` section.
- **v0.30-M1-003 `f16` type intrinsic** (#1381). Hand-rolled IEEE 754 binary16;
  round-to-nearest-ties-even; unblocks scRGB-linear color work.

Known gap: #1379, #1380, #1381 remain open on GitHub — the landing commit did not
carry `Closes #NNNN` trailers, so auto-close never fired despite the code shipping.
Not closed by this entry; recommended as a follow-up housekeeping commit.

Closes #1382.

## v0.31-color-hdr retrospective — 2026-09-05 — bundle close-out (#1386)

Retrospective release notes for the `v0.31-color-hdr` milestone bundle. All three
M1 rows are closed on GitHub already, split across two `workspace.version` tags
(`v0.31.0`, `v0.32.0`) per Wave 0's dependency-resolution dispatch order. See
RELEASE-NOTES-v0.31.md for the full writeup.

- **v0.31-M1-001 `@fixed_point(bits_int, bits_frac)` type modifier** (#1383, CLOSED).
  Trap-on-overflow arithmetic; unblocks G6 color-space matrix arithmetic. Landed
  tag `v0.31.0`, commit `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.
- **v0.31-M1-002 `Matrix<T, R, C>` stdlib type + intrinsic hook** (#1384, CLOSED).
  `pdx/matrix.pdx` + parse-cleanliness smoke. Landed tag `v0.32.0`, commit
  `5a27a99532dd1551d9b2a64b28981ec829a55bc5`.
- **v0.31-M1-003 CICP-tagged image-encoding helpers** (#1385, CLOSED). `pdx/cicp.pdx`;
  5 named tuples (BT.709, sRGB, Display-P3, BT.2020 PQ, BT.2020 HLG). Landed tag
  `v0.32.0`, same commit as above.

Closes #1386.

## v0.32-a11y-toolkit retrospective — 2026-09-05 — bundle close-out (#1390)

Retrospective release notes for the `v0.32-a11y-toolkit` milestone bundle. All three
M1 rows are closed on GitHub already, split across two `workspace.version` tags
(`v0.31.0`, `v0.32.0`) — row #1388 shipped a batch before its own sibling row #1387,
again due to Wave 0's dependency-resolution dispatch order. See
RELEASE-NOTES-v0.32.md for the full writeup.

- **v0.32-M1-001 generational-index trees in stdlib** (#1387, CLOSED).
  `pdx/gen_index_tree.pdx`; backing structure for `KIND_A11Y_NODE`. Landed tag
  `v0.32.0`, commit `5a27a99532dd1551d9b2a64b28981ec829a55bc5`.
- **v0.32-M1-002 row-based subtyping for `KIND_A11Y_NODE`** (#1388, CLOSED).
  `RowRecord`/`RecordRowVar` width subtyping. Landed tag `v0.31.0`, commit
  `af6f91bbf0ac171303ab23096c26f7522dacf0cb`.
- **v0.32-M1-003 `@retain` / `@immediate` functor attributes** (#1389, CLOSED). AST
  `FunctorAttr` + `FunctorAttrTable` + parser; diagnostics M0330-M0332. Landed tag
  `v0.32.0`, same commit as v0.32-M1-001.

Closes #1390.

## 0.33.1 — 2026-09-03 — Wave 0 Batch 5: v0.33 bundle close-out (3 rows, 6 issues closed)

Closes the v0.33 crypto-substrate bundle by delivering the three
companion primitives previously blocked on their upstream tickets.

- **v0.33-M1-005 satellite runtime shim** — mldsa65_verify_runtime_entry
  fail-closed stub companion; extends paideia-satellite-runtime symbol
  coverage so every stdlib_lowering::{cryptoops,mldsaops}-emitted call
  resolves in a satellite `ld -nostdlib` link. Closes #1391. Closes #1348.
- **v0.33-M1-007 real `paideia-as test` runner** — retires the plain-text
  #[test] substring scan; TestRunner::discover uses lexer + token walk;
  TestRunner::run parses + elaborates each unique file; failed files exit
  non-zero. Downstream tools' `tools/build.sh` Phase 2 fixture gates now
  actually catch parse regressions. Closes #1393. Closes #1349.
- **v0.33-M1-009 hw-smoke close-out** — Hardware smoke subsection added
  to v0.33.0 entry above with per-primitive KAT pinning + boot-side ELF
  wiring deferred to Wave 1. Closes #1395. Closes #1353.

workspace.version 0.33.0 -> 0.33.1 (patch — bundle close-out, no new
public API).

paideia-as v0.33 bundle now fully closed (all M1 rows landed across
all 8 bundles: v0.25, v0.26, v0.27, v0.28, v0.29, v0.30, v0.31, v0.32,
v0.33).

## 0.33.0 — 2026-09-03 — Wave 0 Batch 4: v0.26 AML + v0.30 Vulkan/SPIR-V + BLAKE3 + debt catalog

Ten more paideia-as primitives + docs landed in a MECE-verified parallel
wave (Batch 4 of MASTER_PLAN.md Wave 0). Closes 2 more bundle M1 rounds
(v0.26 M1 + v0.30 M1). Consolidated from `.plans/scratch/`.

- **v0.26-M1-001 parser combinator toolbox** (#1360). Zero-alloc recursive-
  descent combinators for AML source consumption; 26 unit tests.
- **v0.26-M1-002 @mulu64 + @divu64 wide-integer intrinsics** (#1361).
  Descriptor + validator; I0100-I0102 diagnostics.
- **v0.26-M1-003 string interner** (#1362). Fixed-seed FxHasher-style;
  reproducible across runs; linear-probe collision safety.
- **v0.26-M1-004 Result Recipe + pretty_error** (#1363). Canonical
  error-return descriptor for Result-returning wrapper generation.
- **v0.30-M1-001 @spirv_module intrinsic descriptor** (#1379). Compile-time
  file-load + LE magic-word validation (0x07230203); .rodata.spirv section.
- **v0.30-M1-002 @wgsl_module intrinsic descriptor** (#1380). UTF-8 +
  BOM + NUL + 1-MiB size gates; .rodata.wgsl section.
- **v0.30-M1-003 f16 type intrinsic** (#1381). Hand-rolled IEEE 754
  binary16 encoding; round-to-nearest-ties-even; subnormal handling.
- **v0.33-M1-006 BLAKE3 hash intrinsic** (#1392). Blake3 marker + hash/
  hash_keyed/derive_key + extern-C thunks; new external dep blake3 v1
  (no_std + alloc, pure feature).
- **v0.33-M1-008 hw-smoke KAT reproduction doc** (#1394). tools/hw-smoke-
  v0.33.md; boot-smoke contract for Argon2id + ChaCha20-Poly1305 +
  ML-KEM-768; consumed by hw-smoke close-out (#1395).
- **PAS-DEBT-CATALOG** (#1396). design/paideia-as-debt-catalog.md; 7-bucket
  categorization of 38 pre-existing debt entries; Phase-2 filer script
  drafted at .plans/scratch/file-pas-debt-issues.sh (not run).
- **v0.33-M1-009 hw-smoke close-out + v0.33 release-cut integration**
  (#1395, #1353). In-place extension of this entry with the Hardware
  smoke subsection below; discharges the v0.33 primitive-delivery +
  host-side testability half of the release-cut contract. Boot-side
  smoke ELF wiring is Wave-1 (see subsection).

### Hardware smoke

The v0.33 crypto substrate — Argon2id KDF (landed 0.29.x, #1302),
ChaCha20-Poly1305 AEAD (landed 0.29.x, #1303), ML-KEM-768 KEM (landed
0.30.0, #1352) — is covered by a documented boot-smoke KAT
reproduction protocol at `tools/hw-smoke-v0.33.md` (v0.33-M1-008,
#1394). Each primitive's host-side `cargo test -p paideia-as-crypto`
suite already reproduces its canonical Known-Answer-Test vector
byte-for-byte, and the doc pins the FFI-thunk SysV register maps,
per-primitive boot-smoke entry-point names, and serial-log markers
(`HWSMOKE_KAT_OK_...`) that the Wave-1 boot-smoke ELF and
`tools/run-smoke.sh` will exercise to prove the same bytes come out
through the extern-C thunk path under QEMU.

- **Argon2id** — RFC 9106 §5.3 canonical tag, pinned in-tree as
  `RFC_9106_ARGON2ID_TAG` at `crates/paideia-as-crypto/src/kdf/argon2id.rs`;
  boot-smoke marker `HWSMOKE_KAT_OK_ARGON2ID_RFC9106_5_3`.
- **ChaCha20-Poly1305** — RFC 8439 §2.8.2 canonical AEAD seal + open
  vector, pinned as `RFC_8439_SEC_2_8_2_{KEY,NONCE,AAD,PLAINTEXT,
  CIPHERTEXT,TAG}` at `crates/paideia-as-crypto/src/aead/chacha20_poly1305.rs`;
  boot-smoke markers `HWSMOKE_KAT_OK_CHACHA20_POLY1305_RFC8439_2_8_2_{SEAL,OPEN}`.
- **ML-KEM-768** — FIPS 203 KeyGen / Encaps / Decaps against three
  NIST ACVP vectors (`ACVP_{KG,EN,DE}_*`, ACVP-Server commit
  `65370b8`), pinned at `crates/paideia-as-crypto/src/kem/ml_kem_768.rs`;
  boot-smoke markers `HWSMOKE_KAT_OK_ML_KEM_768_{KEYGEN,ENCAPS,DECAPS}_ACVP_TC{26,26,88}`.

Sources: RFC 9106 *Argon2 Memory-Hard Function for Password Hashing
and Proof-of-Work Applications*; RFC 8439 *ChaCha20 and Poly1305 for
IETF Protocols*; FIPS 203 *Module-Lattice-Based Key-Encapsulation
Mechanism Standard* (ML-KEM-768 parameter set, §6 KeyGen/Encaps/
Decaps, §6.3 implicit rejection).

Scope of this close-out: v0.33 primitive delivery + host-side KAT
reproduction + documented boot-smoke protocol. Out of scope
(Wave-1 integration, tracked separately): the boot-smoke ELF that
chains the six per-primitive probes, emits the `HWSMOKE_KAT_OK_*`
markers on the serial port, and the `tools/run-smoke.sh` grep
assertion that gates each marker on pass.

Note: v0.33 bundle still open on #1348 + #1349 + #1391 + #1393 —
this close-out takes the hw-smoke sign-off (#1395) + release-cut
integration (#1353); the four remaining rows are elaborator /
lowering / satellite-link work.

Closes #1360. Closes #1361. Closes #1362. Closes #1363. Closes #1379.
Closes #1380. Closes #1381. Closes #1392. Closes #1394. Closes #1396.
Closes #1353. Closes #1395.

## 0.32.0 — 2026-09-03 — Wave 0 Batch 3: 10 more parser/types/stdlib primitives

Ten more paideia-as primitives landed in a second MECE-verified parallel
wave (Batch 3 of MASTER_PLAN.md Wave 0). Closes 5 bundles (v0.25 M1, v0.27
M1, v0.29 M1, v0.31 M1, v0.32 M1). All 10 selected rows are file-disjoint
per the v0.31.1 4-crate scaffold; consolidated from `.plans/scratch/`.

- **v0.25-M1-003 linear-cap consumption verifier for unsafe blocks** (#1357).
  `verify_unsafe_block` in paideia-as-linear; diagnostics L0100-L0102.
- **v0.25-M1-004 @derive(base, refinement) macro expansion** (#1358).
  `expand_derive_refinement` in paideia-as-macro; diagnostics M0100-M0110.
- **v0.27-M1-001 @dma_buffer(size, alignment, coherency) descriptor** (#1365).
  paideia-as-intrinsic; power-of-two align gate + coherency variants.
- **v0.27-M1-003 @atomic128_cas descriptor** (#1367). paideia-as-intrinsic;
  cmpxchg16b target with ordering-monotonicity validation.
- **v0.27-M1-004 @include_bytes_signed for firmware blobs** (#1368).
  paideia-as-intrinsic; keyring probe at parse time (fail-fast on config).
- **v0.29-M1-003 session-type recursion with well-founded induction** (#1377).
  `wf_recursive` companion pass to session.rs; T0300/T0301 rejection of
  unguarded rec.
- **v0.31-M1-002 Matrix<T, R, C> stdlib type + intrinsic hook** (#1384).
  pdx/matrix.pdx + parse-cleanliness smoke; M2 responsibilities enumerated.
- **v0.31-M1-003 CICP-tagged image-encoding helpers** (#1385). pdx/cicp.pdx
  + 5 named tuples (BT.709, sRGB, Display-P3, BT.2020 PQ, BT.2020 HLG).
- **v0.32-M1-001 generational-index trees in stdlib** (#1387).
  pdx/gen_index_tree.pdx; backing structure for KIND_A11Y_NODE.
- **v0.32-M1-003 @retain / @immediate functor attributes** (#1389). AST
  FunctorAttr + FunctorAttrTable + parser; diagnostics M0330-M0332.

Closes #1357. Closes #1358. Closes #1365. Closes #1367. Closes #1368.
Closes #1377. Closes #1384. Closes #1385. Closes #1387. Closes #1389.

## 0.31.1 — 2026-09-03 — Wave 0 Batch 3 prerequisite: 4-crate scaffold + naming drift resolution

Mechanical scaffolding only; zero behaviour change. Unblocks 13 depth-0 rows across the v0.26 / v0.30 / v0.31 / v0.32 M1 bundles for Batch 3 dispatch.

- **Naming drift resolved.** `crates/paideia-stdlib/` renamed to `crates/paideia-as-stdlib/` via `git mv`, bringing the crate in line with the `paideia-as-*` convention every other workspace crate follows. `package.name` updated in `Cargo.toml`; workspace `members` entry rewritten; ten load-bearing path/dep references chased across `crates/paideia-as/tests/build_emit/{atomic_binding_smoke,uefi_stub}.rs`, `tests/self-hosting/Cargo.toml`, `tests/uefi-stdlib-fixture/{Cargo.toml,tests/uefi_stdlib_integration.rs,src/lib.rs}`, and `tests/stdlib-smoke/Cargo.toml`; docstring references in `crates/paideia-as-elaborator/src/stdlib_lowering/*.rs` refreshed for consistency. The `paideia-stdlib-smoke` test-harness crate under `tests/stdlib-smoke/` keeps its name (separate harness, not in Batch 3 scope).
- **Three new empty crates scaffolded** (`lib.rs` doc-comment + minimal `Cargo.toml` only; substantive code lands in Batch 3):
  - `crates/paideia-as-linear/` — linearity-type infrastructure (targets v0.25-M1-003).
  - `crates/paideia-as-macro/` — macro system (targets v0.25-M1-004).
  - `crates/paideia-as-intrinsic/` — AML/DMA/GPU/Vulkan intrinsics (targets v0.26/v0.27/v0.30 rows).
- **Workspace `members` reordered** alphabetically within the paideia-as-* block; three new paths inserted at their sorted position.
- **Version:** `workspace.version` bumped 0.31.0 → 0.31.1 (patch — no API change, only scaffolding + rename).

## 0.31.0 — 2026-09-03 — Wave 0 Batch 2: 10 parser/types primitives (v0.25/v0.27/v0.28/v0.29/v0.31/v0.32 M1)

Ten paideia-as parser/types primitives landed in a single MECE-verified
parallel wave (Batch 2 of MASTER_PLAN.md Wave 0). All 10 selected rows are
file-disjoint per the crypto per-primitive refactor (v0.30.1); consolidated
here from `.plans/scratch/CHANGELOG-*.md`.

- **v0.25-M1-001 session-typed functor signatures** (#1355). `functor F(In)
  -> Out with S: session { ... }` parser + Vasconcelos-style session-type
  ADT (dual, seq, branch, end, well-formedness).
- **v0.27-M1-002 @timeline_wait / @timeline_signal syntax** (#1366). Parser
  for explicit-sync timeline primitives; diagnostics P0300-P0303; unblocks
  R33 + R37 driver work.
- **v0.28-M1-001 @gpu_context(engine) { stmts } block scope** (#1370). AST
  BlockScope enum + parser; single-level rule; nested rejection P0293.
- **v0.28-M1-002 vec<T, N> parameterized type constructor** (#1371). Type
  system extension `Type::Vec { elem, n }`; SIMD alignment floor 16 for N≥2.
- **v0.28-M1-003 @endian(be|le) field attribute** (#1372). AST FieldAttr
  enum + StructFieldAttrTable side-table; integral-scalar validation
  P0301; composes with @packed_struct.
- **v0.28-M1-004 @packed_struct struct-level attribute** (#1373). AST
  StructAttr enum + StructAttrTable side-table; power-of-two align gate.
- **v0.29-M1-001 row-polymorphic effects** (#1375). EffectRow ADT with
  unification; independent from paideia-as-effects crate.
- **v0.29-M1-002 handler composition** (#1376). Handler + compose_handlers
  built on row_poly; disjoint-handled + residual-unification checks.
- **v0.31-M1-001 @fixed_point(bits_int, bits_frac) type modifier** (#1383).
  Trap-on-overflow arithmetic (add/sub/mul/div); unblocks G6 color-space
  matrix arithmetic.
- **v0.32-M1-002 row-based subtyping for KIND_A11Y_NODE** (#1388). Width
  subtyping via RowRecord/RecordRowVar (namespace-distinct from row_poly's
  effect-row variable).

Closes #1355. Closes #1366. Closes #1370. Closes #1371. Closes #1372.
Closes #1373. Closes #1375. Closes #1376. Closes #1383. Closes #1388.

## 0.30.1 — 2026-09-03 — crypto FFI + stdlib lowering per-primitive files (Wave 0 parallelism prerequisite; #1354)

Mechanical refactor, zero behaviour change. Splits the three monolithic crypto files that would otherwise force sequential authoring across the v0.25-v0.32 crypto waves into per-primitive sibling files, and reshapes the trivial-merge touch points so every new primitive appends one line rather than editing inside a shared `{ ... }`.

- **`crates/paideia-as-crypto/src/ffi/` — split per primitive.** The 943-line `ffi/mod.rs` becomes a ~185-line shim: crate-level docs + module declarations + `pub use` re-exports (one line per exported item) + the shared error-code band (`PDX_CRYPTO_*`) + the shared helpers (`aead_err_code`, `kem_err_code`, `params_from_c`). Per-primitive thunks + `#[repr(C)]` parameter bundles + tests move into `ffi/argon2id.rs`, `ffi/chacha20_poly1305.rs`, `ffi/ml_kem_768.rs`. Every symbol on a satellite `nm` dump or a downstream `use paideia_as_crypto::ffi::…` line resolves byte-identically to before the split; only the file that hosts the item changed.
- **`crates/paideia-as-elaborator/src/stdlib_lowering/cryptoops/` — split per primitive.** The 152-line `cryptoops.rs` becomes a directory: `cryptoops/mod.rs` (dispatcher + shared `extern_recipe` helper), `cryptoops/argon2id.rs`, `cryptoops/chacha20_poly1305.rs`, `cryptoops/ml_kem_768.rs`. `stdlib_lowering::mod.rs` still calls `cryptoops::try_lower_argon2id`, etc. — the front-door dispatch table shape is preserved; the delegation is one hop deeper.
- **`crates/paideia-stdlib/pdx/crypto/` — split per primitive.** The 203-line `crypto.pdx` becomes a discoverability shim (comment-only, documenting the append-only recipe for adding a new primitive). Trait declarations move into `crypto/argon2id.pdx`, `crypto/chacha20_poly1305.pdx`, `crypto/ml_kem_768.pdx`. Same three effect / capability rows on each trait as before; the split is pure file reshaping.
- **`paideia-as-crypto/src/lib.rs` — one `pub use` per symbol.** The grouped `pub use kem::{ … }` expands to seven single-line `pub use kem::X;` statements so future append-only primitive additions never collide inside the braces alongside another wave's authoring. Same shape carried into `paideia-satellite-runtime/src/lib.rs`'s `pub use` block (already one-per-line since 0.30.0; comment refreshed to name #1354).
- **`paideia-satellite-runtime/src/lib.rs` — doc-comment refresh.** The hand-maintained enumeration of the six crypto thunks in the module-level docs collapses to a rustdoc pointer at [`paideia_as_crypto::ffi`], because that module now names them one-per-file and is the single source of truth. Adding a new primitive no longer means editing this doc.
- **Merge surface minimised.** Only three shared files touched per new primitive: (1) one arm in `stdlib_lowering::mod.rs`'s `match trait_name` dispatch table, (2) one `pub mod` + a small block of `pub use` lines in `ffi/mod.rs`, (3) one `pub use paideia_as_crypto::ffi::<thunk>;` line in `paideia-satellite-runtime/src/lib.rs`. Each is single-line-per-symbol by construction; parallel PRs on distinct primitives merge without hand-editing.
- **Tests.** All 15 crypto FFI tests (3 argon2id + 5 chacha20_poly1305 + 6 ml_kem_768 + shared error-code paths) survive in-place — the `#[cfg(test)] mod tests { ... }` moves alongside each thunk into its sub-module file. All 9 crypto lowering-recipe tests in `stdlib_lowering::tests` continue to reference the same `Argon2id`/`ChaCha20Poly1305`/`MlKem768` trait names and pin the same extern-symbol strings; the delegation-shape change is invisible to them.
- **Version:** `workspace.version` bumped 0.30.0 → 0.30.1 (patch — no API change, only internal file reshaping). `find-paideia-as.sh` `MIN_VERSION` unchanged.

Closes paideia-as#1354. Wave-0 parallelism prerequisite; unblocks the v0.25-v0.32 parallel crypto authoring described in `MASTER_PLAN.md` §13.4.

## 0.30.0 — 2026-09-03 — v0.33-003 ML-KEM-768 KEM (FIPS 203)

### ML-KEM-768 key-encapsulation mechanism

Closes paideia-as#1352. Third and final primitive of the v0.33 crypto substrate; the other two (Argon2id KDF, ChaCha20-Poly1305 AEAD) landed at #1302/#1305/#1306 in 0.29.x. ML-KEM-768 was the only genuinely new work in v0.33.

- **New crate module `paideia-as-crypto::kem`.** Adds `MlKem768` (three associated functions: `keygen`, `encaps`, `decaps`) and a narrow `KemError` shared with future KEM impls. Byte-buffer surface: 32 B seeds, 1184 B `ek`, 2400 B `dk`, 1088 B `ct`, 32 B `ss` — every size a compile-time constant of the FIPS 203 §7 parameter set. `MlKem768` is `no_std + alloc`-clean (matches every other primitive in the crate). Backend is the RustCrypto [`ml-kem`] crate v0.2 with the `deterministic` feature so seed-driven KeyGen and Encaps reproduce byte-identically against NIST ACVP known-answer vectors. Same "phase-1 FFI over a well-audited Rust crate, phase-6+ paideia-native rewrite behind the same trait" pattern already established for Argon2id and ChaCha20-Poly1305.
- **Three NIST ACVP known-answer vectors embedded and re-exported.** `ACVP_KG_*` (keyGen, tcId 26), `ACVP_EN_*` (encapsulation, tcId 26), `ACVP_DE_*` (decapsulation, tcId 88 "no modification" — the returned `k` is a genuine shared secret rather than an implicit-rejection fallback, so this pins the non-rejection code path). Source: NIST ACVP-Server repository commit `65370b8`, `ML-KEM-{keyGen,encapDecap}-FIPS203/internalProjection.json`. Constants are `pub` so the v0.33-005 integration suite (and any downstream fixture) can pin on them without re-transcribing the ACVP JSON.
- **Three extern-C FFI thunks in `paideia-as-crypto::ffi`.** `paideia_crypto_ml_kem_768_keygen`, `..._encaps`, `..._decaps`. Fixed-size raw-pointer surface (no length arguments, no `written` out-params) because every buffer's length is a compile-time constant of the parameter set — mirrors the `mldsa65_sign_runtime_entry` shape in `paideia-pq-sign`. SysV register mappings documented on each thunk. Null-pointer guards return `PDX_CRYPTO_ERR_INVALID_PARAM`; a `KemError::Primitive` (unreachable on the current backend for fixed-size inputs, kept for future paideia-native impls) maps to `PDX_CRYPTO_ERR_PRIMITIVE`.
- **Elaborator lowering: new `MlKem768` trait dispatcher in `stdlib_lowering::cryptoops`.** `try_lower_ml_kem_768` routes `keygen` / `encaps` / `decaps` through empty SysVRegs recipes whose `extern_target` names the FFI thunks. `mod.rs` adds one arm to the `match trait_name` dispatch. Unknown methods return `None` so a typo (e.g. `MlKem768::keygeen`) falls through to normal call emission and diagnoses T0553 rather than silently emitting a call to an unresolved extern symbol.
- **`.pdx` trait declaration in `crates/paideia-stdlib/pdx/crypto.pdx`.** Adds `trait MlKem768 { fn keygen(...); fn encaps(...); fn decaps(...); }` alongside the existing `Argon2id` and `ChaCha20Poly1305` traits. Same effect row (`!{crypto, mem}`) and capability (`@{paideia.crypto}`) as the other crypto primitives. Header comment documents the implicit-rejection contract explicitly — a `.pdx` caller MUST NOT assume `decaps` errors on tampered ciphertexts; wrap the shared secret in an authenticated transform to detect mismatch.
- **Satellite-runtime re-exports (`paideia-satellite-runtime`).** `pub use` re-export of the three new FFI thunks so satellite `ld -nostdlib` link lines resolve them without changes to individual `build.sh` scripts. Same single-source-of-truth discipline as the existing crypto trio: the `#[unsafe(no_mangle)]` bodies live in `paideia-as-crypto`, cargo's dependency graph forces the object code into the archive, and `ld` finds exactly one definition of each symbol.
- **Consumers.** R108 (paideia-os multi-user identity substrate) will use ML-KEM-768 for device-to-device key agreement; R91+ networking milestones will use it for TLS-1.3-like handshakes. First actual runtime consumption follows once R91's transport layer starts wiring the key-schedule shape.
- **Tests.** Trait level (`paideia_as_crypto::kem::ml_kem_768::tests`): three ACVP vectors + a synthetic-seed round-trip + a determinism-under-fixed-seeds pin + an implicit-rejection pin. FFI level (`paideia_as_crypto::ffi::tests`): the same three ACVP vectors reproduced through the extern-C thunks, plus one NULL-argument guard per thunk. Elaborator level (`paideia_as_elaborator::stdlib_lowering::tests`): each of the three recipes pinned to its FFI symbol name plus an unknown-method fall-through. Runs as `cargo test -p paideia-as-crypto -- ml_kem_768`.
- **Version:** `workspace.version` bumped 0.29.2 → 0.30.0 (minor bump — new public API added: `kem` module, `MlKem768`, three `pub extern "C" fn` thunks, three `stdlib_lowering` recipes, one `.pdx` trait). `find-paideia-as.sh` `MIN_VERSION` unchanged (0.4.0). No git tag this landing per the no-tag-in-session convention; the release tag moves at the next phase close alongside the paideia-os submodule bump.

[`ml-kem`]: https://docs.rs/ml-kem

## 0.29.2 — 2026-09-02

### Satellite runtime: memcpy/memset/memmove/memcmp/bcmp libc primitives

R91-XREPO.M1 Phase C follow-up. When mkfs.pdxfs actually reached the ChaCha20-Poly1305 seal/open path (via `--encrypt`), `ld -nostdlib --gc-sections` still failed with `undefined reference to memcpy` — rustc emits memcpy/memset calls for struct copies and slice ops that survive gc-sections because the crypto call chain transitively reaches them.

Hand-rolled 5 libc mem-op primitives added to `paideia-satellite-runtime/src/lib.rs`: `memcpy`, `memset`, `memmove`, `memcmp`, `bcmp`. All pure-Rust bodies, `#[unsafe(no_mangle)]`, byte-loop implementations matching C11 §7.24 semantics. No new deps; the `compiler_builtins/mem` cargo feature was avoided because it requires nightly `-Zbuild-std`.

Verified end-to-end: all 4 satellite ELFs now link cleanly with `ld -nostdlib --gc-sections`: mkfs.pdxfs (encrypts + hashes), mount.pdxfs, umount.pdxfs, libpdx-volume (build-out only, no ELF).

Kernel path unchanged: paideia-satellite-runtime is only consumed by satellites; the kernel rlib path never sees these symbols.

## 0.29.1 — 2026-09-02

### Satellite runtime shim (R91-XREPO.M1 Phase A follow-up)

- **Restructure: `paideia-as-crypto` reverts to rlib-only; `paideia-satellite-runtime` becomes the workspace's single staticlib and absorbs the no_std runtime infrastructure.** The 0.29.1 first-pass refactor kept `crate-type = ["rlib", "staticlib"]` on `paideia-as-crypto` while turning the crate into a true `no_std + alloc` build. That was still the wrong architecture: emitting a bare staticlib forces the Rust compiler to demand `#[global_allocator]` + `#[panic_handler]` + `panic = "abort"` inside the crate producing the staticlib, and those three decisions do not belong to a leaf crypto library — they belong to the final ELF. Attempting to build the crate failed at compile time with three complementary errors:
    * `no global memory allocator found but one is required; link to std or add #[global_allocator] to a static item that implements the GlobalAlloc trait`
    * `` `#[panic_handler]` function required, but not found ``
    * `unwinding panics are not supported without std`
  The corrected shape:
    1. `crates/paideia-as-crypto/Cargo.toml` `[lib] crate-type = ["rlib"]` only. The `no_std + alloc` posture, the hand-rolled CPUID feature checks, the `default-features = false` on `argon2` / `chacha20poly1305` / `thiserror`, and the opt-in `std` feature all remain — the crate is still built to be safe to link into a satellite via a wrapper. It just no longer emits its own `.a`. Kernel-side consumers (`paideia-as-runtime` and friends) are unaffected: they consumed the rlib path exclusively and continue to do so.
    2. `crates/paideia-satellite-runtime/` becomes the only `crate-type = ["staticlib"]` in the workspace. Its `src/lib.rs` now provides, alongside the four FFI symbols it already carried, a hand-rolled bump allocator (4 MiB static pool, `AtomicUsize`-serialized offset, no free) as `#[global_allocator]`; a `#[panic_handler]` that halts the current thread via inline `hlt`; and an empty `rust_eh_personality` stub exported via `#[unsafe(no_mangle)]`. Rationale: satellite tools are one-shot processes with a bounded Rust-side heap footprint (argon2's memory-hard buffer at paideia-os parameter settings + Vec returns bounded by caller plaintext length), and a bump allocator is the smallest thing that satisfies `#[global_allocator]` without adding a Rust dependency (`linked_list_allocator` was considered — see the module doc comment for the swap path).
    3. Workspace `[profile.release]` gains `panic = "abort"`. Cargo does not allow `panic` in per-package profile overrides (the option is not on the `[profile.<name>.package.<name>]` allowlist), so this decision is workspace-wide by construction. Safety review: no workspace crate calls `catch_unwind` / `resume_unwind` (grep-verified across `crates/`, `tests/`, `tools/`); `cargo test` uses the `test` profile so `should_panic` tests continue to work; kernel rlib consumers run in bare-metal contexts where unwinding is a non-starter anyway. See the Cargo.toml comment for the full audit.
- **Kernel-side impact:** none. `paideia-as-runtime` consumes `paideia-as-crypto` as an rlib; that path is byte-behaviour-identical to before. Release-profile `panic = "abort"` matches the bare-metal semantics kernel builds already expect.
- **Design doc corrections:** `design/infrastructure/satellite-runtime-shim.md` §4.1 "Crypto/sign shim" and §3.1 "one crate emits both rlib and staticlib" updated to reflect the corrected architecture (paideia-as-crypto rlib-only, paideia-satellite-runtime as the wrapping staticlib that owns the allocator + panic handler + eh_personality). The "one Rust source of truth" R1 mitigation from §3.1 remains intact — it is now enforced by cargo's dependency graph via the path-dep in `paideia-satellite-runtime`, not by physically emitting two crate-types from `paideia-as-crypto`. §9 "Out of scope" retroactively records that a `#[global_allocator]` inside `paideia-satellite-runtime` has now landed as a hand-rolled bump allocator; the deferred `linked-list-allocator` feature-gated swap is still noted as a future option.
- **`paideia-as-crypto` refactored to true `no_std + alloc`.** The 0.29.0 landing added `crate-type = ["rlib", "staticlib"]` to `paideia-as-crypto` and asserted, in design §4.1 "Userspace safety", that the crate was already `no_std + alloc`. That claim was wrong: `src/rng/hardware.rs` used `std::is_x86_feature_detected!` at module scope, and every dependency (`argon2`, `chacha20poly1305`, `thiserror`) was pulled with its default `std` feature enabled. The resulting `libpaideia_satellite_runtime.a` carried ~80 unresolved libc / std / panic / unwind symbols (`malloc`, `mmap`, `__rust_alloc`, `_Unwind_*`, `read`, `write`, `getcwd`, and the `compiler_builtins` / `std::io` tails) that satellite `build.sh` lines using `ld -nostdlib --warn-common --fatal-warnings -T link.ld` cannot resolve. This landing fixes the architectural gap:
  1. `crates/paideia-as-crypto/src/lib.rs` becomes `#![cfg_attr(not(test), no_std)]` with `extern crate alloc;`. Under `cfg(test)` the crate is still std-linked so the existing test harness and integration tests (`tests/rfc_vectors.rs`) keep working unchanged; under any other compilation target (rlib for a workspace neighbour, staticlib for the satellite shim) it is a pure `no_std + alloc` build.
  2. `src/rng/hardware.rs` replaces the two `std::is_x86_feature_detected!("rdseed" / "rdrand")` calls with hand-rolled CPUID feature checks (`cpuid_has_rdseed` / `cpuid_has_rdrand`, direct `core::arch::x86_64::__cpuid` / `__cpuid_count`) — same bit sequence Intel SDM Vol. 2A §3.2 table 3-8 documents; no functional change, just a `core::arch` implementation of what the std macro wrapped. The unit test that pins the source-selection preference (`new_selects_source_by_cpu_capability`) now consults the same helpers so it cannot drift from the production path.
  3. `crates/paideia-as-crypto/Cargo.toml` sets `default-features = false` on every dependency that supports it: `argon2 = {..., features = ["alloc"]}`, `chacha20poly1305 = {..., features = ["alloc"]}`, `thiserror = {..., default-features = false}` (`thiserror` v2's `no_std + alloc` mode routes `#[derive(Error)]` through `core::error::Error`, available since Rust 1.81). A new `std` feature (opt-in, non-default) re-enables `thiserror/std` / `argon2/std` / `chacha20poly1305/std` for library consumers that need the full-fat surface.
  4. `crates/paideia-satellite-runtime/Cargo.toml` sets `default-features = false` on its `paideia-as-crypto` dep. This is redundant with `default = []` but makes the intent explicit so a future edit that flips `paideia-as-crypto`'s `default` list cannot silently reintroduce a std leak into the satellite archive.
  5. Alloc-heap types on the source-visible API (`Vec<u8>` returns from `Aead::seal` / `open`; `String` in `AeadError::Primitive` / `KdfError::Primitive`; `format!(...)` renders on the error path in `argon2id.rs` and `chacha20_poly1305.rs`) resolve to `alloc::` variants under `no_std` via explicit `use alloc::{...}` imports at every call site. The same names resolve to `std::` variants under `cfg(test)` — same underlying types (`alloc::vec::Vec` IS `std::vec::Vec`), no API surface change.
- **Consumer contract (as of the restructure above):** the satellite ELF no longer needs to supply its own `#[global_allocator]`, `#[panic_handler]`, or `rust_eh_personality` — the wrapping `paideia-satellite-runtime` staticlib now carries all three, so `-nostdlib` satellite `ld` lines close without additional Rust-side scaffolding. (The earlier "final ELF supplies allocator" contract was the pre-restructure shape; superseded — kept here as historical record of the intermediate architecture.)
- **Design doc corrections:** `design/infrastructure/satellite-runtime-shim.md` §4.1 "Userspace safety", §4.1 "satellite-runtime crate depends only on ml-dsa …" (contradicted §3.2's "Deliberately NO ml-dsa dependency" — code correctly followed §3.2), and §9 out-of-scope "Removing paideia-as-crypto's `std` dependency … just a size concern" all updated to reflect the actual link-time correctness constraint the refactor closes.
- **Retroactive correction to 0.29.0 entry below.** The 0.29.0 note that "the rlib output is byte-identical to before" was inaccurate: adding `crate-type = ["rlib", "staticlib"]` under the workspace's `lto = "fat"` release profile forces eager whole-crate codegen for the staticlib target, which can perturb the rlib artifact's on-disk bytes even though every `#[no_mangle]` symbol's exported name, signature, and behaviour is identical. The `[lib]` block's comment in `paideia-as-crypto/Cargo.toml` now spells this out explicitly; downstream consumers see no source-level or link-time change.
- **Version:** `workspace.version` bumped 0.29.0 → 0.29.1 (patch: corrects the load-bearing `no_std + alloc` correctness gap without changing any public API surface — every trait, type, function signature, and `#[no_mangle]` symbol remains identical). `find-paideia-as.sh` `MIN_VERSION` unchanged (0.4.0). No git tag this landing per the no-tag-in-session convention; the release tag moves at the next phase close alongside libpdx-audit Phase B and the paideia-os submodule bump.

## 0.29.0 — 2026-09-02

### Satellite runtime shim (R91-XREPO.M1 Phase A)

- **Issue #1348 — satellite tools cannot resolve paideia-as FFI intrinsics at link time.** `.pdx` code compiled by paideia-as emits `call` relocations against four intrinsics — `paideia_crypto_argon2id_derive`, `paideia_crypto_chacha20_poly1305_seal`, `paideia_crypto_chacha20_poly1305_open`, `mldsa65_sign_runtime_entry` — that today are shipped only as `.rlib` object code linked into the paideia-os kernel build. Satellite host tools (`mkfs.pdxfs`, `mount.pdxfs`, `umount.pdxfs`) build `.o` cleanly then fail at the final `ld` step with four unresolved symbols. **What lands (Phase A, crypto+sign side):** two coordinated Cargo-side changes that together produce `target/release/libpaideia_satellite_runtime.a`, a single satellite-linkable archive carrying all four symbols.
  1. `crates/paideia-as-crypto/Cargo.toml` gains `crate-type = ["rlib", "staticlib"]`. The exported ABI is unchanged (every `#[no_mangle]` symbol keeps its name, signature, and behaviour); the rlib artifact's on-disk bytes MAY differ under the workspace's `lto = "fat"` release profile because the staticlib target forces eager whole-crate codegen — see the correction in the 0.29.1 entry above. The additional staticlib output produces `libpaideia_as_crypto.a` carrying the three crypto FFI thunks as a single source of truth. This is the R1 (byte-match divergence) mitigation from `design/infrastructure/satellite-runtime-shim.md` §3.1 physically enforced by Cargo's dependency graph — there is exactly one Rust source for the AEAD (RFC 8439) and Argon2id (RFC 9106) bodies in the workspace, and both the kernel-side rlib consumer and the satellite-side staticlib consumer draw from it.
  2. New crate `crates/paideia-satellite-runtime/` with `crate-type = ["staticlib"]`, path-dep on `paideia-as-crypto`. `src/lib.rs` re-exports the three crypto thunks with `pub use` (Rust-level; `ld` finds one definition of each via the original `#[unsafe(no_mangle)]` in `paideia-as-crypto::ffi`) and defines a fail-closed `mldsa65_sign_runtime_entry` returning `PDX_MLDSA_ERR_NO_SIGNER = -6`. The `-6` sentinel is band-consistent with `paideia-pq-sign::ffi`'s existing `-1..-3` codes (`-4`/`-5` reserved for cross-primitive alias reuse in the paideia-as-crypto band). Design §3.2 rationale: satellite tools that currently ship do NOT sign at runtime — `mkfs.pdxfs`'s default is the PUBLIC key used only for BLAKE3 `sig_key_hash` — but the intrinsic MUST resolve at link time (`ld` has no dead-code elimination at `.o` granularity). Consequence tracked as a libpdx-volume follow-up (§3.2 last paragraph): `pdxb_sign_superblock` must propagate `NO_SIGNER` upward as a user-visible error, not swallow it as success (design R4).
- **Deliberately deferred to later phases:**
  - **Phase B (libpdx-audit#19):** the audit shim (`audit_broker_satellite.pdx` + `syscall_shim_satellite.pdx` + a `--profile=satellite` build path) lands in the `libpdx-audit` repo per §4.2. Independent of Phase A; unblocks the second half of the link-line gap.
  - **paideia-os submodule bump:** the kernel build reads paideia-as through a submodule pin; that pin moves to 0.29.0 in a separate paideia-os commit after this landing per the design's §5 step ordering (kernel build unaffected because the rlib path is byte-identical).
  - **Satellite `build.sh` cascade:** `--extra-archive PATH` support in `mkfs.pdxfs` / `mount.pdxfs` / `umount.pdxfs` (§4.1 last paragraph) lands as one PR per satellite repo, all trivially parallelizable, once Phase A + Phase B are both on disk.
  - **`paideia-pq-sign` staticlib for a future real-signer satellite:** deferred until the first signing satellite (`fsck.pdxfs` / `pkg.paideia-os`) is scoped. Would need a `no-hsm` feature gating out yubihsm/cryptoki/reqwest from the satellite build.
- **Version:** `workspace.version` bumped 0.28.1 → 0.29.0 (minor: additive workspace surface — one new crate, one new Cargo `crate-type` value on `paideia-as-crypto`; no source-level breakage anywhere else, no existing symbol renamed, moved, or altered). `find-paideia-as.sh` `MIN_VERSION` unchanged (0.4.0). No git tag this landing per the no-tag-in-session convention; the release tag moves at the next phase close alongside libpdx-audit Phase B and the paideia-os submodule bump.

## 0.28.1 — 2026-09-02

### Crypto

- **Issue #1347 — `mldsa65_verify` intrinsic (FIPS 204 §7.3).** New extern-C thunk `mldsa65_verify_runtime_entry` in `paideia-pq-sign::ffi`, projecting `MlDsa65Marker::verify` onto the SysV 6-register calling convention: `(msg_ptr, msg_len, sig_ptr, sig_len, pubkey_ptr, pubkey_len) -> i64`. Return-code surface matches the paideia-as-crypto FFI sentinels: `0` = valid, `-1` = InvalidParam (NULL where required), `-2` = InvalidLength (`pubkey_len != 1952` or `sig_len != 3309` — length gate is upstream of the borrow so a caller shape bug is never folded into an authentication failure), `-3` = AuthenticationFailed. Companion stdlib intrinsic declaration in `paideia-stdlib/pdx/mldsa.pdx` (added `fn verify` alongside the existing `fn sign` in the `MlDsa65` trait); elaborator recipe in `stdlib_lowering::mldsaops` routes `MlDsa65::verify` to the new symbol with `ArgConvention::SysVRegs`. **New tests:** sign→verify happy-path round-trip; single-bit signature flip rejects with `-3`; wrong pubkey/sig length rejects with `-2`; NULL sig/pubkey rejects with `-1`; empty-message-with-NULL-msg-ptr round-trip; signature-over-different-message rejects with `-3`. Unblocks `libpdx-volume#16` `pdxb_verify_superblock` and the pre-existing `pdxb_verify_inode_tail` v1.0.0 stub — both call the verify intrinsic and depend on the -2/-3 split to separate the malformed-header repair path from the eviction path.
- **Version:** `workspace.version` bumped 0.28.0 → 0.28.1 (patch: additive crypto intrinsic — new `mldsa65_verify_runtime_entry` symbol + one new `MlDsa65::verify` trait method, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` unchanged (0.4.0).

## v0.28.0

### Crypto

- **Issue #1341 (R100-PREP-005d) — Ed25519 sign + verify (RFC 8032 §5.1) + SHA-512 (FIPS 180-4 §6.4).** New `paideia-as-crypto::curve::ed25519` module: `ed25519_public_from_secret(sk) -> [u8; 32]`, `ed25519_sign(sk, msg) -> [u8; 64]`, `ed25519_verify(pk, msg, sig) -> bool`. Also new `paideia-as-crypto::hash::sha512` (portable u64 message schedule, 80-round compression, one-shot + streaming — mirrors the shape of the SHA-256 code from #1338). The Ed25519 point representation is extended twisted-Edwards `(X, Y, Z, T)` with `T = X*Y/Z`; group law is Hisil/Wong/Carter/Dawson 2008 unified add (add-2008-hwcd-3) plus dedicated doubling. Scalar mult for secret scalars is constant-time double-and-add with a `Point::cswap` on every bit. **Decision surfaced:** the previous #1341 stall was on a SUPERCOP `ref10`-transcription of `sc_muladd` using signed 21-bit limbs — the tail-carry chain was too easy to get subtly wrong. This round replaces the whole scalar-arithmetic path with a bit-serial modular reduction over 512-bit intermediates in 8 u32 limbs: `O(512)` iterations with a single conditional subtract per bit — much slower per op (still ≪ 1 ms per `sc_muladd` on modern x86_64), but the code is small enough to audit against the definition of `L = 2^252 + 27742317777372353535851937790883648493` directly, and the four-limb compare + subtract are trivially constant-time. **Point decompression** similarly ditches the SUPERCOP `beta = u * v^3 * (u * v^7)^((p-5)/8)` sqrt template — the intermediate `v^3` / `v^7` factoring is error-prone — for the direct-form `w = u * v^-1`, `candidate = w^((p+3)/8)`, `if candidate^2 != w: candidate *= sqrt(-1)`. Same asymptotic cost (dominant is the 253-square exponentiation), simpler and less bug-prone. **New tests:** RFC 8032 §7.1 TEST 1 / TEST 2 / TEST 3 / TEST SHA(abc) all pass sign + verify byte-for-byte; negative-verify (mutated sig / mutated msg / mutated pk / S ≥ L all reject without panic); round-trip pin on a stable-shape secret. SHA-512 additionally: FIPS 180-4 §D.4 "abc", §D.5 two-block, empty-input pin, streaming-equivalence across chunk sizes, §D.6 one-million-'a' as `#[ignore]`. Unblocks TLS 1.3 raw-key server auth in `libpdx-net` M3.
- **Version:** `workspace.version` bumped 0.27.4 → 0.28.0 (minor: additive crypto surface — new `ed25519` module + new `hash::sha512` module — no source-level breakage).

## v0.27.4

### Test hygiene

- **Issue #1345 — boot snapshot `paideia_os_m3_four_file_text_byte_snapshot` panics when PaideiaOS is absent.** `find_paideia_os` in `paideia_os_m3_829_byte_snapshot.rs` was the last panic-on-missing holdout — its m5_835 / phase1_rebuild siblings already return `Option<PathBuf>` and skip cleanly with an `eprintln!`. In a fresh clone of paideia-as (not embedded as a submodule of paideia-os), no ancestor contains `src/kernel/boot/kernel_main.pdx`, so the panic hard-failed the boot suite. Fix: change `find_paideia_os` to return `Option<PathBuf>` and have the test skip with an `eprintln!` referencing #1345 when it returns `None`. Preserves diagnostic value when PaideiaOS *is* available (via `PAIDEIA_OS_PATH` env or via the canonical submodule layout).
- **Version:** `workspace.version` bumped 0.27.3 → 0.27.4 (patch: test-only fix).

## v0.27.3

### Test hygiene

- **Issue #1344 — SARIF snapshot needs insta refresh (version drift).** `crates/paideia-as-diagnostics/src/sarif.rs` embeds `env!("CARGO_PKG_VERSION")` in the SARIF tool-driver `version` / `semanticVersion` fields, so every workspace version bump broke the `sarif::snapshot_multi_diagnostic` snapshot cosmetically. Rather than accepting the drift once (which just resets the timer to the next bump), wrap the `assert_snapshot!` call in `insta::with_settings!` with a regex filter that normalizes the tool-driver `semanticVersion` + `version` pair to `"0.0.0-snap"`. The regex matches the two fields together as they appear in the tool-driver block only — the outer SARIF-schema `"version": "2.1.0"` is left alone. Snapshot re-captured once with the placeholder in place; future patch/minor bumps now pass without re-accepting.
- **Version:** `workspace.version` bumped 0.27.2 → 0.27.3 (patch: test-hygiene only; SARIF emitter source unchanged).

## v0.27.2

### Test hygiene

- **Issue #1343 — VT-d QI descriptor snapshot regression (p_dev_iotlb PASID mask).** The `vtd_qi_smoke_descriptor_fields_match_intel_vtd_spec` field-decode extracted PASID for descriptors #14/#15 (type-8 `p_dev_iotlb`) with a 20-bit mask (`0xFFFFF`), copy-pasted from the type-6 `p_iotlb` decode where PASID is at bits 32-51 and legitimately 20-bit. The fixture packs `p_dev_iotlb` as three consecutive 16-bit fields (PASID at 16-31, SID at 32-47, MIP at 48-63) — decoding PASID with 20 bits spilled SID's low nibble into the PASID value (`0xD` low nibble of `0xABCD` → PASID read as `0xD0200`). Descriptor #14 accidentally passed because its SID (`0x0100`) has a zero low nibble. Fix is test-only: narrow the PASID mask to `0xFFFF` for both `p_dev_iotlb` decode blocks and add a code comment noting the field-width difference from `p_iotlb`. Encoder output is unchanged — the three other `vtd_qi_smoke_*` tests (byte-exact rodata, descriptor count/size, type coverage) all passed already.
- **Version:** `workspace.version` bumped 0.27.1 → 0.27.2 (patch: test-only fix; encoder/fixture bytes unchanged).

## v0.27.1

### Test fixtures

- **Issue #1342 — M0305 mismatch in `ms_x64_5arg_call` fixture.** `tests/build-emit/ms_x64_5arg_call.pdx` declared `module MsX645ArgCall`, but M0305's PascalCase transform (`crates/paideia-as-elaborator/src/file_module.rs::expected_module_name`) splits the stem on `_`/`-` and can only uppercase a segment's first ASCII letter — the `5arg` segment starts with a digit so its `a` stays lowercase, yielding `MsX645argCall`. Same class of rename that landed today for the paideia-os `sched_wait.pdx` / `elevate_broker_dispatch.pdx` fixtures. Fix: rename the module identifier (fixture-side only — the five build_emit tests reference the file basename, not the module name).
- **Version:** `workspace.version` bumped 0.27.0 → 0.27.1 (patch: test-fixture-only fix).

## v0.27.0

### Crypto

- **Issue #1340 (R100-PREP-005c) — X25519 typed intrinsic (RFC 7748 §5).** New `paideia-as-crypto::curve` module with two submodules: `curve::field25519` (constant-time radix-2^51 arithmetic in `GF(2^255 - 19)` — `add`/`sub`/`mul`/`square`/`invert`/`cswap`/`mul_a24`/`from_bytes`/`to_bytes`, all touching every limb regardless of secret data) and `curve::x25519` (`x25519_scalarmult(scalar, point)` and `x25519_public_from_secret(secret)`). The field code is deliberately factored out because Ed25519 (#1341) shares the same prime `p = 2^255 - 19` — the Montgomery-ladder and twisted-Edwards forms disagree only on the curve group law, not the underlying field. Scalar clamping (RFC 7748 §5: `k[0] &= 248; k[31] &= 127; k[31] |= 64;`) and u-coordinate top-bit masking (RFC 7748 §5 `decodeUCoordinate`) both live inside `x25519_scalarmult`. **Decision surfaced:** used `a24 = (A - 2) / 4 = 121665` from RFC 7748 §5 verbatim, not the `121666` value used in some non-RFC formulations (dalek's `A_PLUS_2_DIVIDED_BY_4` is misnamed — its value is 121665 too; the initial 121666 attempt failed all RFC vectors and pinned the bug in the first CI run). Field inversion uses the standard 254-square + 11-multiply addition chain over `p - 2` (Bernstein `curve25519-donna` notes). Zero-dep. **New tests:** RFC 7748 §5.2 first two published vectors, iteration test after 1 iter (`422c8e7a…3079`), iteration test after 1000 iters (`684cf59b…2c51`), 1M-iter test as `#[ignore]` (CI-time-prohibitive, run with `--ignored`); RFC 7748 §6.1 Diffie-Hellman worked example (Alice+Bob keys and shared secret); field-arithmetic property tests (`(a+b)-b = a`, `a * a^-1 = 1`, `cswap` under 0 vs 1, byte-round-trip with the top-bit mask honoured, `mul_a24` matches `mul(a, 121665)`).
- **Version:** `workspace.version` bumped 0.26.0 → 0.27.0 (minor: additive crypto surface, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` unchanged.

## v0.26.0

### Crypto

- **Issue #1339 (R100-PREP-005b) — HMAC-SHA256 + HKDF-Extract/Expand (RFC 2104 / FIPS 198-1 / RFC 5869).** New `paideia-as-crypto::kdf::hkdf` module: `hmac_sha256(key, msg)`, `hkdf_extract(salt, ikm)`, and `hkdf_expand(prk, info, out)`. HMAC follows the two-pass `H((K' ⊕ opad) ‖ H((K' ⊕ ipad) ‖ msg))` construction with `K'` derived per RFC 2104 §2 (zero-pad if `len(K) ≤ 64`, else hash-then-zero-pad). HKDF-Extract routes through HMAC-SHA256 with the RFC 5869 §2.2 empty-salt equivalence (empty salt ≡ 32 zero bytes) handled explicitly. HKDF-Expand iterates `T(i) = HMAC(PRK, T(i-1) ‖ info ‖ [i])` and enforces the RFC 5869 §2.3 `L ≤ 255 * HashLen` upper bound with a typed `HkdfExpandError::OutputTooLong` error. Zero-dep, built on the `Sha256Ctx` from #1338. Unblocks TLS 1.3's key schedule in `libpdx-net` M3. **New tests:** RFC 4231 HMAC-SHA-256 vectors §4.2 (case 1), §4.3 (case 2), §4.4 (case 3), §4.5 (case 4), §4.7 (case 6 — long-key hashed-key path), §4.8 (case 7 — long-key + long-data); RFC 5869 HKDF-SHA-256 vectors §A.1, §A.2 (82-byte OKM, all fields non-empty), §A.3 (empty salt/info); boundary tests for the `L = 255*32` max-length success and `L = 255*32 + 1` rejection; RFC 5869 §2.2 equivalence pin (empty salt vs 32-zero salt).
- **Version:** `workspace.version` bumped 0.25.0 → 0.26.0 (minor: additive crypto surface, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` unchanged.

## v0.25.0

### Crypto

- **Issue #1338 (R100-PREP-005a) — SHA-256 typed intrinsic (FIPS 180-4 §6.2).** New `paideia-as-crypto::hash::sha256` module: one-shot [`sha256`](crates/paideia-as-crypto/src/hash/sha256.rs) and streaming [`Sha256Ctx`] (`new` / `update` / `finalize`) built from a portable u32 message schedule + 64-round compression, entirely branch-free on secret data. The round constants K (FIPS 180-4 §4.2.2) and initial hash H(0) (§5.3.3) are compile-time constants; padding follows §5.1.1 (append 0x80, zero-pad, 64-bit big-endian bit length). No external dependency, matching the crate's zero-dep posture (ChaCha20-Poly1305 in `aead::` and Argon2id in `kdf::` follow the same pattern). Foundational primitive — unblocks HMAC-SHA256 / HKDF (#1339) and Ed25519 (#1341, which additionally needs SHA-512). **Deferred:** SHA-NI hardware acceleration lands as a follow-up once we're on real hardware; the portable u32 core stays as the fallback and the trait shape does not change. **New tests:** FIPS 180-4 §D.1 "abc", §D.2 448-bit two-block, §D.3 one-million-'a's (streamed with an odd 997-byte chunk to prove non-block-aligned boundaries), empty-input pin, streaming-equivalence across chunk sizes 1/32/55..65/128/199/200, padding-boundary distinctness across 55/56/57/63/64/65-byte inputs, and the widely-cited "quick brown fox" pair (avalanche smoke).
- **Version:** `workspace.version` bumped 0.24.1 → 0.25.0 (minor: additive crypto surface, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` unchanged — no consumer has a hard dependency on this intrinsic yet.

## v0.24.1

### Lexer / Parser / AST

- **Issue #1337 — regular string literals accept the full `\xNN` (0x00..=0xFF) byte range.** The lexer's `scan_string` already treated `\xFF` as a valid escape, but the downstream extractor (`process_string_escape` in `crates/paideia-as-lexer/src/scan_string.rs`) rejected any hex escape with `byte_val > 127` as "hex escape out of ASCII range in string". The parser turned that extractor error into an E0004 diagnostic whose *catalog brief* is "unterminated string literal" — so `pub let case7_rec : [u8; 32] = "PDXARGV\0\xFF\xFF…"` (libpdx-argv `tests/parse_schema_record.pdx:270`) surfaced as an unterminated-string error even though the source was well-formed. **What lands:** `extract_string_content` and its helpers (`extract_regular_string_content`, `extract_raw_string_content`, `process_string_escape_into`) now return `Vec<u8>` and preserve every `\xNN` byte literally instead of routing through a `char`. `ExprData::StringLiteral(String)` becomes `ExprData::StringLiteral(Vec<u8>)` so byte-array (`[u8; N]`) initializers written as regular string literals round-trip byte-exactly (previously a high-byte `\xNN` would have been re-encoded as a two-byte UTF-8 sequence — wrong for byte arrays). Callers that need valid UTF-8 (the `@guid`/`@include_str`/`@include_bytes` embed parsers in `parse_primary/embed.rs`) now decode via `String::from_utf8` and emit their existing P0278/P0279 diagnostic on non-UTF-8 payloads. The emit path (`cmd_build.rs`'s AST→IR `literal_bytes` walk) drops the redundant `s.as_bytes().to_vec()` in favour of `bytes.clone()`. Unblocks libpdx-argv ENH-002 regression tests (case7 — `flag_count = 0xFFFFFFFFFFFFFFFF` bit-63-set schema record). **New tests:** `string_high_byte_hex_escape_xff`, `byte_string_full_xff_range`, `extract_byte_string_full_xff_range` in `scan_string::tests` — pin the lexer regression and confirm the extractor now round-trips `\x00..\xFF` cleanly for both regular and byte strings.
- **Version:** `workspace.version` bumped 0.24.0 → 0.24.1 (patch: bug fix, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` unchanged.

## v0.24.0

### Encoder / Elaborator / IR

- **Issue #1333 (R89-XREPO.PAS-001) — scalar f32/f64 arithmetic codegen substrate (register-register only).** `Type::Float(u16)` was already a first-class `paideia-as-types` variant with real `layout.rs`/`unify.rs` support (not merely a display-string token as an earlier scoping-doc grep suggested — that grep only found the two diagnostic-message call sites in `check_expr.rs`/`check_fn_ptr_sig.rs`); the actual gap was purely in the encoder, which had zero scalar-SSE mnemonics. **What lands:** a new `RegId` band 53–68 for XMM0–XMM15 (`crates/paideia-as-runtime/src/instruction.rs`), kept disjoint from the pre-existing YMM band (37–52, #1004) because XMM selects the legacy-SSE non-VEX encoder path rather than VEX; 20 new `Mnemonic` variants — `MovSd`/`MovSs`, `AddSd`/`AddSs`, `SubSd`/`SubSs`, `MulSd`/`MulSs`, `DivSd`/`DivSs`, `Sqrtsd`/`Sqrtss`, `Ucomisd`/`Ucomiss`, `Comisd`/`Comiss`, `Cvtsi2sd`/`Cvtsi2ss`, `Cvttsd2si`/`Cvttss2si`, `MovdBitcast{to_xmm}`/`MovqBitcast{to_xmm}` — encoded in a new `crates/paideia-as-encoder/src/encode_sse.rs` (mirrors the per-family-file convention `encode_vex.rs` established for AVX2), wired into `encode_instruction.rs`'s dispatch and both of `Mnemonic`'s exhaustive `arity()`/`estimated_size()` matches. `MNEMONIC_TABLE` (`unsafe_walker.rs`) gets the string spellings — `movd`/`movq` get `_ld`/`_st` suffixes (mirroring the `vmovdqu_ld`/`vmovdqu_st` precedent) since bitcast direction can't be inferred from the mnemonic alone — and `unsafe_walker/register.rs` gets `xmm0`–`xmm15` name→`RegId` parsing. ABI: `paideia-as-ir::abi` gains `ArgClass::Float`, `XMM_ARG_REGS` (XMM0–XMM7), `XMM_RET`, and `map_args`/`map_return` now track independent Integer/Float register counters per SysV AMD64 ABI §3.2.3 (a mixed `f(i64, f64, i64)` call correctly maps to `RDI, XMM0, RSI`, not `RDI, XMM0, RDX`); MS x64 gets the simpler unified-index model as a documented follow-up. Effect/capability: no new effect introduced — raw-asm SIMD mnemonics (`vpxor`, `vmovdqu`, #1004) already ship under the same generic `unsafe`-block gating as GP-register mnemonics, with no dedicated per-instruction-family effect; inventing one for SSE would break that convention. **Deferred (see issue #1333 for follow-up):** memory-operand scalar-float forms (`movsd xmm, [mem]` spill/reload — every mnemonic here is register-register only); `maxss`/`minss`/`roundss` family (explicitly optional in the issue); the full compiler-backend wiring — parser/typer float-literal inference, an xmm register-allocator pool, and `emit_walker.rs`/`lower.rs` branching on `Type::Float` to pick these mnemonics for `let x: f64 = ...; y = x * 2.0` source. That last piece is the actual remaining gap for source-level float arithmetic; this release ships the encoder + ABI substrate it will lower onto. IR-level note: this compiler already models arithmetic generically via operator-string dispatch (`operators.rs`'s `KNOWN_OPERATORS`/`BINARY_OPERATORS`) plus the operand's `Type`, not per-op-per-type `IrKind` variants — adding a parallel `FloatBinOp`/`FloatCmp` IR enum as originally scoped would have duplicated that mechanism rather than extended it, so no new IR node kind was added; the missing piece is the `Type::Float` branch in codegen, tracked under the deferred backend-wiring item above. **New tests:** 24 in `crates/paideia-as-encoder/tests/simd/scalar_float.rs` (byte-exact for every mnemonic + operand-shape rejection + 2 iced-x86 round-trips), 3 `xmm_id_from_regid`/`encode_xmm_xmm`/`encode_cvtsi2s` unit tests in `encode_sse.rs`, 6 `resolve_mnemonic_*`/register-band tests in `unsafe_walker.rs`, 7 `ArgClass::Float` ABI-mapping tests in `abi.rs`.
- **Issue #1334 (R89-XREPO.PAS-002) — version/CHANGELOG discipline for the scalar-float encoder substrate.** This entry; `workspace.version` bumped 0.23.0 → 0.24.0 (minor: additive encoder/ABI surface, no source-level breakage — no existing `.pdx` source references XMM registers or these mnemonics). `find-paideia-as.sh` `MIN_VERSION` is unchanged.

## v0.23.0

### Elaborator / Crypto

- **Issue #1330 (R64v2.PAS-001) — `mldsa65_sign` typed intrinsic for ML-DSA-65 in-`.pdx` signing.** New `MlDsa65::sign(seed_ptr, msg_ptr, msg_len, sig_out_ptr) -> i64` trait call (`crates/paideia-stdlib/pdx/mldsa.pdx`) routes through a new `stdlib_lowering::mldsaops` recipe (mirrors #1305's `cryptoops`) to an extern-C thunk, `mldsa65_sign_runtime_entry`, in a new `paideia-pq-sign::ffi` module. Calling convention: caller allocates a 3309-byte (`MLDSA65_SIG_LEN`) output buffer (RCX) and the thunk writes the encoded signature into it, returning a status code in RAX — chosen over an sret record-return convention since the encoder does not yet support one (same rationale as `cpuidops`'s deferred `cpuid_leaf` record). `paideia-pq-sign`'s crate-level `#![forbid(unsafe_code)]` is downgraded to `#![deny(unsafe_code)]` so the new `ffi` module (the only module touching raw pointers) can locally opt back in, mirroring `paideia-as-crypto::ffi`. Effect/capability row `!{crypto, mem} @{paideia.crypto}` reuses the capability `Argon2id`/`ChaCha20Poly1305` already declare. **New tests:** 2 recipe-shape unit tests in `mldsaops::tests`; 5 FFI-level tests in `paideia_pq_sign::ffi::tests` (sign→verify round-trip, cross-check against the direct `Signer::sign` call, null-seed / null-output rejection, empty-message-with-null-pointer handling).
- **Issue #1331 (R64v2.PAS-002) — version/CHANGELOG discipline for the `mldsa65_sign` intrinsic.** This entry; `workspace.version` bumped 0.22.0 → 0.23.0 (minor: additive stdlib intrinsic, no source-level breakage). `find-paideia-as.sh` `MIN_VERSION` is unchanged — no consumer has a hard dependency on this intrinsic yet (libpdx-volume#7 is a future consumer; that repo is skeleton-only).

## v0.22.0

### Elaborator / Parser / Encoder

- **Issue #1326 (paideia-os R51.M2 `nvme_ns_dual_kind_mint` unblock)** — SysV lambdas may now take more than 6 arguments. **Why:** paideia-as capped lambda arity at 6 primitive `u64` params (P0276 at the parser, T0521 at SysV call sites) even though neither the AST (`ExprData::Lambda.params: Vec<NodeId>`) nor the type/effect system encoded any such bound — the cap was a codegen gap, not a language-surface restriction. It blocked paideia-os R51.M2's `nvme_ns_dual_kind_mint` (9 args), forcing a struct-pointer-packing workaround (`cb6291e`) that this release lets paideia-os revert as a follow-up. Design record: `design/compiler/lambda-arity-stack-spill.md`. **What lands, across six phases:**
  1. **Parser** (`b631012`) — deletes the `params.len() > 6` guard in `parse_lambda_fn`; params of any count now flow to codegen. P0276 catalog entry rewritten to "reserved" wording rather than retired, so old diagnostic references still resolve.
  2. **Caller-side stack-spill** (`d71b723`) — `emit_call.rs` mirrors the MS x64 #1277 caller pattern for SysV: args 6+ marshal to `[rsp + 8*(i-6)]` ahead of `CALL` (Literal / Var / EnumCons / module-level `Object`-const dispatch), with `sysv_stack_arg_bytes + sysv_stack_arg_pad` composing additively with the pre-existing `#1195` bridge-parity pad to keep every `sub rsp` / `add rsp` pair 16-byte-aligned at the `CALL`. The old T0521 "max 6 arguments" rejection is gone.
  3. **Callee-side stack intake** (`887b95d`) — new `BindingHome::StackSlot(i32)` (`local_binding_table.rs`) and `resolve_var_operands` arm lower a stack-passed param to `[rbp + 16 + 8*(i-6)]`, anchored on the frame-pointer prologue every non-`@no_frame`, non-unsafe-bodied lambda already emits. New diagnostic **B1708** (error): a lambda whose body never emits that prologue — `@no_frame` *or* an `unsafe { ... }` body — cannot accept more than 6 params, since there is no `rbp` to read them back through.
  4. **Encoder verification** (`967024a`) — a 23-arg (17 stack-arg) golden-byte + iced-x86 round-trip fixture confirms the disp8→disp32 boundary at `[rsp/rbp + 128]` encodes correctly; no encoder production changes needed (SIB-relative `mov` already handles arbitrary displacement).
  5. **Scratch-materialisation coverage** (`39b3e93`) — regression tests for module-level `Object`-const (RIP-relative load) and nullary `EnumCons` (variant-index immediate) arguments at stack positions 7+, plus a paideia→`@abi("sysv")` bridge fixture proving `sysv_stack_arg_bytes+pad` composes correctly with the bridge-parity pad.
  6. **Test corpus + docs + version (this release)** — cross-module registration fixture (`sysv_x64_7arg_cross_module_call`, two independently-built modules) proving arg count plays no role in symbol identity; an unsafe-bodied (as opposed to `@no_frame`) B1708 regression at the 7-arg boundary (`sysv_x64_7arg_unsafe_body_b1708`); and a smoke fixture using the real `nvme_ns_dual_kind_mint` field names (`ns_slot, blk_slot, parent_slot, ns_rights, blk_rights, nsid, lba_size, block_count, parent_ctrl_row`) rather than placeholder `a..i` (`sysv_x64_nvme_ns_dual_kind_mint_shape`). `design/toolchain/calling-convention.md` §2.3.1 cross-links the new design doc from the System V bridge section. SARIF catalog snapshot regenerated for the version bump (mechanical, same pattern as the v0.21.0 bump).
  **The ≤6-arg fast path is byte-identical:** every new code path is gated on `arg_count > 6` (caller) / `idx >= 6` (callee); `sysv_stack_arg_count == 0` collapses `sysv_bump` back to exactly what v0.21.0 emitted.
  **Verified:** 6 new tests this phase (440 total across the `#1326` corpus, phases 2–6); `paideia-as` `build_emit` suite 426 passed / 12 failed (12 pre-existing, identical set confirmed via `git stash` against `39b3e93`); `paideia-as-elaborator` lib 984 passed / 1 failed (pre-existing, same test as phases 3–5); `paideia-as-elaborator`'s `codegen` integration test binary fails to *compile* independently of this work (`emit_call_sysvregs.rs` missing the `extern_target` field added by #1305 in v0.21.0 — confirmed pre-existing via `git stash`, out of scope for #1326).
  **Version bumped 0.21.0 → 0.22.0** (minor): additive language capability, no source-level breakage, no ABI change to ≤6-param lambdas.
  **Follow-up (paideia-os, not part of this release):** revert `nvme_ns_dual_kind_mint` to its original 9-arg signature and audit for other struct-pointer-packing workarounds of the arity cap.

## v0.21.0

### Elaborator

- **Issue #1305 (v0.33-004; unblocks paideia-os R48 user management)** — `stdlib_lowering` recipes for `Argon2id::derive` and `ChaCha20Poly1305::seal` / `open`. **Why:** the traits landed in `paideia-as-crypto` at #1302 (Argon2id, RFC 9106) and #1303 (ChaCha20-Poly1305, RFC 8439) but nothing routed `.pdx` call sites through them; `design/user/model.md` §2.1 passphrase unlock and §9.2 sealed-`user_sk` cannot begin until a `.pdx` caller can reach these primitives. **What lands:** three orthogonal pieces. (1) `LoweringRecipe` gains an `extern_target: Option<String>` field (`crates/paideia-as-elaborator/src/stdlib_lowering/mod.rs`); when `Some(sym)`, `emit_call_args_and_call` splices the (usually empty) recipe body, rewrites the CALL destination to `sym`, and falls through to the normal CALL / scratch-pop / postlude path so caller-save preservation is unchanged. Every pre-existing recipe gains `extern_target: None`; a new unit test (`preexisting_sysvregs_recipes_have_no_extern_target`) pins that invariant across `MsrOps::rdmsr`, `CpuidOps::cpuid_leaf_ad` and `ChecksumOps::ipv4_checksum` — a future refactor that flips one to `Some(_)` would silently emit an unresolved CALL, and the pin catches it. (2) A new family submodule `stdlib_lowering::cryptoops` dispatches `Argon2id::derive` → `paideia_crypto_argon2id_derive`, `ChaCha20Poly1305::seal` → `paideia_crypto_chacha20_poly1305_seal`, `ChaCha20Poly1305::open` → `paideia_crypto_chacha20_poly1305_open` — trait names on the source side match the Rust type names so a reader tracing a call from `.pdx` to Rust never has to memorise a translation table. (3) A new C-ABI shim module `paideia-as-crypto::ffi` exposes those three symbols under `#[unsafe(no_mangle)] pub unsafe extern "C" fn` with `#[repr(C)]` parameter bundles (`Argon2idParamsC`, `AeadParamsC`) — flattened from the trait's GAT-lifetime `Params<'a>` to plain pointer + length pairs so `.pdx` code can populate them by hand. Return-code contract (0 OK, -1 InvalidParam, -2 InvalidLength, -3 AuthenticationFailed, -4 Primitive, -5 BufferTooSmall) is shared across all three thunks. **`#[deny(unsafe_code)]` scope preserved:** the crate-level deny stays; `ffi/mod.rs` opts in via `#![allow(unsafe_code)]` at the module level (the only module that touches raw pointers). **New tests:** 5 recipe-shape assertions in `stdlib_lowering::tests` (`argon2id_derive_recipe_targets_ffi_thunk`, `chacha20_poly1305_seal_recipe_targets_ffi_thunk`, `chacha20_poly1305_open_recipe_targets_ffi_thunk`, `unknown_argon2id_method_returns_none`, `unknown_chacha20_poly1305_method_returns_none`); the existing-recipe pin above; 7 FFI-level vector tests in `paideia_as_crypto::ffi::tests` that re-run the RFC 9106 §5.3 Argon2id vector and the RFC 8439 §2.8.2 ChaCha20-Poly1305 vector through the extern thunks (byte-exact against the same tag / ciphertext constants the trait tests pin) plus AEAD tag-mismatch, undersized-output and undersized-sealed error-code checks. **Not in this landing:** a `.pdx` end-to-end fixture linking against `paideia-as-crypto` at build time — the CLI linker path for extern-C rlibs is R49+ tooling work, and the FFI vector tests already prove the C thunks reproduce the RFC bytes. **New `.pdx` file:** `crates/paideia-stdlib/pdx/crypto.pdx` declares the two source-visible traits so consumers have a canonical spelling and register / return-code contract.

- **Issue #1311 (paideia-os R30.M2 #1054/#1055 unblock)** — `not r64` is reachable from `.pdx` source. **Why:** the same shape as #1295 — every layer below the source-level name already existed. `Mnemonic::Not` is defined at `crates/paideia-as-runtime/src/instruction.rs:201` and documented as emitting `not r64` (REX.W F7 /2); `encode_not` lives at `crates/paideia-as-encoder/src/encode_instruction.rs:727`; the dispatch arm `Mnemonic::Not => encode_not(inst, buf)` is at line 373; and two encoder unit tests (`encode_not_rax_emits_48_f7_d0`, `encode_not_rax_round_trips_through_iced_x86`) assert the bytes. What did not exist was the `("not", Mnemonic::Not)` row in `MNEMONIC_TABLE` (`crates/paideia-as-elaborator/src/unsafe_walker.rs`), so the elaborator rejected the instruction with U1605 "unknown mnemonic: not" and a fully-encoded instruction was unwritable. The adjacent `("bswap", Mnemonic::Bswap)` row is present, which is what makes this an omission rather than a decision — `Not` and `Bswap` sit next to each other in the enum. **Surfaced by:** paideia-os R30.M2 (#1054/#1055), the AML evaluator's arithmetic operators. ACPI 6.5 §19.6 defines `Not`, `Nand` and `Nor`, all three a one's complement of a 64-bit value; the workarounds are an all-ones mask register plus `xor` (an extra register and an extra instruction on the hot path of three operators) or `neg` + `sub 1`, and `Mnemonic::Neg` does not exist either. **What lands:** the one table row. No encoder, IR or schema change. **New test:** `crates/paideia-as/tests/milestone/pa_r30_1311_not_r64.rs` builds `tests/data/pa_r30_1311_not_r64.pdx` through the real CLI and asserts the emitted `.text` contains `48 F7 D0` (`not rax`), `48 F7 D1` (`not rcx` — different r/m, so a mis-set `/2` opcode extension cannot hide behind the rax case) and `49 F7 D4` (`not r12` — the REX.B path). The test deliberately starts from **source**, not from a hand-built `Instruction`: the pre-existing encoder tests did the latter and passed throughout the entire period the bug existed, which is exactly the coverage gap that let a table row go missing. **Verified:** workspace regression clean — 5405 passed, and the 4 failures (`paideia_os_m3_four_file_text_byte_snapshot` plus three `typed_encoder_diagnostics` cases) are all present on `c036289` with this change stashed.

- **Issue #1308 (p0 — silent memory corruption in shipping paideia-os code)** — `[v; N]` repeat-array literals now allocate `N * sizeof(elem)` bytes. **Why:** `crates/paideia-as-elaborator/src/lower/array_repeat.rs::extract_repeat_count` was a stub that unconditionally returned `None`, so `expand_array_repeat` took its "count is not a literal" fallback and emitted a **single** element child for every `[v; N]`. The declared type `[T; N]` was still honoured by the type system, so the front end reported the full array while the storage allocator reserved one element, with no diagnostic anywhere on the path — the promised P0211 was referenced in three comments and emitted by nobody. Two symbols in the shipping paideia-os kernel image were affected: `runqueue : [u64; 2]` (`src/kernel/core/sched/runqueue.pdx`) and `_loader_seed_empty_sidecar : [u64; 2]` (`src/kernel/core/loader/seed_caps.pdx`), both linking at 8 bytes instead of 16 per `readelf -sW`. Every write to index 1 landed in whichever symbol the linker placed next; that this had not yet crashed was luck, not safety. **What lands:** `extract_repeat_count` resolves the count by reading the literal's source text back out of the `SourceMap` — integer literals are stored in the AST as bare `Placeholder` nodes carrying only a span, so the value is not otherwise recoverable during lowering (same technique as `unsafe_walker::immediate::extract_integer_from_span` and `cmd_build::layout`). Accepts decimal / `0x` / `0o` / `0b`, `_` digit separators and integer type suffixes. `expand_array_repeat` gains `source_map`, `sink` and `span` parameters and now returns `count` copies of the element node; the second lowering pass maps each occurrence through `ast_to_ir` to the same IR node, which is exactly repeat-literal semantics (one shared element value, N slots). **Failure is loud, not lossy:** a non-constant count, a zero count, or a count above `MAX_REPEAT_COUNT` (1 << 20 elements — an OOM guard, since expansion materialises N structural children) emits the new **P0211** and returns *no* children, so the data pass cannot emit an under-allocated symbol and the build fails. Returning empty rather than one element is deliberate: a one-element fallback is the exact defect being removed. **New diagnostic:** `P0211` "Array repeat count must be a constant" in `crates/paideia-as-diagnostics/catalog.toml`. **New tests:** 6 unit tests in `array_repeat::tests` (base/separator/suffix parsing, N=512 expansion, N=2 not special-cased, and P0211 for non-constant / zero / oversized counts); 2 existing `lower::tests` rewritten from the old buggy contract — `lower_array_repeat_with_non_literal_count` now asserts 0 children + P0211, `lower_array_repeat_nested_structs` now uses a real literal count and asserts the `RecordCons` element is replicated 3×; 1 new `lower_array_repeat_with_literal_count_expands_to_n_children`. Byte-exact integration tests in `crates/paideia-as/tests/build_emit/array_storage_arity.rs`: `[u64; 2] = [0; 2]` → symbol size 16 with both qwords zero; `[u64; 512] = [0; 512]` → 4096 zero bytes (catches small-N special-casing); `[u32; 4] = [7; 4]` → 16 bytes of `07 00 00 00` (proves the repeated *value* and the per-element width are both honoured, not just the count).

### Build / data emission

- **Issue #1309 (p0 — second, distinct silent under-allocation path)** — module-level array-literal storage is now reconciled against the declared `[T; N]` arity. **Why:** found while fixing #1308, and the root cause of the `_frame_meta` anomaly flagged there as "separate but adjacent". The ArrayLit branch of the data pass in `crates/paideia-as/src/cmd_build.rs` packs one element per child that is an `IrKind::Literal` with a resolvable value, then emits whatever it accumulated — it never compared that against the declared arity. Two silent failure modes fell out: (1) a short initialiser list, e.g. paideia-os `_frame_meta : [u64; 1024]` whose literal was written with 992 elements (62 rows of 16 instead of 64) and linked at 7936 bytes, leaving indices 992..1023 aliasing the next symbol; (2) an element that is not an encodable constant — a named binding, an arithmetic expression, a negative literal (which parses as `ExprPrefix`, not `ExprLiteral`) — falling through both `if`s with no byte emitted and no diagnostic, so `[u64; 4] = [1, 2, k, 4]` produced a 24-byte symbol. **What lands:** after packing, the emitted element count is compared against the declared arity (`declared_array_len_from_type`, already present for the StringLiteral path) or, absent an annotation, against the number of elements actually written. A mismatch emits the new **T0576** and the symbol is *not* pushed into `data_entries`, so any build that survives this pass has byte-exact array storage. The two messages distinguish the cases: "N elements but the declared type is [_; M]" vs "N elements but only K could be encoded as constants". **New diagnostic:** `T0576` "Array initialiser arity mismatch". **New tests:** `short_array_initialiser_is_rejected_with_t0576` (`[u64; 4] = [1, 2, 3]`) and `unencodable_array_element_is_rejected_with_t0576` (`[u64; 4] = [1, 2, k, 4]`) in `crates/paideia-as/tests/build_emit/array_storage_arity.rs`. The correct-arity cases in the same file pin that a well-formed `[u64; N]` still emits `N * 8` bytes unchanged. **Scope:** the guard requires that this branch actually claimed the array — it fires only when at least one element encoded. An array in which *nothing* encodes is not a partially-emitted symbol but a shape this branch does not own: paideia-os `_klog_files : [u64; 205] = [(rip + name_file_0), ...]` is an array of symbol-address relocations, produces no data entry, and is absent from the linked kernel image entirely. That gap is real but materially different — a reference to a missing symbol is a loud undefined-symbol link error, not a silent short read — and is tracked separately as **#1310** rather than reported here as an arity mismatch, which would be a misleading message for an unimplemented element shape. **Cross-repo:** paideia-os `_frame_meta` is a genuine source error — the literal really is 32 elements short — and is repaired on the paideia-os side against this compiler. **Design doc:** `design/toolchain/array-storage-allocation.md` records the invariant, both allocation paths, and the rationale for each choice (empty-not-single fallback, `MAX_REPEAT_COUNT`, reject-not-pad, and the #1310 scope boundary).

### Diagnostics

- **SARIF catalog snapshot refreshed.** `integration__sarif__snapshot_multi_diagnostic` enumerates the full diagnostic catalog including the tool's `version` / `semanticVersion` fields, and was left stale at `0.20.1` by the v0.21.0 version bump in c768935 — it was already failing on `origin/main` before this landing, independently of the array work (verified by `git stash`). Regenerated so it carries the correct `0.21.0` version alongside the new `P0211` and `T0576` entries; without the refresh the two new catalog entries would have had no test coverage at all. Net effect on the suite is one *fewer* failure, not one more.

- **Issue #1307 (paideia-os R29.M2-002 #1024 unblock)** — Effect-row → cap-set coupling walker. **Why:** `next-wave-softarch.md` §3 R29 structural witness: every driver process' effect row is checked at link time; a driver claiming `!{mmio_read}` in its effect row without holding `MmioMemCap` (spelled `paideia.mmio` in source) must fail elaboration. Prior to this landing `paideia-as build` silently accepted `let f : (u32) -> u64 !{Mmio} @{} = ...` with no diagnostic — the C1300 cap-inference path exists but is driven by injection tables populated only by tests, never by AST-level function signatures. **What lands:** three components. (1) `crates/paideia-as-effects/src/effect_cap_binding.rs` — a static registry `BINDINGS: &[EffectCapBinding]` mapping root effect names to the built-in cap they require: `RawMem` → `paideia.raw_mem`; `Mmio` / `MmioRead` / `MmioWrite` / `mmio_read` / `mmio_write` → `paideia.mmio`. Non-root effects (`Io`, `Net`, …) are intentionally absent — those are user-handled via `with handle E` blocks, so the coupling constraint applies at the handler-installation site rather than at every caller. Exposes `required_cap_for_effect(name) -> Option<&'static str>` and `effects_requiring_cap(cap) -> impl Iterator`. (2) `crates/paideia-as-elaborator/src/effect_cap_coupling.rs` — an AST-level walker (`check_effect_cap_coupling`) that recurses `Module → Structure → Let`, extracts the effect-row + cap-set idents of every function-shaped type annotation, and for each effect with a required cap verifies the cap is present in `@{...}`. Emits `C1301` per (function, missing cap) pair, deduplicated. Dotted cap paths (`paideia.mmio`) are recovered from the source text of the `@{...}` span rather than the parser's split-by-dot Ident nodes — this avoids extending the AST for the R29 landing. (3) `crates/paideia-as-elaborator/src/cap_infer.rs` gains `pub const C_EFFECT_REQUIRES_CAP: u16 = 1301` alongside the existing `C_MISSING_CAP: u16 = 1300`. **Wired into cmd_build:** `crates/paideia-as/src/cmd_build.rs` invokes the walker after `parse_source_file`, gated on `!parse_errored && !lex_errored` (same gate as `validate_file_module_mapping` — a broken tree yields cascade noise). Failing diagnostics push into the main sink; `paideia-as build` exits 1 as with any error diagnostic. **New tests:** 8 in `effect_cap_binding::tests` (mapping correctness, unique-keys invariant, non-root effect exclusion); 9 in `effect_cap_coupling::tests` (accept: matching cap, empty row, unknown effect silent, over-declaration; reject: `Mmio`+`@{}`, `mmio_read`+`@{}`, `RawMem`+`@{}`, dedup of two-effect same-cap case); 2 in `tests/effects-corpus/tests/runner.rs` (`effect_cap_coupling_reject_fixture_emits_c1301`, `effect_cap_coupling_accept_fixture_emits_no_codes`) that exercise the CLI end-to-end via `paideia-as build --emit placeholder`. Corpus fixtures land at `tests/effects-corpus/corpus/reject/r_mmio_effect_without_cap.pdx` (+ `.expect` naming C1301) and `tests/effects-corpus/corpus/accept/effect_cap_pair_satisfied.pdx`. The effects-corpus stderr parser (`parse_codes_from_stderr`) now recognizes `C` prefix in addition to `F` / `T`. **Verified:** paideia-as-elaborator lib 958/958 green; paideia-as-effects 2 + 8 green; paideia-effects-corpus 3/3 green (with one pre-existing ignored aspirational reject-corpus test); full workspace regression clean modulo the 1 pre-existing `paideia_os_m3_four_file_text_byte_snapshot` failure noted in prior CHANGELOG entries (paideia-os kernel evolved beyond the snapshot; unrelated to this change). All 8 example fixtures under `examples/` that use `!{RawMem} @{paideia.raw_mem}` continue to elaborate without spurious C1301. **Cross-repo:** paideia-os#1024 (R29.M2-002 elaborator witness) consumes this at the same HEAD via a submodule bump. **Version bumped 0.20.1 → 0.21.0** — this is the first source-driven cap-enforcement landing (structural, not injection-table-driven), so the minor bump reflects the new externally-visible surface.

## v0.20.1

### Encoder

- **Issue #1295-b (paideia-os R21.M2 #832 unblock)** — RIP-relative memory operands for `vmovdqu` (both load and store forms). **Why:** the v0.18 #1004 encoder wired `Operand::MemSib { base, index: None, scale: X1, disp }` for the base-register-plus-disp memory form (e.g. `vmovdqu ymm0, [rax + 8]`), but every real paideia-os SIMD consumer references .rodata / .bss patterns via labels — the `[rip + label]` idiom lowers to `Operand::MemRipRelSym { name, addend }`, which the encoder rejected with `EncodeError::OperandShape`. Surfaced immediately by paideia-os#832's YMM-preservation fixture (`vmovdqu_ld ymm0, [rip + _ymm_pattern_a]` — the natural spelling for seeding YMM0 from a .rodata pattern). **What lands:** two new helpers in `crates/paideia-as-encoder/src/encode_vex.rs` — `encode_vmovdqu_ymm_riprel(buf, dst_id, disp) -> usize` and `encode_vmovdqu_riprel_ymm(buf, disp, src_id) -> usize` — each emits the VEX (2- or 3-byte, chosen by dst/src high-bit), opcode 6F / 7F, ModR/M `0x05 | ((ymm_id & 7) << 3)` (mod=00, rm=101 for RIP-rel), and disp32 placeholder; returns the disp32's absolute byte offset for the caller to translate to instruction-local and attach a `RelocKind::PcRel32` reloc. Four new match arms in `encode_vmovdqu` (`crates/paideia-as-encoder/src/encode_instruction.rs`) dispatch on `MemRipRelSym` (with symbol → PcRel32 reloc) and `MemRipRel` (compile-time disp → direct write) for both load and store forms. Follows the byte_offset instruction-local convention already established by the mov/lea RIP-rel arms (#1143) — capture `start = buf.bytes.len()` before the encoder call, compute `disp_abs - start` for `RelocSite.byte_offset`. **Verified:** paideia-os#832 fixture (`tests/kernel/cpu/ymm_preserve.pdx`) compiles, links, boots under `qemu -cpu max` and emits both `YMM PRESERVE A OK` / `YMM PRESERVE B OK` fingerprints — round-trips YMM0 through xsave_save_for/xsave_restore_for correctly with distinct pids (60, 61) and distinct patterns (0xAA / 0xBB). Objdump confirms byte-exact encodings: `c5 fe 6f 05 <PC32-reloc>` (2-byte VEX load) and `c5 fe 7f 05 <PC32-reloc>` (2-byte VEX store). No regression to workspace tests beyond the pre-existing `paideia_os_m3_four_file_text_byte_snapshot` failure.

### Elaborator

- **Issue #1295 (paideia-os R21.M2 #832 unblock)** — Parser wiring for AVX2 mnemonics. **Why:** #1004 (v0.18) landed the encoder + IR primitives for `vmovdqu` / `vpxor` / `vpcmpeqb` / `vpmovmskb` byte-exact against Intel SDM Vol 2B VEX.256 encodings, but the string-to-Mnemonic table in `crates/paideia-as-elaborator/src/unsafe_walker.rs::MNEMONIC_TABLE` never gained the corresponding source spellings. Consequence: any `.pdx` `unsafe { vmovdqu ymm0, [rip + src] }` failed at elaboration with U1605 "unknown mnemonic" — the encoder shipped bytes that no source file could reach. Surfaced by paideia-os R21.M2 #832 planning (YMM-preservation regression fixture: two tasks pinned to same CPU each seed YMM0 with a distinct pattern, get preempted by the LAPIC timer, and re-check YMM0 to prove sched_switch's XSAVE/XRSTOR round-trip preserved the YMM subset — needs `vmovdqu_ld ymm0, [rip + pattern]` and `vmovdqu_st [rip + verify], ymm0`). **What lands:** 5 MNEMONIC_TABLE entries. The `Mnemonic::Vmovdqu` variant carries an `is_store: bool` field that can't be inferred from the mnemonic string, so two spellings map to the two variants; the three three-operand VEX-encoded arithmetic ops each get one spelling. `("vmovdqu_ld", Mnemonic::Vmovdqu { is_store: false })` — ymm dst from ymm src or [mem] src (VEX.256 F3 0F 6F /r); `("vmovdqu_st", Mnemonic::Vmovdqu { is_store: true })` — [mem] dst from ymm src (VEX.256 F3 0F 7F /r); `("vpxor", Mnemonic::Vpxor)`; `("vpcmpeqb", Mnemonic::Vpcmpeqb)`; `("vpmovmskb", Mnemonic::Vpmovmskb)`. The `_ld` / `_st` suffix convention parallels the existing `_d`/`_q` width-suffix idiom in the same table. **New tests:** 5 in `unsafe_walker::tests` — `resolve_mnemonic_vmovdqu_ld`, `resolve_mnemonic_vmovdqu_st`, `resolve_mnemonic_vpxor`, `resolve_mnemonic_vpcmpeqb`, `resolve_mnemonic_vpmovmskb`. Encoder byte-exact + iced round-trip tests already exist for every operand shape (they were the v0.18 #1004 delivery); this landing only opens the front-door path from source to those bytes. **Verified:** elaborator unit suite green; workspace regression clean. Cross-repo: paideia-os R21.M2 #832 fixture (`tests/kernel/cpu/ymm_preserve.pdx`) consumes this at the same HEAD via a submodule bump.

### Encoder

- **Issue #1294 (paideia-os R21.M1 #826 unblock)** — Zero-arity `xgetbv` (`0F 01 D0`) and `xsetbv` (`0F 01 D1`) extended-control-register access mnemonics. **Why:** paideia-os R21 XSAVE hinges on programming XCR0 (state-component enable mask) before any XSAVE/XRSTOR variant executes — without XCR0.YMM=1 an `xsaveopt` covering YMM raises `#UD`. XCR0 can only be written via `xsetbv`; no MSR or CR alternative exists. paideia-os#826 also wants an XGETBV-based fixture to observe the configured mask, so both halves land together. **What lands:** `Mnemonic::Xgetbv` + `Mnemonic::Xsetbv` variants in `crates/paideia-as-runtime/src/instruction.rs` (arity 0, `estimated_size` = 3 exact — no REX, fixed 3-byte encoding). Encoder dispatch + `encode_xgetbv_inst` / `encode_xsetbv_inst` functions in `crates/paideia-as-encoder/src/encode_instruction.rs` push `[0x0F, 0x01, 0xD0]` / `[0x0F, 0x01, 0xD1]` respectively; both reject any explicit operand with `EncodeError::OperandCount` (mirrors `wrmsr`/`rdmsr` shape). Scheduling classifier (`crates/paideia-as-ir/src/opt/schedule.rs::classify_instruction`) treats both as `InstructionClass::Other` — privileged system-ISA that must not reorder around surrounding memory ops. String resolver in `crates/paideia-as-elaborator/src/unsafe_walker.rs` gains `("xgetbv", Mnemonic::Xgetbv)` and `("xsetbv", Mnemonic::Xsetbv)` table entries so `unsafe {...}` blocks can call them directly (no typed stdlib wrapper — the same pattern as raw `rdmsr`/`wrmsr` in paideia-os `msr.pdx`). **New tests:** 4 in `crates/paideia-as-encoder/tests/system/supervisor_mode_agnostic.rs` — `xgetbv_mode32_equals_mode64` / `xsetbv_mode32_equals_mode64` (byte-exact + mode-agnostic — mirrors the CLI/STI/HLT/RDMSR/WRMSR shape), `xgetbv_rejects_explicit_operand` / `xsetbv_rejects_explicit_operand` (guard: any operand → `EncodeError`, so a caller's mistake surfaces at encode time rather than mis-encoding subsequent instructions). Plus 2 resolver tests in `unsafe_walker::tests` (`resolve_mnemonic_xgetbv`, `resolve_mnemonic_xsetbv`). **Explicitly not in this landing:** typed `XcrOps { xgetbv(idx) -> u64; xsetbv(idx, val) }` stdlib wrapper — mirrors #1284 (MsrOps) which is also open; the paideia-os R21.M1 consumer uses raw mnemonic in an `unsafe {}` block just as paideia-os `syscall/msr.pdx` does with `rdmsr`/`wrmsr`. **Verified:** encoder integration suite 693/693 passing; elaborator new resolvers 2/2 passing; full workspace regression clean modulo the 1 pre-existing `paideia_os_m3_four_file_text_byte_snapshot` failure noted in prior CHANGELOG entries (paideia-os kernel evolved beyond the snapshot; unrelated to this change).

### Stdlib

- **PA-R18-M2-003 (paideia-os#767)** — `PerCpuOps` trait extended with `read_u64` / `write_u64` / `cmpxchg64` for per-CPU control-block runtime access. **Why:** paideia-os R18.M2 wires the per-CPU CB via `WRMSR IA32_GS_BASE = &_percpu_cbs[cpu_idx]` (paideia-os#766) but had no accessor that returned the u64 payload at a given offset — the existing `percpu_inc` / `percpu_add` methods only cover atomic-counter mutation with a compile-time-literal offset, and the raw `[gs:disp32]` no-base SIB form remains unsupported for plain `mov`/`lea` (the CHANGELOG PA-R13-002 known-gap). **What lands:** three new methods on `crates/paideia-stdlib/pdx/percpu.pdx` with `SysVRegs` lowering recipes at `crates/paideia-as-elaborator/src/stdlib_lowering.rs`:
  - `read_u64(off: u64) -> u64`             → `mov rax, [gs:rdi + 0]`         (RDI = off, RAX = return)
  - `write_u64(off: u64, val: u64) -> ()`   → `mov [gs:rdi + 0], rsi`         (RDI = off, RSI = val)
  - `cmpxchg64(off, expected, new) -> u64`  → `mov rax, rsi; lock cmpxchg [gs:rdi + 0], rdx` (RDI = off, RSI = expected, RDX = new, RAX = observed old value)

  All three use `ArgConvention::SysVRegs`, so callers can pass runtime-computed offsets — the elaborator's `emit_call` marshals args into RDI/RSI/RDX ahead of splicing. Recipes lean on the already-proven `[gs:reg + disp]` encoder path (see `tests/addressing/gs_relative.rs::mov_rax_gs_rax_disp0`); no new encoder work required. The `[Atomic, RawMem]` effect row on `cmpxchg64` matches `percpu_inc/add`; `read_u64` is `[RawMem]` only (plain aligned qword load has no cross-CPU ordering under x86-64 without an `mfence`); `write_u64` is `[RawMem]` only for the same reason. **Not in this landing:** `read_u32`/`write_u32`/`cmpxchg32` and 128-bit `cmpxchg16b` variants — filed for follow-up when a paideia-os consumer needs them. Also not landed: the disp32-only `[gs:absolute]` encoding for `mov`/`lea` — the PA-R13-002 gap; not needed for this ticket since SysVRegs carries the offset in a register. **New tests:** 4 recipe-shape assertions in `crates/paideia-as-elaborator/tests/lowering/stdlib_percpu.rs` (`read_u64_lowers_to_mov_gs_rdi_disp0`, `write_u64_lowers_to_mov_gs_rdi_disp0_rsi`, `cmpxchg64_lowers_to_mov_rax_rsi_then_lock_cmpxchg`, `read_write_cmpxchg_do_not_use_literal_extraction` — the last one pins that SysVRegs recipes must accept non-literal args, guarding against a regression that would defeat the point of R18-M2-003). `percpu_pdx_parses_cleanly` (stdlib parse-roundtrip test) refreshed by the extended trait declaration; passes. Full elaborator suite 942 + 26 + 78 + 40 = 1086 tests passing. Cross-repo: paideia-os#767 consumes this at the same HEAD via a submodule bump.

### Elaborator

- **Issue #1276 phase 3** — Default SysV frame-pointer prologue/epilogue emission for non-`@no_frame` lambdas. Wires the phase-1 `LetInfo::no_frame` plumbing (paideia-as 8a9e935) and the phase-2 paideia-os `@no_frame` annotation pass (paideia-os b368508, 42 sites) into the elaborator's actual byte emission so paideia-os#716 (`klog_walk_rbp` inside `klog_panic`) can walk real rbp chains once phase-4 wires the call site. **What lands:** the walker now emits `push rbp; mov rbp, rsp` at every non-`@no_frame`, non-`Unsafe`-body Lambda entry and `mov rsp, rbp; pop rbp` immediately before the terminal `ret`; `@no_frame` lambdas and Unsafe-bodied lambdas (whose user asm owns its own `ret`) are unchanged. Emission is LAZY — `visit_lambda` arms `EmitPassState::pending_frame_prologue` for the lambda id and the first `emit_inst` call whose `current_function` matches injects the two prologue instructions ahead of the body's first instruction; if the body-shape arm never fires an `emit_inst` (e.g. the App arm's `+`/`<<` imm-out-of-range early-out at `crates/paideia-as-elaborator/src/emit_visit_lambda.rs:811,875`), the pending arm is silently dropped and B1704 (`function_symbol_no_offset`) continues to fire on the empty function symbol exactly as pre-#1276. The lazy path also overrides `lambda_first_instr[L]` to name the `push rbp` id so the ELF symbol starts AT the frame prologue, not after it — otherwise callers would jump into the function past `push rbp`, `mov rsp, rbp` would restore rsp to the caller's frame, and `pop rbp; ret` would corrupt both. `emit_ret` mirrors the flag via `EmitPassState::was_frame_prologue_emitted` — the epilogue emits only when the paired prologue actually fired. **Files:** `crates/paideia-as-elaborator/src/emit_pass_state.rs` gains `lambda_no_frame` / `pending_frame_prologue` / `emitted_frame_prologue` HashSets and `mark_lambda_no_frame` / `arm_pending_frame_prologue` / `take_pending_frame_prologue` / `mark_frame_prologue_emitted` / `is_lambda_no_frame` / `was_frame_prologue_emitted` methods; `crates/paideia-as-elaborator/src/emit_visit_lambda.rs::visit_lambda` arms the pending prologue after registering closure captures (before closure_frame_meta's `sub rsp, N`) and downgrades the closure-frame arm to `arm_pending_first_instr_unless_claimed`; `crates/paideia-as-elaborator/src/emit_walker.rs::emit_inst` injects the prologue lazily; `emit_ret` emits `mov rsp, rbp; pop rbp` before `ret` when `was_frame_prologue_emitted` is true; `walk_inner` gains a pre-pass over every Let→Lambda binding to propagate `LetInfo::no_frame` into `lambda_no_frame` BEFORE the main flat-walker loop visits the Lambda (Lambda ids are smaller than their wrapping Let's, so the in-loop Let-handler mark would arrive too late); the Let handler still redundantly marks for belt-and-suspenders. **Parser:** `crates/paideia-as-parser/src/parse_item/let_item.rs::parse_let_decl_with_visibility` now rejects `@no_frame` on non-`ExprLambda` RHS with P0250, so downstream phases can trust `LetInfo::no_frame == true` implies a Lambda RHS. **New tests:** 5 emit unit tests in `crates/paideia-as-elaborator/src/emit_walker_tests/frame_prologue.rs` (`emit_prologue_by_default`, `no_prologue_with_no_frame`, `epilogue_leave_ret`, `no_epilogue_with_no_frame`, `lambda_first_instr_points_at_prologue`); 1 parser test `no_frame_on_non_fn_binding_errors`. **Baseline refresh:** 26 build_emit / milestone tests + 1 EmitFixture helper (`lambda_with_frame`) updated to expect the new prologue+epilogue bytes; 11 lower-level elaborator unit tests that construct bare Lambdas (no Let wrapper) mark the lambda `@no_frame` via `mark_lambda_no_frame` to preserve their virtual-ID / estimated_offset invariants. **Verified:** full workspace suite 5198 passed / 0 new failures (5 pre-existing: `paideia_os_m3_four_file_text_byte_snapshot`, `typed_encoder_diagnostics` ×3, `accept_corpus_emits_no_s_codes` all confirmed on baseline via `git stash`). **Followup:** phase 4 bumps the paideia-os submodule, wires `klog_walk_rbp` into `klog_panic` per paideia-os#716, and closes out both issue chains.

- **Issue #1276 phase 1** — `@no_frame` symbol-attribute parser + AST/IR plumbing (inert). Unblocks [paideia-os#716](https://github.com/paideia-os/paideia-os/issues/716) (`klog_walk_rbp` wire-up into `klog_panic`), whose enabling landing (Option C — walkable-by-default stack frames with an `@no_frame` opt-out for hand-crafted trampolines/ISRs/syscall entries) is staged across four phases per the parent issue. **This phase:** the parser now recognizes bare-flag `@no_frame` on let bindings (`crates/paideia-as-parser/src/parse_item/let_item.rs::parse_optional_symbol_attributes`), stores it in `LetSymbolAttrs::no_frame`, and threads it into the AST as a new `no_frame: bool` field on `ItemData::Let`. The IR side-table `LetInfo` gains a matching `no_frame: bool` field (`crates/paideia-as-ir/src/let_meta.rs`), and both the elaborator's `populate_let_meta` pass (`crates/paideia-as-elaborator/src/lower.rs`) and cmd_build's seeding pass (`crates/paideia-as/src/cmd_build.rs`) propagate the flag AST → IR. **Explicitly not in this landing:** no elaborator emit change — `emit_visit_lambda` / `emit_walker::emit_ret` still ignore `no_frame`, and function bodies still emit today's prologue-less shape. Byte-exact output is unchanged for every pdx source in-tree (verified: 20-mode smoke green in paideia-os). P0250 unknown-attribute diagnostic message updated to include `no_frame` in the accepted list. **New tests:** three parser unit tests in `crates/paideia-as-parser/src/parse_item/let_item.rs::tests` — `parse_no_frame_attribute` (attribute captured), `no_frame_absent_by_default` (default is `false`), `no_frame_composes_with_other_attributes` (guards against a refactor that short-circuits the attribute loop after `no_frame`). Phase-2 (paideia-os annotation pass over hand-crafted asm — see the audit in #1276) and phase-3 (elaborator emit change) follow.

### Tooling

- **Issue #1275** — `klog-migrate` honors `// klog-migrate: skip` opt-out annotation. Surfaced by [paideia-os#704](https://github.com/paideia-os/paideia-os/issues/704) verify (via paideia-as#1274 adversarial re-run): `kernel_main.pdx` HEAD keeps two `uart_rx_smoke_prefix_msg` sites raw because `klog_s1` appends its own trailing `\n`, which would split the two-line `"UART RX: abc"` wire fingerprint. Before this fix, every dry-run reported those intentional-raw sites as noise. **Fix:** the scanner now checks a case-insensitive `(?i)klog-migrate\s*:\s*skip` regex against the byte range spanning every source line the match touches (`lea` line through `call uart_puts` line, inclusive). A hit sets `Match::skip = Some(SkipReason::Annotation)`; the migrator filters annotated matches from rewriting and reports them separately. `--check` treats a file whose only remaining hits are annotated as clean (exit 0) — the marker is an explicit "reviewed and kept as-is" signal. **New API surface:** `Match` gains a `skip: Option<SkipReason>` field; `migrate()` returns a new `MigrateReport { source, rewritten, skipped_by_annotation, warnings }` instead of the previous `(String, usize, Vec<Warning>)` tuple. **New fixtures:** `skip_annotation_lea.pdx`, `skip_annotation_call.pdx`, `skip_annotation_between.pdx`, `skip_annotation_case_insensitive.pdx` (each with a `.expected.pdx` peer that is byte-identical to the input — the whole point of the annotation is no-rewrite). The four fixtures pin the annotation on the `lea` line, on the `call` line, on an intermediate line, and in an all-caps spelling; each pair adds one round-trip test + one `--check` cleanliness test. Two additional CLI tests cover the stderr advisory format and the mixed annotated-plus-plain case (annotated site preserved, plain site rewritten in the same pass). Two out-of-scope tests (annotation on preceding / following line) confirm the check window is line-tight. **Test count:** 39 unit + 33 CLI = 72 (up from 31 + 26 = 57 at #1274). Design doc `design/toolchain/klog-migration-helper.md` gains a full "Opt-out annotation" section describing syntax, scoping rule, CLI behavior, and interaction with `--fail-pattern`. Cross-repo: paideia-os bump annotates both `kernel_main.pdx` `uart_rx_smoke_prefix_msg` sites (L5867, L8068 at HEAD; the CHANGELOG-quoted L5864/L8033 were the surrounding comment block); post-annotation dry-run reports 0 rewritable + 2 skipped-by-annotation. No behavior change in `kernel_main.pdx` — the annotation is a comment; only the tool's report changes.

- **Issue #1274** — `klog-migrate` default `--fail-level` corrected from `5` to `1` (LEVEL_ERROR). Surfaced by [paideia-os#704](https://github.com/paideia-os/paideia-os/issues/704) verify: paideia-os's `src/kernel/core/klog/level.pdx` defines `LEVEL_ERROR=1`, `LEVEL_INFO=3`, `LEVEL_TRACE=5`, and `klog_emit_core` (`src/kernel/core/klog/emit.pdx`) gates emission with `cmp rdi, KLOG_COMPILE_LEVEL=3; ja emit_skip`. The v0.20.1 delivery (#1272) defaulted `--fail-level` to `5`, meaning every `*_fail_msg` / `*_err_msg` witness the tool emitted mapped to LEVEL_TRACE and was silently dropped by the compile-time gate — 84 fail/err sites in `kernel_main.pdx` produced no visible output. paideia-os inline-fixed all 84 at commit 463b16f; this fix aligns the upstream tool default with paideia-os's canonical LEVEL scheme so any future migration of any target lands emit-visible on the first pass. **Fix:** `RenderOpts::defaults().fail_level = 1` and CLI `--fail-level` `default_value_t = 1`, with updated doc-comments citing #1274. **New fixtures:** `level_error_fail.pdx`, `level_error_err.pdx`, `level_info_ok.pdx` (each with a `.expected.pdx` peer) — three-way pin that `*_fail_msg` → `mov rdi, 1;`, `*_err_msg` → `mov rdi, 1;`, and `*_ok_msg` → `mov rdi, 3;` respectively; each fixture pair adds one migration test + one idempotency check. **Test count:** 31 unit + 26 CLI = 57 (up from 31 + 20 = 51 at #1273). Design doc `design/toolchain/klog-migration-helper.md` gains a full LEVEL literal mapping table cross-referenced to paideia-os's `level.pdx` and `emit.pdx`. Adversarial re-run on kernel_main.pdx: `--check` reports 2 rewritable sites, both intentionally-preserved raw `uart_puts` calls at lines 5864 and 8033 (comment: `klog_s1 would append its own newline after "UART RX: ", splitting "UART RX: abc" into two lines and breaking the fingerprint's contiguity check`). The two sites use `uart_rx_smoke_prefix_msg` (non-fail/non-err) and would render as `mov rdi, 3;` (LEVEL_INFO) if migrated — no #1274 LEVEL-mapping bug is involved and no existing `mov rdi, 1;` site is reverted. This surfaces a separate design gap (scanner has no opt-out annotation) filed as [#1275](https://github.com/paideia-os/paideia-as/issues/1275); not a #1274 blocker. Cross-repo: paideia-os submodule bumps to this HEAD; the kernel_main.pdx binary itself is unchanged (fix is tool-only; the 84 LEVEL_ERROR sites were already at `mov rdi, 1;` from paideia-os 463b16f).

- **Issue #1273** — `klog-migrate` scanner accepts semicolon-optional style at both `lea` and `call` sites. The original v0.20.1 delivery (#1272) fixed the pattern to a rigid 12-token window that hard-required `;` at positions 8 (after `]`) and 11 (after `uart_puts`). `.pdx` accepts newline-terminated statements alongside semicolon-terminated ones, and real kernel sources mix both styles freely: on `paideia-os/src/kernel/boot/kernel_main.pdx` the fixed window silently skipped 54 valid migration targets (140 rewritten instead of 194). **Fix:** refactor `scan_tokens` from a fixed-width window walk to a cursor-based `try_match_at` returning `Option<(Match, tokens_consumed)>`, with positions 8 and 11 both greedily consumed when present but never required. Match extent narrows to the last-consumed token's `byte_end()`; the rendered replacement always emits the semicolon-terminated form, so migrated output is stylistically uniform regardless of source-style. New fixtures `no_semi_lea.pdx`, `no_semi_call.pdx`, `no_semi_both.pdx` (each with a `.expected.pdx` peer) pin all three semicolon-optional variants; new scan unit tests + 6 CLI tests cover the fix (31 unit + 20 CLI = 51 total, up from 27 + 14 = 41). Adversarial re-run on kernel_main.pdx: 140 → 194 rewritable, with the 4 residual `call uart_puts` sites correctly left alone (1 comment mention + 3 sites using `mov rdi, r12` / `mov rdi, rsi` non-lea RDI setup). Doc refresh: `design/toolchain/klog-migration-helper.md` updated to describe the 10..=12-token variable-width pattern and lists the actual fixture corpus (was documenting non-existent `same_line.pdx` / `string_safe.pdx`).

- **Issue #1272** — New workspace member `tools/klog-migrate` (bin `paideia-as-klog-migrate`): a tokenizer-driven `.pdx` rewriter that replaces the direct-UART fingerprint (`lea rdi, [rip + <MSG>]; call uart_puts;`) with the structured `klog_s1(LEVEL, SUBSYS, MSG)` 4-instruction block. Uses `paideia_as_lexer` to identify the 12-token pattern, so matches inside `//` comments or string literals are impossible by construction. Preserves per-line indentation, reuses existing NUL-terminated msg symbols as tag pointers (no new `.pdx` rodata emitted), and elevates fail/err messages to `LEVEL_ERROR` via a configurable regex. Supports `--check`, `--diff`, `--in-place`, `--level`, `--subsys`, `--fail-level`, `--fail-pattern`. Warns on stderr when a rewrite consumes a trailing `//` comment between the two matched instructions. 28 unit + 14 CLI tests. Cross-repo unblock for [paideia-os#704](https://github.com/paideia-os/paideia-os/issues/704) (mirrors [paideia-os#717](https://github.com/paideia-os/paideia-os/issues/717)). Dry-run against real `kernel_main.pdx` reports 140 rewritable sites out of 198 total `call uart_puts` occurrences (the remainder are bare `call uart_puts` calls without a preceding `lea rdi, [rip + SYM]`, correctly left alone). Design doc: `design/toolchain/klog-migration-helper.md`. **Followup #1273 loosens the scanner to include semicolon-optional variants.**

## v0.20.1 — unsafe_walker store-direction retarget fix

### Critical bug fixes

- **Issue #1251** — `unsafe_walker` `Mnemonic::Mov` retarget dispatch was missing the store direction. The elaborator recovered destination width for `mov reg, imm` (#827) and `mov reg, [mem]` (#930), but had no equivalent branch for `mov [mem], reg`. Every narrow-suffix store (`mov [rax], ecx`, `mov [rdi], dx`, `mov [rsi], dl`) silently collapsed to a 64-bit REX.W store, ignoring the source register's declared width. The encoder's narrow-store path (pa-r17-006 / #984) was already in place; only the elaborator retarget branch was missing. **Fix:** add `is_store` matching `[MemSib, Reg]`, reading width from the source register (operand position 1) instead of the destination. Byte-exact regression test locks all three widths (W8/W16/W32) plus a W64-unchanged guard.

  Latent downstream hazards in paideia-os cleared by this fix:
  - `src/kernel/core/syscall/dispatch.pdx` (`wait4` `wstatus` store) — 8 bytes written to a 4-byte user slot (see paideia-os #668, #672).
  - `src/kernel/core/syscall/handlers/sys_exit.pdx`, `sys_wait.pdx` — `state` / `exit_status` u32 field stores.
  - `src/kernel/core/apic/eoi.pdx`, `ioapic.pdx` — LAPIC/IOAPIC MMIO stores per SDM Vol.3A §10.4.1 (see paideia-os #646).

  Scope note: `[MemRipRelSym, Reg]` bare-symbol stores tracked as follow-up (mirrors is_load which also doesn't cover MemRipRelSym).

---

## v0.20.0 — SELF-HOST: runtime library + API freeze (released)

Self-hosting foundation release. Eight planned issues closed. Delivers stable public API for runtime library (`paideia-as-runtime` + `paideia-as-emit`) used by JIT/WASM/eventual self-hosting consumers. Includes design audit identifying self-hosting blockers ranked by effort, enabling v0.21+ planning.

### Key changes

- **Issue #1019** — Extract `paideia-as-runtime` crate (PA-R20-001). No_std compatible runtime library (~3k LoC) with stable Instruction + IrNodeId types. Re-exports from `paideia-as-ir` maintain backward compatibility; no source-site edits required for existing code. 8 runtime integration tests + 2 AC-lock canaries verify type identity and import paths. Unblocks WASM/JIT consumers; paves path to self-hosting.

- **Issue #1020** — Stable `emit_instruction(&mut CodeBuffer, Instruction)` public API (PA-R20-002). New `paideia-as-emit` crate with entry point for runtime JIT code emission. Non-exhaustive `EmitError` enum for extensibility. Pre-flight checks reject unresolved relocations and Var operands. Buffer rollback on error maintains "unchanged on Err" contract. 17 comprehensive test cases cover success, error, and discipline paths.

- **Issue #1023** — WASM i32.add dynamic-emit example (PA-R20-003). First end-to-end proof the v0.20 SELF-HOST substrate works for downstream consumers. Runnable example lowers WASM i32.add opcode to x86_64 bytes via public paideia-as-emit API. 266-LOC fixture demonstrates full decode-lower-emit pipeline.

- **Issue #1024** — `resolve_symbols` operand-level rewrite API (PA-R20-004). Second stable public entry point on paideia-as-runtime. Rewrites every reloc-producing operand in Instruction slice to forms emit_instruction accepts (no SymbolRef, LabelRef, MemRipRelSym, MemSymIndexed remain). New module `paideia-as-runtime/src/resolve.rs` + SymbolTable, LabelMap types. 12 test cases verify single/batch rewrite + error paths.

- **Issue #1025** — `sign_runtime_buffer` PQ signing wrapper (PA-R20-005). Thin wrapper for paideia-stdlib's post-quantum signing APIs. Accepts runtime buffer + key material, returns signed PAX blob. Pre-flight checks validate buffer format. Deferred full key-wrapping to follow-up.

- **Issue #1026** — API-freeze test suite (PA-R20-006). Land paideia-as-runtime and paideia-as-emit API freeze tests via syn parsing + insta snapshots. Freeze captures stable public surface of both crates and enforces breaking-change discipline through snapshot diffs in PR review. ~700 LOC across two test modules + 4 canaries verify surface stability.

- **Issue #1027** — v0.20 self-hosting audit (PA-R20-008). 751-LOC design document enumerating gaps between Rust-hosted paideia-as v0.20 and eventual `.pdx` self-hosted compiler. Assesses 23 workspace crates component-by-component. Identifies three tiers of blockers: (A) 8 language features (~6–12 months), (B) 5 stdlib libraries (~3–6 months), (C) 4 syscall surfaces (~1–2 months). Ranks five hard blockers: monomorphization, runtime evaluator, file I/O, serde, BLAKE3. Surfaces 13 gaps deferred to v0.21 (pa-r21-XXX issues). Refreshes Phase 4-m13 planning; reflects true v0.20 codebase (~145k LoC Rust vs m13-quoted ~93k).

- **Issue #1028** — v0.20 integration + release notes (PA-R20-010). Milestone-close hygiene: CHANGELOG entry, workspace version bump (v0.16 → v0.20), release notes. Verifies 5101 workspace tests green. Closes v0.20 SELF-HOST milestone.

### Non-milestone follow-ups landed this cycle

- **Issue #1237** — Root-walker seeding simplification.
- **Issue #1122** — Option C to end-to-end .efi drift detection.
- **Issue #1234** — RecordCons Borrow accepts data-symbol targets.
- **Issue #1113** — PE cross-section relocation resolution.
- **Issue #1171** — Primitive-payload width discriminator.
- **Issue #1177** — Stack-form LEA regressions.
- **Issue #1238** — emit_closure_cons capture handling.
- **Issue #1236** — Parser: OrOr split for zero-parameter closures.
- **Issue #1243** — T0556 diagnostic snapshot promotion.
- **Issue #1244** — Unsafe-block raw asm + call statement ordering.
- **Issue #1228** — BulkMemOps stdlib lowering recipes + encoding.
- **Issue #1230** — Central operator registry.

### Breaking changes

None. v0.20 adds public API surface (`paideia-as-runtime`, `paideia-as-emit`) without breaking existing consumers. Re-exports from `paideia-as-ir` maintain backward compatibility.

---

## v0.19.0 — UEFI-ABI (unreleased)

### Key changes

- **Issue #1107** — `paideia-as build --target <triplet>` shortcut for output format selection (PA-R6-M4-002). Phase 6 MVP adds 4 target triplets (`uefi-x86_64`, `elf-kernel-x86_64`, `elf-user-x86_64`, `pax-x86_64`) as user-friendly aliases for emit formats (PE32+, ELF64, ELF64, PAX). Target and emit flags conflict (clap enforces `conflicts_with`). Omitting both defaults to `.placeholder` (backward compat unchanged). New grammar: target triplets follow `<arch>-<format>` pattern; MVP locks x86_64 + 4 formats; extension points documented for future architectures/formats. New CLI enum `Target` (4 variants) + mapping function `resolve_target()` in cmd_build.rs. Test coverage: 8 integration tests (PE32+ magic validation, byte-identity with --emit, ELF64 magic, PAX magic, conflict error, invalid value error, backward compat), 6 adversarial mutation probes with quoted RED output. New documentation: `design/toolchain/cli-target-triplets.md`.

- **Issue #996 / #1242** — HashMapU64U64 fixed-capacity open-addressing stdlib (PA-R18-003), revived after the #1241 label-offset fix. The original dd98dc7 delivery (reverted as 2a2b60b after runtime crashes) turned out to have three independent fixture bugs, none of them elaborator/emit defects:
  1. Every `unsafe { block: {...} }` function body (`fibhash`, `hashmap_u64_new/put/get/contains/len`) was missing an explicit trailing `ret`. The elaborator does not synthesize an epilogue for `IrKind::Unsafe` bodies (by design — the raw block is emitted byte-for-byte), so execution fell through into the next function's bytes and eventually segfaulted.
  2. `hashmap_u64_new`'s zeroing loop tested `r8` as the loop counter but indexed and incremented `rsi`, an uninitialized register — an infinite/runaway loop that walked off the `.bss` arrays.
  3. `hashmap_u64_get`'s `OptionU64` discriminant convention was inverted relative to the enum's declared order (`Some(u64), None` → `Some`=0, `None`=1): the asm returned 1 for found/Some and 0 for not-found/None, so a successful `get` after `put` decoded as `None` in `match`.
  Also discovered along the way (both now avoided in the fixtures, tracked as follow-ups rather than blocking this revival): match scrutinees must be a bound `Var` (a direct call expression as scrutinee produces U1650 "Match node shape violation" instead of the T0556 "unsupported scrutinee" diagnostic — see #1243); a function body caps out at 4 in-flight let-literal bindings (T0527, existing documented limit); and a call-expression *statement* mixed into an `unsafe` block is deferred to a later emission pass and ends up ordered after all raw asm in that block, even after a `ret` (see #1244). `hashmap_u64_collisions.pdx`'s `entry` was rewritten as pure raw-asm calls to sidestep both. All 5 runtime canaries (`new_returns_empty`, `put_get_roundtrip`, `get_missing_returns_none`, `contains_present`, `collision_probes_sum`) pass. Baseline 4954 → 4959.

- **Issue #1016** — UEFI header emission helpers (PA-R19-011). Declare PE32+ header constants and field-offset patching interface via new `crates/paideia-stdlib/pdx/uefi.pdx`. Four-layer design: (1) PE/COFF subsystem and magic constants (UEFI_SUBSYSTEM_APPLICATION, PE32PLUS_MAGIC, COFF_MACHINE_AMD64, section characteristics), (2) 512-byte pre-baked UEFI_HEADER_TEMPLATE blob with @include_bytes + @link_section + @align, (3) field offsets for in-place patching (OFF_COFF_TIMESTAMP, OFF_OPT_SUBSYSTEM, etc.), (4) UefiHeaderOps trait declaration (set_entry, set_size_of_image, set_subsystem). New `uefi_header_template.bin` binary generated via feature-gated `regen-uefi-template` build.rs (uses paideia-as-emitter-pe to construct header). Unit tests: 4 in `crates/paideia-stdlib/tests/parse_pdx.rs` (parse cleanly, valid PE32+ magic, defaults reproducible, offsets match spec). Integration fixture: `tests/uefi-stdlib-fixture/` with 3 tests (compiles, patches entry RVA, link section placement). No changes to Rust PE emitter (`paideia-as-emitter-pe/`).

### Critical bug fixes

- **Issue #1185** — Nested field access (`a.b.c`) silently dropped in assignments and read contexts. Root cause: (1) Store-lvalue classifier (`store_lvalue.rs::is_lvalue_infix_assignment`) rejects nested FieldAccess LHS, causing the `=` to remain as `IrKind::App` instead of `IrKind::Store`; (2) emit_block_body's App arm silently drops the assignment when callee has no `binding_names()` entry; (3) source-text extraction on a nested receiver span like `"Outer.Inner"` inserts wrong flat symbol name in module_field_refs (silent miscompile). **Fix:** Add nested-FA diagnostic check in `lower/field_access.rs::populate_field_access_info` that fires T0541 before source-text extract, blocking both read and write paths with clear error message: "Nested field access (a.b.c) is not yet supported. Introduce a temporary: `let tmp = a.b; tmp.c = ...`". Two new test fixtures (read and write) + integration tests verify T0541 fires cleanly instead of silent drop.

- **Issue #1099** — SysV function calls with 1+ args emit dead-code MOVs after RET. Root cause: arg MOV IDs (1_000_000+) sorted after CALL/RET IDs (L*2, L*2+1), producing broken byte order. **Fix:** Unified CALL/RET ID scheme across SysV and MS to 1_050_000+L*100 (CALL) and 1_150_000+L*100 (RET), ensuring MOVs sort before CALL and RET sorts last. Fixed 3 indirect-call sites in `emit_lambda.rs`. Updated `record_lambda_entry` to use first-MOV ID when args exist. New unit test in `text_emitter.rs` + integration test in `codegen/call_byte_order.rs`. Regression probe: `tools/verify-byte-order.sh`.

### Key changes

- **Issue #1009** — MS x64 arg-marshalling encoder audit. 18 byte-exact test fixtures lock in behavior across all four ModR/M patterns for MS x64 calling convention registers (RCX, RDX, R8, R9): P1 movabs r_ms, imm64 (10-byte), P2 mov r_ms, r_sysv (REX.B/R correct), P3 mov r_ms, [rsp+N] (RSP SIB escape), P4 mov [rsp+N], r_ms. Auxiliary tests verify sequence consistency and iced-x86 roundtrip compliance. Encoder already correct (no source changes); test-only PR. New module: `crates/paideia-as-encoder/tests/mov/mov_ms_x64_args.rs`.

- **Issue #1006** — `@abi("ms" | "sysv")` calling-convention annotation on let bindings with function-shaped values (lambdas only). Phase 19 MVP: parse acceptance + semantic validation gates. `@abi("ms")` emits U1620 (deferred to #1011 for MS x64 prologue/epilogue codegen); `@abi("sysv")` and unannotated lambdas build normally. Non-lambda bindings with `@abi` emit P0286 error. Parser diagnostics: P0285 for invalid/malformed arguments (unknown string, non-string, missing parens, case violation).

- **Issue #1007** — Pure argument classification and slot-mapping layer for MS x64 calling convention. Extends `crates/paideia-as-ir/src/abi.rs` with `ArgClass`, `ArgSlot`, `ReturnSlot` types, `MS_ARG_REGS`/`MS_SHADOW_SPACE_BYTES` constants, and `map_args`/`map_return` functions. Supports both SysV and MS x64 calling conventions. No emit-side changes; used by elaborator (#1008, #1011) to classify and map function arguments.

- **Issue #1014** — `@include_str("...")` and `@include_bytes_as_str("...")` compile-time text embed primitives. `@include_str` performs UTF-8 validation (P0281 diagnostic on error); `@include_bytes_as_str` accepts any bytes without validation. Both lower to `IrKind::StringLiteral` with interned rodata symbols (`__str_<hash>`), giving users truncate/pad control via existing `[u8; N]` type annotation machinery.

- **Issue #1018** — UEFI stub integration test (PA-r19-013). FINAL issue of v0.19 UEFI-ABI milestone. 7 structural tests verify the 2-arg MS x64 identity function fixture compiles to PE/COFF with correct magic, machine type, subsystem, optional header, section layout, and callee prologue byte patterns. 1 boot smoke test (ignored) validates end-to-end paideia-as → PE/COFF → OVMF+QEMU pipeline. New fixture: `tests/uefi-smoke/fixtures/hello.pdx`. New test module: `crates/paideia-as/tests/build_emit/uefi_stub.rs`. New helper: `build_hello_efi_via_paideia_as()` in `tests/uefi-smoke/src/lib.rs`. Marks v0.19 milestone completion.

- **Issue #1103** — PE data-section wiring (pa-r19-013-followup). Completes data emission for PE/COFF: `@include_bytes`, `@include_str`, `@guid`, `@link_section` now emit into `.rdata`, `.data`, or `.bss` sections and custom-named sections in the PE image. New `NamedSectionError` type for 8-byte PE section name validation. Four new methods in `section.rs`: `add_rodata_bytes`, `add_data_bytes`, `add_bss_space`, `add_bytes_to_named_section`. Five new unit tests verify section append, alignment padding, BSS-only-size, custom-section deduplication, and name-length gating. Three new integration tests: `include_bytes_emits_exact_file_bytes_pe` (PE variant of #1013), `uefi_stub_with_include_bytes_has_rdata_and_text`, `uefi_stub_link_section_appears_in_pe`. MVP gates: cross-section relocations skipped (deferred #1105); COFF symbol table omitted; SectionKind::Text deferred. New diagnostic P0289 (section name exceeds 8 bytes).

- **Issue #1125** — Diagnostic code split: U1610 → U1615 for imm64 r11 collision. PA-R13-010 macro-expansion (`or/and/xor r64, imm64`) reserves R11 as scratch register. When the destination register is r11, expansion cannot proceed. The collision guard's diagnostic code is split from U1610 (which is reserved for label-reference unknowns) to U1615 (unsafe-block discipline category, range 1600–1699). Updated `imm64_expand.rs` constant, test vectors in `imm64_bitops.rs`, and diagnostic catalog entry.

### Breaking changes

- **Issue #1110** — Output selection is now mandatory (PA-R6-M4-003). Omitting both `--target` and `--emit` on `paideia-as build` is now a usage error (exit code 2) instead of silently defaulting to `--emit placeholder`. The clap `ArgGroup(required=true)` enforces this at parse time. **Migration:** Restore old smoke-test behavior explicitly with `--emit placeholder`. All four output formats (`placeholder`, `elf64`, `pax`, `pe-coff`) remain fully available; this change requires callers to choose one explicitly. Existing scripts using `--emit` or `--target` are unaffected.

- **Issue #1107** — `paideia-as build --target <triplet>` (PA-R6-M4-002) adds user-friendly target triplets as alternatives to `--emit` formats. See Issue #1110 above for interaction with output selection requirements. `--target` and `--emit` conflict at parse time; callers must use one or the other (not both).

- **Issue #1108** — `paideia-as check` no longer auto-writes SARIF sidecar at `<input>.sarif.json`. Use `--sarif <PATH>` flag explicitly on both `check` and `build` commands to emit diagnostics in SARIF 2.1.0 format to a specified file path. Removes implicit output coupling and aligns with symmetric flag treatment across subcommands.

- **LetInfo (v0.19)** — `Copy` trait removed from `LetInfo` struct (in `paideia-as-ir`). The struct now carries an `Option<String>` field for `@link_section` support (issue #1015), which is not `Copy`. Dependent code must clone LetInfo instead of copying. Migrating: change patterns like `let info = table.get(id).unwrap().clone()` or adjust iterator patterns to use references.

## v0.18.0 — STDLIB: Option<T>, Result<T,E>, and Str types

**In development:** Milestones PA-R18-004 (#997) and PA-R18-005 (#998, downgraded scope due to #998a).

Foundational stdlib types `Option<T>`, `Result<T,E>`, and `Str` now have concrete implementations in `crates/paideia-stdlib/pdx/`. Generic enum declarations establish the surface API for Option/Result; hand-monomorphized aliases (`OptionU64`, `ResultU64U64`) provide kernel-testable implementations. The `Str { ptr: *u8, len: u64 }` type enables string operations via pointer parameters (module-level constants deferred due to issue #998a, a gap in data-symbol Borrow elaboration). Four Option/Result canaries verify constructor + match-based extraction round-trips.

### Key changes

- **Issue #997** — Option<T> and Result<T,E> in stdlib (PA-R18-004). Delivers:
  - Generic `enum Option<T> { Some(T), None }` in `pdx/option.pdx` + documented method surface.
  - Generic `enum Result<T, E> { Ok(T), Err(E) }` in `pdx/result.pdx` + method surface.
  - Hand-monomorphized `enum OptionU64 { Some(u64), None }` in `pdx/option_u64.pdx` + free-function `option_u64_unwrap_or`.
  - Hand-monomorphized `enum ResultU64U64 { Ok(u64), Err(u64) }` in `pdx/result_u64_u64.pdx` + free functions `result_u64_u64_unwrap_or_ok` / `result_u64_u64_unwrap_or_err`.
  - 20 fixture files (12 modified, 8 new) for parse-cleanliness testing.
  - 4 runtime canaries: `option_some_extract` (exit 42), `option_none_default` (exit 99), `result_ok_extract` (exit 42), `result_err_extract` (exit 7).
  - Deferred combinators (map/and_then/map_err/ok_or) to issue #997b (blocked on closure primitives #995).
  - Deferred impl<T> method blocks to issue #997c (blocked on monomorphization #994/#995).
  - Deferred auto-prelude/use grammar to issue #997d (structural).

- **Issue #998** — Str type + field accessors in stdlib (PA-R18-005, DOWNGRADED SCOPE). Scope reduced due to #998a (RecordCons Borrow field targeting data symbols not yet supported). Delivers:
  - Canonical `struct Str { ptr: *u8, len: u64 }` in `pdx/str.pdx` (16-byte record).
  - Field-read accessors: `fn(s: *Str) -> u64` (str_len) and `fn(s: *Str) -> *u8` (str_ptr) via FieldAccess(Deref(Var)).
  - 7 parse-clean fixtures (2 ptr-form accessors + 4 parse-only API shapes + 1 type definition).
  - 5 modified fixture stubs aligned to Str { ptr, len } naming.
  - Deferred module-level Str constants to #998a (data-symbol Borrow gap).
  - Deferred unsafe-asm `str_byte_at` to #998a (requires module constants).
  - Deferred string comparison, hashing, substring, split to issues #998b–e (blocked on deref/loop/by-value args/by-value return).

- **Issue #999** — Command-dispatch pattern documentation (PA-R18-006). Canonicalises the dispatch pattern for semantic-shell command routing as a hash-table mapping command names to closures (target shape, blocked on #994/#995/#996/#998b–e). Documents three dispatch strategies buildable today: (1) enum-tag dispatch via cmp/je cascade, (2) enum-tag dispatch via @jump_table O(1), (3) function-pointer indirect dispatch. Deliverables: design documentation at `design/toolchain/command-dispatch-pattern.md` (~265 LOC), reference fixture `tests/build-emit/pa_r18_006_command_dispatch_shell.pdx`, runtime canary returning exit code 3, build-emit integration test. Witness fixtures demonstrate enum-tag dispatch + @jump_table codegen on unit-variant commands (Ls, Pwd, Echo, Exit); expected exit code 3. Blocks paideia-os phase 11 semantic-shell implementation; migration path table shows when each blocker lands.

## v0.17.0 — CONTROL-FLOW: pure functions with if/match/while/loop

**In development:** Milestone PA-R17-012 (#990).

Pure function bodies now support full control-flow lowering: `if`-then-else, `match`, `while`, and `loop`. T0532 diagnostic stub (issue #913) retired; lower.rs now transfers AST children for control-flow nodes (If/Match/Loop/For), and IR kinds Loop/While properly distinguish infinite loops from conditional ones. Three upstream fixes: (1) child-transfer match arms in lower.rs; (2) ExprLoop kind refinement to map Loop/While separately; (3) emit_control_flow.rs pattern coordination with emit_block_body_arm.

### Key changes

- **PA-R17-012** (issue #990) — Retire T0532 stub for pure-function control flow. Implement three upstream fixes: (1) add match arms for ExprData::If/Match/Loop/For in lower.rs child-transfer pass; (2) refine ExprLoop to map to IrKind::Loop or IrKind::While based on LoopKind; (3) coordinate emit_control_flow.rs visit_branch/visit_while with emit_block_body_arm pattern. Delete check_body_shape.rs module; T0532 code (113 in cmd_build.rs) now exclusive to address-of validation (pa-r17-003 #981). Test coverage: 12 unit tests for if/match/while/loop in pure fns + nested conditionals + trailing positions + break/continue + regression (no T0532).

## v0.16.0 — COW-ATOMICS: atomic RMW substrate for phys_alloc + CoW refcount

**Released:** Tag pushed at PA-R16-012 closure (v0.16.0 release).

COW-ATOMICS release. 12 planned issues + 5 in-flight backtracks filed. Focus is the encoder + stdlib substrate for copy-on-write filesystem allocation: locked bit-test-and-set/clear/complement, locked compare-and-swap (both 32-bit and 128-bit), locked fetch-and-add completion, plus stdlib forward-declarations for bitmap scanning, per-page reference counting, lock-free freelist operations, and spinloop-hint pause instruction.

  Encoder additions:
    PA-R16-001 (#967)  bt/bts/btr/btc r/m32/r/m64, r32/r64  — bit test register forms.
    PA-R16-002 (#968)  lock bts/btr/btc [mem], imm8         — locked bit ops, atomic page alloc fast path.
    PA-R16-003 (#969)  lock cmpxchg [m], r32                — 32-bit CAS; CoW refcount decrement.
    PA-R16-004 (#970)  lock cmpxchg16b [m]                  — 128-bit CAS; freelist ABA-safe pop.
    PA-R16-005 (#971)  lock xadd [m], r32/r64 (completion)  — landed at PA-R15-002 (v0.15.0).
    PA-R16-006 (#972)  lock and/or/xor [m], r64             — atomic RMW; flag clear/set/toggle.
    PA-R16-007 (#973)  pause (F3 90)                        — spinloop hint in CAS retry loops.
    PA-R16-008 (#974)  bsf / bsr / tzcnt (W64)              — bitmap-scan intrinsics for first-free.

  Language + stdlib additions:
    PA-R16-009 (#975)  refcount.pdx — per-page CoW refcounts — trait RefcountOps (incr/decr/decr_and_test).
    PA-R16-010 (#976)  bitmap.pdx — free-page tracking       — trait BitmapOps (8 fns for bit manipulation).
    PA-R16-011 (#977)  freelist.pdx — ABA-safe pool          — trait FreelistOps (push/pop/empty).
    PA-R16-012 (#978)  CoW FS integration canary             — v0.16 canary composing all atomics surface.

  Backtracks filed in-release (5 open; codegen + elaborator work):
    PA-R16-004a (#1033) compile-time CPU-feature declaration + gating mechanism.
    PA-R16-004b (#1034) register-clobber and implicit-operand tracking for LOCK-prefixed mnemonics.
    PA-R16-005-backtrack (#1035) reclassify LOCK atomics + fences as InstructionClass::AtomicLocked — LANDED at af14387.
    PA-R16-007-backtrack (#1036) elaborator lowering for stdlib trait methods (PauseOps::spin_hint, PerCpuOps, MmioOps, BytesOps, ChecksumOps).
    PA-R16-backtrack (#1037) pre-existing stdlib parse failures — Phase-4 modules using unsupported 'use paideia.raw_mem;' import syntax.

### Detailed bullets

- **PA-R16-012** (issue #978) — CoW FS canary trait declaration modelling a minimal copy-on-write filesystem physical-page allocator via v0.16 atomics substrate (BitmapOps, RefcountOps, FreelistOps, PauseOps, PhysAllocOps). Multi-trait module test (grammar probe for single module = structure holding 5 traits); `check` and fixture assertions both green. Canary gates paideia-os Phase 16 M1 work.
- **PA-R16-011** (issue #977) — freelist.pdx forward-declared FreelistOps trait with freelist_push/pop/empty. Lock-free ABA-safe fast-path pool backed by lock cmpxchg16b. Trait interface stable; lowering to lock cmpxchg16b primitives deferred to elaborator (#1036). Companion to #975 (refcount) and #976 (bitmap).
- **PA-R16-010** (issue #976) — bitmap.pdx forward-declared BitmapOps trait with 8 functions: bitmap_get/word_count (read-only), bitmap_set/clear/toggle (atomic via lock bts/btr/btc), bitmap_first_free (linear scan fallback), bitmap_claim_first_free (atomic bit-search + claim). Lowering to bt/lock bts/bsr intrinsics deferred to #1036. Companion to #977 (freelist) and #975 (refcount).
- **PA-R16-009** (issue #975) — refcount.pdx forward-declared RefcountOps trait with refcount_incr/decr/decr_and_test. Atomic per-page reference counters for CoW share tracking; all three methods carry `!{Atomic}`. Lowering to lock xadd + cmpxchg deferred to #1036. Companion to #976 (bitmap) and #977 (freelist).
- **PA-R16-008** (issue #974) — Bitmap-scan intrinsics: bsf r64, r/m64 (bit-scan-forward), bsr r64, r/m64 (bit-scan-reverse), tzcnt r64, r/m64 (trailing-zero count). bsf/bsr: AMD/Intel forms; tzcnt: AMD BMI extension (F3 prefix). Encoding forms: RM (no REX required) + SIB variants. No W64 handling for bsf/bsr (no 32-bit form); tzcnt carries both W32/W64. Companion to #976 bitmap_first_free scaling.
- **PA-R16-007** (issue #973) — `pause` spinloop-hint mnemonic (F3 90). 2-byte instruction; REP prefix (0xF3) + NOP (0x90). Retires the bare-NOP spinloop antipattern. Scheduling class Other. Test coverage: byte-exact (F3 90) + iced-x86 round-trip. Lowers to pause in CAS retry loops for #970/#971/#977 atomics.
- **PA-R16-006** (issue #972) — `lock and [m], r64` / `lock or [m], r64` / `lock xor [m], r64` (locked bitwise RMW). Encoding: F0 [REX.W] [23/0B/33] /r (base+disp and SIB forms). Operand order: memory destination (ModR/M /r form), register source. Scheduling class Other. Test coverage: 12 byte-exact (3 mnemonics × 4 bases/SIBs) + iced-x86 round-trip. Enables atomic flag-set/clear/toggle in kernel spinlocks + device drivers.
- **PA-R16-005** (issue #971) — `lock xadd [m], r32/r64` (fetch-and-add). Already landed in v0.15.0 PA-R15-002. This PA-R16 issue marks the completion of the lock + arithmetic family in v0.16.
- **PA-R16-004** (issue #970) — `lock cmpxchg16b [m]` (128-bit CAS on 16-byte-aligned operand). Encodes as F0 REX.W 0F C7 /1 (10-byte upper bound). Implicit operand pairing: EDX:EAX (comparand), RCX:RBX (new value). Memory operand must be 16-byte aligned else #GP. Unblocks lock-free freelist (issue #977). Scheduling class Other. Test coverage: 4 byte-exact tests (16-byte-aligned `[rdi]`, `[r8]`, `[rsp]`, `[rbp]` with escape handling) + iced-x86 round-trip verifying implicit operands.
- **PA-R16-003** (issue #969) — `lock cmpxchg [m], r32` (32-bit compare-and-swap). Encodes as F0 0F B1 /r (9-byte upper bound). Implicit RAX comparand (8-byte for r64 variant from v0.12 #917); new value in second register operand. Test coverage: 4 byte-exact tests + iced-x86 round-trip. Unblocks CoW refcount decrement-and-test atomic primitive (issue #975).
- **PA-R16-002** (issue #968) — `lock bts [base+disp], imm8` / `lock btr [base+disp], imm8` / `lock btc [base+disp], imm8` (locked bit-test operations with immediate). Encoding: F0 0F [AB/B3/BB] /0 ib (7-byte). Immediate range i8 (0..63 for standard x86, extended by AMD). Memory form is locked; register form unsupported in R16. Also encodes SIB variant `lock bts [base+index*scale+disp], imm8`. Scheduling class Other. Test coverage: 12 byte-exact tests (3 mnemonics × 4 addressing modes) + iced-x86. Unblocks fast-path bitmap atomic set/clear (issue #976).
- **PA-R16-001** (issue #967) — `bt / bts / btr / btc r/m64, r64` (bit-test register forms). Encoding: 0F [A3/AB/B3/BB] /r (no LOCK prefix for register form). Operand order: bit string (register or memory) / bit index. Each produces CF from selected bit; bts/btr/btc also modify the bit. Register destination forms (bts r64, r64) modify destination in-place. Scheduling class Other. Test coverage: 16 byte-exact tests (4 mnemonics × 4 REX combinations) + iced-x86 round-trip. Companion register form to #968 locked-memory operations.

Cross-cut discipline:
- Every issue closed via softarch → workerbee → debugger triangle.
- One debugger REJECT in-release (#978) fixed before landing — no placeholder shipped.
- Five backtrack issues filed during #970/#973/#974 and scheduled to v0.16 for elaborator + codegen follow-up.
- Additive-only Mnemonic / Operand growth held.
- SARIF snapshot regenerated at v0.16.0 (no new diagnostics; encoders only).

---

## v0.15.0 — NET-PRIMITIVES: bit ops, checksums, endian scalars (paideia-os network stack foundation)

**Released:** Tag pushed at PA-R15-011 closure (v0.15.0 release).

Net-primitives release. 11 planned issues + 2 in-flight backtracks filed. Focus is the encoder + stdlib substrate for the paideia-os network stack: bit rotation, atomic increment/decrement/fetch-and-add, carry-chain arithmetic, byte swap, population count, plus stdlib forward-declarations for byte parsing, IPv4 checksum, per-CPU counters, and the @jump_table attribute for O(1) protocol dispatch.

  Encoder additions:
    PA-R15-001 (#956)  bswap r32                           — bswap_d mnemonic, 0F C8+rd no REX.W.
    PA-R15-002 (#957)  lock xadd [mem], r32/r64            — fetch-and-add for shared counters.
    PA-R15-003 (#958)  lock add/sub [mem], imm8/imm32/r64  — atomic increment/decrement w/ smart imm8/imm32 select.
    PA-R15-004 (#959)  rol/ror r32/r64, imm8/cl            — bit rotation, short-form D1 for imm=1.
    PA-R15-005 (#960)  adc/sbb r32/r64, r/m32/r64          — carry-chain arithmetic (RM-encoded).
    PA-R15-006 (#961)  popcnt r32/r64, r/m32/r64           — F3 0F B8 /r, Nehalem+ baseline.

  Language + stdlib additions:
    PA-R15-007 (#962)  bytes.pdx — byte-parsing surface     — 14 fns u8/u16/u32/u64 BE/LE R/W.
    PA-R15-008 (#963)  checksum.pdx — RFC 1071 ipv4_checksum — forward-declared intrinsic.
    PA-R15-009 (#964)  @jump_table attribute                — parser+AST+diagnostics; codegen deferred to #1032.
    PA-R15-010 (#965)  percpu.pdx — GS-relative counter idiom — trait interface + design doc.
    PA-R15-011 (#966)  UDP echo canary                      — v0.15 canary combining the surface.

  Backtracks filed in-release (both open under v0.15 milestone; codegen work):
    PA-R15-009a (#1031) encode_jmp_mem_rip_index_scale primitive (FF 24 SIB + disp32).
    PA-R15-009b (#1032) @jump_table codegen — rodata table + memory-indirect jmp.

### Detailed bullets

- **PA-R15-011** (issue #966) — UDP echo canary trait declaration modelling IPv4+UDP surface via v0.15 stdlib shapes (bytes/checksum/percpu). Trait-only fixture; `check` and `build --emit elf64` both green. Debugger caught two false-green iterations (grammar mismatch, unresolved bare mnemonics) — both fixed before landing.
- **PA-R15-010** (issue #965) — percpu.pdx forward-declared PerCpuOps trait with percpu_inc/percpu_add, `!{Atomic, RawMem}` effect and `@{paideia.raw_mem}` capability. design/toolchain/percpu-idiom.md documents the planned lowering (F0 65 [REX] FF 04 25 disp32 for `lock inc gs:[disp32]`). Codegen deferred; interface stable.
- **PA-R15-009** (issue #964) — @jump_table attribute on match, between scrutinee and `{`. Parser + AST + P0270/P0271 diagnostics live now. P0272–P0275 registered in catalog; elaborator emission tracked by #1032. Density contract: `covered*2 >= range` AND `range <= 256`. Filed backtracks #1031 (missing FF 24 SIB primitive) and #1032 (codegen synthesis pass). Debugger caught false-green tests + broken fixture grammar + regressed SARIF snapshot + doc/catalog code mismatch across two iterations — all fixed.
- **PA-R15-008** (issue #963) — checksum.pdx forward-declared ChecksumOps trait with `ipv4_checksum(hdr: u64, len: u64) -> u16`. RFC 1071 reference-vector fixtures (8) exercise parse-cleanliness; adc-chain + fold lowering deferred to codegen.
- **PA-R15-007** (issue #962) — bytes.pdx forward-declared BytesOps trait with 14 fns (u8, u16/u32/u64 × BE/LE × R/W). Signatures use raw u64 addresses (no slice types yet parseable in .pdx). 6 IPv4 header fixtures document intended use. Capability `@{paideia.raw_mem}`.
- **PA-R15-006** (issue #961) — popcnt r32/r64, r/m32/r/m64. F3 prefix → REX → 0F B8 → ModR/M order per SDM §2.1.1. W32 REX suppression when no high registers. Nehalem+ CPUID baseline (paideia-os target).
- **PA-R15-005** (issue #960) — adc/sbb r32/r64, r/m32/r64. RM-encoded (opcode 13/1B → dst in ModR/M.reg, opposite of add/sub 01/29 MR forms). W32 REX-byte suppression preserved. Reads/writes CF.
- **PA-R15-004** (issue #959) — rol/ror r32/r64, imm8/cl. Short-form D1 automatically selected for imm=1. Non-CL/ECX count register rejected via `E0036: rol variable count requires CL`. imm outside i8 → `E0035`.
- **PA-R15-003** (issue #958) — lock add/sub [mem], imm8/imm32/r32/r64. 12 primitives with smart immediate selection: fits in i8 → 83+imm8; else fits in i32 → 81+imm32; else `E0033: imm out of i32 range`. `/0` (add) / `/5` (sub) digits; opcodes 83/81/01/29.
- **PA-R15-002** (issue #957) — lock xadd [mem], r32/r64. F0 [REX.W] 0F C1 /r. Scheduling class Other alongside LockCmpxchg/Xchg. iced round-trip asserts `has_lock_prefix() == true`.
- **PA-R15-001** (issue #956) — bswap r32 (bswap_d mnemonic). 0F C8+rd with optional REX.B for r8d..r15d; REX.W never set (else decodes as bswap r64). All 16 GPRs verified via iced round-trip.

Cross-cut discipline:
- Every issue closed via softarch → workerbee → debugger triangle.
- Two debugger REJECTs in-release (#964, #966) fixed before landing — no placeholder shipped.
- Two backtrack issues filed during #964 and scheduled to milestone v0.15 for codegen follow-up.
- Additive-only Mnemonic / Operand growth held.
- SARIF snapshot regenerated at v0.15.0 including P0270–P0275.

---

## v0.14.0 — DRIVER-SUBSTRATE: MMIO, ring buffers, fnptr in unsafe (paideia-os drivers foundation)

**Released:** Tag pushed at PA-R14-012 closure (v0.14.0 release).

Driver-substrate release. 12 planned issues + 1 in-flight backtrack landed. Focus is idiomatic MMIO, cache-control ops, ring buffer synthesis, driver-side effect vocabulary, and first-class optimization pipeline.

  Encoder additions:
    PA-R14-001 (#944)  mov_[bwdq] narrow-width mem stores  — store-form counterpart to v0.13 #930.
    PA-R14-002 (#945)  mov r32,[mem] audit + tests         — audit-only end-to-end coverage.
    PA-R14-002b (#1030) mov [rip+sym] narrow-width         — surfaced during #945 audit; landed in-release.
    PA-R14-003 (#946)  movnti [mem], r32/r64               — non-temporal store.
    PA-R14-004 (#947)  sfence / lfence                     — store + load barriers.
    PA-R14-005 (#948)  wbinvd/invd/clflush/clflushopt       — cache-control instructions.
    PA-R14-006 (#949)  prefetch[nta/t0/t1/t2] family       — cache-hint instructions.

  Language + toolchain additions:
    PA-R14-007 (#950)  MMIO helper stdlib skeleton         — trait MmioOps + capability paideia.mmio.
    PA-R14-008 (#951)  @ring(slots=N, slot_size=M)         — first 1-to-N attribute synthesis.
    PA-R14-009 (#952)  fnptr dispatch unsafe pattern docs  — combines pa-r13-003 with unsafe blocks.
    PA-R14-010 (#953)  driver-side effect vocabulary       — MmioRead/Write, CachePolicy, NonTemporal, DmaBarrier.
    PA-R14-011 (#954)  peephole cmp reg,0 -> test reg,reg  — first optimization pass. -O 1 flag.
    PA-R14-012 (#955)  AHCI FIS driver corpus integration test — v0.14 canary.

### Detailed bullets

- **PA-R14-012** (issue #955) — AHCI FIS ring driver stub + integration test. Composes @ring synthesis, mov_q stores, movnti/clflush/sfence, cmp/jz dispatch, register-offset constants in .rodata. First real cross-feature exercise; designated v0.14 canary.
- **PA-R14-011** (issue #954) — Peephole `cmp reg, 0` → `test reg, reg` optimization. First optimization pass in the pipeline. New `-O/--optimize <level>` CLI flag (default 0). Rewrite fires when cmp with imm 0 is followed by jz/jnz/je/jne. Correctness: test and cmp both clear CF/OF and set ZF/SF/PF identically for zero comparison. Saves 4 bytes per site. Debugger caught 2 in-flight bugs: CLI plumbing was missing in first pass; instruction_table was cloned BEFORE optimization in second pass (stale IR bug — silent no-op). Both fixed before landing.
- **PA-R14-010** (issue #953) — Driver-side effect vocabulary. Adds CachePolicy, NonTemporal, DmaBarrier to abi.pdx alongside #950's MmioRead/MmioWrite. Documentation covers composition rules and consumer map. Effect registry interning + signature composition deferred to v0.15+. Debugger caught invalid `.pdx` fixture syntax (`effect Name = {}` vs correct `effect Name { }`) — fixed before landing.
- **PA-R14-009** (issue #952) — Fnptr dispatch unsafe pattern docs + 11 integration tests. Documents 4 canonical dispatch shapes: reg-indirect load+call, memory-indirect base+disp, SIB table dispatch, RIP-relative. Combines pa-r13-003 (indirect call) with unsafe-block source. First-class typed fn-ptr support deferred to v0.17 pa-r17-004.
- **PA-R14-008** (issue #951) — `@ring(slots=N, slot_size=M)` attribute. First 1-to-N attribute synthesis in paideia-as: a single Let with @ring emits 4 symbols (_slots BSS align 64, _head/_tail .data, _mask .rodata = slots-1 LE). Parser diagnostics P0253/P0260/P0261. E2E ELF verification. Debugger caught missed SARIF snapshot regen.
- **PA-R14-007** (issue #950) — MMIO helper stdlib skeleton. Trait MmioOps with 8 fn signatures (r8/r16/r32/r64 × read/write) carrying !{RawMem, MmioRead|Write} and @{paideia.mmio}. Capability paideia.mmio added to BUILTIN_CAPABILITIES. Effect declarations MmioRead/MmioWrite added to abi.pdx.
- **PA-R14-006** (issue #949) — `prefetchnta/t0/t1/t2` family. 4 flat Mnemonic variants; arity 1 with /0../3 opcode extension. Debugger caught missing MNEMONIC_TABLE entries + missing iced round-trip in first pass; fixed before landing.
- **PA-R14-005** (issue #948) — `wbinvd`, `invd`, `clflush [mem]`, `clflushopt`. Full cache-control instruction set. arity-0 pair + arity-1 pair with SIB variants.
- **PA-R14-004** (issue #947) — `sfence` (0F AE F8) + `lfence` (0F AE E8). Completes the fence trio with the pre-existing mfence.
- **PA-R14-003** (issue #946) — `movnti_d` / `movnti_q` non-temporal stores. Mnemonic::Movnti{width}; 4 primitives (base+disp + SIB × W32 + W64).
- **PA-R14-002b** (issue #1030) — `mov r{8,16,32,64}, [rip + sym]` narrow-width RIP-relative loads. encode_mov_sized was missing arms for MemRipRel/MemRipRelSym at narrow widths; only W64 went through the pre-existing rip-relative path. Filed by workerbee during pa-r14-002 audit; retired in-release.
- **PA-R14-002** (issue #945) — Full mov r32, [mem] audit. Load-form narrow-width paths already worked (delivered as part of #930); this issue landed 8+2 tests covering the r32 load-form surface + surfaced the rip-relative gap #1030.
- **PA-R14-001** (issue #944) — `mov_[bwdq] [mem], imm` distinct-mnemonic store forms. Zero IR schema change (reuses Mnemonic::MovSized{width}). First workerbee attempt tried to extend Operand::MemSib with a `size_hint` field — cascaded into ~20 struct-literal sites and syntax errors from botched sed. Reverted; redesigned to the mnemonic-only approach. Landed clean with 16 tests.

## v0.13.0 — GAP-CATCH: R14B workaround-retirement wave (paideia-os user substrate)

**Released:** Tag pushed at PA-R13-014 closure (v0.13.0 release).

R14B-cycle encoder + elaborator additions and bug fixes commissioned by paideia-os R14B (higher-half kernel → shell demo). Fourteen planned issues + one in-flight backtrack landed. Retires the three biggest cross-repo escalations filed during paideia-os R14B (paideia-os#927 narrow-load, #928 REX.B SIB drop, #929 indirect call) plus every workaround pattern noted in `design/roadmap/paideia-as-tactical-issues.md` §3.

  Encoder additions:
    PA-R13-001 (#930)  narrow-width mov r8/r16/r32,[mem]  — retires paideia-os#927.
    PA-R13-002 (#931)  REX.B on SIB base + dest ModR/M    — retires paideia-os#928.
    PA-R13-003 (#932)  indirect call [mem] and call reg   — retires paideia-os#929.
    PA-R13-004 (#933)  ud2 (0F 0B)                        — enables unreachable-tail idiom.
    PA-R13-005 (#934)  dec/inc r64 (REX.W FF /1, /0)      — retires sub-1/add-1 loop workarounds.
    PA-R13-006 (#935)  test r64, imm32 (REX.W F7 /0)      — retires and+cmp workaround.
    PA-R13-007 (#936)  test r/m64, r64 audit + tests      — audit-only (already existed).
    PA-R13-008 (#937)  cld / std (FC / FD)                — direction-flag discipline.
    PA-R13-009 (#938)  imul three-operand form audit      — audit-only + test coverage.
    PA-R13-011 (#940)  rep_movsb robustness audit         — audit-only (v0.12 label-drain fix was the real cure).
    PA-R13-012 (#941)  rep_stosq robustness audit         — audit-only, same story.
    PA-R13-013 (#942)  setcc r8 family (16 conditions)    — via Mnemonic::Setcc(Cond), mirrors Jcc(Cond).
    PA-R13-014 (#943)  bswap r64 (REX.W 0F C8+rd)         — endianness conversion substrate.

  Elaborator additions:
    PA-R13-010 (#939)  or/and/xor r64, imm64 macro-expansion via movabs r11 + reg-reg — retires mov+shl+or workaround.

  Backtracks addressed in-release:
    PA-R13-001b (#1029) SIB base=RBP/R13 disp=0 escape — centralised SIB tail into emit_mem_sib_disp() reused by 5 call sites.

### Detailed bullets

- **PA-R13-014** (issue #943) — `bswap r64` (REX.W 0F C8+rd). Endianness conversion; no ModR/M byte (opcode-plus-register form). Byte-exact + iced round-trip; 16-register length sweep. `bswap rax` = `48 0F C8`; `bswap r15` = `49 0F CF`. Substrate for future network stack (Phase 8) and disk-format code.
- **PA-R13-013** (issue #942) — SETCC family via `Mnemonic::Setcc(Cond)`. Extended `Cond` enum with `Parity`/`NotParity` (for setp/setnp). One variant + payload avoids 16-mnemonic bloat; aliases (setz/sete, seta/setnbe, setb/setc/setnae, ...) share IR variants. Encoder primitive derives SETCC opcode from JCC opcode (SDM invariant `SETCC = JCC + 0x10`). RegId sentinel range 33..36 for spl/bpl/sil/dil (bare REX required). 21 tests: byte-exact for all 16 conditions + 4 iced round-trip.
- **PA-R13-012** (issue #941) — `rep_stosq` audit-only. Encoder was correct (`F3 48 AB`); R14B workaround in elf_lite_load was stale. Added tests/build-emit/rep_stosq_smoke.pdx + integration driver + negative encoder unit test. Follow-up: retire elf_lite manual qword zero loop in paideia-os.
- **PA-R13-011** (issue #940) — `rep_movsb` audit-only. Encoder correct (`F3 A4`); R14B workaround was working around v0.12's label-drain bug (fixed in v0.12 #924), not a rep_movsb defect. Same treatment: fixture .pdx + Rust driver + negative encoder unit test. Follow-up: retire elf_lite byte-copy loop in paideia-os.
- **PA-R13-010** (issue #939) — `or/and/xor r64, imm64` macro-expansion. Elaborator-level 1→2 expansion at Instruction-build time (in unsafe_walker's retarget block, next to MovSized). Reserves R11 as expander scratch; collision guard emits diagnostic 1615 when dst == r11. Trigger: `mnemonic ∈ {Or, And, Xor}` ∧ `[Reg, Imm64(v)]` ∧ `v != (v as i32 as i64)`. Emits `movabs r11, imm64; <op> dst, r11`. Labels alias to the movabs (head of expansion). Follow-ups filed: dynamic scratch rotation when dst == r11 (avoid E1710 fatal); unsafe-block r11 clobber-audit (W1711). Retires the paideia-os workaround pattern where 64-bit immediate bit-packing (aspace_map MAP_HUGE sentinel, tss.pdx IOMAP_BASE, idt.pdx IST masks) was emulated via mov+shl+or.
- **PA-R13-009** (issue #938) — Three-operand `imul r64, r/m64, imm8/imm32` audit-only. Primitives already existed (encode.rs:593/609); dispatch correctly selected imm8 form when `imm == (imm as i8 as i64)`. Added 14 new tests to `tests/imul_three_op.rs`: spec vectors, boundary quartet (±127/128, -129), REX.R+REX.B combinations, 4 iced round-trip. Retires the elf_lite_load two-register `mov r11, 56; imul r10, r11` workaround pattern.
- **PA-R13-008** (issue #937) — `cld` (0xFC) and `std` (0xFD). 1-byte arity-0 mnemonics; extends encode_zero_operand sentinel table (0x84 → CLD, 0x85 → STD). Retires the paideia-os workaround where elf_lite_load relied on the SysV kernel-entry DF=0 assumption instead of emitting explicit `cld` before `rep_movsb`. 6 tests: byte-exact + mode-agnostic + iced round-trip.
- **PA-R13-007** (issue #936) — `test r/m64, r64` reg-reg form audit-only. `test_reg64_reg64` already existed at encode.rs:1441. Added 8 tests to `tests/test_reg.rs`: 6 byte-exact spanning all 4 REX combinations + 2 iced round-trip. Prepares peephole lowering `cmp r,0 → test r,r` deferred to v0.14.
- **PA-R13-006** (issue #935) — `test r64, imm32` (REX.W F7 /0). Special-cases RAX to short form (`48 A9 <imm32>`, 6 bytes); other GPRs use general form (`REX.W F7 /0 modrm <imm32>`, 7 bytes). Values > i32 range → `EncodeError::Unsupported` (no imm64 direct encoding — the elaborator's imm64 macro-expansion at #939 doesn't apply to TEST; imm64 test emulation is the "and+cmp workaround" pointed at by the error message). No 83 /X ib subgroup for TEST. 14 tests: 4 required byte-exact vectors + rax short-form guard + i32 boundary tests + 3 iced round-trip.
- **PA-R13-005** (issue #934) — `dec` and (scope-expanded) `inc` r64. Both encode as REX.W FF /1 and /0 respectively (differ only by ModR/M reg field). Legacy 40+rd / 48+rd short forms deliberately avoided — those bytes are repurposed as REX prefixes in long mode. Retires the paideia-os workaround pattern where loop counters used `sub r,1` instead of `dec r` (see paideia-os#512, #521). 16 tests spanning both mnemonics × 4 REX shapes + iced round-trip.
- **PA-R13-004** (issue #933) — `ud2` (0F 0B). Undefined instruction, always raises #UD. Enables idiomatic unreachable-tail slots after iretq / sysretq / any never-return sink. Retires the paideia-os workaround at enter_userland_initial (which used `hlt` because ud2 was absent). Once paideia-os bumps the submodule, that site can express `ud2` and get real #UD handling via the wired handle_ud (from paideia-os#644 IDT vector wiring). Arity-0 sentinel pattern.
- **PA-R13-003** (issue #932) — Indirect `call [mem]` and `call reg` (retires paideia-os#929). New IR variant `Operand::MemRipRelSym { name, addend }` disambiguates bracketed `[rip + sym]` from bare `SymbolRef`; parser change makes bare-symbol path unambiguously `SymbolRef`, bracketed path unambiguously `MemRipRelSym`. Four new encoder helpers: `call_reg64`, `call_mem_base_disp`, `call_mem_sib_disp`, `call_mem_rip_rel`. `encode_call` gains 5 new arms (Reg, base+disp MemSib, indexed MemSib, MemRipRel, MemRipRelSym). Ripple: parallel `MemRipRelSym` arms added to `encode_mov`, `encode_lea`, `encode_lgdt`, `encode_lidt`. Unblocks paideia-os syscall dispatch table (paideia-os#536) and all future function-pointer tables (VFS vops Phase 6, driver ops Phase 7, UEFI protocols Phase 12, WASM opcode dispatch Phase 10).
- **PA-R13-002** (issue #931) — REX.B on SIB base + dest ModR/M reg field (retires paideia-os#928). `emit_indexed_load` / `emit_indexed_store` were dropping REX.R (silently forcing dest to RAX) AND REX.B (aliasing r12→rsp, r13→rbp). Fixed both helpers with real dest/src param; W8 special case forces REX prefix for r8-r15 to select SPL/BPL/SIL/DIL over AH/CH/DH/BH. `encode_mov` SIB-load path redirected to pre-existing `mov_reg64_mem_sib_disp` (which already computed all four REX bits correctly). `encode_lea` SIB path refactored to delegate to `emit_mem_sib_disp` (made pub(crate)) for free RBP/R13 disp=0 escape. Retires the aspace_teardown 4-level SIB workaround from paideia-os R15.M1 (silent r12→rsp aliasing).
- **PA-R13-001b** (issue #1029, in-flight backtrack) — SIB base=RBP/R13 with disp=0 escape (Intel SDM Vol 2 §2.1.5 Table 2-3). Both new `mov_reg_mem_sib_disp_sized` from #930 AND pre-existing `mov_reg64_mem_sib_disp` / `mov_mem_sib_disp_reg64` / `emit_indexed_load` / `emit_indexed_store` were choosing mod=00 purely from `disp == 0`, without the RBP/R13 escape (which needs mod=01 with disp8=0 to distinguish from "no base, disp32 follows"). Centralized SIB tail into `emit_mem_sib_disp` helper; refactored 5 call sites. Filed by workerbee during #930 review; landed in-release before continuing (backtracking discipline).
- **PA-R13-001** (issue #930) — narrow-width `mov r8/r16/r32, [mem]` (retires paideia-os#927). Reuses existing `Mnemonic::MovSized{width}` (was imm-only) by extending its operand-shape ladder; no new IR variant. Elaborator retargets `Mov [Reg, MemSib]` to `MovSized{width}` when destination register name resolves to a narrow width via `register_name_width`. Four new encoder primitives: `mov_reg8_mem_base_disp` (8A /r), `mov_reg16_mem_base_disp` (66 8B /r), `mov_reg32_mem_base_disp` (8B /r, no REX.W), `mov_reg_mem_sib_disp_sized` (width-parameterized SIB). W64 delegates to existing helpers for byte-identical regression. AH/CH/DH/BH guard: EncodeError when W8 dest RegId 4-7 combined with REX-requiring memory. Adds T0533 diagnostic (warn-only in v0.13) for width mismatch. Retires the paideia-os masked-read workaround at 9+ sites in `src/kernel/core/loader/elf_lite.pdx`. 28 tests: 24 byte-exact + 4 iced round-trip.

## v0.12.0 — R13 encoder-gap batch (paideia-os SMP/security substrate)

**Released:** Tag pushed at PA-R13-011 closure (v0.12.0 release).

R13-cycle encoder additions and bug fixes commissioned by paideia-os R13 preflight and R14 kickoff. Nine encoder items landed:

  Encoders added:
    PA-R13-001 (#914)  ltr r16              — TSS load; unblocks ring-3 exception delivery.
    PA-R13-002 (#915)  [gs:.] / [fs:.]      — segment-prefix memory operand for per-CPU state.
    PA-R13-003 (#916)  xchg [mem], r64      — atomic exchange; spinlock acquire.
    PA-R13-004 (#917)  lock cmpxchg [m], r64— compare-and-swap; CAS-based spinlocks.
    PA-R13-005 (#918)  mfence               — memory ordering barrier; TLB shootdown handshake.
    PA-R13-007 (#920)  fxsave / fxrstor     — FPU state save/restore; context switch + signals.
    PA-R13-010 (#923)  sub r64, imm8/imm32  — immediate subtraction; retires add-r,0xFF...FF workaround.

  Bug fixes:
    PA-R13-008 (#921)  mutable-scalar literal → .data (was .rodata; would fault under SMEP + W^X).
    PA-R13-011 (#924)  back-to-back label aliasing (was silently dropping preceding label).

Also included: PA-R12-001..004, PA-R11-006, PA10-006w/x/y, PA-R10-001, #872 canary — post-v0.11.0 patches that were bundled with this release.

### Detailed bullets

- **PA-R13-008** (issue #921) — `pub let mut X : u64 = <literal>` now emits to `.data` instead of `.rodata`. Root cause: two branches in `crates/paideia-as/src/cmd_build.rs` (`IrKind::Literal` and `IrKind::ArrayLit`) unconditionally called `DataEntry::new_rodata(...)` without consulting `let_meta().mutable`, while the sibling `IrKind::StringLiteral` branch (added in PA-R12-001) already had the correct mutable-aware routing. Fix: gate DataEntry construction on `let_meta().mutable` in both branches, mirroring StringLiteral. Impact: mutable-scalar and mutable-array globals with literal initializers now land in a proper `.data` PT_LOAD segment; previously they were writable only because paideia-os's boot_stub identity map lacked W^X enforcement, and would have faulted once SMEP + W^X activated. Test coverage in `build_emit_pa_r13_008_mut_literal_data.rs`: `pub let mut u64 = 0` → `.data`, `pub let u64 = 0` → `.rodata` (no over-correction), `pub let mut [u64; N] = uninit` → `.bss` (Placeholder branch unaffected), `pub let mut [u64; N] = [...]` → `.data` (ArrayLit branch). Architectural smell called out for a follow-up: `EmitWalker::populate_data_table` implements the correct routing but is only referenced from unit tests; `cmd_build.rs` re-implements the walk inline and drifted. Recommend unifying in a follow-up.
- **PA-R13-011** (issue #924) — back-to-back labels in unsafe blocks now alias correctly to the next instruction. Before this fix, `label1: label2: mov ...;` silently dropped `label1` because the elaborator's Pass 2 stored the pending label in a scalar `Option<String>` and each new label declaration overwrote the previous one; `mov` only got `label2`, and any jump to `label1` emitted U1610 "unresolved label 'label1'". Fix: replaced the scalar with a `Vec<String>` "pending_labels" list; every label pushes; the next instruction consumes the whole list, aliasing all names to the same `IrNodeId` (→ same byte offset). Retires the paideia-os workaround pattern of duplicating identical `mov rax, 0; ret` blocks under each error tail label (see paideia-os #430 kind_process.pdx). Single-site fix in `crates/paideia-as-elaborator/src/unsafe_walker.rs` Pass 2 loop; parser, encoder, and downstream fixup passes untouched. Test coverage: unit tests verify Vec drain behavior (`pass_two_pending_labels_is_vec`, `pass_two_label_drain_consumes_all`, `pass_two_label_clear_on_encode_fail`); integration test at `tests/build-emit/back_to_back_labels.pdx` exercises the full parser → elaborator → encoder pipeline with two-label and three-label sequences.
- **PA-R13-010** (issue #923) — `sub r64, imm8` (REX.W `83 /5 ib`) and `sub r64, imm32` (REX.W `81 /5 id`) immediate forms added to encoder. Mirrors the existing `add r64, imm8`/`imm32` primitives at `encode.rs:1312`/`1326`; only delta is the ModR/M reg-field extension (`/0` → `/5`, base byte `0xC0` → `0xE8`). `encode_sub` gains the `[Reg, Imm64]` arm with the identical range-selection predicate as `encode_add`: values in -128..=127 take the 4-byte 8-bit form and record a tightening; values in i32::MIN..=i32::MAX take the 7-byte 32-bit form and record a tightening; values outside i32 return `Unsupported("64-bit immediate sub not yet supported")`. Register coverage: rax, rcx, r9, r12 (byte-exact) + iced-x86 round-trip. No new mnemonic variants — `Mnemonic::Sub` already carried arity-2 and 10-byte estimated size. Unblocks paideia-os R13 handler prologues that shrink RSP by small immediates (issue #430).
- **PA-R13-007** (issue #920) — `fxsave [base + disp]` and `fxrstor [base + disp]` (floating-point state save/restore) one-operand instructions added to encoder. Encoding: `0F AE /0` for fxsave, `0F AE /1` for fxrstor (9-byte upper bound). REX.B for r8–r15 base; no REX.W. Saves/restores x87/MMX/SSE state to/from 512-byte memory region. Mnemonic table entry added; IR arity 1; estimated size 9 bytes. Scheduling pass treats as Other (conservative FP state access). Test coverage: 12 byte-exact tests (fxsave: `[rdi]`, `[rdi+8]`, `[r8]`, `[rsp]`, `[rbp]`, `[r15+0x100]`; fxrstor: same 6 bases) + 2 iced-x86 round-trip tests + 1 negative shape test (rejects reg operand). Unblocks paideia-os R13 m2-002 FP state management in context save/restore.
- **PA-R13-005** (issue #918) — `mfence` (memory fence) zero-operand instruction added to encoder. Encoding: `0F AE F0` (3 bytes). Serializing memory barrier: all preceding loads and stores complete before subsequent ones. Mnemonic table entry added; IR arity 0; estimated size 3 bytes. Scheduling pass treats as Other (conservative barrier). Test coverage: 2 tests (byte-exact `0F AE F0` + iced-x86 round-trip). Unblocks paideia-os R13 m2-002 memory barrier support.
- **PA-R13-004** (issue #917) — `lock cmpxchg [base + disp], reg64` (locked compare-and-swap) two-operand instruction added to encoder. Encoding: `F0 REX.W 0F B1 /r` (10-byte upper bound). Compares implicit RAX with r/m64; if equal writes reg64, else loads r/m64 into RAX. Memory form requires LOCK prefix (F0); register-register form unsupported in R13. Mnemonic table entry added; IR arity 2; estimated size 10 bytes. Scheduling pass treats as Other (conservative atomic). Test coverage: 4 byte-exact tests (`[rdi], rcx`; `[rdi+8], r10`; `[r8], rcx`; `[rsp], rax`) + 1 iced-x86 round-trip verifying `has_lock_prefix()`. Unblocks paideia-os R13 m2-002 atomic compare-and-swap operations.
- **PA-R13-003** (issue #916) — `xchg [base + disp], reg64` (exchange register with memory) two-operand instruction added to encoder. Encoding: `REX.W 87 /r` (8-byte upper bound). Memory form is implicitly locked per Intel SDM Vol 2A — no explicit LOCK prefix required. Register-register form unsupported in R13. Mnemonic table entry added; IR arity 2; estimated size 8 bytes. Scheduling pass treats as Other (conservative atomic). Test coverage: 6 byte-exact tests (`[rdi], rax`; `[rdi+8], r10`; `[r8], rax`; `[rdi], r15`; `[rsp], rax`; `[rbp], rax`; all with SIB/BP escape handling) + 1 iced-x86 round-trip. Unblocks paideia-os R13 m2-002 atomic exchange operations.
- **PA-R13-002** (issue #915) — GS/FS-relative memory operands `[gs:...]` and `[fs:...]` with segment prefix emission (0x65/0x64). AST SegPrefix enum added; parser detects `gs:` or `fs:` token pair after `[` and captures segment. Elaborator translates AST SegPrefix to IR SegPrefix; wraps inner operand (MemSib, MemDisp, MemRipRel) in new Operand::MemSeg variant. Encoder pre-pass: finds MemSeg operand, emits prefix byte, unwraps inner, and shifts reloc/label offsets by +1. MemSeg pattern-matches applied conservatively (passthrough or skip) in analysis passes per softarch design. Rejects gs-relative symbol references (deferred). Test coverage (`crates/paideia-as-encoder/tests/gs_relative.rs`, 11 tests, byte-exact): `mov`/`lea` load and store forms with `[gs:reg+0]`, `[gs:reg+disp8]`, `[fs:reg+0]`, `[gs:reg+index*scale+disp]` (positive and negative disp, scale 2 and 4), REX.R+REX.B combined (`r10`/`r9`), and store direction (`[gs:reg+disp], reg`); 2 iced-x86 round-trip tests confirm `decoded.segment_prefix()` is `GS`/`FS`. Known gap (pre-existing, not introduced here): the disp32-only/no-base SIB form (`[gs:0]`, `[gs:absolute]`) is undeliverable because `Operand::MemSib` requires a base register and the no-base `Operand::MemDisp` variant has no `mov`/`lea` encoder support at all yet — tracked as a follow-up on `MemDisp` encoding, not part of this ticket.
- **PA-R13-001** (issue #914) — `ltr r16` (load task register) mnemonic added to encoder. Encoding: `0F 00 /3` per Intel SDM Vol 2A; REX.B (0x41) prepended for r8–r15; no REX.W. Register operand collapses onto `RegId(0..15)` via `register_name_to_regid`, so `ltr rax` / `ltr ax` / `ltr r10` all resolve identically and emit the 16-bit form the SDM mandates. Corrects the paideia-os R13 arch-pins audit's `/1` opcode extension and its `ltr r10 → 0F 00 D2` byte sequence (which would actually decode as `lldt dx`); correct `ltr r10` encoding is `41 0F 00 DA`. Register coverage: ax, cx, r8, r10, r15 (byte-exact + iced round-trip). Unblocks paideia-os #424 (TSS install + `ltr`).
- **PA-R12-004** (issue #913) — Pure function bodies containing `if`/`match`/`while`/`loop` expressions now fail elaboration with diagnostic T0532 instead of silently compiling to sequential `mov rax, imm64` instructions with no branching or `ret`. Root cause: `lower_ast_to_ir` does not transfer children for `ExprData::If` (emit_walker sees Branch nodes with 0 children); combined with a skeletal Branch lowering that assumes the condition is already in RAX, the emitter silently drops the fn body and points the symbol at unrelated module-level constant loads. Full Option A lowering (evaluate condition into RAX, emit test/jcc, walk arm bodies, merge into ret) is tracked as a follow-up on #913. Interim: wrap the body in `unsafe { block: { ... } }` (the pattern every existing paideia-os handler uses). Reported from paideia-os R12 m5-001 (paideia-os #412) via request_mmio_mapping compiling to sequential movabs causing infinite loop in cap_dispatch_smoke. **Superseded by PA-R17-012 (#990): T0532 stub retired; control-flow support in pure functions now available.**
- **PA10-006x** (issue #877) — `unsafe_walker::try_parse_symbol_memory` now packs an addend from all sum-of-terms shapes containing `rip`, not just `[rip + sym]`. Supported: `[rip + sym + N]`, `[rip + sym - N]`, `[rip + (sym + N)]`, `[(rip + sym) + N]`, and commuted `[N + rip + sym]`. Previously these all emitted `SymbolRef { addend: 0 }`, dropping the displacement silently. Encoder already honors `addend` (#876); no encoder change required. Addend overflow of `i32` is now detected and rejected instead of truncated.
- **PA10-006w** (issue #876) — `mov [rip + sym], r64` store form (REX.W 89 /r rip-relative). Symmetric to the existing `mov r64, [rip + sym]` load; opcode 0x8B → 0x89, REX.R still tracks the register operand (now the source). Emits R_X86_64_PC32 with -4 field bias. Paideia-os boot path previously worked around the missing form via `lea r_scratch, [rip + sym]; mov [r_scratch], src`; direct store now available. Register coverage: rax, rdi, r8 (byte-exact) + rax (iced-x86 roundtrip).
- **PA-R10-001** (issue #908, commit b1ecea7) — SIB+BP escape encoding bug fix. RSP base always emits SIB byte escape; RBP base with disp=0 forces mod=01/disp8=0. Reported from paideia-os R10 substrate audit.
- **PA-R12-002** (issue #911) — REX.X now emitted for r8-r15 as SIB index register in `mov r64, [base + index*scale]` (and 8/16/32-bit variants) and the symmetric store form. Bug: `emit_indexed_load` / `emit_indexed_store` hard-coded the REX prefix and dropped the SIB.index high bit, silently masking r8-r15 to r0-r7. Reported from paideia-os R12 m3-001 (paideia-os #408) via `cap_handler_page`'s `mov rax, [rsi + r9 * 8]` producing `48 8B 04 CE` instead of `4A 8B 04 CE`. REX.B for r8-r15 as base and REX.R for r8-r15 as dest in `emit_indexed_*` remain out of scope for this fix (tracked separately).
- **PA-R12-001** (issue #910) — `pub let X : [u8; N] = "string"` inside `module` now emits a `.rodata` symbol. Bug: cmd_build.rs's RHS data-table cascade handled Literal/ArrayLit/Placeholder branches but silently dropped StringLiteral, producing no symbol despite clean compilation. Reported from paideia-os R12 m1-002 (paideia-os #405) tags.pdx. Fallback B in paideia-os moved 6 tag strings into boot_stub.S; that fallback can now revert to inline .pdx form. Byte payload is truncated to declared N (if literal is longer) or zero-padded to N (if shorter). Immutable → .rodata; mutable → .data.
- **PA-R11-006** (issue #909) — `div r64` (REX.W F7 /6) and `idiv r64` (REX.W F7 /7) mnemonics added to the encoder surface. Bug: unsigned/signed 64-bit divide had no IR variant, no MNEMONIC_TABLE entry, and no encoder wrapper, so `unsafe { div rcx }` failed at elaboration. Defensive filing during R11 (hex TICK-counter workaround didn't need divide, non-blocking); paideia-os R12+ needs divide for decimal counters. Follows Not's REX.W F7 /N form. Register coverage: rax, rcx, rbx, r8, r15 (byte-exact + iced roundtrip).
- **Issue #872: pml4/pdpt symbol canary** — Cross-repo regression test for paideia-os boot_stub.S page-table symbol sizing. Test GAS-assembles boot_stub.S and validates `pml4` and `pdpt` symbols each reserve at least 4096 bytes via address arithmetic (symbol start to next symbol in section or section end). Uses address arithmetic rather than st_size because GAS `.skip N` emits st_size=0, making size unreliable. Canary guards against silent truncation of page-table declarations in boot-phase allocation. Test added to paideia_os_phase1_rebuild.rs.
- **PA10-006y** (issue #878) — Per-symbol alignment attribute `@align(N)` for item-level let declarations. Postfix syntax `let mut pml4 : [u64; 512] = uninit @align(4096)` drives explicit alignment on data symbols. Widened DataEntry.align from u8 to u32 to support alignment up to 2^30 bytes. Parser validates power-of-two and range [1, 2^30]; AST thread extracts align and seeds let_meta; routing blocks use explicit_align with sensible defaults (8 for Placeholder/Literal/ArrayLit, 1 for StringLit). Three new parser diagnostics: P0250 (unknown attribute), P0251 (malformed syntax), P0252 (invalid value). Unblocks paideia-os page-table symbol declaration with explicit 4096-byte alignment in boot_stub kernel.
- **PA-R12-003** (issue #912) — Hex literals with top bit set (values > 0x7FFF_FFFF_FFFF_FFFF) silently encoded as 0. `mov rax, 0xFFFFFFFFFFFFFFFD` now correctly emits `48 b8 fd ff ff ff ff ff ff ff` instead of `48 b8 00 00 00 00 00 00 00 00`. Root cause: both `unsafe_walker::extract_integer_from_span` and `cmd_build::parse_integer_literal` used `i64::from_str_radix`, which rejects values > i64::MAX. Both now use `u64::from_str_radix` for hex/oct/bin with bit-preserving `as i64` cast. Decimal parsing unchanged. Also replaces `-n` with `n.wrapping_neg()` on negative-decimal reconstruction to fix latent `i64::MIN` panic. Reported from paideia-os R12 m3-002 (paideia-os #409) via INVOKE_DENIED (0xFFFFFFFFFFFFFFFD) silently returning 0.

## v0.11.0 — Phase 15 m6 round: 32-bit mode encoding substrate complete (v1.5 closure)

**Released:** Tag pushed at m6-003 closure (v0.11.0 release).

paideia-as v1.5 round closes Phase 15 m6 feature work. Scope: 32-bit mode (Mode32) support across the encoder surface, enabling boot-stub x86 assembly to be targeted via `.pdx` substrate (deferred pending cross-module symbol export). Phase 15 m1–m6 implements real 32-bit instruction dispatch, symbol-relative memory operands with offsets, and supervisor-mode roundtrip verification.

### Milestones

- **PA15-m1-001 — bits surveyor** — Document 32-bit mode implications across elaborator/encoder/emitter; establish Mode16/Mode32/Mode64 enum in IR; lay ground for multi-mode instruction dispatch.
- **m2-001 — #![bits=N] inner attribute** — Module-level bits annotation; parser integration; per-module InstrMode enumeration + propagation to root Instruction IR nodes.
- **m2-002 — InstrMode field on Instruction** — Add InstrMode to Instruction IR type; encoders dispatch on InstrMode; m2-002a follow-up: scope-stack bits propagation (interim layering).
- **m3-001 — mode-aware mov r32 dispatch** — Real Mov r32, r32/imm32 forms with Mode32-aware encoding; operand width inference; register mapping updates.
- **m3-002 — mov r32, [abs32]** — Memory-source forms for 32-bit registers in Mode32; absolute addressing [abs32] support with relocation handling.
- **m3-003 — mov [abs32], imm32** — Memory-destination register encoding for Mode32; immediate-to-memory stores with width inference.
- **m3-004 — or r32, imm8/imm32** — Bitwise-or for 32-bit registers; sign-extended immediates; mode-dependent encoding variants.
- **m4-001 — lgdt [abs32]** — Descriptor-table load (supervisor mnemonic) with Mode32 addressing; GDT entry relocation support.
- **m4-002 — mode-agnostic supervisor verification** — 10-test corpus verifying 32-bit supervisor mnemonics (lgdt, lidt, ltr, movzx, etc.); cross-mode semantic equivalence checks.
- **m5-001 — symbolic ljmp Abs32 reloc** — Far-jump relocation for Mode32 selectors + offsets; PLT32 relocation in boot stubs; selector encoding.
- **m5-002 — mov sreg, r16** — Segment-register moves for 16-bit operands; instruction-form selection based on width; cross-module symbol reference plumbing.
- **m6-001a — [sym + N] parser/lowering** — Parse memory operand with symbol + offset; lower to MemoryOperand with symbol reference + displacement; elaborator symbol lookup + offset integration.
- **m6-001b — ljmp selector,offset parser tests** — Parser surface for ljmp with explicit selector,offset form; semantic lvalue dispatch; 6-test parser suite.
- **m6-001c — lea r32, sym Mode32** — LEA (load effective address) for Mode32 registers with symbol references; relocation table output for symbol + offset.
- **m6-001d — [sym + N] non-rip case integration** — Memory operands with symbol + offset outside RIP-relative context; full Mode32 integration; mode-specific relocation branches.
- **m6-001e — or r32, imm32 + mov [abs] imm32 sign-bit-set fix** — Fix sign-extension trap in imm32 encoding for Mode32 or-immediate and mov-to-memory immediate; regress test suite updates.

### Highlights

- **3119 workspace tests** (+215 from v0.10.0 baseline at 2904; all-green; no regression).
- **32-bit mode substrate complete**: all Mode32 instruction forms, addressing modes, and relocation paths now present in the encoder. Boot stub assembly can be written in `.pdx` targeting Mode32.
- **Supervisor mnemonic verification**: 10-test corpus validates lgdt, lidt, ltr, movzx, and other privileged instructions in mode-agnostic contexts.
- **Symbol-relative memory addressing**: [sym + offset] form works across Mode16/Mode32/Mode64 with proper displacement encoding and relocation generation.
- **Far-jump relocation ready**: ljmp selector,offset ready for cross-module symbol reference + selector encoding (boot stub entry points).
- **PaideiaOS B2 → B3 unblock**: boot_stub.S migration to `.pdx` Mode32 surface **deferred to v0.12.0** pending:
  - Cross-module symbol export (issue #900, PA16 carryover).
  - Elaborator U1606 fix for symbol-offset lookup in non-module contexts (issue #871, PA16 carryover).

### Operational deferrals (Phase 15+ carryover)

- **Boot stub migration to .pdx**: m6-002 deferral → v0.12.0. Blocks on #900 (cross-module symbol export) and #871 (elaborator U1606 symbol resolution).
- **Nested scope bits propagation**: m2-002a interim layering remains pending full nested scope propagation (deferred Phase 16+).

## v0.10.0 — PA10 PVH/string-literals/bitwise-arith/narrow-Mov closure (PA10-001..006 substrate unblocked)

**Released:** Tag pushed at PA10-006 closure (v0.10.0 release).

paideia-as PA10 v0.10 round closes phase 10 feature work. Scope: PVH ELF note generation for QEMU -kernel acceptance (PA10-001); string literal lowering to .rodata (PA10-002); bitwise arithmetic encoders for AND/OR/XOR (PA10-003); narrow-form Mov instructions for r8-imm and r16-imm (PA10-004); nested let-of-Var in deep block bodies (PA10-005); end-to-end closure fixture demonstrating all features compose (PA10-006 + PA10-006a-l recovery commits).

### Milestones

- **PA10-001 — PVH ELF note** — Multiboot2/PVH note generation for QEMU -kernel; marks kernel-main as PVH-compatible.
- **PA10-002 — string literals** — String literal lowering to .rodata; FNV-1a interning; R_X86_64_64 relocations for references.
- **PA10-003 — bitwise arithmetic** — Real Imul/And/Or/Xor encoders with reg-reg, reg-imm8, reg-imm32 forms; sign-extension trap guards.
- **PA10-004 — narrow Mov** — Mov instructions for r8-imm8, r16-imm16 with high-byte register support.
- **PA10-005 — nested let-of-Var** — Scope stack with flat fallback for variable lookup in deep block bodies.
- **PA10-006 — closure fixture** — boot_observable.pdx integration test exercising PA10-001..005 end-to-end; qemu-smoke conditional on tool availability.
- **PA10-006a-l — recovery commits** — ljmp immediate/two-operand, RIP-relative addressing, I/O port mnemonics, integer literal immediates.

### Highlights

- **2991 workspace tests** (+134 from v0.9.0 baseline at 2857; all-green).
- **PVH note infrastructure complete**: kernel emitted as PVH-Note ELF; QEMU -kernel acceptance path validated.
- **PA10-001..005 composed end-to-end**: boot_observable.pdx fixture demonstrates all features working together; disasm validation confirms narrow Mov, AND/OR/XOR, control flow present.
- **String literal IR infrastructure**: complete pipeline from parser → elaborator → emit, with deduplication and relocation generation.
- **Bitwise operation encoders**: full reg-reg/reg-imm8/reg-imm32 coverage with byte-exact test vectors.
- **Recovery commits PA10-006a-l**: ljmp selector:offset, [rip + symbol] addressing, in_al/out_al mnemonics, integer immediates in operands.
- **PaideiaOS R8 substrate unblocked**: kernel can now boot via QEMU -kernel, output observable via serial, and leverage bitwise operations for low-level manipulation.

### Operational deferrals (Phase 10+ carryover)

- **Full QEMU smoke validation**: boot_observable smoke test conditional on qemu-system-x86_64 + ld; linker script format validation deferred.
- **String literal expression syntax**: parser support for string/byte literals in top-level let-bindings (phase 11+).
- **Module-level string constants**: require module-language const elaboration (phase 11+).

## v0.9.0 — Phase 9 m1–m3 substrate closure (bare-if/nested-ArrayRepeat/SIB encoder + full paideia-os unquarantine)

**Released:** Tag pushed at m3-003 closure (v0.9.0 release).

paideia-as PA9 v0.9 round closes 3 issues across m1–m3. Scope: gap fixes to bare-if (no-else), nested ArrayRepeat, general SIB MOV encoder; 9 paideia-os checkpoint-2 kernel files unquarantined; and 5-file rewrite campaign on paideia-os side. First complete Phase-2-capability-system + Phase-3-IPC kernel build.

### Milestones

- **m1 — substrate fixes** — PA9-m1-001: Bare-if without else arm (single-path control flow); PA9-m1-002: nested ArrayRepeat in IR elaboration (multi-level array init); PA9-m1-003: general SIB form encoder for [base + index*scale + disp] addressing modes.
- **m2 — paideia-os rewrite campaign** — 5 checkpoint-2 kernel file rewrites to native paideia-as; removal of legacy syntax workarounds; cross-file consistency audit.
- **m3 — unquarantine + cleanup** — Restore 9 quarantined paideia-os kernel files (.quarantine/src/kernel/* → src/kernel/*); workspace test regen (2834 → 2857+ tests); version bump 0.8.0 → 0.9.0; phase-transition-9.md retrospective.

### Highlights

- **2857+ workspace tests** (+23 from v0.8.0 baseline; all-green including paideia-os checkpoint-2 fixtures).
- **9 paideia-os files unquarantined**: checkpoint-2 kernel build now produces clean kernel.elf (44864 bytes) with full Phase-2 + Phase-3 structures.
- **SIB encoder complete**: general x86-64 addressing [base + index*scale + disp] now supported; enables complex memory operands in kernel code.
- **Bare-if control flow**: enables simpler kernel control structures without forced else-arm workarounds.
- **Cross-repo verification**: kernel.elf end-to-end smoke test passed with Phase-2 capability system + Phase-3 IPC messaging in place.

### Operational deferrals (Phase 9 m4+ carryover)

- **paideia-os R6.5 IRQ subsystem**: resumed after Phase 9 m3 close.
- **paideia-os D7 driver backlog**: resumed after Phase 9 m3 close.

## v0.8.0 — Phase 8 checkpoint (elaborator gap closure + regression verification)

**Released:** Tag pushed at m7-003 closure (v0.8.0 release).

paideia-as PA8 v0.8 round closes 5 issues across m6–m7. Scope: regression verification (v0.7→v0.8 semantic surface), elaborator gap closure (if-as-tail, array/record literals, cast operator, unsafe blocks, supervisor mnemonics, memory operands), and end-to-end orchestration fixture.

### Milestones

- **m6-001 — debug-trace gating** — Gate 34 eprintln! debug traces in EmitWalker behind cfg(debug_assertions) for clean release builds.
- **m6-002 — diagnostics audit** — Add B1704 catalog entry (function symbol missing offset); regenerate SARIF snapshot; verify all PA8-added diagnostic codes (T0526–T0528, B1702–B1704) present in catalog.
- **m7-001 — checkpoint2 orchestration** — Write comprehensive .pdx fixture (checkpoint2_orchestration.pdx) exercising V2–V11 (m2–m5 milestones) in single cohesive module; add integration test validating structure.
- **m7-002 — kernel unquarantine attempt** — Attempt unquarantine of 9 paideia-os kernel files (.quarantine/src/kernel/*); document that all remain blocked on Module-language support (Phase 9+); defer to future phases.
- **m7-003 — closure ceremony** — Bump workspace.version 0.7.0 → 0.8.0; append v0.8.0 to CHANGELOG; write phase-transition-8.md retrospective (~150 lines); regenerate SARIF snapshot; git tag v0.8.0; bump paideia-os submodule.

### Highlights

- **2483 workspace tests** (same baseline as m6 start; no regression, all-green).
- **Regression verification clean**: v0.7→v0.8 elaborator surface passes all existing test suites.
- **Checkpoint 2 fixture complete**: end-to-end orchestration covering all m2–m5 features ready for Phase 9 continued elaboration.
- **Kernel unquarantine deferred**: 9 files blocked on Module language; cross-filed for Phase 9+ follow-up.
- **Diagnostics surface hardened**: all new Phase 8 codes catalogued and SARIF-compliant.

### Operational deferrals (Phase 9 carryover)

- **Kernel checkpoint 2**: Full unquarantine requires Module-language functor/signature support (Phase 9 m3–m4).
- **Memory-operand general form**: Phase 8 m5-002 covers [base + disp]; [base + index*scale + disp] and RIP-relative deferred.
- **String literals, multiboot2 notes**: Deferred to Phase 9+ per design roadmap.

## v0.7.0 — Phase 7 completion (elaborator/encoder surface for PaideiaOS Phase-2)

**Released:** Tag pushed at m6-004 closure (v0.7.0 release).

paideia-as PA7-completion round closes 20 issues across 6 milestones (m1–m6). Scope: implement missing elaborator/encoder surface to accept real PaideiaOS kernel code (checkpoint 1 unquarantine) and prepare for checkpoint 2 (capability/IPC/scheduling structures).

### Milestones

- **m1 — symbol export + PLT32** — unsafe_exported_fn IR node; PLT32 relocation off-by-one fix; symbol export parser/encoder closure. Enables PaideiaOS checkpoint 1 boot-layer unquarantine (4 G2-blocked files).
- **m2 — operand resolution** — unsafe-body IR lowering; Let-literal scratch binding; Operand::Var structural resolution; PaideiaOS R1.5/R2.5 four-file rebuild regression suite.
- **m3 — parser quality** — free `handle` identifier; optional arrow in fn-literals; unit-typed block trailing `;` support.
- **m4 — expression surface** — bitwise NOT prefix operator; EXPR as TYPE cast syntax; width-threaded integer literals; iced-x86 cast/arith round-trip witness.
- **m5 — l-value assignment** — pointer-deref l-values (`*p = expr`); field l-values (`(*p).f = expr`) via chained Deref IR.
- **m6 — round closure** — PaideiaOS boot_orchestration_v2 integration smoke test; PA7-completion verification script; phase-transition-7.md retrospective; v0.7.0 tag + submodule bump.

### Highlights

- **2760+ workspace tests** (+109 from v0.6.0 at 2651, +4.1%).
- **Checkpoint 1 unquarantined**: 4 PaideiaOS G2-blocked files now build cleanly.
- **Elaborator/encoder milestones complete**: symbol export, unsafe blocks, operand binding, l-value assignment all realized.
- **Checkpoint 2 awaiting**: 9 PaideiaOS capability/IPC/scheduler files remain quarantined; require unit-block-expr and module-level-const elaboration (Phase 8).
- 7 new diagnostic codes: P0158, T0527, P0101.
- Integration with PaideiaOS stabilized via tools/paideia-as submodule pin + smoke test gate.

### Operational deferrals (Phase 8+ carryover)

- **G11–G15**: Supervisor mnemonics, memory operand general form, array initializers, string literals, Multiboot2 ELF Note generation. Documented in design/DESIGN.md roadmap.
- **Checkpoint 2 elaboration**: Unit-typed blocks with if-statement-as-final-expression (emit_block_body Branch handling); module-level constant syntax/elaboration.

## v0.6.0 — Phase 6 (build-emit surface expansion + self-hosting groundwork)

**Released:** Tag pushed at m7-003 closure (this PR).

paideia-as Phase 6 closes 7 milestones across 37 issues, PRs #737–#776. Scope: (1) activate build-emit surface beyond Phase 5's narrow (paideia-os Phase-1 boot code) scope to reach full-program codegen; (2) begin Tier 1 self-hosting crate ports to `.pdx` and prove cross-compile infrastructure. Cross-repo escalation from paideia-os Phase 2 continued unbroken per `feedback_phase6_to_paideia_os_resume.md`.

### Milestones

- **m1 — records + lowering** — struct field access + RecordLayoutTable codegen; record-expression lowering; record-pattern binding; field-access lvalue contexts; EmitWalker record-cons visitor + cmd_build wiring; corpus regression tests.
- **m2 — generics + monomorphisation** — generic-type parameter real lowering; monomorphisation table walk-time codegen; multi-instance struct vs single monomorphic version; generic-trait associated-type scaffolding.
- **m3 — struct walker + traits** — struct-field-walker activation pipeline; trait-method codegen stubs (activation deferred to Phase 7); trait-object placeholder codegen; call-site trait-bound resolution wiring.
- **m4 — control-flow encoders** — branch-condition real rewrites (phase 3 m3-001 upgraded); match-discriminant encoder phase; loop-unroll real rewrite; break / continue target-tracking + stack unwinding.
- **m5 — static-data triple (.text / .rodata / .data / .bss)** — .bss section uninitialized-static codegen; array-literal type-inference (.rodata vs .data); cross-section linking (PC32 + GOT); static-initialiser evaluation frame.
- **m6 — end-to-end smoke (paideia-os Phase-2 unblock)** — cap_smoke.pdx fixture + boot-header multiboot2; 18 paideia-os boot files build verification; runtime cap_smoke.link.ld + tools/run-cap-smoke.sh driver; byte-sequence assertion + reloc-table verification; workspace test total 2619+ (QEMU smoke pending paideia-os integration).
- **m7 — documentation + closure** — phase-transition-6.md retrospective; STATUS.md m1–m7 closure; this v0.6.0 tag + CHANGELOG; phase-6-decision-gate-g8.md documenting Phase 7 entry criteria (self-hosting prerequisites).

### Highlights

- **2619 workspace tests** across the workspace (+203 from Phase 5 close at 2416).
- **Full build-emit surface** now complete: records, generics, traits, borrowed-refs, stdlib types (String / Vec / Option / Result) all lower to machine code.
- **18 paideia-os boot files build cleanly**: multiboot2 headers, GDT loaders, interrupt stubs — all verified byte-sequence + relocation table. Execution gated by paideia-os Phase 2 QEMU integration.
- **Tier 1 self-hosting proof-of-concept validated**: paideia-as-lexer partial port + paideia-as-parser bootstrap fixture demonstrate `.pdx` can express all required AST + type structures. No architectural surprises.
- 6 new diagnostic codes: P0220, P0221 (generic resolution); T0513–T0518 (trait resolution); U1607–U1611 (unsafe-walker phase-5 deferrals).
- 3 new GitHub labels: `phase:6`, `area:walker-activation`, `area:bug-fix-from-paideia-os`.
- Cross-repo escalation from paideia-os Phase 2 maintained unbroken; one early blocker (cap_smoke multiboot2 header format) resolved m6, no others reached m7.

### Operational deferrals (Phase 7 carryover)

- **Full Tier 1 self-host ports** — paideia-as-lexer, paideia-as-ast, paideia-as-parser, paideia-as-diagnostics complete porting Phase 7 m1+. Tier 2/3 follow Phase 7+ per `rust-dep-gap-analysis.md`.
- **The originally-planned Phase 5 self-hosting work** — 5 stdlib expansions (SmallVec, Unicode XID, serde-family, BLAKE3, Lru) + Tier 1-3 paideia-as port to `.pdx`. All ship Phase 7+ per `phase-6-decision-gate-g8.md` prerequisites.
- **Associated-type codegen** — trait-method resolution per impl block deferred. Phase 7+.
- **Full const-generics** — const `N: usize` lowering; Phase 7+.
- **Curried multi-arg lambda eta-reduction** — Phase 7+.
- **LEA symbolref direct RIP-relative encoding** — Phase 7+ optimisation.
- **paideia-lsp + paideia-pq-sign self-hosting** — async runtime decisions deferred. Phase 7+.
- **NIST ACVP test vectors for ML-DSA-65** — gates on upstream `ml-dsa` crate; stays open.
- **Stage-0b GAS AT&T-syntax variants** — Phase 7+.

See `design/toolchain/phase-transition-6.md` for the full retrospective and Phase-7 carryover catalogue. `phase-6-decision-gate-g8.md` documents Phase 7 entry checkpoint: all stdlib expansions must ship + Tier 1 architectural feasibility must be GREEN before Phase 7 starts.

---

## v0.5.0 — Phase 5 (build-emit activation; paideia-os Phase-1 unblock)

**Released:** Tag pushed at m7-003 closure (this PR).

paideia-as Phase 5 closes 7 milestones across 38 issues, PRs #695–#733. Scope: make `paideia-as build --emit elf64` produce real machine code from `.pdx` source, enough to unblock paideia-os Phase-1 kernel bring-up. The originally-planned Phase 5 (self-hosting) shifts to Phase 6+.

This Phase was a cross-repo escalation response: paideia-os Phase-1 work on 2026-06-20 surfaced that `paideia-as build` was emitting a fixed placeholder (`lea 0x1(%rdi), %rax; ret`) regardless of source content. Phase 5 wired the full EmitWalker → UnsafeWalker → InstructionSideTable → emit chain so user code reaches the binary.

### Milestones

- **m1 — elaborator: real per-construct lowering** — EmitWalker skeleton + per-construct visitors for Let(Literal) and Lambda body (identity / double / add-immediate) + Unsafe delegation + cmd_build chain.
- **m2 — encoder: boot intrinsics** — 20 new x86_64 mnemonics with encoders covering all PaideiaOS Phase-1 needs: control-flow (cli / sti / hlt / nop / swapgs / cpuid), I/O ports (in/out × 3 widths), MSRs (wrmsr / rdmsr / int), CR0-4 + CR8 moves, DR0-7 moves, descriptor-table loads (lgdt / lidt), returns (iret / iretq / sysret), rep stosq, far-jmp m16:64.
- **m3 — unsafe-block payload walker** — IrKind::RawInstruction preserving AST back-pointer; operand parser for register names + memory references + immediates; mnemonic-name resolver (30+ mnemonics); UnsafeWalker::run consuming pending blocks; cmd_build wiring after EmitWalker. New diagnostics U1605 (unknown mnemonic) + U1606 (malformed operand).
- **m4 — initialised static-data surface** — `[T; N]` array type parsing; `[expr, expr, ...]` array literals; DataSideTable + `.rodata` / `.data` section population; R_X86_64_PC32 relocation linking. New diagnostic P0210 (empty array needs type annotation).
- **m5 — symbol export + relocations** — top-level binding SymbolTable; `Operand::SymbolRef { name, addend }` + `RelocSite` + `EncodeOutput`; real symbol-table emission with proper STT_FUNC / STT_OBJECT / STB_GLOBAL bindings; undefined-symbol entries for cross-file references; real `.text` from InstructionSideTable iteration (`lower_add_one` placeholder finally killed).
- **m6 — end-to-end smoke (paideia-os Phase-1 unblock)** — uart_smoke.pdx fixture; link.ld + run-smoke.sh driver; byte-sequence assertion test (+ fixes UnsafeWalker bug that was processing only the first instruction per block); QEMU smoke under cargo test gated by qemu availability; **add_one byte-identical regression** — the closure marker for the paideia-os Phase-1 unblock, with 4 separate chain bugs fixed in lower.rs / emit_walker.rs / cmd_build.rs / encode_instruction.rs.
- **m7 — documentation + closure** — phase-transition-5.md retrospective; STATUS.md update; this v0.5.0 tag + CHANGELOG; examples build-clean parity.

### Highlights

- **2416 workspace tests** across the workspace (+244 from Phase 4 close at 2172).
- **paideia-os Phase-1 unblocked**: `cargo test -p paideia-as --test build_emit_smoke add_one_byte_identical` is the closure marker. All three lambda shapes lower to byte-identical x86_64:
  - `fn (x) -> x` → `48 89 F8 C3` (mov rax, rdi; ret).
  - `fn (x) -> x + 1` → `48 8D 47 01 C3` (lea rax, [rdi + 1]; ret).
  - `fn (x) -> x + x` → `48 8D 04 3F C3` (lea rax, [rdi + rdi]; ret).
- 4 new diagnostic codes: U1605, U1606, P0210, M0305 enforcement.
- 4 new GitHub labels: `phase:5`, `gated:downstream-paideia-os`, `area:emit-activation`, `area:boot-intrinsics`.
- Continuous-tempo loop (no per-milestone pause) executed cleanly across 7 milestones.

### Operational deferrals (Phase 6+ carryover)

- **The originally-planned Phase 5 self-hosting work**: 5 stdlib expansions (SmallVec, Unicode XID, serde-family, BLAKE3, Lru) + Tier 1-3 paideia-as port to `.pdx`. All shifts to Phase 6+.
- **Surface lowering for records / generics / traits / borrowed-refs / stdlib types**: still placeholder in `paideia-as build` for these. Phase 5 was scoped narrowly to paideia-os Phase-1 needs (let / fn / lambda / unsafe / *T). Phase 6+ activates the rest.
- **Full m1-003 lambda body shapes**: covers identity, double, add-immediate. Curried 2-arg `add l r → l + r` not yet lowered. Phase 6+.
- **General RIP-relative addressing**: only for far-jmp m16:64 (one mnemonic). General-case `mov rax, [rip + symbol]` works via SymbolRef but conservatively encoded. Phase 6+.
- **paideia-lsp + paideia-pq-sign self-hosting**: Phase 6+ (async runtime + crypto crate decisions).
- **NIST ACVP test vectors for ML-DSA-65**: gates on upstream `ml-dsa` crate; stays open.
- **Stage-0b GAS AT&T-syntax variants**: still `.intel_syntax noprefix` only.

See `design/toolchain/phase-transition-5.md` for the full retrospective and Phase-6 carryover catalogue.

---

## v0.4.0 — Phase 4 (substrate expansion for PaideiaOS readiness)

**Released:** Tag pushed at m14-003 closure (this PR).

paideia-as Phase 4 closes fourteen milestones across 101 enumerated issues, PRs #592–#693. PaideiaOS-aware re-ordering applied: m7 → m9 → m10 → m8 → m11 → m1 → m2 → m3 → m4 → m5 → m6 → m12 → m13 → m14.

### Milestones

- **m7 — records + enums** — `struct` types with layout (RecordLayoutTable); pattern bindings + P0199 (refutable-let); record codegen; `enum` sum types with 3 payload shapes (EnumLayoutTable); match exhaustiveness T0512; enum discriminant + match codegen; RecordCons / FieldAccess / EnumCons / EnumDiscriminant IR; corpus regression. Closes records / enums for PaideiaOS kernel data structures.
- **m9 — generics + traits** — `<T>` grammar (P0200); Type::Var with HrKind::Star / Arrow; trait declarations (P0201) + impl blocks (P0202); trait-bound resolution (T0514); coherence (T0513); monomorphisation table; associated types; derive-macro infrastructure (Eq / Hash / Debug). Closes parametric polymorphism for stdlib + PaideiaOS subsystem reuse.
- **m10 — allocator + memory model** — Allocator trait + Layout; BumpAllocator; Arena; SystemAllocator with C1401/C1402 cfg-gates; Box<T>. Q3 dual-default resolved: Arena for PaideiaOS targets, SystemAllocator for host. Closes allocation discipline for kernel-vs-host context.
- **m8 — strings + loops** — string + byte-string literals (E0010/E0011); Type::Str fat pointer; heap String; for / while / loop / break / continue keywords; Loop / Break / Continue IR + LoopMetaTable; m3-006 unroll over explicit loops. Closes the control-flow + text substrate.
- **m11 — stdlib bring-up** — Option / Result / Vec / String + Str ops / HashMap / Stdin/Stdout/Stderr (IO effect + paideia.io capability) / File + Read + Write traits / Iterator + Map/Filter adapters; 135-LoC stdlib-smoke kitchen-sink. Closes the runtime-library surface.
- **m1 — walker hookups** — Call / Match / Handle / Branch walker surfaces; PositionIndex + NameResolutionTable population; macro-fusion / branch-hint / align / pool-constants 4-pass would-fire-to-real-rewrite flip. Closes the Phase 3 m3-007 deferral chain.
- **m2 — encoder real-rewrites** — PE/COFF + DWARF + PAX emitters consume InstructionSideTable; per-emit DDC fixture. Closes Phase-2-m9 honesty-disclaimer chain.
- **m3 — runtime integrations** — real cryptoki PKCS#11 + yubihsm runtime integration; reqwest RFC 3161 TSA fetch (`verify --tsa-token`); hardware-lane activation guide. Closes Phase-3-m6 runtime-deferral.
- **m4 — borrowed references grammar** — `&T` / `&mut T` types + expressions; Type::Ref interner; substructural Affine/Linear; IR Borrow / BorrowMut / Deref + BorrowSideTable; codegen as pointers.
- **m5 — region calculus** — RegionId + RegionGraph + transitive closure; lexical region inference; lifetime-variable surface syntax; per-binding region metadata in PositionIndex; Rust-style elision rules + L2001.
- **m6 — borrow checker** — BorrowWalker (S0906/S0907, renamed from spec'd A0700/A0701), LifetimeWalker (S0908, was A0702), MutationWalker (S0909, was A0703); two-phase borrows for method receivers; NLL precise drop + LastUseAnalyzer; ExtendedBorrowDiagnostic with SARIF relatedLocations; 40-fixture corpus. Closes safe-aliasing discipline for PaideiaOS kernel code.
- **m12 — paideia-as tooling** — `paideia-as test` runner (discovery + listing; execution gates on Phase 5 runtime evaluator); `paideia-as fmt` CLI (file / stdin / --check); `paideia-as doc` HTML generator with cross-reference linking. Package manager deferred to Phase 5+.
- **m13 — self-hosting groundwork** — port-target inventory (21 crates, 3 tiers); m13-002 mini-lexer bootstrap fixture in tests/self-hosting/; Rust-dep gap analysis (10 stdlib expansions identified — SmallVec, Unicode XID, serde/serde_json/toml, BLAKE3, Lru, etc.); stage-1 + DDC fixture; Phase 5 opening conditions.
- **m14 — documentation closure** — phase-transition-4.md retrospective; STATUS.md update; this v0.4.0 tag + CHANGELOG; examples README + stdlib walkthrough refresh.

### Highlights

- **2172 workspace tests** across 29+ crates and 26+ test harnesses (+343 from Phase 3 close at 1829).
- Full borrowed-reference + region + borrow-checker stack ships — paideia-as has a Rust-equivalent safe-aliasing story for PaideiaOS subsystem code.
- Stdlib bring-up (Option / Result / Vec / String / HashMap / Iterator + IO traits) is sufficient for kernel scaffolding and self-host bring-up.
- 18 new diagnostic codes (P0196..P0202, T0511..T0514, S0906..S0909, L2001, C1401..C1402, E0010..E0011, M0900) — every code in its category's reserved range.
- PaideiaOS-mode (no PR / direct-push) workflow eliminated ~50 issues of PR-overhead while keeping the cargo-green gate.
- 20-example tutorial-ordered catalog under `examples/` rewritten mid-Phase to reflect current syntax.
- Self-hosting groundwork: inventory + gap analysis + bootstrap fixture + DDC harness in place for Phase 5 m1 kickoff.

### Operational deferrals (Phase 5 carryover)

- Walker chain activation: per-walker activation in the full elaborator IR walk (m1-005..006 / m6-001..003 walkers are unit-tested but not yet activated globally; lands incrementally as the elaborator threads them).
- CLI parser consolidation: drop the older `-> ret !{Eff}` form OR migrate to the newer `-!{Eff}->` form (lex/parser layer drift exposed by examples rewrite).
- paideia-as build end-to-end for the new surface (gates on walker activation).
- L2001 elision-rule per-fn-signature activation.
- TSA token attachment as .paideia.sig sub-record (Phase 3 m8-001 scaffolded; m4 emit-stage not threaded).
- `record` vs `struct` keyword pick + migration.
- Test execution via Phase 5 runtime evaluator (m12-001 discovers; execution gates on m13).
- 5 stdlib expansions before Tier 1 self-host port: SmallVec, Unicode XID tables, serde-equivalent, BLAKE3, Lru cache.
- paideia-lsp + paideia-pq-sign self-hosting → Phase 6+ (async runtime + crypto crate decisions deferred).
- NIST ACVP test vectors for ML-DSA-65 (#525 stays open per its AC; gates on upstream ml-dsa crate).
- Stage-0b GAS AT&T-syntax variants (current: .intel_syntax noprefix only).

See `design/toolchain/phase-transition-4.md` for the full retrospective + Phase 5 carryover catalogue.

---

## v0.3.0 — Phase 3 (substrate-deferral cleanup)

**Released:** Tag pushed at m9-004 closure (this PR).

paideia-as Phase 3 closes nine milestones across 56 enumerated issues (plus 3 cross-cutting). Issue #525 (NIST ACVP test vectors for ML-DSA-65) intentionally stays open per its own AC pending upstream `ml-dsa` crate support. PRs #475–#589.

### Milestones

- **m1 — pointer types + raw memory** (PRs #475–#487) — `*T` in the type grammar; `index_*` + `ptr_sub*` intrinsic families (40 entries); `RawMem` effect + built-in `paideia.raw_mem` capability; `IrKind::Load`/`Store` + `LoadStoreSideTable`; SIB-form encoder (`48 8b 04 cf` etc.); examples 15/16/17 retired to compiles-end-to-end status. Closes the Phase 2 §15 borrowed-references open question with the documented deferral.
- **m2 — per-node IR payload** (PRs #488–#493) — `Instruction { mnemonic, operands, encoding_hint }` schema + `InstructionSideTable` keyed by `IrNodeId` (mirrors m3-007 `HandlerSideTable` / m1-006 `LoadStoreSideTable`); `encode_instruction` dispatch entry with iced-x86 round-trip tests; elaborator populate chokepoint; opt-pass helper signatures migrated to consume `&InstructionSideTable`.
- **m3 — opt-pass real-rewrites** (PRs #494–#502) — 5 passes ship real rewrites: peephole (5/8 rules), schedule, dse, encode-tight, tailcall (structural). 4 passes ship as documented would-fire pending m4 encoder/emit-stage integration: macro-fusion, branch-hint, align, pool-constants. Per-pass regression corpus `tests/opt-regression/`.
- **m4 — elaborator-driven LSP** (PRs #503–#509) — `PositionIndex` + `NameResolutionTable` side-tables; lookup paths wired through hover, definition, references, completion, inlay-hints handlers. m8-014 latency probe reactivated. Per-walker population (the insert side) lands incrementally as the walkers grow.
- **m5 — stage-0b GAS source** (PRs #569–#571) — `src/toolchain/stage-0/entrypoint.s` (`.intel_syntax noprefix`) is 1:1 with the NASM stage-0a entry-point; `tools/ddc/run.sh` byte-compares both `.text` sections (verified locally: `48 8d 47 01 c3`). `docs/g4-prep.md` §5 Stage-0b row flips checked. Activates the dual stage-0 Wheeler-CTTTDC argument.
- **m6 — hardware HSM integration** (PRs #572–#576) — `Pkcs11Signer` (cryptoki backend), `YubiHsmSigner` (with the hybrid-fallback rule for YubiHSM2's missing PQ firmware), `HybridSigner<H, S>` composer, `HsmSigner` trait with `is_hardware()`, `Q0902 hsm-no-pq-support` diagnostic, hardware-lane test corpus (`#[ignore]`'d). Runtime crate integrations (real cryptoki / yubihsm sessions) deferred.
- **m7 — substructural + effects cleanup** (PRs #577–#582) — S0902 (linear let-shadow), S0904 (affine consumed across match arms), S0905 (ordered out of order across handler) wired with detection logic + reject corpus fixtures. Row-polymorphic scope subsumption (`check_scope_subsumption_with_row_poly`) closes the m7-004 D-row from `phase-transition-2.md` §1.
- **m8 — signature lifecycle** (PRs #583–#586) — RFC 3161 timestamping client (`paideia-pq-sign::timestamp` + CLI subcommand); JSON-lines revocation list + `verify --revocation-list --ignore-revocation`. #525 (NIST ACVP test vectors) stays open per its own AC; upstream tracking in `tests/pq-corpus/ML_DSA_ACVP_STATUS.md`.
- **m9 — documentation closure** (PRs #587–#590) — `design/toolchain/phase-transition-3.md` retrospective; STATUS.md update; examples README refresh; this v0.3.0 tag.

### Highlights

- **1829 workspace tests** across 27+ crates and 24+ test harnesses (+215 from Phase 2 close at 1614).
- 12 design-clarification deferrals resolved; 2 stay deferred; 2 scope-changed; 2 resolved-with-gating-note.
- The dual stage-0 Wheeler-CTTTDC argument has both legs operational; `tools/ddc/run.sh` byte-compares.
- Hybrid PQ signing gains lifecycle handles (timestamping + revocation) and hardware HSM backends.
- Pointer types retire the most common Phase 2 `unsafe` wrappers; example 17_strlen has zero unsafe escapes.

### Operational deferrals (Phase 4 carryover)

- **Walker-side IR insert points**: PositionIndex / NameResolutionTable / Instruction populate paths cover the m2-003 minimum (Load / Store) but not the full IR-kind tree. Per-walker inserts during linearity / effect / capability walks land at Phase 4.
- **Real cryptoki / yubihsm runtime integrations**: m6 ships the scaffolds + the `HsmSigner` trait; live-device exercise needs the runtime crates plus operator validation.
- **Macro-fusion / branch-hint / align / pool-constants real rewrites**: ship as would-fire; activation lands at the m4 encoder/emit-stage integration.
- **RFC 3161 TSA HTTP fetch**: m8-001 ships synthetic-token scaffold; real fetch needs `reqwest`.
- **GitHub Actions billing restoration**: CI workflows still disabled at the org level from Phase 2; activation pairs with billing restoration.
- **NIST ACVP test vectors for ML-DSA-65**: #525 stays open until upstream `ml-dsa` crate ships them.

### Documentation

Phase 3 ships per-milestone closure appendices:

- `design/toolchain/phase-transition-3.md` (m9-001) — the retrospective.
- `design/toolchain/pointer-types-phase3.md` (m1-013) — pointer types catalogue.
- `design/toolchain/per-node-ir-payload-phase3.md` (m2-006) — IR schema + side-table catalogue.
- `design/toolchain/optimization-passes.md` Phase-3-m3 closure section (m3-009).
- `design/toolchain/lsp-phase3.md` (m4-007) — m8 + m4 LSP architecture.
- `design/toolchain/bootstrap.md` §3-§4 Phase 3 closure (m5-003).
- `design/security/pq-trust-root.md` Phase 3 m6 + m7 + m8 sections (m6-005, m7-005, m8-004).
- `tests/pq-corpus/ML_DSA_ACVP_STATUS.md` (m8-003) — open-issue tracker.
- `docs/release-signing.md` Hardware HSM backends section (m6-004).
- `docs/g4-prep.md` §5 Stage-0b row checked (m5-002).

### Decision gate

G4 was stamped during Phase 2 m11-004 prep; G5 (the Phase 3 closure gate) follows the same framework. The Phase 4 plan will introduce G5's formal checklist.

## v0.2.0 — Phase 2 (substrate complete)

**Released:** Tag pushed at m11-006 closure.

paideia-as Phase 2 ships the full substrate for PaideiaOS subsystem migration. Eleven milestones across 130+ closed PRs (#347–#470). The toolchain went from "phase-1 ELF64 smoke" to "ready to compile a capability-system module end-to-end with deterministic build, hybrid PQ signing, vendor DWARF, LSP tooling, and the opt-pass catalog."

### Milestones

- **m1** (IR walker wiring) — `IrArena.children_table` + LinearityWalker (S0900/0901/0903/0907) + EffectRowWalker (F1100/01/02/05/06) + CapWalker (C1300) + linearity-regression / end-to-end corpora + ABI doc + cross-build smoke. PRs #347–#360.
- **m2** (typed-elaborator reflection) — `Term` handle + quote / antiquote + `splice` + `elab` builtin + macro hygiene + reflection-corpus. PRs #361–#372.
- **m3** (full algebraic effects) — row polymorphism + let-generalization + handler well-typedness + deep-handler compilation + R15 / SysV bridge + RowDiff diagnostic. PRs #374–#387.
- **m4** (PAX + paideia-link) — 96-byte PaxHeader + 64-byte SectionTable + 12 vendor section content types + BLAKE3 content hash + paideia-link 4-phase pipeline + pax-introspect tool. PRs #388–#400.
- **m5** (ML modules + functors) — Signature / Structure / Functor AST + module-kind machinery + structure / sig matching + applicative-functor cache + pack / unpack + sharing-constraint checker + `.paideia.functors` PAX section + file → module mapping. PRs #401–#413.
- **m6** (PE/COFF emitter) — PE/COFF headers + shared encoder lift + section emission + `.reloc` + UEFI imports + UEFI thunk + EFI subsystem + `--emit pe-coff` + UEFI smoke harness + cross-build fixture. PRs #414–#423.
- **m7** (PQ signing) — Ed25519 + ML-DSA-65 wrappers + hybrid signature scheme + PAX header signature integration + delegation-scope check (Q0901) + release-artifact signing + soft-HSM + verification corpus. PRs #424–#431.
- **m8** (LSP server) — tower-lsp scaffold + workspace manifest reader + textDocument sync + publishDiagnostics + parse cache + hover + definition / references + incremental engine + completion + code actions + paideia-fmt + semantic tokens + inlay hints + tree-sitter grammar + VS Code / Helix / Emacs / Neovim configs + LSP harness. PRs #432–#445.
- **m9** (optimization pass catalog) — OptPass trait + peephole + scheduling + macro fusion + DSE + REX/EVEX tightening + branch-hint / align / pool-constants + tail-call elimination + loop unrolling + catalog composition + O-code registration. PRs #446–#457.
- **m10** (DDC bring-up) — dual-build orchestrator + byte-level differ + build-determinism env contract (SOURCE_DATE_EPOCH + PDX_PATH_PREFIX_MAP) + format-gate corpus + nightly CI workflow + release-pipeline gate + operational docs. PRs #458–#465.
- **m11** (Phase 2 closure) — DWARF vendor ID + vendor section content builders + capability-system smoke + G4 prep checklist + retrospective. PRs #466–#470.

### Highlights

- ~1614 workspace tests across 26+ crates + 23+ test harnesses.
- 8 design-clarification items resolved (AS3 / AS5 / AS7 / AS8 / OS §3.2 / OS §4 N1 / OS §6 ¶1 / OS §6 ¶5). 7 deferred to Phase 3 with documented mitigation paths. 1 scope-changed.
- Dual stage-0 bootstrap commitment recorded (`design/toolchain/bootstrap.md`).
- Opt-pass catalog ships 11 passes (O1500–O1512) with callable helpers; real per-node rewrites flip on when the IR exposes per-node instruction payloads.
- LSP at parity with tower-lsp 0.20: 11 textDocument handlers wired.
- Full hybrid PQ signing: Ed25519 (RFC 8032 §7.1 KAT) + ML-DSA-65 (FIPS-204) with AND semantics; 3373-byte signature ≈ 3.4 KB.

### Operational deferrals

- **GitHub Actions billing block**: CI workflows (`ci.yml`, `cross-build.yml`, `ddc.yml`, `release.yml`) shipped but disabled at the org level. `cargo test --workspace` is the gate today. Activation pairs with billing restoration.
- **Stage-0b GNU `as` entry-point**: the dual-stage-0 commitment is documented (`bootstrap.md`); the GAS source is Phase 3 work.
- **Per-node IR instruction payloads**: required to flip the m9 opt passes from "would-fire" markers to real rewrites. Helper functions are unit-tested today.
- **Elaborator-driven LSP semantics**: m8-006..009 use lexical stand-ins. m8-008 QueryEngine is in place; per-position type queries land in Phase 3.

### Documentation

Every Phase 2 design doc has a phase-2-outcome appendix:

- `design/toolchain/calling-convention.md` (m3-011 + m6-005)
- `design/toolchain/paideia-link.md` (m4-013)
- `design/toolchain/macros-phase1.md` (m2-012)
- `design/security/pq-trust-root.md` (m7-008)
- `design/toolchain/optimization-passes.md` (m9-012)
- `design/toolchain/bootstrap.md` (m10-007)
- `design/toolchain/debug-info.md` (m11-001)
- `design/toolchain/phase-transition-2.md` (m11-005) — the retrospective.
- `docs/ddc.md` (m10-007)
- `docs/build-determinism.md` (m10-003)
- `docs/release-signing.md` (m7-005)
- `docs/g4-prep.md` (m11-004) — the G4 verification checklist.

### Decision gate G4

G4 stamping is pending the reviewer note in `docs/g4-prep.md` §6. Once stamped, paideia-as enters Phase 3 with its scope set by the m11-005 retrospective's §5 carryover list.

## v0.1.0 — Phase 1 (decision gate G2)

The phase-1 closing release. See the original `STATUS.md` for the per-deliverable PR map. Highlights:

- Lexer / parser / AST + diagnostics (PRs #29–#62).
- Substructural lattice + effect rows + handlers + macros + hygiene (PRs #122–#139).
- IR + ANF + effect rewrite (PRs #140–#141).
- ELF64 emitter + x86_64 encoder + DWARF stubs (PRs #142–#147).
- Linearity-regression corpus harness (PRs #149–#152).
- `paideia-as build --emit elf64` CLI (PR #148).
