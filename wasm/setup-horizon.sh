#!/usr/bin/env bash
# ==============================================================================
# Mauve Web — External Horizon Worldgen Crate Fetcher & Patcher
#
# Populates wasm/vendor/{horizon-core,horizon-threads,horizon-world} locally
# from upstream Horizon (MIT) and applies wasm/patches/horizon-wasm.patch so
# mauve-web keeps zero third-party Horizon source committed in Git.
#
# Usage:
#   ./wasm/setup-horizon.sh [options]
#
# Options:
#   --horizon-dir <path>   Use an existing local Horizon checkout/tarball
#                          (or set HORIZON_DIR=/path/to/horizon)
#   --repo <git-url>       Override upstream Git clone URL
#                          (or set HORIZON_REPO_URL=<url>)
#   --force                Rebuild wasm/vendor/ even if already patched
#   -h, --help             Show this help message
# ==============================================================================
set -euo pipefail

WASM_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$WASM_DIR/.." && pwd)"
VENDOR_DIR="$WASM_DIR/vendor"
PATCH_FILE="$WASM_DIR/patches/horizon-wasm.patch"
MARKER_FILE="$VENDOR_DIR/.horizon-patched"

HORIZON_COMMIT="f4d8d62c31ec2b08046faded7bef1b476783f319"
HORIZON_TAG="launcher@0.2.64"
HORIZON_REPO_URL="${HORIZON_REPO_URL:-https://github.com/horizon-rust/horizon.git}"
HORIZON_DIR="${HORIZON_DIR:-}"
FORCE="false"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --horizon-dir)
      [[ $# -ge 2 ]] || { echo "ERROR: --horizon-dir requires a path" >&2; exit 1; }
      HORIZON_DIR="$2"; shift 2 ;;
    --repo)
      [[ $# -ge 2 ]] || { echo "ERROR: --repo requires a URL" >&2; exit 1; }
      HORIZON_REPO_URL="$2"; shift 2 ;;
    --force|--repatch) FORCE="true"; shift ;;
    -h|--help)
      sed -n '2,18p' "${BASH_SOURCE[0]}"
      exit 0
      ;;
    *)
      echo "ERROR: Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

if [[ ! -f "$PATCH_FILE" ]]; then
  echo "ERROR: Missing Mauve WASM patch file: $PATCH_FILE" >&2
  exit 1
fi

if ! command -v git >/dev/null 2>&1; then
  echo "ERROR: git is required to apply $PATCH_FILE (and fetch Horizon if needed)." >&2
  exit 1
fi

hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    wc -c < "$1" | tr -d ' '
  fi
}

EXPECTED_MARKER="${HORIZON_COMMIT}:$(hash_file "$PATCH_FILE")"
if [[ "$FORCE" != "true" \
   && -f "$MARKER_FILE" \
   && -f "$VENDOR_DIR/horizon-world/Cargo.toml" \
   && "$(cat "$MARKER_FILE" 2>/dev/null || true)" == "$EXPECTED_MARKER" ]]; then
  echo "[MAUVE-WEB] wasm/vendor/ is already set up and patched (${HORIZON_COMMIT:0:7})."
  exit 0
fi

# Auto-detect sibling ../horizon checkout when HORIZON_DIR is not explicitly set
if [[ -z "$HORIZON_DIR" ]]; then
  SIBLING_HORIZON="$(cd "$ROOT_DIR/.." && pwd)/horizon"
  if [[ -d "$SIBLING_HORIZON/crates/horizon-world" || -e "$SIBLING_HORIZON/.git" ]]; then
    HORIZON_DIR="$SIBLING_HORIZON"
  fi
fi

TMP_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/mauve-horizon-XXXXXX")"
trap 'rm -rf "$TMP_ROOT"' EXIT
STAGE_DIR="$TMP_ROOT/vendor"
mkdir -p "$STAGE_DIR"

extract_from_git_repo() {
  local repo_path="$1"
  local ref="$2"
  git -C "$repo_path" archive "$ref" \
    crates/horizon-core crates/horizon-threads crates/horizon-world \
    | tar -xf - -C "$STAGE_DIR" --strip-components=1
}

if [[ -n "$HORIZON_DIR" ]]; then
  if [[ ! -d "$HORIZON_DIR" ]]; then
    echo "ERROR: HORIZON_DIR does not exist: $HORIZON_DIR" >&2
    exit 1
  fi
  if [[ -e "$HORIZON_DIR/.git" ]] && git -C "$HORIZON_DIR" cat-file -e "${HORIZON_COMMIT}^{commit}" 2>/dev/null; then
    echo "[MAUVE-WEB] Extracting pinned Horizon ${HORIZON_COMMIT:0:7} from local git repo: $HORIZON_DIR"
    extract_from_git_repo "$HORIZON_DIR" "$HORIZON_COMMIT"
  elif [[ -f "$HORIZON_DIR/crates/horizon-world/Cargo.toml" \
       && -f "$HORIZON_DIR/crates/horizon-core/Cargo.toml" \
       && -f "$HORIZON_DIR/crates/horizon-threads/Cargo.toml" ]]; then
    echo "[MAUVE-WEB] Copying Horizon crates from local directory: $HORIZON_DIR"
    cp -a "$HORIZON_DIR/crates/horizon-core" "$STAGE_DIR/horizon-core"
    cp -a "$HORIZON_DIR/crates/horizon-threads" "$STAGE_DIR/horizon-threads"
    cp -a "$HORIZON_DIR/crates/horizon-world" "$STAGE_DIR/horizon-world"
  else
    echo "ERROR: $HORIZON_DIR does not contain crates/horizon-{core,threads,world}." >&2
    exit 1
  fi
else
  echo "[MAUVE-WEB] Fetching Horizon ${HORIZON_COMMIT:0:7} from $HORIZON_REPO_URL ..."
  FETCH_REPO="$TMP_ROOT/repo"
  mkdir -p "$FETCH_REPO"
  git -C "$FETCH_REPO" init -q
  git -C "$FETCH_REPO" remote add origin "$HORIZON_REPO_URL"
  FETCHED="false"
  if git -C "$FETCH_REPO" fetch --depth 1 origin "$HORIZON_COMMIT" 2>/dev/null; then
    FETCHED="true"
  elif git -C "$FETCH_REPO" fetch --depth 1 origin "refs/tags/${HORIZON_TAG}" 2>/dev/null; then
    FETCHED="true"
  fi
  if [[ "$FETCHED" != "true" ]]; then
    echo "" >&2
    echo "ERROR: Could not fetch Horizon commit ${HORIZON_COMMIT} from:" >&2
    echo "  $HORIZON_REPO_URL" >&2
    echo "" >&2
    echo "If the upstream GitHub repo is temporarily unavailable, provide a local copy or mirror:" >&2
    echo "  HORIZON_DIR=/path/to/horizon ./build-wasm.sh" >&2
    echo "  HORIZON_REPO_URL=https://<mirror>/horizon.git ./build-wasm.sh" >&2
    exit 1
  fi
  ACTUAL_SHA="$(git -C "$FETCH_REPO" rev-parse FETCH_HEAD)"
  if [[ "$ACTUAL_SHA" != "$HORIZON_COMMIT" ]]; then
    echo "WARNING: Fetched commit $ACTUAL_SHA differs from pinned $HORIZON_COMMIT; patch may not apply cleanly." >&2
  fi
  extract_from_git_repo "$FETCH_REPO" FETCH_HEAD
fi

# Remove test/example/binary targets not used by the WASM library crates
rm -rf \
  "$STAGE_DIR/horizon-core/tests" \
  "$STAGE_DIR/horizon-core/examples" \
  "$STAGE_DIR/horizon-core/src/bin" \
  "$STAGE_DIR/horizon-threads/examples" \
  "$STAGE_DIR/horizon-world/tests" \
  "$STAGE_DIR/horizon-world/examples" \
  "$STAGE_DIR/horizon-world/src/bin" \
  "$STAGE_DIR/horizon-world/src/main.rs"

echo "[MAUVE-WEB] Applying Mauve WASM patch (wasm/patches/horizon-wasm.patch) ..."
(
  cd "$STAGE_DIR"
  git apply --check "$PATCH_FILE"
  git apply "$PATCH_FILE"
)

printf '%s\n' "$EXPECTED_MARKER" > "$STAGE_DIR/.horizon-patched"

rm -rf "$VENDOR_DIR"
mv "$STAGE_DIR" "$VENDOR_DIR"

echo "[MAUVE-WEB] Horizon crates installed & patched into wasm/vendor/."
