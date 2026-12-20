#!/bin/bash
# Build the `paideia-satellite-runtime` staticlib.
#
# The crate lives in its own nested cargo workspace at
# `crates/paideia-satellite-runtime/Cargo.toml` (PAS-DEBT-B6-002 /
# #1528) so parent-workspace feature unification cannot leak
# `std` into its `#![no_std]` dependency graph. It is therefore
# NOT built by `cargo build --workspace` at the repo root and must
# be built by this script.
#
# Output: `target/release/libpaideia_satellite_runtime.a` at the repo root, the
# path paideia-os links satellites and host tools against. cargo writes the archive
# to the crate's own `target/release/`; this script installs a copy at the root, by
# rename so a concurrent link never reads half an archive.
#
# Usage: `bash tools/build-satellite-runtime.sh` from the repo root.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${REPO_ROOT}/crates/paideia-satellite-runtime/Cargo.toml"

if [[ ! -f "${MANIFEST}" ]]; then
    echo "error: satellite runtime manifest not found at ${MANIFEST}" >&2
    exit 2
fi

echo "=== building paideia-satellite-runtime (nested workspace) ==="
cargo build --release --manifest-path "${MANIFEST}"

ARCHIVE="${REPO_ROOT}/crates/paideia-satellite-runtime/target/release/libpaideia_satellite_runtime.a"
if [[ ! -f "${ARCHIVE}" ]]; then
    echo "error: expected staticlib not produced at ${ARCHIVE}" >&2
    exit 3
fi

INSTALLED="${REPO_ROOT}/target/release/libpaideia_satellite_runtime.a"
mkdir -p "$(dirname "${INSTALLED}")"
TMP="$(mktemp "${INSTALLED}.XXXXXX")"
trap 'rm -f "${TMP}"' EXIT
cp "${ARCHIVE}" "${TMP}"
chmod 644 "${TMP}"
mv -f "${TMP}" "${INSTALLED}"

echo "=== built: ${ARCHIVE} ==="
echo "=== installed: ${INSTALLED} ==="
