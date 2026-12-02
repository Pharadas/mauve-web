# Contributing to `mauve-web`

Thanks for helping improve Mauve's browser HUD, admin/portal UI, and Rust WebAssembly worldgen engine!

## Local Workflow

1. Clone [`mauve-server`](https://github.com/pharadas/mauve-server) and `mauve-web` side-by-side.
2. Start `mauve-server` (`MAUVE_EULA=true ./mauve.sh` or `./mauve.sh --edge`) — it automatically serves `../mauve-web/web`.
3. If editing Rust code under `wasm/src/`, rebuild the WASM module with `./build-wasm.sh`.
4. Before opening a PR, verify:
   - `bash -n build-wasm.sh`
   - `node --check web/mauve-common.js && node --check web/worker.js`
   - `cd wasm && RUSTFLAGS="-C target-feature=+simd128,+bulk-memory" cargo check --target wasm32-unknown-unknown --release`
   - Zero Mojang/Paper JARs or `.bin.gz` worldgen bundles are committed.
