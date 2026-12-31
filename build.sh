#!/bin/sh
# Builds `holds` and puts it into dist/, with the prover beside it.
set -eu
cd "$(dirname "$0")"
[ -f toolchain/libz3.so ] || ./get-z3.sh
cargo build --release --locked "$@"
mkdir -p dist
cp "${CARGO_TARGET_DIR:-target}/release/holds" "${CARGO_TARGET_DIR:-target}/release/cargo-holds" toolchain/libz3.so dist/
