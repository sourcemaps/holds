#!/bin/sh
# Runs the tests. All words behind it go to the test program, such as a part of a test's name.
# HOLDS_RUST=1.85 ./test.sh builds them as always, and then lets `holds` work with that Rust.
set -eu
cd "$(dirname "$0")"
[ -f toolchain/libz3.so ] || ./get-z3.sh
[ -z "${HOLDS_RUST:-}" ] || export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env RUSTUP_TOOLCHAIN=$HOLDS_RUST"
exec cargo test --locked --quiet --no-fail-fast -- "$@"
