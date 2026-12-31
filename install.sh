#!/bin/sh
# Installs `holds` for this user, without Node:
#   curl -fsSL https://raw.githubusercontent.com/sourcemaps/holds/main/install.sh | sh
# HOLDS_VERSION=0.0.2 picks a version, HOLDS_HOME another folder for the program, HOLDS_BIN another one for the command.
set -eu
main() {
    say() { printf 'holds: %s\n' "$1"; }
    stop() { say "$1" >&2; exit 1; }
    [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ] || stop "there's no version for $(uname -s) on $(uname -m) yet, only for Linux on x86_64"
    if ldd --version 2>&1 | grep -qi musl; then stop "this Linux uses musl (such as Alpine), and that doesn't work yet"; fi
    for one in curl tar sha256sum; do command -v "$one" >/dev/null || stop "\`$one\` is missing"; done
    home=${HOLDS_HOME:-$HOME/.local/share/holds}; bin=${HOLDS_BIN:-$HOME/.local/bin}; file=holds-linux-x64.tar.gz
    base=${HOLDS_FROM:-https://github.com/sourcemaps/holds/releases}
    if [ -n "${HOLDS_VERSION:-}" ]; then from=$base/download/v$HOLDS_VERSION; else from=$base/latest/download; fi
    new=$(mktemp -d); trap 'rm -rf "$new"' EXIT
    say "downloading"
    curl -fsSL -o "$new/$file" "$from/$file" || stop "the download failed: $from/$file"
    curl -fsSL -o "$new/SHA256SUMS" "$from/SHA256SUMS" || stop "the download failed: $from/SHA256SUMS"
    (cd "$new" && grep " $file\$" SHA256SUMS | sha256sum -c --quiet - >/dev/null) || stop "the download is damaged, nothing was installed"
    mkdir "$new/holds" && tar -xzf "$new/$file" -C "$new/holds"
    version=$("$new/holds/holds" --version) || stop "the program doesn't start here. It needs glibc 2.30 or newer, and libstdc++"
    mkdir -p "$home" "$bin"
    if [ -e "$bin/holds" ] && [ ! -L "$bin/holds" ]; then stop "$bin/holds is there already and isn't from here"; fi
    rm -rf "${home:?}/$version"; mv "$new/holds" "$home/$version"
    ln -sfn "$home/$version/holds" "$bin/holds"
    # For `cargo holds`. An older version doesn't have it, and what somebody else has put there stays
    if [ -f "$home/$version/cargo-holds" ] && { [ -L "$bin/cargo-holds" ] || [ ! -e "$bin/cargo-holds" ]; }; then ln -sfn "$home/$version/cargo-holds" "$bin/cargo-holds"; fi
    say "version $version is in $home/$version, and the command is $bin/holds"
    case ":$PATH:" in *":$bin:"*) ;; *) say "$bin isn't in your PATH yet. Add this to your shell's settings: export PATH=\"$bin:\$PATH\"" ;; esac
}
main # Only here, so that half a download does nothing
