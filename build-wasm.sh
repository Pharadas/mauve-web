#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if ! command -v cargo >/dev/null 2>&1; then
  echo "ERROR: Rust/Cargo not found. Install Rust 1.85+ via https://rustup.rs" >&2
  exit 1
fi

if ! rustup target list --installed 2>/dev/null | grep -qx "wasm32-unknown-unknown"; then
  echo "[MAUVE-WEB] Installing wasm32-unknown-unknown target..."
  rustup target add wasm32-unknown-unknown
fi

echo "[MAUVE-WEB] Building web/mauve-worldgen.wasm (SIMD128 + bulk-memory)..."
(
  cd "$ROOT_DIR/wasm"
  RUSTFLAGS="-C target-feature=+simd128,+bulk-memory" \
    cargo build --target wasm32-unknown-unknown --release
)

cp "$ROOT_DIR/wasm/target/wasm32-unknown-unknown/release/mauve_worldgen.wasm" \
   "$ROOT_DIR/web/mauve-worldgen.wasm"
ls -lh "$ROOT_DIR/web/mauve-worldgen.wasm"

if [[ "${1:-}" == "--package" ]]; then
  mkdir -p "$ROOT_DIR/dist"
  tar -czf "$ROOT_DIR/dist/mauve-web.tar.gz" -C "$ROOT_DIR" web
  sha256sum "$ROOT_DIR/dist/mauve-web.tar.gz" > "$ROOT_DIR/dist/mauve-web.tar.gz.sha256"
  echo "[MAUVE-WEB] Packaged dist/mauve-web.tar.gz"
  ls -lh "$ROOT_DIR/dist/mauve-web.tar.gz"
fi
