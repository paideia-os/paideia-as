# paideia-as status

What the toolchain is today and what is open. Version: `Cargo.toml` `[workspace.package]` (the README
line and the CHANGELOG top entry are tested against it). Phase history through Phase 7:
`design/toolchain/status-archive-phases-1-7.md`. Cross-repo plan:
paideia-os `design/roadmap/ecosystem-plan-2026-12.md` §3 P2.

## What ships

- `paideia-as`: the `.pdx` compiler (typed elaborator → ELF64 / PAX / PE-COFF), `build`, `test`, `lsp`, `fmt`.
- Verifiers on `unsafe` blocks: B1709 (rsp % 16 at `call`), B1710 (stack balance at `ret`), B1711
  (callee-saved restored). paideia-os ratchets them through `tools/gates/rules/stack-abi-*.tsv`.
- Strict symbol binding by default (v0.43): private data `STB_LOCAL`, `pub` data `STB_GLOBAL`; a
  duplicate definition is a link error, not a silent WEAK pick.
- Satellite crates paideia-os links or mirrors: `paideia-as-crypto` (Argon2id, ChaCha20-Poly1305,
  BLAKE3, SHA-256, X25519, ML-KEM-768, ML-DSA-65), `paideia-pq-sign`, `paideia-as-unicode`,
  `paideia-as-shell-*` (the host reference for the `.pdx` shell libraries), `paideia-satellite-runtime`.
- `dev-opt` profile: a compiler edit rebuilds in about a second; paideia-os `find-paideia-as.sh`
  uses whichever of dev-opt/release is newer.

## How paideia-os consumes it

Submodule at `tools/paideia-as`; every tag is a workspace-version bump plus a CHANGELOG entry
(`cargo test` fails when README or CHANGELOG lag). After a compiler change, rebuild or touch the
binary or every paideia-os build refuses to start (freshness check).

## Open (program P2 of the ecosystem plan)

| Item | Issues |
|---|---|
| Miscompiles and silent acceptance | #1617 frame padding vs `push rbp`, #1631 indirect call clobbers r11, #1630 `@abi("ms")` params 5+, #1619 `lea [rip+local]`, #1614 duplicate `pub let`, #1612 weak data vs function |
| ABI verifier phase 2 | #1611 |
| Typed module interfaces (T3.1) | #1634 (slices #1635–#1637) |
| Declared confinement (T3.2) | #1638 |
| Crypto conformance | #1604 ML-DSA-65 ACVP verify vectors, #1639 SLH-DSA |
| Test debt | #1529–#1532 reactivations, #1550 boot snapshot baseline |
| fmt / LSP polish (parked) | #1582–#1586 |
| Shell-parser debt | #1507, #1509, #1511 |

## Not pursued

Self-hosting (Phase 7 "Tier 1 foundations") is on hold until PaideiaOS is a daily driver; the
dual stage-0 bootstrap decision (`design/toolchain/bootstrap.md`) stands for when it resumes.
