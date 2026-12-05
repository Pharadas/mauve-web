# Third-Party Notices (`mauve-web`)

`mauve-web` integrates with or includes the following third-party open-source components:

## 1. External Build-Time Rust Crates (`wasm/vendor/`, gitignored)

- **`horizon-core`, `horizon-threads`, `horizon-world`** (from [Horizon](https://github.com/horizon-rust/horizon), commit `f4d8d62c31ec2b08046faded7bef1b476783f319`)
  - **License:** MIT License
  - **Usage:** Not committed to this Git repository. Fetched locally at build time via `wasm/setup-horizon.sh` (or `wasm/setup-horizon.ps1`) and patched with `wasm/patches/horizon-wasm.patch` to supply clean-room Minecraft noise, math, and worldgen primitives compiled into `web/mauve-worldgen.wasm`.

## 2. Cargo Dependencies (`wasm/Cargo.lock`)

- **`flate2` / `zlib-rs`**
  - **License:** MIT / Apache-2.0
  - **Usage:** Decompressing locally supplied `HWGB+MLGT v3` worldgen bundles inside WebAssembly.

## 3. Self-Hosted Fonts (`web/fonts/`)

- **Caveat** & **Patrick Hand** (WOFF2 subsets)
  - **License:** SIL Open Font License 1.1 (OFL-1.1)
  - **Usage:** Bundled locally so the Mauve web UI makes zero external font CDN requests.

## 4. Mojang / Minecraft Assets

`mauve-web` distributes **zero** Mojang, Minecraft, or PaperMC binaries, textures, or data files. All Minecraft version metadata is loaded at runtime from the server owner's locally compiled `HWGB` bundle.
