# Mauve Web & WASM Worldgen Engine (`mauve-web`)

The browser UI, multi-threaded Web Worker pool, and clean-room Rust WebAssembly worldgen co-processor for **[Mauve Server](https://github.com/pharadas/mauve-server)** (`Paper 1.18.2–26.3+`).

> **Zero Mojang assets & zero vendored Horizon source in Git:** `mauve-web` contains only Mauve's own web UI, worker harness, WASM co-processor (`wasm/src/`), and patch (`wasm/patches/horizon-wasm.patch`). The upstream MIT-licensed Horizon worldgen crates (`wasm/vendor/`) and compiled `web/wasm/mauve-worldgen.wasm` are gitignored and installed/built locally on demand. All version-specific block, biome, noise, and structure definitions are streamed dynamically at runtime from the server's locally compiled `HWGB+MLGT v3` bundle (`cache/mauve-worldgen*.bin.gz`).

---

## What's Inside

| Path | Purpose |
| :--- | :--- |
| `web/pages/index.html` | **Field Book HUD & Browser Chunk Worker** — live 67-biome topographic minimap, discovery-scoped Chest Search, Held-Item & Recipe Inspector, and multi-core WASM worker controls. |
| `web/pages/worlds.html` | **Self-Service Multi-World Portal (`/worlds`)** — create, configure, wake/queue, sleep, backup, and share Paper, Fabric, and Bedrock worlds with optional Cloudflare Turnstile anti-abuse. |
| `web/pages/admin.html` | **Admin Workbench (`/admin`)** — self-hosted login, live console & logs, server options/icon/rules, players & pre-wake allowlist/disallowlist, plugins/Bedrock cross-play, sandboxed file manager, and backups. |
| `web/pages/stats.html` | **Fleet Telemetry Dashboard (`/stats`)** — host RAM/PSS/CoW metrics, SQLite WAL & container/cgroup v2 isolation status, Wake Queue depth, and per-world TPS/MSPT sparklines. |
| `web/styles/mauve.css` | Shared Field Book, Portal, and Admin stylesheet. |
| `web/scripts/mauve-common.js` | Shared browser UI helpers, API utilities, and common components. |
| `web/scripts/worker.js` | Multi-threaded Web Worker driving `mauve-worldgen.wasm` (`SIMD128 + bulk-memory`) for terrain, structures, and StarLight lighting. |
| `web/assets/` | Brand icons, social preview card, PWA manifest, and self-hosted `fonts/*.woff2`. |
| `wasm/src/` | Mauve's Rust WASM co-processor (`lib.rs`, `map.rs`, `locate.rs`, `java/{bundle,decorate,light,wire}.rs`, `bedrock/{mod,biomes,blocks,entities,features}.rs`). |
| `wasm/setup-horizon.sh` & `wasm/patches/` | Fetches upstream MIT `horizon-{core,threads,world}` crates into gitignored `wasm/vendor/` and applies `horizon-wasm.patch` for `wasm32-unknown-unknown` builds. |

---

## Installing & Building `web/wasm/mauve-worldgen.wasm`

Requires **Git**, **Rust 1.95+** (`edition = "2024"`), and the `wasm32-unknown-unknown` target (installed automatically by `build-wasm.sh`):

```bash
chmod +x build-wasm.sh wasm/setup-horizon.sh
./build-wasm.sh            # fetches & patches Horizon into wasm/vendor/, builds web/wasm/mauve-worldgen.wasm
./build-wasm.sh --package  # also creates dist/mauve-web.tar.gz + .sha256
```

If you already have a local Horizon checkout (sibling `../horizon` is auto-detected) or want to fetch from a custom Git mirror:

```bash
HORIZON_DIR=/path/to/horizon ./build-wasm.sh
# or:
HORIZON_REPO_URL=https://<mirror>/horizon.git ./build-wasm.sh
```

To only install and patch the Horizon crates into `wasm/vendor/` without compiling yet:

```bash
./wasm/setup-horizon.sh
```

On Windows:
```bat
build-wasm.bat
```

See [`wasm/README.md`](wasm/README.md) for manual installation steps, compiler flags, and browser compatibility details (Chrome 91+, Firefox 89+, Edge 91+, Safari 16.4+).

---

## Using With `mauve-server`

### Option 1: Automatic Release Download
Running `./mauve.sh --setup` (or `mauve.bat --setup`) in [`mauve-server`](https://github.com/pharadas/mauve-server) downloads the latest `mauve-web.tar.gz` release bundle into `mauve-server/web/` when available.

### Option 2: Local Sibling Development (Build From Source)
Clone both repos side-by-side and build `web/wasm/mauve-worldgen.wasm`:

```bash
git clone https://github.com/pharadas/mauve-server.git
git clone https://github.com/pharadas/mauve-web.git
(cd mauve-web && ./build-wasm.sh)
cd mauve-server
MAUVE_EULA=true ./mauve.sh
```

`mauve-server` automatically detects `../mauve-web/web` (or any custom path set via `MAUVE_WEB_DIR=/path/to/mauve-web/web`).

---

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [`LICENSE`](LICENSE) and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
