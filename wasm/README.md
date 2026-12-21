# Installing Horizon & Building `web/wasm/mauve-worldgen.wasm`

`web/wasm/mauve-worldgen.wasm` is a clean-room WebAssembly module (`SIMD128 + bulk-memory`) compiled from Mauve's Rust co-processor (`wasm/src/`) against the external MIT-licensed `horizon-core`, `horizon-threads`, and `horizon-world` crates (from [Horizon](https://github.com/horizon-rust/horizon), pinned to commit `f4d8d62c31ec2b08046faded7bef1b476783f319` / tag `launcher@0.2.64`).

To keep this repository focused purely on Mauve's own code, both `wasm/vendor/` and the compiled `web/wasm/mauve-worldgen.wasm` are **gitignored** and populated locally at build time.

It contains **zero** Mojang assets — all Minecraft `1.18.2–26.3+` block, biome, feature, and worldgen definitions are loaded dynamically at runtime from the server's locally built `HWGB+MLGT v3` bundle (`cache/mauve-worldgen*.bin.gz`).

---

## Prerequisites

- **Git** (to fetch upstream Horizon and apply `wasm/patches/horizon-wasm.patch`)
- **Rust 1.95+** (`edition = "2024"`) with the `wasm32-unknown-unknown` target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```

---

## One-Command Setup & Build

From the repository root:

```bash
./build-wasm.sh
```

On Windows:

```bat
build-wasm.bat
```

`build-wasm.sh` automatically invokes [`setup-horizon.sh`](setup-horizon.sh), which:
1. Locates upstream Horizon (`f4d8d62`):
   - Uses `HORIZON_DIR` (or `--horizon-dir <path>`) if provided,
   - Auto-detects a sibling `../horizon` checkout if present,
   - Otherwise shallow-fetches commit `f4d8d62c31ec2b08046faded7bef1b476783f319` (falling back to tag `launcher@0.2.64`) from `HORIZON_REPO_URL` (default: `https://github.com/horizon-rust/horizon.git`).
2. Extracts only the library crates (`horizon-core`, `horizon-threads`, `horizon-world`) without tests, examples, or native binaries.
3. Applies [`patches/horizon-wasm.patch`](patches/horizon-wasm.patch) into gitignored `wasm/vendor/`.
4. Compiles `mauve_worldgen.wasm` with `+simd128,+bulk-memory` and copies it to `web/wasm/mauve-worldgen.wasm`.

### Using a Local Clone or Mirror

If `https://github.com/horizon-rust/horizon.git` is temporarily unavailable, point the installer at a local checkout or mirror:

```bash
# Local git checkout or extracted Horizon source tree:
HORIZON_DIR=/path/to/horizon ./build-wasm.sh

# Alternative Git mirror:
HORIZON_REPO_URL=https://<mirror>/horizon.git ./build-wasm.sh

# Only populate & patch wasm/vendor/ without compiling yet:
./wasm/setup-horizon.sh --force
```

---

## Manual Steps

If you prefer to perform the setup and compile manually:

```bash
# 1. Extract crates from a Horizon checkout at commit f4d8d62
mkdir -p wasm/vendor
git -C /path/to/horizon archive f4d8d62c31ec2b08046faded7bef1b476783f319 \
  crates/horizon-core crates/horizon-threads crates/horizon-world \
  | tar -xf - -C wasm/vendor --strip-components=1

# 2. Remove unused native binaries/tests/examples
rm -rf wasm/vendor/horizon-core/{tests,examples,src/bin} \
       wasm/vendor/horizon-threads/examples \
       wasm/vendor/horizon-world/{tests,examples,src/bin,src/main.rs}

# 3. Apply Mauve's wasm32 portability & HWGB bundle patch
git apply --directory=wasm/vendor wasm/patches/horizon-wasm.patch

# 4. Build the release WASM module
cd wasm
RUSTFLAGS="-C target-feature=+simd128,+bulk-memory" \
  cargo build --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/mauve_worldgen.wasm ../web/wasm/mauve-worldgen.wasm
```

> **Browser compatibility note:** The default release build uses WebAssembly SIMD128 (`+simd128`), which is supported in Chrome 91+, Firefox 89+, Edge 91+, and Safari 16.4+. `web/scripts/worker.js` detects missing SIMD128 support cleanly and surfaces an actionable error if opened in an older browser.
