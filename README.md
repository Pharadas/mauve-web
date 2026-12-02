# Mauve Web & WASM Worldgen Engine (`mauve-web`)

The browser UI, multi-threaded Web Worker pool, and clean-room Rust WebAssembly worldgen engine for **[Mauve Server](https://github.com/pharadas/mauve-server)** (`Paper 1.18.2–26.3+`).

> **Zero Mojang assets:** `web/mauve-worldgen.wasm` contains no Mojang/Minecraft data. All version-specific block, biome, noise, and structure definitions are streamed dynamically at runtime from the server's locally compiled `HWGB+MLGT v3` bundle (`cache/mauve-worldgen*.bin.gz`).

---

## What's Inside

| Path | Purpose |
| :--- | :--- |
| `web/index.html` | **Field Book HUD & Browser Chunk Worker** — live 67-biome topographic minimap, discovery-scoped Chest Search, Held-Item & Recipe Inspector, and multi-core WASM worker controls. |
| `web/worlds.html` | **Self-Service Multi-World Portal (`/worlds`)** — create, configure, wake/queue, sleep, backup, and share Paper `1.18.2–26.3+` worlds with optional Cloudflare Turnstile anti-abuse. |
| `web/admin.html` | **Admin Workbench (`/admin`)** — self-hosted login, live console & logs, server options/icon/rules, players & pre-wake allowlist/disallowlist, plugins/Bedrock cross-play, sandboxed file manager, and backups. |
| `web/stats.html` | **Fleet Telemetry Dashboard (`/stats`)** — host RAM/PSS/CoW metrics, SQLite WAL & cgroup v2 isolation status, Wake Queue depth, and per-world TPS/MSPT sparklines. |
| `web/worker.js` | Multi-threaded Web Worker driving `mauve-worldgen.wasm` (`SIMD128 + bulk-memory`) for terrain, structures, and StarLight lighting. |
| `web/mauve-worldgen.wasm` | Prebuilt release WebAssembly module so server owners don't need a Rust toolchain installed. |
| `wasm/` | Standalone Rust crate (`edition = "2024"`) and vendored MIT `horizon-*` crates to reproduce `web/mauve-worldgen.wasm` from source. |

---

## Using With `mauve-server`

### Option 1: Automatic Download (Default)
Running `./mauve.sh --setup` (or `mauve.bat --setup`) in [`mauve-server`](https://github.com/pharadas/mauve-server) automatically downloads the latest `mauve-web.tar.gz` release bundle into `mauve-server/web/`.

### Option 2: Local Sibling Development
Clone both repos side-by-side:

```bash
git clone https://github.com/pharadas/mauve-server.git
git clone https://github.com/pharadas/mauve-web.git
cd mauve-server
MAUVE_EULA=true ./mauve.sh
```

`mauve-server` automatically detects `../mauve-web/web` (or any custom path set via `MAUVE_WEB_DIR=/path/to/mauve-web/web`).

---

## Building `mauve-worldgen.wasm` from Source

Requires Rust 1.85+ (`edition = "2024"`) and the `wasm32-unknown-unknown` target:

```bash
chmod +x build-wasm.sh
./build-wasm.sh            # builds web/mauve-worldgen.wasm
./build-wasm.sh --package  # also creates dist/mauve-web.tar.gz + .sha256
```

On Windows:
```bat
build-wasm.bat
```

See [`wasm/README.md`](wasm/README.md) for compiler flags and browser compatibility details (Chrome 91+, Firefox 89+, Edge 91+, Safari 16.4+).

---

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [`LICENSE`](LICENSE) and [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
