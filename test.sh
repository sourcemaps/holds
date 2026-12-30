#!/bin/sh
# Runs the tests. All words behind it go to the test program, such as a part of a test's name.
set -eu
cd "$(dirname "$0")"
[ -f toolchain/libz3.so ] || ./get-z3.sh
exec cargo test --locked --quiet -- "$@"
