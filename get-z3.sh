#!/bin/sh
# Fetches the prover Z3 5.5.0 (MIT, by Microsoft) from its official package on PyPI, checks it, and puts libz3.so into toolchain/.
set -eu
cd "$(dirname "$0")"
url=https://files.pythonhosted.org/packages/7e/46/fae38234604627a175c91baa0a02bcb4c42786e33102a0f83cd3604e5965/z3_solver-5.5.0.0-py3-none-manylinux_2_27_x86_64.whl
sum=fd14a8733748c4e5a6f8aa458ab592753436c97ee0900a17bcfd6f618bc7d060
mkdir -p toolchain
curl -fsSL -o toolchain/z3.whl "$url"
echo "$sum  toolchain/z3.whl" | sha256sum -c --quiet -
unzip -q -o -j toolchain/z3.whl z3/lib/libz3.so -d toolchain
rm toolchain/z3.whl
echo "toolchain/libz3.so is there"
