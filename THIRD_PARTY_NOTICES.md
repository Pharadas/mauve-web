# Third-Party Notices (`mauve-web`)

`mauve-web` includes the following third-party open-source components:

## 1. Vendored Rust Crates (`wasm/vendor/`)

- **`horizon-core`, `horizon-threads`, `horizon-world`** (from [Horizon](https://github.com/horizon-rust/horizon))
  - **License:** MIT License
  - **Usage:** Clean-room Minecraft noise, math, and worldgen primitives compiled into `web/mauve-worldgen.wasm`.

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
