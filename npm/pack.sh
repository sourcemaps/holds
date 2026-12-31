#!/bin/bash
# pack.sh SOURCE COMMIT    builds that commit into holds-VERSION.tgz for npm, and into holds-linux-x64.tar.gz with SHA256SUMS for a direct download. Publishes nothing.
set -euo pipefail; src="$(realpath "$1")"; commit="$(git -C "$src" rev-parse "$2")"; cd "$(dirname "$0")"; to=package/linux-x64; mkdir -p "$to"
./build-linux.sh "$src" "$commit" "$to"; cp -L "$src/toolchain/libz3.so" "$to/libz3.so"; chmod 755 "$to/holds" "$to/cargo-holds" package/bin/*.js; chmod 644 "$to/libz3.so"
version="$("$to/holds" --version)"; [ "$version" = "$(node -p 'require("./package/package.json").version')" ] || { echo "the program says $version, and package.json something else"; exit 1; }
rm -f holds-*.tgz holds-*.tar.gz SHA256SUMS; (cd package && npm pack --silent --pack-destination ..)
tar -czf holds-linux-x64.tar.gz --owner=0 --group=0 -C "$PWD/$to" holds cargo-holds libz3.so -C "$PWD/package" README.md LICENSE THIRD-PARTY-LICENSES.txt
sha256sum holds-linux-x64.tar.gz > SHA256SUMS; echo "$commit" > COMMIT; tar -tzf holds-*.tgz; tar -tzf holds-linux-x64.tar.gz; ls -la holds-*.tgz holds-*.tar.gz | awk '{print $5, $9}'
