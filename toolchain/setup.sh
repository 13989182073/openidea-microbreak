#!/usr/bin/env bash
# Install the portable Rust toolchain used to build this plugin.
#
# No Visual Studio, MinGW or rustup needed: the gnullvm toolchain bundles its
# own linker (rust-lld) and MinGW libraries. Downloads come from the USTC Rust
# mirror; override BASE to use another mirror.
set -euo pipefail
cd "$(dirname "$0")"

BASE="${BASE:-https://mirrors.ustc.edu.cn/rust-static/dist/2026-11-27}"
DL="$PWD/dl"
PREFIX="$PWD/rust"
UNPACKED="$PWD/unpacked"
CARGO_HOME_DIR="$PWD/cargo-home"

FILES=(
  rustc-1.100.1-x86_64-pc-windows-gnullvm
  cargo-1.100.1-x86_64-pc-windows-gnullvm
  rust-std-1.100.1-x86_64-pc-windows-gnullvm
  rust-mingw-1.100.1-x86_64-pc-windows-gnullvm
  rust-std-1.100.1-wasm32-wasip2
)

mkdir -p "$DL"
for f in "${FILES[@]}"; do
  if [ ! -s "$DL/$f.tar.gz" ]; then
    echo "downloading $f"
    curl -sL --retry 3 --max-time 900 "$BASE/$f.tar.gz" -o "$DL/$f.tar.gz"
  fi
done

rm -rf "$PREFIX" "$UNPACKED"
mkdir -p "$PREFIX/bin" "$PREFIX/lib" "$PREFIX/share" "$UNPACKED"

for f in "${FILES[@]}"; do
  echo "== $f"
  mkdir -p "$UNPACKED/$f"
  tar -xzf "$DL/$f.tar.gz" -C "$UNPACKED/$f"
  for comp in "$UNPACKED/$f"/*/*/; do
    [ -d "$comp/bin" ] && cp -r "$comp/bin/." "$PREFIX/bin/"
    [ -d "$comp/lib" ] && cp -r "$comp/lib/." "$PREFIX/lib/"
    [ -d "$comp/libexec" ] && cp -r "$comp/libexec/." "$PREFIX/libexec/"
    [ -d "$comp/share" ] && cp -r "$comp/share/." "$PREFIX/share/"
  done
done

# Cargo config: crates.io via USTC, host linker is the bundled rust-lld.
mkdir -p "$CARGO_HOME_DIR"
if command -v cygpath >/dev/null 2>&1; then
  WIN_PREFIX="$(cygpath -m "$PREFIX")"
else
  WIN_PREFIX="$PREFIX"
fi
cat > "$CARGO_HOME_DIR/config.toml" <<CFG
[source.crates-io]
replace-with = "ustc"

[source.ustc]
registry = "sparse+https://mirrors.ustc.edu.cn/crates.io-index/"

[net]
git-fetch-with-cli = true

[target.x86_64-pc-windows-gnullvm]
linker = "$WIN_PREFIX/lib/rustlib/x86_64-pc-windows-gnullvm/bin/rust-lld.exe"
CFG

echo "== versions"
PATH="$PREFIX/bin:$PATH" rustc --version
PATH="$PREFIX/bin:$PATH" cargo --version
PATH="$PREFIX/bin:$PATH" rustc --print target-list | grep -x wasm32-wasip2
echo "toolchain installed at: $PREFIX"
