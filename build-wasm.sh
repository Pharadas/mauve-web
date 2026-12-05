#!/usr/bin/env bash
# ==============================================================================
# Mauve Web — Build web/mauve-worldgen.wasm from Source
#
# Usage:
#   ./build-wasm.sh [options]
#
# Options:
#   --horizon-dir <path>   Use an existing local Horizon checkout/tarball
#                          (or set HORIZON_DIR=/path/to/horizon)
#   --repo <git-url>       Override upstream Horizon Git URL
#                          (or set HORIZON_REPO_URL=<url>)
#   --setup-only           Only fetch & patch Horizon crates into wasm/vendor/
#   --repatch              Re-extract & re-apply wasm/patches/horizon-wasm.patch
#   --package              Also create dist/mauve-web.tar.gz + .sha256
#   -h, --help             Show this help message
# ==============================================================================
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Include default rustup location when invoked from non-login shells
if [[ -d "${HOME:-}/.cargo/bin" && ":${PATH}:" != *":${HOME}/.cargo/bin:"* ]]; then
  export PATH="${HOME}/.cargo/bin:${PATH}"
fi

SETUP_ARGS=()
SETUP_ONLY="false"
PACKAGE="false"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --horizon-dir) SETUP_ARGS+=(--horizon-dir "$2"); shift 2 ;;
    --repo)        SETUP_ARGS+=(--repo "$2"); shift 2 ;;
    --repatch|--force) SETUP_ARGS+=(--force); shift ;;
    --setup-only|--setup-horizon) SETUP_ONLY="true"; shift ;;
    --package)     PACKAGE="true"; shift ;;
    -h|--help)
      sed -n '2,17p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      echo "ERROR: Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

# Ensure Horizon worldgen crates are fetched & patched into wasm/vendor/ (gitignored)
"$ROOT_DIR/wasm/setup-horizon.sh" "${SETUP_ARGS[@]}"

if [[ "$SETUP_ONLY" == "true" ]]; then
  exit 0
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "ERROR: Rust/Cargo not found. Install Rust 1.95+ via https://rustup.rs" >&2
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

if [[ "$PACKAGE" == "true" ]]; then
  mkdir -p "$ROOT_DIR/dist"
  tar -czf "$ROOT_DIR/dist/mauve-web.tar.gz" -C "$ROOT_DIR" web
  sha256sum "$ROOT_DIR/dist/mauve-web.tar.gz" > "$ROOT_DIR/dist/mauve-web.tar.gz.sha256"
  echo "[MAUVE-WEB] Packaged dist/mauve-web.tar.gz"
  ls -lh "$ROOT_DIR/dist/mauve-web.tar.gz"
fi
