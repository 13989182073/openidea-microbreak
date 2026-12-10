#!/usr/bin/env bash
# Build Micro Break (Rust -> wasm32-wasip2 component).
set -euo pipefail
cd "$(dirname "$0")"

# Use a local toolchain if present; otherwise reuse the Stocker toolchain on
# this machine; on CI (Linux) fall back to the system cargo.
PREFIX=""
if [ -x "$PWD/toolchain/rust/bin/cargo.exe" ]; then
  PREFIX="$PWD/toolchain/rust"
elif [ -x "$PWD/toolchain/rust/bin/cargo" ]; then
  PREFIX="$PWD/toolchain/rust"
elif [ -x "$PWD/../openidea-stocker/toolchain/rust/bin/cargo.exe" ]; then
  PREFIX="$PWD/../openidea-stocker/toolchain/rust"
fi

if [ -n "$PREFIX" ]; then
  if command -v cygpath >/dev/null 2>&1; then
    WIN_PREFIX="$(cygpath -m "$PREFIX")"
  else
    WIN_PREFIX="$PREFIX"
  fi
  CARGO_HOME_DIR="$PWD/toolchain/cargo-home"
  mkdir -p "$CARGO_HOME_DIR"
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
  export CARGO_HOME="$CARGO_HOME_DIR"
  export PATH="$PREFIX/bin:$PREFIX/lib/rustlib/x86_64-pc-windows-gnullvm/bin:$PATH"
fi

echo "[1/3] Rust unit tests"
cargo test --manifest-path rust/Cargo.toml

echo "[2/3] Build wasm32-wasip2 component"
cargo build --release --manifest-path rust/Cargo.toml --target wasm32-wasip2

WASM="rust/target/wasm32-wasip2/release/openidea_microbreak.wasm"
if [ ! -f "$WASM" ]; then
  echo "expected $WASM, got:" >&2
  ls rust/target/wasm32-wasip2/release/*.wasm >&2 || true
  exit 1
fi

echo "[3/3] Install into plugin/dist"
mkdir -p plugin/dist
cp "$WASM" plugin/dist/.plugin.wasm.tmp
mv -f plugin/dist/.plugin.wasm.tmp plugin/dist/plugin.wasm
ls -lh plugin/dist/plugin.wasm
