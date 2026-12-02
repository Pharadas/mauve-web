# Building `web/mauve-worldgen.wasm` from Source

`web/mauve-worldgen.wasm` is a clean-room WebAssembly module (SIMD128 + bulk-memory) built from Rust (`src/*.rs`) using the vendored MIT-licensed [`horizon-core`, `horizon-threads`, and `horizon-world`](https://github.com/horizon-rust/horizon) crates under `wasm/vendor/`. It contains **zero** Mojang assets — all Minecraft `1.18.2–26.3+` block, biome, feature, and worldgen definitions are loaded dynamically at runtime from the locally built `HWGB+MLGT v3` bundle (`cache/mauve-worldgen*.bin.gz`).

## Prerequisites

- Rust 1.85+ (edition 2024)
- `wasm32-unknown-unknown` target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```

## Reproducible Standalone Build

All Rust workspace dependencies are self-contained inside `mauve/wasm/` (no external sibling repo required):

```bash
cd wasm
RUSTFLAGS="-C target-feature=+simd128,+bulk-memory" \
  cargo build --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/mauve_worldgen.wasm ../web/mauve-worldgen.wasm
```

> **Browser compatibility note:** The default release build uses WebAssembly SIMD128 (`+simd128`), which is supported in Chrome 91+, Firefox 89+, Edge 91+, and Safari 16.4+. `web/worker.js` detects missing SIMD128 support cleanly and surfaces an actionable error if opened in an older browser.

Prebuilt `web/mauve-worldgen.wasm` is included in the repository so server owners do not need a Rust toolchain installed to run Mauve.
