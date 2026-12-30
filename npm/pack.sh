#!/bin/bash
# pack.sh SOURCE COMMIT    builds everything into holds-VERSION.tgz. Publishes nothing.
set -euo pipefail; cd "$(dirname "$0")"; mkdir -p package/linux-x64; ./build-linux.sh "$1" "$2" package/linux-x64; cp -L "$1/toolchain/libz3.so" package/linux-x64/libz3.so; chmod 755 package/linux-x64/holds package/bin/holds.js; chmod 644 package/linux-x64/libz3.so
rm -f holds-*.tgz; (cd package && npm pack --silent --pack-destination ..); git -C "$1" rev-parse "$2" > COMMIT; tar -tzvf holds-*.tgz | awk '{print $3, $6}'; ls -la holds-*.tgz | awk '{print $5" bytes packed"}'
