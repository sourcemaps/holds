#!/bin/bash
# build-linux.sh SOURCE COMMIT OUT    builds `holds` in a container with an old glibc (2.31), so that it runs on Linux from about 2020 on. No network while it builds: `cargo fetch` first. RUST_TOOLCHAIN picks one of rustup's.
set -euo pipefail; here="$(cd "$(dirname "$0")" && pwd)"; src="$(realpath "$1")"; commit="$2"; mkdir -p "$3"; out="$(realpath "$3")"
docker image inspect holds-build:bullseye >/dev/null 2>&1 || docker build -q -t holds-build:bullseye "$here/image" >/dev/null
w="$(mktemp -d "$here/.build.XXXXXX")"; trap 'rm -rf -- "$w"' EXIT; git -C "$src" archive "$commit" | tar -x -C "$w"
docker run --rm --network none --memory 8g --cpus "$(n=$(nproc); echo $((n < 6 ? n : 6)))" --user "$(id -u):$(id -g)" -v "$w:/w" -v "$HOME/.rustup/toolchains/${RUST_TOOLCHAIN:-stable}-x86_64-unknown-linux-gnu:/rust:ro" -v "$HOME/.cargo/registry:/registry:ro" -v "$out:/out" -w /w holds-build:bullseye sh -c '
  export HOME=/w/.home CARGO_HOME=/w/.home/cargo PATH=/rust/bin:$PATH; mkdir -p $CARGO_HOME; ln -s /registry $CARGO_HOME/registry
  RUSTFLAGS="--remap-path-prefix=/w=holds --remap-path-prefix=/registry=registry" nice -n 19 cargo build --release --offline --locked --quiet 2>&1 | grep -vE "^warning|^ |^$" ; cp target/release/holds target/release/cargo-holds /out/'
strip "$out/holds" "$out/cargo-holds"; echo "needs glibc $(objdump -T "$out/holds" | grep -oE 'GLIBC_[0-9.]+' | sort -V | tail -1)"; if strings "$out/holds" | grep -qF "$HOME"; then echo "it names $HOME"; exit 1; fi
