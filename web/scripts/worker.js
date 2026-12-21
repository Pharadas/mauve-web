// Mauve Multi-Threaded Browser WASM Worldgen Worker Pool & Companion Multiplexer
// Zero-dependency dual-role Web Worker (?role=compute vs Pool Supervisor).
// Supports: Byzantine peer auditing (AUDIT_CHUNK / MCPA), 4x4 spatial sector affinity + work-stealing,
// minimap tile extraction (wasm_minimap_tile_ptr), per-core POOL_STATE telemetry, Chest Search & Item Inspector.

const SHA256_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

/** Pure-JS SHA-256 (works identically on plain HTTP and HTTPS without crypto.subtle). */
function sha256Hex(bytes) {
  const len = bytes.length;
  const bitLenHi = Math.floor(len / 0x20000000);
  const bitLenLo = (len << 3) >>> 0;
  const paddedLen = ((len + 9 + 63) & ~63);
  const buf = new Uint8Array(paddedLen);
  buf.set(bytes, 0);
  buf[len] = 0x80;
  const dv = new DataView(buf.buffer);
  dv.setUint32(paddedLen - 8, bitLenHi, false);
  dv.setUint32(paddedLen - 4, bitLenLo, false);

  let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const w = new Uint32Array(64);

  for (let off = 0; off < paddedLen; off += 64) {
    for (let i = 0; i < 16; i++) w[i] = dv.getUint32(off + (i << 2), false);
    for (let i = 16; i < 64; i++) {
      const s0 = ((w[i - 15] >>> 7) | (w[i - 15] << 25)) ^ ((w[i - 15] >>> 18) | (w[i - 15] << 14)) ^ (w[i - 15] >>> 3);
      const s1 = ((w[i - 2] >>> 17) | (w[i - 2] << 15)) ^ ((w[i - 2] >>> 19) | (w[i - 2] << 13)) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
    for (let i = 0; i < 64; i++) {
      const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
  }
  const hs = [h0, h1, h2, h3, h4, h5, h6, h7];
  let out = "";
  for (let i = 0; i < 8; i++) out += hs[i].toString(16).padStart(8, "0");
  return out;
}

async function inflateZlib(compBytes) {
  const ds = new DecompressionStream("deflate");
  const writer = ds.writable.getWriter();
  const readPromise = new Response(ds.readable).arrayBuffer();
  const writePromise = (async () => {
    try {
      await writer.write(compBytes);
      await writer.close();
    } catch (err) {
      try { await writer.abort(err); } catch (_) {}
      throw err;
    }
  })();
  const [, ab] = await Promise.all([writePromise, readPromise]);
  return new Uint8Array(ab);
}

const WASM_SIMD128_PROBE = new Uint8Array([
  0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11,
]);

function hasWasmSimd128() {
  try {
    return typeof WebAssembly === "object"
      && typeof WebAssembly.validate === "function"
      && WebAssembly.validate(WASM_SIMD128_PROBE);
  } catch (_) {
    return false;
  }
}

function readWasmLastError(wasm) {
  try {
    if (wasm && typeof wasm.wasm_last_error_len === "function" && typeof wasm.wasm_query_out_ptr === "function") {
      const len = wasm.wasm_last_error_len() >>> 0;
      if (len > 0 && len <= 65536) {
        const ptr = wasm.wasm_query_out_ptr() >>> 0;
        return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, ptr, len));
      }
    }
  } catch (_) {}
  return "";
}

function initWasmWithDatapacks(wasm, bundleView, datapackBufs, biomeRegistry) {
  if (typeof wasm.wasm_clear_datapacks === "function") {
    wasm.wasm_clear_datapacks();
  }
  if (Array.isArray(datapackBufs) && datapackBufs.length > 0) {
    if (typeof wasm.wasm_alloc_datapack !== "function" || typeof wasm.wasm_add_datapack !== "function") {
      throw new Error("Loaded mauve-worldgen.wasm does not support datapacks (rebuild WASM)");
    }
    for (let i = 0; i < datapackBufs.length; i++) {
      const raw = datapackBufs[i];
      if (!raw) continue;
      const dpView = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
      if (dpView.byteLength === 0) continue;
      const dpPtr = wasm.wasm_alloc_datapack(dpView.byteLength) >>> 0;
      if (dpPtr === 0) {
        const detail = readWasmLastError(wasm);
        throw new Error(detail || `wasm_alloc_datapack(${dpView.byteLength}) failed`);
      }
      new Uint8Array(wasm.memory.buffer, dpPtr, dpView.byteLength).set(dpView);
      const dpOk = wasm.wasm_add_datapack(dpView.byteLength) >>> 0;
      if (dpOk !== 1) {
        const detail = readWasmLastError(wasm);
        throw new Error(detail ? `wasm_add_datapack failed: ${detail}` : "wasm_add_datapack failed");
      }
    }
  }
  if (
    Array.isArray(biomeRegistry) &&
    biomeRegistry.length > 0 &&
    typeof wasm.wasm_set_biome_registry_json === "function" &&
    typeof wasm.wasm_alloc_query === "function"
  ) {
    const enc = new TextEncoder().encode(JSON.stringify(biomeRegistry));
    const qp = wasm.wasm_alloc_query(enc.byteLength) >>> 0;
    if (qp !== 0) {
      new Uint8Array(wasm.memory.buffer, qp, enc.byteLength).set(enc);
      const bOk = wasm.wasm_set_biome_registry_json(enc.byteLength) >>> 0;
      if (bOk !== 1) {
        const detail = readWasmLastError(wasm);
        throw new Error(detail ? `wasm_set_biome_registry_json failed: ${detail}` : "wasm_set_biome_registry_json failed");
      }
    }
  }
  const dstPtr = wasm.wasm_alloc_bundle(bundleView.byteLength) >>> 0;
  new Uint8Array(wasm.memory.buffer, dstPtr, bundleView.byteLength).set(bundleView);
  const ok = wasm.wasm_init_worldgen_bundle(bundleView.byteLength) >>> 0;
  if (ok !== 1) {
    const detail = readWasmLastError(wasm);
    throw new Error(detail ? `wasm_init_worldgen_bundle failed: ${detail}` : "wasm_init_worldgen_bundle failed");
  }
}

/**
 * Matches MauveChunkCodec.computeCanonicalChunkSha256 (Java 0x2E: excludes MCPL light trailer;
 * keeps MCPE & MCPS) and MauveBedrockCodec (Bedrock MCPB v1: hashes payload before MCBA trailer).
 */
async function computeCanonicalChunkSha256FromFrame(uploadU8) {
  const raw = await inflateZlib(uploadU8.subarray(280));
  if (raw.length >= 18 + 61 && raw[0] === 0x4d && raw[1] === 0x43 && raw[2] === 0x50 && raw[3] === 0x42) {
    const tStart = raw.length - 61;
    if (
      raw[tStart] === 0x4d &&
      raw[tStart + 1] === 0x43 &&
      raw[tStart + 2] === 0x42 &&
      raw[tStart + 3] === 0x41 &&
      raw[tStart + 4] === 1
    ) {
      const dv = new DataView(raw.buffer, raw.byteOffset, raw.byteLength);
      if (dv.getUint32(raw.length - 4, true) === 61) {
        return sha256Hex(raw.subarray(0, tStart));
      }
    }
    return sha256Hex(raw);
  }
  const findTrailer = (endLimit, b0, b1, b2, b3) => {
    for (let p = endLimit - 8; p >= 9; p--) {
      if (raw[p] === b0 && raw[p + 1] === b1 && raw[p + 2] === b2 && raw[p + 3] === b3) {
        const len = ((raw[p + 4] << 24) | (raw[p + 5] << 16) | (raw[p + 6] << 8) | raw[p + 7]) >>> 0;
        if (len > 0 && p + 8 + len === endLimit) return p;
      }
    }
    return -1;
  };
  const mcpsStart = findTrailer(raw.length, 0x4d, 0x43, 0x50, 0x53); // MCPS
  const beforeMcps = mcpsStart >= 0 ? mcpsStart : raw.length;
  const mcpeStart = findTrailer(beforeMcps, 0x4d, 0x43, 0x50, 0x45); // MCPE
  const beforeMcpe = mcpeStart >= 0 ? mcpeStart : beforeMcps;
  const mcplStart = findTrailer(beforeMcpe, 0x4d, 0x43, 0x50, 0x4c); // MCPL
  const beforeMcpl = mcplStart >= 0 ? mcplStart : beforeMcpe;
  if (beforeMcpe < raw.length) {
    const tailLen = raw.length - beforeMcpe;
    const joined = new Uint8Array(beforeMcpl + tailLen);
    joined.set(raw.subarray(0, beforeMcpl), 0);
    joined.set(raw.subarray(beforeMcpe), beforeMcpl);
    return sha256Hex(joined);
  }
  return sha256Hex(raw.subarray(0, beforeMcpl));
}

function tagAsAuditFrame(buf, auditId) {
  const u8 = new Uint8Array(buf);
  const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
  dv.setUint32(8, auditId >>> 0, false);
  u8[12] = 0x4d; // 'M'
  u8[13] = 0x43; // 'C'
  u8[14] = 0x50; // 'P'
  u8[15] = 0x41; // 'A'
  return u8;
}

function extractChunkSummary(wasm, upload, dim) {
  let sumY = 0;
  let maxY = (dim | 0) === 0 ? -64 : 0;
  const offY = (dim | 0) === 0 ? -64 : 0;
  for (let i = 20; i < 276; i++) {
    const y = upload[i] + offY;
    sumY += y;
    if (y > maxY) maxY = y;
  }
  const avgY = Math.round(sumY / 256);
  let tileV2 = null;
  let mapFlags = 0;
  if (typeof wasm.wasm_map_tile_v2_ptr === "function") {
    const v2Ptr = wasm.wasm_map_tile_v2_ptr() >>> 0;
    tileV2 = new Uint8Array(wasm.memory.buffer, v2Ptr, 2048).slice();
    mapFlags = typeof wasm.wasm_map_tile_v2_flags === "function" ? (wasm.wasm_map_tile_v2_flags() >>> 0) : 0;
  }
  let tile512 = null;
  if (!tileV2 && typeof wasm.wasm_minimap_tile_ptr === "function") {
    const tPtr = wasm.wasm_minimap_tile_ptr() >>> 0;
    tile512 = new Uint8Array(wasm.memory.buffer, tPtr, 512).slice();
  }
  const hash = (typeof wasm.wasm_last_checksum === "function" ? (wasm.wasm_last_checksum() >>> 0) : 0)
    .toString(16)
    .padStart(8, "0");
  return { avgY, maxY, tile512, tileV2, mapFlags, hash, wireBytes: Math.max(0, upload.byteLength - 280) };
}

function levelTypeToCode(lt) {
  const s = String(lt || "normal").toLowerCase().replace(/^minecraft:/, "");
  if (s === "flat") return 1;
  if (s === "large_biomes" || s === "largebiomes") return 2;
  if (s === "amplified") return 3;
  return 0;
}

function isBedrockChunkMode(edition, chunkFormat) {
  const cf = String(chunkFormat || "").trim().toLowerCase();
  if (cf === "mcpb" || cf === "bedrock") return true;
  if (cf === "mcpz" || cf === "java") return false;
  const ed = String(edition || "").trim().toLowerCase();
  return ed === "bedrock";
}

function isMatchingFormatFrame(buf, isBedrock) {
  if (!buf) return false;
  const u8 = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  if (u8.byteLength <= 280) return false;
  const m0 = u8[12], m1 = u8[13], m2 = u8[14], m3 = u8[15];
  if (m0 !== 0x4d || m1 !== 0x43) return false; // "MC"
  if (isBedrock) {
    return (m2 === 0x50 && m3 === 0x42) // MCPB
      || (m2 === 0x42 && (m3 === 0x4e || m3 === 0x45)); // MCBN / MCBE
  }
  return m2 === 0x50 && (m3 === 0x5a || m3 === 0x4e || m3 === 0x45); // MCPZ / MCPN / MCPE
}

const params = new URL(self.location.href).searchParams;
const isComputeThread = params.get("role") === "compute";

if (isComputeThread) {
  let wasm = null;
  let currentSeedLo = null;
  let currentSeedHi = null;
  let currentLevelType = null;
  let currentGenStruct = null;

  function ensureWasmConfig(sLo, sHi, ltCode, genStruct, spawnX, spawnZ) {
    if (
      currentSeedLo !== sLo ||
      currentSeedHi !== sHi ||
      currentLevelType !== ltCode ||
      currentGenStruct !== genStruct
    ) {
      if (
        typeof spawnX === "number" &&
        typeof spawnZ === "number" &&
        Number.isFinite(spawnX) &&
        Number.isFinite(spawnZ) &&
        typeof wasm.wasm_init_world_settings_with_spawn === "function"
      ) {
        wasm.wasm_init_world_settings_with_spawn(sLo, sHi, ltCode | 0, genStruct ? 1 : 0, spawnX | 0, spawnZ | 0);
      } else if (wasm.wasm_init_world_settings) {
        wasm.wasm_init_world_settings(sLo, sHi, ltCode | 0, genStruct ? 1 : 0);
      } else if (wasm.wasm_init_seed) {
        wasm.wasm_init_seed(sLo, sHi);
      }
      currentSeedLo = sLo;
      currentSeedHi = sHi;
      currentLevelType = ltCode;
      currentGenStruct = genStruct;
    }
  }

  self.onmessage = async (ev) => {
    const m = ev.data;
    if (m.type === "INIT") {
      try {
        const inst = await WebAssembly.instantiate(m.wasmModule, {});
        wasm = inst.exports;
        const bView = new Uint8Array(m.bundleBuf);
        initWasmWithDatapacks(wasm, bView, m.datapackBufs, m.biomeRegistry);
        // Pre-warm seed state during parallel worker boot when spawn is already known
        // (Bedrock & returning Java worlds), avoiding redundant NoiseSpawnFinder runs!
        if (m.prewarmSeed === true && typeof m.spawnX === "number" && typeof m.spawnZ === "number") {
          ensureWasmConfig(
            m.seedLo >>> 0,
            m.seedHi >>> 0,
            m.levelTypeCode | 0,
            m.generateStructures !== false,
            m.spawnX | 0,
            m.spawnZ | 0
          );
        }
        let biomeNamesJson = null;
        let datapackInfoJson = null;
        if (m.workerId === 0 && typeof wasm.wasm_query_out_ptr === "function") {
          if (typeof wasm.wasm_biome_names_json === "function") {
            const blen = wasm.wasm_biome_names_json() >>> 0;
            if (blen > 0 && blen <= 131072) {
              const bptr = wasm.wasm_query_out_ptr() >>> 0;
              biomeNamesJson = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, bptr, blen));
            }
          }
          if (typeof wasm.wasm_datapack_info_json === "function") {
            const dlen = wasm.wasm_datapack_info_json() >>> 0;
            if (dlen > 0 && dlen <= 131072) {
              const dptr = wasm.wasm_query_out_ptr() >>> 0;
              datapackInfoJson = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, dptr, dlen));
            }
          }
        }
        self.postMessage({ type: "READY", workerId: m.workerId, biomeNamesJson, datapackInfoJson });
      } catch (err) {
        self.postMessage({ type: "INIT_ERROR", workerId: m.workerId, error: String(err) });
      }
    } else if (m.type === "MAP_TILE") {
      try {
        const sLo = m.seedLo >>> 0;
        const sHi = m.seedHi >>> 0;
        ensureWasmConfig(sLo, sHi, m.levelTypeCode | 0, m.generateStructures !== false, m.spawnX, m.spawnZ);
        const sliceArg = m.sliceY == null ? -2147483648 : (m.sliceY | 0);
        if (typeof wasm.wasm_render_map_tile === "function") {
          const t0 = performance.now();
          const ptr = wasm.wasm_render_map_tile(sLo, sHi, m.dim | 0, m.cx | 0, m.cz | 0, sliceArg) >>> 0;
          const genMs = Math.max(1, performance.now() - t0);
          const flags = typeof wasm.wasm_map_tile_v2_flags === "function" ? (wasm.wasm_map_tile_v2_flags() >>> 0) : 0;
          let structures = null;
          if ((flags & 1) !== 0 && typeof wasm.wasm_chunk_structures_json === "function" && typeof wasm.wasm_query_out_ptr === "function") {
            const slen = wasm.wasm_chunk_structures_json(m.dim | 0, m.cx | 0, m.cz | 0) >>> 0;
            if (slen > 2 && slen <= 65536) {
              try {
                const sptr = wasm.wasm_query_out_ptr() >>> 0;
                structures = JSON.parse(new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, sptr, slen)));
              } catch (_) {}
            }
          }
          const tileV2 = new Uint8Array(wasm.memory.buffer, ptr, 2048).slice();
          self.postMessage(
            {
              type: "MAP_TILE_DONE",
              reqId: m.reqId,
              mapEpoch: m.mapEpoch,
              workerId: m.workerId,
              dim: m.dim | 0,
              cx: m.cx | 0,
              cz: m.cz | 0,
              sliceY: m.sliceY == null ? null : (m.sliceY | 0),
              flags,
              structures,
              genMs,
              tileV2Buf: tileV2.buffer,
            },
            [tileV2.buffer]
          );
        } else {
          self.postMessage({ type: "MAP_TILE_ERROR", reqId: m.reqId, mapEpoch: m.mapEpoch, error: "wasm_render_map_tile unavailable" });
        }
      } catch (err) {
        self.postMessage({ type: "MAP_TILE_ERROR", reqId: m.reqId, mapEpoch: m.mapEpoch, error: String(err) });
      }
    } else if (m.type === "FIND_SPAWN") {
      try {
        const sLo = m.seedLo >>> 0;
        const sHi = m.seedHi >>> 0;
        ensureWasmConfig(sLo, sHi, m.levelTypeCode | 0, m.generateStructures !== false);
        const sx = wasm.wasm_find_spawn_x ? (wasm.wasm_find_spawn_x(sLo, sHi) | 0) : 8;
        const sz = wasm.wasm_find_spawn_z ? (wasm.wasm_find_spawn_z() | 0) : 8;
        self.postMessage({ type: "SPAWN_FOUND", sessionEpoch: m.sessionEpoch, spawnX: sx, spawnZ: sz });
      } catch (err) {
        self.postMessage({ type: "SPAWN_ERROR", sessionEpoch: m.sessionEpoch, error: String(err) });
      }
    } else if (m.type === "LOCATE_STRUCTURE" || m.type === "LOCATE_BIOME") {
      try {
        const sLo = m.seedLo >>> 0;
        const sHi = m.seedHi >>> 0;
        ensureWasmConfig(sLo, sHi, m.levelTypeCode | 0, m.generateStructures !== false, m.spawnX, m.spawnZ);
        const enc = new TextEncoder().encode(String(m.names || ""));
        let resJson = "{\"found\":false}";
        if (wasm.wasm_alloc_query && wasm.wasm_query_out_ptr) {
          const qp = wasm.wasm_alloc_query(enc.byteLength) >>> 0;
          new Uint8Array(wasm.memory.buffer, qp, enc.byteLength).set(enc);
          let rlen = 0;
          if (m.type === "LOCATE_STRUCTURE") {
            if (typeof wasm.wasm_locate_structure_ex === "function") {
              rlen = wasm.wasm_locate_structure_ex(
                sLo, sHi, m.dim | 0, enc.byteLength, m.ox | 0, m.oy | 0, m.oz | 0, m.radius | 0, m.skipKnown ? 1 : 0
              ) >>> 0;
            } else if (typeof wasm.wasm_locate_structure === "function") {
              rlen = wasm.wasm_locate_structure(
                sLo, sHi, m.dim | 0, enc.byteLength, m.ox | 0, m.oy | 0, m.oz | 0, m.radius | 0
              ) >>> 0;
            }
          } else if (m.type === "LOCATE_BIOME" && typeof wasm.wasm_locate_biome === "function") {
            rlen = wasm.wasm_locate_biome(
              sLo, sHi, m.dim | 0, enc.byteLength, m.ox | 0, m.oy | 0, m.oz | 0,
              m.radius | 0, m.hStep | 0, m.vStep | 0
            ) >>> 0;
          }
          if (rlen > 0) {
            const rp = wasm.wasm_query_out_ptr() >>> 0;
            resJson = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, rp, rlen));
          }
        }
        self.postMessage({ type: "LOCATE_DONE", reqId: m.reqId, sessionEpoch: m.sessionEpoch, resJson });
      } catch (err) {
        self.postMessage({ type: "LOCATE_DONE", reqId: m.reqId, sessionEpoch: m.sessionEpoch, resJson: "{\"found\":false}", error: String(err) });
      }
    } else if (m.type === "GEN" || m.type === "AUDIT") {
      try {
        const sLo = m.seedLo >>> 0;
        const sHi = m.seedHi >>> 0;
        ensureWasmConfig(sLo, sHi, m.levelTypeCode | 0, m.generateStructures !== false, m.spawnX, m.spawnZ);
        const t0 = performance.now();
        const useBedrock = m.bedrockMode === true || m.chunkFormat === "mcpb";
        let ptr;
        if (useBedrock) {
          if (typeof wasm.wasm_gen_chunk_bedrock !== "function") {
            throw new Error("wasm_gen_chunk_bedrock unavailable in loaded WASM module");
          }
          ptr = wasm.wasm_gen_chunk_bedrock(sLo, sHi, m.cx | 0, m.cz | 0, 1, m.dim | 0) >>> 0;
        } else {
          ptr = wasm.wasm_generate_mcpz_chunk_dim(sLo, sHi, m.cx | 0, m.cz | 0, 1, m.dim | 0) >>> 0;
        }
        const len = wasm.wasm_last_len() >>> 0;
        const genUs = Math.max(1, Math.round((performance.now() - t0) * 1000));
        if (ptr === 0 || len < 12) {
          throw new Error(readWasmLastError(wasm) || `WASM returned empty chunk frame (len=${len})`);
        }
        const upload = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
        if (m.type === "AUDIT") {
          if (m.mode === "full") {
            tagAsAuditFrame(upload.buffer, m.auditId);
            self.postMessage(
              { type: "AUDIT_FULL_DONE", reqId: m.reqId, sessionEpoch: m.sessionEpoch, auditId: m.auditId, buf: upload.buffer },
              [upload.buffer]
            );
          } else {
            const sha256 = await computeCanonicalChunkSha256FromFrame(upload);
            self.postMessage(
              { type: "AUDIT_HASH_DONE", reqId: m.reqId, sessionEpoch: m.sessionEpoch, auditId: m.auditId, cx: m.cx, cz: m.cz, dim: m.dim, sha256, buf: upload.buffer },
              [upload.buffer]
            );
          }
        } else {
          new DataView(upload.buffer).setUint32(8, genUs >>> 0, false);
          const meta = extractChunkSummary(wasm, upload, m.dim | 0);
          const tileBuf = meta.tile512 ? meta.tile512.buffer : null;
          const tileV2Buf = meta.tileV2 ? meta.tileV2.buffer : null;
          const transfers = [upload.buffer];
          if (tileBuf) transfers.push(tileBuf);
          if (tileV2Buf) transfers.push(tileV2Buf);
          self.postMessage(
            {
              type: "DONE",
              reqId: m.reqId,
              sessionEpoch: m.sessionEpoch,
              workerId: m.workerId,
              cx: m.cx | 0,
              cz: m.cz | 0,
              dim: m.dim | 0,
              genUs,
              wireBytes: meta.wireBytes,
              avgY: meta.avgY,
              maxY: meta.maxY,
              hash: meta.hash,
              buf: upload.buffer,
              tileBuf,
              tileV2Buf,
              mapFlags: meta.mapFlags || 0,
            },
            transfers
          );
        }
      } catch (err) {
        self.postMessage({ type: "TASK_ERROR", reqId: m.reqId, sessionEpoch: m.sessionEpoch, cx: m.cx, cz: m.cz, dim: m.dim, error: String(err) });
      }
    }
  };
} else {
  let ws = null;
  let config = null;
  let manualStop = false;
  let reconnectDelayMs = 250;
  let reconnectTimer = null;
  let pingTimer = null;
  let lastKeepaliveSentMs = 0;
  let snapshotTimer = null;

  let wasmModule = null;
  let wasmBytes = 0;
  let bundleTemplate = null;
  let datapackTemplates = [];
  let localDatapacks = [];
  let localDatapacksEpoch = 0;
  let bootPromise = null;
  let bootEpoch = 0;
  let sessionEpoch = 0;
  let wasmVersion = "";
  let worldgenVersion = "";
  let worldgenUrl = "/mauve-worldgen.bin";
  let datapacksUrl = "";
  let datapacksVersion = "";
  let biomeRegistry = null;
  let biomeRegistryKey = "";
  let bootedWasmVersion = null;
  let bootedWorldgenVersion = null;
  let bootedWorldgenUrl = null;
  let bootedDatapacksUrl = null;
  let bootedDatapacksVersion = null;
  let bootedBiomeRegistryKey = null;
  let bootedLocalDatapacksEpoch = -1;
  let pool = [];
  const slotRespawnCounts = new Map();
  let inlineWasm = null;
  let inlineSeedLo = null;
  let inlineSeedHi = null;
  let inlineLevelType = null;
  let inlineGenStruct = null;
  let inlineBusy = false;

  const MAX_WS_BUFFERED = 4 * 1024 * 1024;
  const MAX_QUEUED_CHUNKS = 768;
  const MAX_SLOT_RESPAWNS = 5;
  let backpressureTimer = null;

  const hwThreads = Math.max(1, Math.min(16, navigator.hardwareConcurrency || 4));
  const isMobileUa = /Android|iPhone|iPad|iPod|Mobile/i.test(navigator.userAgent || "");
  let isMobile = isMobileUa;
  let pageHidden = false;
  let userInteracting = false;
  let inlineCooldownUntil = 0;
  let cooldownTimer = null;
  let cooldownWakeAt = 0;
  let lastStatsEmitMs = 0;
  const deviceMemGb = Number(navigator.deviceMemory || 0);
  const defaultCap = isMobileUa
    ? ((hwThreads >= 4 && (deviceMemGb === 0 || deviceMemGb >= 4)) ? 2 : 1)
    : ((deviceMemGb > 0 && deviceMemGb <= 2) ? 2 : ((deviceMemGb > 0 && deviceMemGb <= 4) ? 3 : 6));
  let targetThreads = Math.max(1, Math.min(defaultCap, hwThreads > 2 ? hwThreads - 1 : hwThreads));

  /**
   * Adaptive mobile duty-cycle cooldown between WASM chunk jobs so phones never freeze touch UI,
   * while desktop stays strictly at 0ms and background tabs (`pageHidden` = playing Minecraft) or
   * urgent spawn/player chunks are NEVER artificially throttled.
   */
  function computeMobileCooldownMs(genMs, urgent, isMapTile) {
    if (!isMobile) return 0;
    const ms = Math.max(8, Number(genMs) || 30);
    // When the browser tab is hidden (user switched into Minecraft!), zero UI rendering occurs —
    // never sleep on urgent chunks, and keep normal chunk pacing near-zero so terrain streams fast.
    if (pageHidden) {
      if (urgent) return 0;
      return targetThreads <= 1 ? Math.min(18, Math.round(ms * 0.15)) : 0;
    }
    if (userInteracting) {
      return urgent ? Math.max(24, Math.min(80, Math.round(ms * 0.35))) : 120;
    }
    if (urgent) return 0;
    if (isMapTile) {
      const ratio = targetThreads <= 1 ? 0.35 : 0.15;
      return Math.max(12, Math.min(60, Math.round(ms * ratio)));
    }
    if (targetThreads <= 1) {
      return Math.max(16, Math.min(65, Math.round(ms * 0.35)));
    }
    return Math.min(35, Math.round(ms * 0.18));
  }

  function scheduleCooldownWake(delayMs) {
    if (delayMs <= 0) return;
    const clamped = Math.max(12, Math.round(delayMs));
    const targetAt = performance.now() + clamped;
    if (cooldownTimer !== null && targetAt >= cooldownWakeAt - 8) return;
    if (cooldownTimer !== null) clearTimeout(cooldownTimer);
    cooldownWakeAt = targetAt;
    cooldownTimer = setTimeout(() => {
      cooldownTimer = null;
      cooldownWakeAt = 0;
      drain();
    }, clamped);
  }

  function isWithinCircularRadius(dx, dz, radius) {
    if (radius < 0) return false;
    return (dx * dx + dz * dz) <= (radius * radius + radius);
  }

  function chunkLookPriorityScore(dx, dz, dirX, dirZ) {
    const distSq = dx * dx + dz * dz;
    if (distSq === 0) return 0;
    const dirLenSq = dirX * dirX + dirZ * dirZ;
    const hasDir = dirLenSq > 0.01;
    const dist = Math.sqrt(distSq);
    let cos = 0;
    if (hasDir) {
      const invLen = Math.abs(dirLenSq - 1.0) > 1e-3 ? (1.0 / Math.sqrt(dirLenSq)) : 1.0;
      cos = (dx * dirX + dz * dirZ) * invLen / dist;
      if (cos > 1.0) cos = 1.0;
      else if (cos < -1.0) cos = -1.0;
    }
    if (distSq <= 8) {
      return Math.round(dist * 100 + (hasDir ? (1.0 - cos) * 20 : 0));
    }
    if (!hasDir) {
      return 10000 + Math.round(dist * 100);
    }
    if (cos >= 0.42) {
      return 10000 + Math.round(dist * (100 + 55 * (1.0 - cos)));
    }
    if (cos >= 0.0) {
      return 25000 + Math.round(dist * (100 + 45 * (1.0 - cos)));
    }
    return 40000 + Math.round(dist * (100 + 30 * (1.0 - cos)));
  }
  let seedReady = false;
  let seedLo = 0;
  let seedHi = 0;
  let knownSpawnX = null;
  let knownSpawnZ = null;
  let levelTypeCode = 0;
  let generateStructures = true;
  let pendingVanillaSpawn = false;
  let bedrockMode = false;

  let seq = 1;
  const urgentQueue = [];
  const sectorQueues = [];
  const mapSectorQueues = []; // lowest-priority Field Book map tiles with spatial affinity for instant Y-slice scrubbing
  const mapTileQueuedKeys = new Set();
  let mapTileEpoch = 0;
  let biomeNamesEpochSent = -1;
  const auditQueue = []; // strictly lowest-priority peer audit jobs (capped at 8)
  const locateQueue = []; // locate requests queued cleanly onto compute workers (capped at 16)
  const auditCache = new Map(); // auditId -> ArrayBuffer (last 4 audited frames)
  const queuedKeys = new Set();
  const inflightByReq = new Map();
  let playerFocus = null; // { dim, cx, cz, dx, dz, sim, outer, fast }

  let chunksGenerated = 0;
  let totalGenMs = 0;
  let totalBytesSent = 0;
  const recentTimestamps = [];

  function emitStatus(state, detail = "") {
    self.postMessage({ type: "STATUS", state, detail });
  }

  function computeChunksPerSec() {
    const now = performance.now();
    while (recentTimestamps.length > 0 && now - recentTimestamps[0] > 4000) {
      recentTimestamps.shift();
    }
    if (recentTimestamps.length <= 1) return recentTimestamps.length;
    const span = Math.max(0.25, (now - recentTimestamps[0]) / 1000);
    return +(recentTimestamps.length / span).toFixed(1);
  }

  function emitStats(force = false) {
    if (pageHidden && isMobile && !force) return;
    const now = performance.now();
    const minGap = isMobile ? 900 : 250;
    if (!force && (now - lastStatsEmitMs) < minGap) return;
    lastStatsEmitMs = now;
    const cps = computeChunksPerSec();
    const activeWorkers = pool.filter((s) => s && s.ready).length || (inlineWasm ? 1 : 0);
    self.postMessage({
      type: "STATS",
      chunksGenerated,
      avgMs: chunksGenerated > 0 ? +(totalGenMs / chunksGenerated).toFixed(1) : 0,
      chunksPerSec: cps,
      bytesSent: totalBytesSent,
      activeWorkers,
      queued: queuedKeys.size,
    });
  }

  function emitThreadSnapshotNow() {
    snapshotTimer = null;
    if (pageHidden && isMobile) return;
    const threads = pool.length > 0
      ? pool.filter(Boolean).map((s) => ({
          id: s.id,
          busy: s.busy,
          chunksDone: s.chunksDone,
          lastMs: s.lastMs,
          chunk: s.curChunk,
        }))
      : (inlineWasm ? [{
          id: 0,
          busy: inlineBusy,
          chunksDone: chunksGenerated,
          lastMs: chunksGenerated > 0 ? +(totalGenMs / chunksGenerated).toFixed(1) : 0,
          chunk: null,
        }] : []);
    self.postMessage({
      type: "POOL_STATE",
      queueDepth: queuedKeys.size,
      threads,
    });
  }

  function scheduleThreadSnapshot() {
    if (pageHidden && isMobile) return;
    if (snapshotTimer !== null) return;
    snapshotTimer = setTimeout(emitThreadSnapshotNow, isMobile ? 250 : 65);
  }

  function sectorOwner(cx, cz) {
    const n = Math.max(1, pool.length);
    const h = (Math.imul(cx >> 2, 73856093) ^ Math.imul(cz >> 2, 19349663)) >>> 0;
    return h % n;
  }

  function versionedUrl(basePath, v) {
    if (!v) return basePath;
    const sep = basePath.includes("?") ? "&" : "?";
    return `${basePath}${sep}v=${encodeURIComponent(v)}`;
  }

  function clearMapTileQueues() {
    mapTileEpoch++;
    for (let i = 0; i < mapSectorQueues.length; i++) {
      if (mapSectorQueues[i]) mapSectorQueues[i].length = 0;
    }
    mapTileQueuedKeys.clear();
  }

  function clearAllQueuesAndCaches() {
    urgentQueue.length = 0;
    auditQueue.length = 0;
    locateQueue.length = 0;
    for (let i = 0; i < sectorQueues.length; i++) {
      if (sectorQueues[i]) sectorQueues[i].length = 0;
    }
    auditCache.clear();
    queuedKeys.clear();
    inflightByReq.clear();
  }

  function resetWasmPoolForReload() {
    bootEpoch++;
    sessionEpoch++;
    for (const s of pool) {
      try { s?.worker?.terminate(); } catch (_) {}
    }
    pool = [];
    slotRespawnCounts.clear();
    inlineWasm = null;
    inlineSeedLo = null;
    inlineSeedHi = null;
    inlineLevelType = null;
    inlineGenStruct = null;
    inlineBusy = false;
    wasmModule = null;
    bundleTemplate = null;
    datapackTemplates = [];
    bootPromise = null;
    bootedWasmVersion = null;
    bootedWorldgenVersion = null;
    bootedWorldgenUrl = null;
    bootedDatapacksUrl = null;
    bootedDatapacksVersion = null;
    bootedBiomeRegistryKey = null;
    bootedLocalDatapacksEpoch = -1;
    biomeNamesEpochSent = -1;
    clearMapTileQueues();
    clearAllQueuesAndCaches();
  }

  async function compileWasm(v) {
    if (!hasWasmSimd128()) {
      throw new Error("WebAssembly SIMD128 is required by Mauve worldgen but is not supported by this browser. Please update your browser.");
    }
    const url = versionedUrl("/mauve-worldgen.wasm", v);
    const resp = await fetch(url);
    if (!resp.ok) throw new Error(`Failed to fetch ${url} (${resp.status})`);
    const cl = Number(resp.headers.get("content-length") || 0);
    if (typeof WebAssembly.compileStreaming === "function") {
      const clone = resp.clone();
      try {
        const mod = await WebAssembly.compileStreaming(resp);
        wasmBytes = cl > 0 ? cl : 0;
        return mod;
      } catch (_) {
        const ab = await clone.arrayBuffer();
        wasmBytes = ab.byteLength;
        return await WebAssembly.compile(ab);
      }
    }
    const ab = await resp.arrayBuffer();
    wasmBytes = ab.byteLength;
    return WebAssembly.compile(ab);
  }

  function notifyChunkDropped(dim, cx, cz) {
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ type: "CHUNK_DROPPED", chunks: [[dim | 0, cx | 0, cz | 0]] }));
    }
  }

  function clearSlotBusy(slot, reqId, jobEpoch) {
    const prevKey = slot.curKey;
    const prevReq = slot.curReqId;
    const prevEpoch = slot.curEpoch;
    const prevJob = slot.curJob;
    slot.busy = false;
    slot.curKey = null;
    slot.curChunk = null;
    slot.curReqId = null;
    slot.curEpoch = 0;
    slot.curJob = null;
    const sameEpoch = (jobEpoch != null ? jobEpoch : prevEpoch) === sessionEpoch;
    const rid = reqId ?? prevReq;
    if (rid != null) {
      const qk = inflightByReq.get(rid);
      if (qk) {
        if (sameEpoch) queuedKeys.delete(qk);
        inflightByReq.delete(rid);
      }
    }
    if (sameEpoch && prevKey) queuedKeys.delete(prevKey);
    return { prevJob, sameEpoch };
  }

  function scheduleSlotRespawn(idx, myEpoch, reason) {
    if (manualStop || myEpoch !== bootEpoch || !wasmModule || !bundleTemplate || idx >= targetThreads) return;
    const tries = (slotRespawnCounts.get(idx) || 0) + 1;
    slotRespawnCounts.set(idx, tries);
    self.postMessage({ type: "WORKER_ERROR", workerId: idx, error: reason, attempt: tries });
    if (tries > MAX_SLOT_RESPAWNS) return;
    const delayMs = Math.min(4000, 250 * tries);
    setTimeout(() => {
      if (manualStop || myEpoch !== bootEpoch || !wasmModule || !bundleTemplate || idx >= targetThreads) return;
      if (pool[idx] && pool[idx].ready) return;
      spawnSlot(idx).catch(() => {});
    }, delayMs);
  }

  function spawnSlot(idx) {
    const myEpoch = bootEpoch;
    const vParam = wasmVersion ? `&v=${encodeURIComponent(wasmVersion)}` : "";
    const w = new Worker(`/scripts/worker.js?role=compute&id=${idx}${vParam}`);
    const slot = { id: idx, worker: w, ready: false, busy: false, cooldownUntil: 0, curKey: null, curChunk: null, curReqId: null, curEpoch: 0, curJob: null, lastDim: -1, lastCx: 0, lastCz: 0, hasLast: false, chunksDone: 0, lastMs: 0 };
    pool[idx] = slot;
    if (!sectorQueues[idx]) sectorQueues[idx] = [];
    if (!mapSectorQueues[idx]) mapSectorQueues[idx] = [];

    return new Promise((resolve, reject) => {
      let settled = false;
      w.onerror = (ev) => {
        const msg = ev?.message || "Compute worker error";
        const err = new Error(msg);
        if (!settled) {
          settled = true;
          try { w.terminate(); } catch (_) {}
          if (pool[idx] === slot) pool[idx] = null;
          reject(err);
        } else {
          const { prevJob, sameEpoch } = clearSlotBusy(slot, slot.curReqId, slot.curEpoch);
          if (sameEpoch && prevJob) {
            if (prevJob.isLocate && ws && ws.readyState === WebSocket.OPEN) {
              ws.send(JSON.stringify({ type: "LOCATE_RESULT", req_id: prevJob.reqId, found: false }));
            } else if (prevJob.isFindSpawn) {
              pendingVanillaSpawn = true;
            } else if (!prevJob.isAudit && !prevJob.isMapTile) {
              notifyChunkDropped(prevJob.dim, prevJob.cx, prevJob.cz);
            }
          }
          if (prevJob && prevJob.isMapTile && prevJob.mqk) {
            mapTileQueuedKeys.delete(prevJob.mqk);
          }
          try { w.terminate(); } catch (_) {}
          if (pool[idx] === slot) pool[idx] = null;
          emitStats();
          scheduleThreadSnapshot();
          scheduleSlotRespawn(idx, myEpoch, msg);
          drain();
        }
      };
      w.onmessage = (ev) => {
        if (pool[idx] !== slot || myEpoch !== bootEpoch) return;
        const m = ev.data;
        if (m.type === "READY") {
          slot.ready = true;
          if (m.biomeNamesJson && biomeNamesEpochSent !== myEpoch) {
            biomeNamesEpochSent = myEpoch;
            try {
              self.postMessage({ type: "BIOME_NAMES", names: JSON.parse(m.biomeNamesJson) });
            } catch (_) {}
          }
          if (m.datapackInfoJson && m.workerId === 0) {
            try {
              self.postMessage({ type: "DATAPACK_INFO", info: JSON.parse(m.datapackInfoJson) });
            } catch (_) {}
          }
          if (!settled) { settled = true; resolve(); }
          emitStats();
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "MAP_TILE_DONE") {
          const { prevJob } = clearSlotBusy(slot, m.reqId, slot.curEpoch);
          if (prevJob && prevJob.mqk) mapTileQueuedKeys.delete(prevJob.mqk);
          const mapCool = computeMobileCooldownMs(m.genMs || 25, false, true);
          if (mapCool > 0) slot.cooldownUntil = performance.now() + mapCool;
          if (m.tileV2Buf && (m.mapEpoch == null || m.mapEpoch === mapTileEpoch)) {
            self.postMessage(
              {
                type: "MAP_TILE_READY",
                dim: m.dim | 0,
                cx: m.cx | 0,
                cz: m.cz | 0,
                sliceY: m.sliceY == null ? null : (m.sliceY | 0),
                flags: m.flags >>> 0,
                structures: Array.isArray(m.structures) ? m.structures : null,
                tileV2Buf: m.tileV2Buf,
              },
              [m.tileV2Buf]
            );
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "MAP_TILE_ERROR") {
          const { prevJob } = clearSlotBusy(slot, m.reqId, slot.curEpoch);
          if (prevJob && prevJob.mqk) mapTileQueuedKeys.delete(prevJob.mqk);
          if (prevJob && prevJob.isMapTile && (m.mapEpoch == null || m.mapEpoch === mapTileEpoch)) {
            self.postMessage({
              type: "MAP_TILE_FAILED",
              dim: prevJob.dim | 0,
              cx: prevJob.cx | 0,
              cz: prevJob.cz | 0,
              sliceY: prevJob.sliceY == null ? null : (prevJob.sliceY | 0),
            });
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "INIT_ERROR") {
          if (!settled) {
            settled = true;
            try { w.terminate(); } catch (_) {}
            if (pool[idx] === slot) pool[idx] = null;
            reject(new Error(m.error || "INIT_ERROR"));
          }
        } else if (m.type === "DONE") {
          const { prevJob } = clearSlotBusy(slot, m.reqId, m.sessionEpoch);
          slot.chunksDone++;
          const genMs = m.genUs / 1000;
          slot.lastMs = Number(genMs.toFixed(1));
          slotRespawnCounts.delete(idx);
          const cool = computeMobileCooldownMs(genMs, Boolean(prevJob?.urgent), false);
          if (cool > 0) slot.cooldownUntil = performance.now() + cool;
          if (m.sessionEpoch === sessionEpoch) {
            handleChunkReady(m.buf, m.genUs, m);
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "AUDIT_HASH_DONE") {
          clearSlotBusy(slot, m.reqId, m.sessionEpoch);
          if (m.sessionEpoch === sessionEpoch) {
            cacheAuditFrame(m.auditId, m.buf);
            if (ws && ws.readyState === WebSocket.OPEN && m.sha256) {
              ws.send(JSON.stringify({
                type: "AUDIT_RESULT",
                audit_id: m.auditId,
                dim: m.dim,
                cx: m.cx,
                cz: m.cz,
                sha256: m.sha256,
              }));
            }
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "AUDIT_FULL_DONE") {
          clearSlotBusy(slot, m.reqId, m.sessionEpoch);
          if (m.sessionEpoch === sessionEpoch && ws && ws.readyState === WebSocket.OPEN && m.buf) {
            ws.send(m.buf);
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "SPAWN_FOUND") {
          clearSlotBusy(slot, null, m.sessionEpoch);
          if (m.sessionEpoch === sessionEpoch) {
            knownSpawnX = m.spawnX | 0;
            knownSpawnZ = m.spawnZ | 0;
            if (ws && ws.readyState === WebSocket.OPEN) {
              ws.send(JSON.stringify({ type: "WASM_SPAWN", spawn_x: knownSpawnX, spawn_z: knownSpawnZ }));
            }
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "SPAWN_ERROR") {
          clearSlotBusy(slot, null, m.sessionEpoch);
          self.postMessage({ type: "WORKER_ERROR", workerId: idx, error: `FIND_SPAWN failed: ${m.error || "unknown"}` });
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "LOCATE_DONE") {
          clearSlotBusy(slot, null, m.sessionEpoch);
          if (m.sessionEpoch === sessionEpoch && ws && ws.readyState === WebSocket.OPEN) {
            try {
              const parsed = JSON.parse(m.resJson || "{\"found\":false}");
              parsed.type = "LOCATE_RESULT";
              parsed.req_id = m.reqId;
              ws.send(JSON.stringify(parsed));
            } catch (_) {
              ws.send(JSON.stringify({ type: "LOCATE_RESULT", req_id: m.reqId, found: false }));
            }
          }
          scheduleThreadSnapshot();
          drain();
        } else if (m.type === "TASK_ERROR") {
          const { prevJob, sameEpoch } = clearSlotBusy(slot, m.reqId, m.sessionEpoch);
          if (sameEpoch && prevJob && !prevJob.isAudit && !prevJob.isMapTile) {
            notifyChunkDropped(prevJob.dim, prevJob.cx, prevJob.cz);
          }
          if (prevJob && prevJob.isMapTile && prevJob.mqk) {
            mapTileQueuedKeys.delete(prevJob.mqk);
          }
          const errStr = String(m.error || "task_error");
          const isTrap = /RuntimeError|unreachable|out of bounds|memory/i.test(errStr);
          if (isTrap) {
            try { w.terminate(); } catch (_) {}
            if (pool[idx] === slot) pool[idx] = null;
            emitStats();
            scheduleSlotRespawn(idx, myEpoch, errStr);
          } else {
            self.postMessage({ type: "WORKER_ERROR", workerId: idx, error: errStr });
          }
          scheduleThreadSnapshot();
          drain();
        }
      };
      const copy = bundleTemplate.slice().buffer;
      const dpCopies = [];
      const transfers = [copy];
      for (const dp of datapackTemplates) {
        const dpAb = dp.slice().buffer;
        dpCopies.push(dpAb);
        transfers.push(dpAb);
      }
      const initMsg = {
        type: "INIT",
        workerId: idx,
        wasmModule,
        bundleBuf: copy,
        datapackBufs: dpCopies,
        biomeRegistry,
      };
      if (seedReady && knownSpawnX !== null && knownSpawnZ !== null) {
        initMsg.prewarmSeed = true;
        initMsg.seedLo = seedLo;
        initMsg.seedHi = seedHi;
        initMsg.levelTypeCode = levelTypeCode;
        initMsg.generateStructures = generateStructures;
        initMsg.spawnX = knownSpawnX;
        initMsg.spawnZ = knownSpawnZ;
      }
      w.postMessage(initMsg, transfers);
    });
  }

  async function ensureWasmBooted() {
    if (bootPromise) return bootPromise;
    const myEpoch = ++bootEpoch;
    const reqWasmV = wasmVersion;
    const reqBundleV = worldgenVersion;
    const reqBundleUrl = worldgenUrl || "/mauve-worldgen.bin";
    const reqDpUrl = datapacksUrl || "";
    const reqDpV = datapacksVersion || "";
    const reqBioKey = biomeRegistryKey || "";
    const reqLocalEpoch = localDatapacksEpoch;
    bootedWasmVersion = reqWasmV;
    bootedWorldgenVersion = reqBundleV;
    bootedWorldgenUrl = reqBundleUrl;
    bootedDatapacksUrl = reqDpUrl;
    bootedDatapacksVersion = reqDpV;
    bootedBiomeRegistryKey = reqBioKey;
    bootedLocalDatapacksEpoch = reqLocalEpoch;
    const p = (async () => {
      emitStatus("loading", reqDpUrl ? "Downloading WASM engine, worldgen bundle & datapacks..." : "Downloading WASM engine & worldgen bundle...");
      const bundleUrl = versionedUrl(reqBundleUrl, reqBundleV);
      const dpFetchPromise = reqDpUrl
        ? fetch(versionedUrl(reqDpUrl, reqDpV)).then(async (resp) => {
            if (resp.status === 204 || resp.status === 404) return null;
            if (!resp.ok) throw new Error(`Failed to fetch datapacks ${reqDpUrl} (${resp.status})`);
            const buf = new Uint8Array(await resp.arrayBuffer());
            return buf.byteLength > 0 ? buf : null;
          })
        : Promise.resolve(null);
      const [mod, bundleResp, serverDpBuf] = await Promise.all([
        compileWasm(reqWasmV),
        fetch(bundleUrl),
        dpFetchPromise,
      ]);
      if (!bundleResp.ok) {
        throw new Error(`Failed to fetch ${bundleUrl} (${bundleResp.status})`);
      }
      const bundleBuf = new Uint8Array(await bundleResp.arrayBuffer());
      if (myEpoch !== bootEpoch) throw new Error("WASM boot superseded by reload");
      wasmModule = mod;
      bundleTemplate = bundleBuf;
      datapackTemplates = [];
      if (serverDpBuf) datapackTemplates.push(serverDpBuf);
      for (const ldp of localDatapacks) {
        if (ldp && ldp.byteLength > 0) datapackTemplates.push(ldp);
      }

      let nestedOk = false;
      if (typeof Worker === "function") {
        try {
          // Desktop: launch ALL targetThreads concurrently in one wave so threads 2..N don't wait
          // behind a serial first wave. Mobile: launch up to 2 concurrently (defaultCap <= 2).
          // Resolve as soon as the FIRST worker is ready so chunk #1 starts immediately!
          const initial = isMobile ? Math.min(2, targetThreads) : targetThreads;
          const first = [];
          for (let i = 0; i < initial; i++) first.push(spawnSlot(i));
          await Promise.any(first);
          if (myEpoch !== bootEpoch) throw new Error("WASM boot superseded by reload");
          nestedOk = true;
          const readyNow = pool.filter((s) => s && s.ready).length;
          self.postMessage({
            type: "WASM_READY",
            wasmBytes,
            bundleBytes: bundleTemplate.byteLength,
            poolSize: targetThreads,
            hwThreads,
          });
          emitStatus(
            (ws && ws.readyState === WebSocket.OPEN) ? "paired" : "exploring",
            `WASM ready (${readyNow}/${targetThreads} threads)`
          );
          scheduleThreadSnapshot();
          drain();
          // Suppress unhandled rejections on any remaining initial slots (onerror/INIT_ERROR handles cleanup)
          for (const sp of first) sp.catch(() => {});
          if (initial < targetThreads) {
            (async () => {
              for (let start = initial; start < targetThreads; start += 2) {
                if (myEpoch !== bootEpoch) break;
                try {
                  const pair = [];
                  for (let i = start; i < Math.min(start + 2, targetThreads); i++) {
                    if (pool[i]) continue;
                    pair.push(spawnSlot(i));
                  }
                  await Promise.all(pair);
                } catch (_) {
                  break;
                }
              }
            })();
          }
        } catch (_) {
          for (const s of pool) { try { s?.worker?.terminate(); } catch (_) {} }
          pool = [];
        }
      }

      if (!nestedOk) {
        const inst = await WebAssembly.instantiate(wasmModule, {});
        inlineWasm = inst.exports;
        try {
          initWasmWithDatapacks(inlineWasm, bundleTemplate, datapackTemplates, biomeRegistry);
        } catch (err) {
          inlineWasm = null;
          throw new Error(`inline ${err.message || err}`);
        }
        if (biomeNamesEpochSent !== myEpoch && typeof inlineWasm.wasm_biome_names_json === "function" && typeof inlineWasm.wasm_query_out_ptr === "function") {
          const blen = inlineWasm.wasm_biome_names_json() >>> 0;
          if (blen > 0 && blen <= 131072) {
            biomeNamesEpochSent = myEpoch;
            try {
              const str = new TextDecoder().decode(new Uint8Array(inlineWasm.memory.buffer, inlineWasm.wasm_query_out_ptr() >>> 0, blen));
              self.postMessage({ type: "BIOME_NAMES", names: JSON.parse(str) });
            } catch (_) {}
          }
        }
        if (typeof inlineWasm.wasm_datapack_info_json === "function" && typeof inlineWasm.wasm_query_out_ptr === "function") {
          const dlen = inlineWasm.wasm_datapack_info_json() >>> 0;
          if (dlen > 0 && dlen <= 131072) {
            try {
              const dstr = new TextDecoder().decode(new Uint8Array(inlineWasm.memory.buffer, inlineWasm.wasm_query_out_ptr() >>> 0, dlen));
              self.postMessage({ type: "DATAPACK_INFO", info: JSON.parse(dstr) });
            } catch (_) {}
          }
        }
        self.postMessage({
          type: "WASM_READY",
          wasmBytes,
          bundleBytes: bundleTemplate.byteLength,
          poolSize: 1,
          hwThreads,
        });
        emitStatus(
          (ws && ws.readyState === WebSocket.OPEN) ? "paired" : "exploring",
          "WASM ready (1 thread fallback)"
        );
        scheduleThreadSnapshot();
        drain();
      }
    })().catch((err) => {
      // Clear bootPromise on failure so transient network/503/compile errors auto-recover on reconnect!
      if (bootPromise === p) {
        bootPromise = null;
        bootedWasmVersion = null;
        bootedWorldgenVersion = null;
        bootedWorldgenUrl = null;
        bootedDatapacksUrl = null;
        bootedDatapacksVersion = null;
        bootedBiomeRegistryKey = null;
        bootedLocalDatapacksEpoch = -1;
      }
      throw err;
    });
    bootPromise = p;
    return p;
  }

  function resizePool(nextThreads) {
    targetThreads = Math.max(1, Math.min(16, nextThreads | 0));
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ type: "SET_THREADS", threads: targetThreads }));
    }
    if (!wasmModule || !bundleTemplate || inlineWasm) return;
    const myEpoch = bootEpoch;
    if (pool.length > targetThreads) {
      for (let i = targetThreads; i < pool.length; i++) {
        const victim = pool[i];
        if (victim) {
          const { prevJob, sameEpoch } = clearSlotBusy(victim, victim.curReqId, victim.curEpoch);
          if (sameEpoch && prevJob && !prevJob.isAudit && !prevJob.isMapTile) {
            notifyChunkDropped(prevJob.dim, prevJob.cx, prevJob.cz);
          }
          if (prevJob && prevJob.isMapTile && prevJob.mqk) {
            mapTileQueuedKeys.delete(prevJob.mqk);
          }
        }
        try { victim?.worker?.terminate(); } catch (_) {}
        if (sectorQueues[i]?.length) {
          for (const item of sectorQueues[i]) urgentQueue.push(item);
          sectorQueues[i] = [];
        }
        if (mapSectorQueues[i]?.length) {
          if (!mapSectorQueues[0]) mapSectorQueues[0] = [];
          for (const item of mapSectorQueues[i]) mapSectorQueues[0].push(item);
          mapSectorQueues[i] = [];
        }
      }
      pool.length = targetThreads;
      sectorQueues.length = targetThreads;
      mapSectorQueues.length = targetThreads;
      emitStats();
      scheduleThreadSnapshot();
    } else if (pool.length < targetThreads) {
      const prev = pool.length;
      (async () => {
        if (!isMobile) {
          const added = [];
          for (let i = prev; i < targetThreads; i++) {
            if (myEpoch !== bootEpoch || i >= targetThreads) break;
            if (pool[i]) continue;
            added.push(spawnSlot(i).catch(() => {}));
          }
          await Promise.all(added);
        } else {
          for (let i = prev; i < targetThreads; i++) {
            if (myEpoch !== bootEpoch || i >= targetThreads) break;
            if (pool[i]) continue;
            try { await spawnSlot(i); } catch (_) { break; }
          }
        }
      })();
    }
  }

  let simChunkUploadUrl = "";

  function handleChunkReady(buf, genUs, meta) {
    const wsOpen = Boolean(ws && ws.readyState === WebSocket.OPEN);
    if (!buf || (!wsOpen && !simChunkUploadUrl)) return;
    // Strict Java-vs-Bedrock generator isolation: never emit a mismatched MCPB/MCPZ frame!
    if (!isMatchingFormatFrame(buf, bedrockMode)) return;
    if (wsOpen) {
      ws.send(buf);
    } else {
      const targetUrl = simChunkUploadUrl;
      fetch(targetUrl, {
        method: "POST",
        headers: { "Content-Type": "application/octet-stream" },
        body: buf,
        credentials: "same-origin",
      }).then((res) => {
        if (!res.ok) {
          self.postMessage({ type: "WORKER_ERROR", workerId: meta?.workerId ?? 0, error: `Sim chunk upload failed (HTTP ${res.status})` });
        }
      }).catch(() => {});
    }
    chunksGenerated++;
    totalGenMs += genUs / 1000;
    totalBytesSent += buf.byteLength;
    recentTimestamps.push(performance.now());
    const cps = computeChunksPerSec();
    emitStats();
    if (meta) {
      const msg = {
        type: "CHUNK_BUILT",
        workerId: meta.workerId ?? 0,
        cx: meta.cx,
        cz: meta.cz,
        dim: meta.dim | 0,
        bytes: meta.wireBytes ?? Math.max(0, buf.byteLength - 280),
        genMs: (genUs / 1000).toFixed(1),
        hash: meta.hash || "00000000",
        avgY: meta.avgY ?? 64,
        maxY: meta.maxY ?? 64,
        chunksPerSec: cps,
        tileBuf: meta.tileBuf || null,
        tileV2Buf: meta.tileV2Buf || null,
        mapFlags: meta.mapFlags || 0,
      };
      const xfers = [];
      if (meta.tileBuf) xfers.push(meta.tileBuf);
      if (meta.tileV2Buf) xfers.push(meta.tileV2Buf);
      if (xfers.length > 0) {
        self.postMessage(msg, xfers);
      } else {
        self.postMessage(msg);
      }
    }
  }

  function cacheAuditFrame(auditId, buf) {
    if (!buf) return;
    auditCache.set(auditId, buf);
    while (auditCache.size > 4) {
      const oldest = auditCache.keys().next().value;
      auditCache.delete(oldest);
    }
  }

  function handleLocateRequest(msg) {
    if (!seedReady) {
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: "LOCATE_RESULT", req_id: msg.req_id, found: false }));
      }
      return;
    }
    if (locateQueue.length >= 16) {
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: "LOCATE_RESULT", req_id: msg.req_id, found: false }));
      }
      return;
    }
    locateQueue.push({
      type: msg.type,
      reqId: msg.req_id,
      sessionEpoch,
      seedLo,
      seedHi,
      spawnX: knownSpawnX,
      spawnZ: knownSpawnZ,
      levelTypeCode,
      generateStructures,
      dim: msg.dim | 0,
      names: String(msg.names || ""),
      ox: msg.ox | 0,
      oy: msg.oy | 0,
      oz: msg.oz | 0,
      radius: msg.radius | 0,
      skipKnown: Boolean(msg.skip_known),
      hStep: msg.h_step | 0,
      vStep: msg.v_step | 0,
    });
    drain();
  }

  function enqueueAudit(auditId, cx, cz, dim, mode) {
    if (mode === "full" && auditCache.has(auditId)) {
      const cached = auditCache.get(auditId);
      auditCache.delete(auditId);
      if (ws && ws.readyState === WebSocket.OPEN) {
        const copy = new Uint8Array(cached).slice();
        tagAsAuditFrame(copy.buffer, auditId);
        ws.send(copy.buffer);
      }
      return;
    }
    if (auditQueue.length >= 8) return;
    const qk = `audit:${auditId}:${mode}`;
    if (queuedKeys.has(qk)) return;
    queuedKeys.add(qk);
    auditQueue.push({ isAudit: true, auditId, cx: cx | 0, cz: cz | 0, dim: dim | 0, mode: mode || "hash", qk });
    drain();
  }

  function enqueueChunk(cx, cz, dim, urgent) {
    const qk = `${dim}:${cx},${cz}`;
    if (queuedKeys.has(qk)) {
      // Promote already-queued outer-ring chunk to front of urgentQueue when player flies into it!
      if (urgent) {
        for (let i = 0; i < sectorQueues.length; i++) {
          const sq = sectorQueues[i];
          if (!sq || !sq.length) continue;
          const idx = sq.findIndex((j) => j.qk === qk);
          if (idx >= 0) {
            const [job] = sq.splice(idx, 1);
            job.urgent = true;
            urgentQueue.unshift(job);
            drain();
            return;
          }
        }
      }
      return;
    }
    if (queuedKeys.size >= MAX_QUEUED_CHUNKS) {
      if (!urgent) {
        if (ws && ws.readyState === WebSocket.OPEN) {
          ws.send(JSON.stringify({ type: "CHUNK_DROPPED", chunks: [[dim | 0, cx | 0, cz | 0]] }));
        }
        return;
      }
      // Make room for urgent chunk by evicting one low-priority outer chunk
      for (let i = 0; i < sectorQueues.length; i++) {
        const sq = sectorQueues[i];
        if (sq && sq.length > 0) {
          const evicted = sq.pop();
          queuedKeys.delete(evicted.qk);
          if (ws && ws.readyState === WebSocket.OPEN) {
            ws.send(JSON.stringify({ type: "CHUNK_DROPPED", chunks: [[evicted.dim, evicted.cx, evicted.cz]] }));
          }
          break;
        }
      }
    }
    queuedKeys.add(qk);
    const job = { isAudit: false, urgent: Boolean(urgent), cx: cx | 0, cz: cz | 0, dim: dim | 0, qk };
    if (urgent) {
      urgentQueue.push(job);
    } else {
      const owner = sectorOwner(cx, cz);
      if (!sectorQueues[owner]) sectorQueues[owner] = [];
      sectorQueues[owner].push(job);
    }
    drain();
  }

  function jobPriorityScore(job) {
    if (!playerFocus || !job) return 10000;
    if (job.dim !== playerFocus.dim) return 90000;
    const dx = job.cx - playerFocus.cx;
    const dz = job.cz - playerFocus.cz;
    const distSq = dx * dx + dz * dz;
    const sim = playerFocus.sim || 4;
    const dirX = playerFocus.dx || 0;
    const dirZ = playerFocus.dz || 0;
    const lookScore = chunkLookPriorityScore(dx, dz, dirX, dirZ);
    // Tier 0: Immediate 5x5 terrain around player ALWAYS builds first!
    if (distSq <= 8) return lookScore;
    // Fast-flight forward corridor boost during rapid movement
    if (playerFocus.fast && (dirX * dirX + dirZ * dirZ) > 0.01) {
      const cheb = Math.max(Math.abs(dx), Math.abs(dz));
      const dot = dx * dirX + dz * dirZ;
      if (dot > 0.25) {
        const perp = Math.abs(dx * (-dirZ) + dz * dirX);
        if (perp <= 2.3 && cheb <= sim + 3) {
          return 400 + cheb * 20 + Math.round(perp * 15);
        }
      } else if (dot < -0.35) {
        return 60000 + lookScore;
      }
    }
    return lookScore;
  }

  function applyPlayerFocus(msg) {
    playerFocus = {
      dim: msg.dim | 0,
      cx: msg.cx | 0,
      cz: msg.cz | 0,
      dx: Number(msg.dx) || 0,
      dz: Number(msg.dz) || 0,
      sim: Math.max(2, msg.sim | 0 || 4),
      outer: Math.max(4, msg.outer | 0 || 12),
      fast: msg.fast === true,
    };
    const dropped = [];
    const maxSim = playerFocus.sim + 1;
    const outerPruneR = playerFocus.outer + 1;
    const hasDir = (playerFocus.dx * playerFocus.dx + playerFocus.dz * playerFocus.dz) > 0.01;
    // Never drop still-visible circular chunks from urgentQueue: demote chunks that left the active sim bubble
    // (but remain inside circular outer render distance) to sectorQueues so immediate terrain & forward view
    // always build first while every visible circular chunk still renders!
    for (let i = urgentQueue.length - 1; i >= 0; i--) {
      const j = urgentQueue[i];
      const dx = j.cx - playerFocus.cx;
      const dz = j.cz - playerFocus.cz;
      const inOuterCircle = j.dim === playerFocus.dim && isWithinCircularRadius(dx, dz, outerPruneR);
      if (!inOuterCircle) {
        urgentQueue.splice(i, 1);
        queuedKeys.delete(j.qk);
        dropped.push([j.dim, j.cx, j.cz]);
        continue;
      }
      const dist = Math.max(Math.abs(dx), Math.abs(dz));
      const dot = hasDir ? (dx * playerFocus.dx + dz * playerFocus.dz) : 0;
      const perp = hasDir ? Math.abs(dx * (-playerFocus.dz) + dz * playerFocus.dx) : 999;
      const inForwardCone = playerFocus.fast && hasDir && dot > 0.25 && perp <= 2.3 && dist <= playerFocus.sim + 2;
      const behind = playerFocus.fast && hasDir && dist > 2 && dot < -0.35;
      if ((dist > maxSim && !inForwardCone) || behind) {
        urgentQueue.splice(i, 1);
        j.urgent = false;
        const owner = sectorOwner(j.cx, j.cz);
        if (!sectorQueues[owner]) sectorQueues[owner] = [];
        sectorQueues[owner].push(j);
      }
    }
    // Prune sectorQueues jobs outside the circular outer horizon
    for (let s = 0; s < sectorQueues.length; s++) {
      const sq = sectorQueues[s];
      if (!sq || !sq.length) continue;
      for (let i = sq.length - 1; i >= 0; i--) {
        const j = sq[i];
        const inOuterCircle = j.dim === playerFocus.dim
          && isWithinCircularRadius(j.cx - playerFocus.cx, j.cz - playerFocus.cz, playerFocus.outer);
        if (!inOuterCircle) {
          sq.splice(i, 1);
          queuedKeys.delete(j.qk);
          dropped.push([j.dim, j.cx, j.cz]);
        }
      }
    }
    if (dropped.length > 0 && ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify({ type: "CHUNK_DROPPED", chunks: dropped }));
    }
  }

  function slotLocalityBonus(job, slot, strong) {
    if (!slot || !job) return 0;
    let bonus = 0;
    if (slot.hasLast && job.dim === slot.lastDim) {
      const cheb = Math.max(Math.abs(job.cx - slot.lastCx), Math.abs(job.cz - slot.lastCz));
      if (cheb <= 1) bonus -= strong ? 500 : 95;
      else if (cheb <= 2) bonus -= strong ? 320 : 50;
    }
    if (sectorOwner(job.cx, job.cz) === slot.id) {
      bonus -= strong ? 850 : 45;
    }
    return bonus;
  }

  function popBestFromQueue(q, slot) {
    if (!q || !q.length) return null;
    if (q.length === 1) return q.shift();
    if (!playerFocus && (!slot || !slot.hasLast)) return q.shift();
    let bestIdx = 0;
    let bestScore = jobPriorityScore(q[0]) + slotLocalityBonus(q[0], slot, false);
    for (let i = 1; i < q.length; i++) {
      const sc = jobPriorityScore(q[i]) + slotLocalityBonus(q[i], slot, false);
      if (sc < bestScore) { bestScore = sc; bestIdx = i; }
    }
    return q.splice(bestIdx, 1)[0];
  }

  function popBestAcrossSectors(slotIdx, slot) {
    // Own-sector-first 4x4 affinity: each compute thread drains its own 4x4 chunk sectors first
    // (picking the highest look-priority chunk inside its own sector) so its WASM 3x3 decoration
    // proto_cache stays hot (~1.6x-1.7x faster than cross-sector stealing!). Only work-steal from
    // another slot when our own sector queue is completely empty.
    if (sectorQueues[slotIdx]?.length > 0) {
      return popBestFromQueue(sectorQueues[slotIdx], slot);
    }
    let bestQ = -1;
    let bestIdx = -1;
    let bestScore = Infinity;
    for (let s = 0; s < sectorQueues.length; s++) {
      const sq = sectorQueues[s];
      if (!sq || !sq.length) continue;
      if (!playerFocus) {
        if (bestQ < 0 || sq.length > sectorQueues[bestQ].length) {
          bestQ = s;
          bestIdx = 0;
        }
        continue;
      }
      for (let i = 0; i < sq.length; i++) {
        const sc = jobPriorityScore(sq[i]) + slotLocalityBonus(sq[i], slot, false);
        if (sc < bestScore) {
          bestScore = sc;
          bestQ = s;
          bestIdx = i;
        }
      }
    }
    if (bestQ >= 0 && bestIdx >= 0) {
      return sectorQueues[bestQ].splice(bestIdx, 1)[0];
    }
    return null;
  }

  function hasPendingSectorWork() {
    for (let s = 0; s < sectorQueues.length; s++) {
      if (sectorQueues[s] && sectorQueues[s].length > 0) return true;
    }
    return false;
  }

  let inGameLocked = false;

  function enqueueMapTiles(dim, sliceY, chunks, replace) {
    if (!Array.isArray(chunks)) return;
    if (replace) {
      clearMapTileQueues();
    }
    const d = dim | 0;
    const sy = sliceY == null ? null : (sliceY | 0);
    const sliceKey = sy == null ? "S" : String(sy);
    const limit = Math.min(chunks.length, 320);
    for (let i = 0; i < limit; i++) {
      const item = chunks[i];
      if (!Array.isArray(item) || item.length < 2) continue;
      const cx = item[0] | 0;
      const cz = item[1] | 0;
      const mqk = `${d}:${sliceKey}:${cx},${cz}`;
      if (mapTileQueuedKeys.has(mqk)) continue;
      mapTileQueuedKeys.add(mqk);
      const owner = sectorOwner(cx, cz);
      if (!mapSectorQueues[owner]) mapSectorQueues[owner] = [];
      mapSectorQueues[owner].push({
        isMapTile: true,
        dim: d,
        cx,
        cz,
        sliceY: sy,
        mqk,
        mapEpoch: mapTileEpoch,
      });
    }
    drain();
  }

  function nextMapJobFor(slotIdx) {
    if (mapSectorQueues[slotIdx]?.length > 0) return mapSectorQueues[slotIdx].shift();
    let best = -1;
    let bestLen = 0;
    for (let j = 0; j < mapSectorQueues.length; j++) {
      const l = mapSectorQueues[j]?.length || 0;
      if (l > bestLen) { bestLen = l; best = j; }
    }
    if (best >= 0) return mapSectorQueues[best].shift();
    return null;
  }

  function nextJobFor(slotIdx, allowWsJobs, slot) {
    if (allowWsJobs) {
      if (urgentQueue.length > 0) {
        return popBestFromQueue(urgentQueue, slot);
      }
      // While the user is actively touch-dragging/scrolling on mobile, hold non-urgent outer chunks
      // briefly so scrolling & pinch-zooming stay silky smooth.
      if (isMobile && userInteracting) {
        return null;
      }
      const sectorJob = popBestAcrossSectors(slotIdx, slot);
      if (sectorJob) return sectorJob;
      if (auditQueue.length > 0) return auditQueue.shift();
    }
    // Map tiles run strictly at lowest priority: never compete with active in-game chunk generation
    // (or buffered WS uploads), so idle threads cleanly paint the Field Book map even while in-game!
    if (urgentQueue.length > 0 || hasPendingSectorWork() || auditQueue.length > 0) {
      return null;
    }
    if (isMobile && userInteracting) return null;
    return nextMapJobFor(slotIdx);
  }

  function ensureInlineWasmSeed() {
    if (
      inlineSeedLo !== seedLo ||
      inlineSeedHi !== seedHi ||
      inlineLevelType !== levelTypeCode ||
      inlineGenStruct !== generateStructures
    ) {
      if (
        knownSpawnX !== null &&
        knownSpawnZ !== null &&
        typeof inlineWasm.wasm_init_world_settings_with_spawn === "function"
      ) {
        inlineWasm.wasm_init_world_settings_with_spawn(
          seedLo, seedHi, levelTypeCode | 0, generateStructures ? 1 : 0, knownSpawnX | 0, knownSpawnZ | 0
        );
      } else if (inlineWasm.wasm_init_world_settings) {
        inlineWasm.wasm_init_world_settings(seedLo, seedHi, levelTypeCode | 0, generateStructures ? 1 : 0);
      } else if (inlineWasm.wasm_init_seed) {
        inlineWasm.wasm_init_seed(seedLo, seedHi);
      }
      inlineSeedLo = seedLo;
      inlineSeedHi = seedHi;
      inlineLevelType = levelTypeCode;
      inlineGenStruct = generateStructures;
    }
  }

  function drain() {
    if (!seedReady) return;
    const wsThrottled = Boolean(ws && ws.readyState === WebSocket.OPEN && ws.bufferedAmount > MAX_WS_BUFFERED);
    if (wsThrottled && !backpressureTimer) {
      backpressureTimer = setTimeout(() => {
        backpressureTimer = null;
        drain();
      }, 60);
    }

    if (inlineWasm) {
      if (inlineBusy) return;
      const nowInline = performance.now();
      if (inlineCooldownUntil > nowInline) {
        scheduleCooldownWake(inlineCooldownUntil - nowInline);
        return;
      }
      const mySessionEpoch = sessionEpoch;
      if (pendingVanillaSpawn) {
        pendingVanillaSpawn = false;
        inlineBusy = true;
        scheduleThreadSnapshot();
        setTimeout(() => {
          try {
            ensureInlineWasmSeed();
            const sx = inlineWasm.wasm_find_spawn_x ? (inlineWasm.wasm_find_spawn_x(seedLo, seedHi) | 0) : 8;
            const sz = inlineWasm.wasm_find_spawn_z ? (inlineWasm.wasm_find_spawn_z() | 0) : 8;
            if (mySessionEpoch === sessionEpoch) {
              knownSpawnX = sx;
              knownSpawnZ = sz;
              if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({ type: "WASM_SPAWN", spawn_x: sx, spawn_z: sz }));
              }
            }
          } catch (err) {
            self.postMessage({ type: "WORKER_ERROR", workerId: 0, error: `FIND_SPAWN failed: ${String(err)}` });
          } finally {
            inlineBusy = false;
            scheduleThreadSnapshot();
            drain();
          }
        }, 0);
        return;
      }
      if (locateQueue.length > 0) {
        const loc = locateQueue.shift();
        inlineBusy = true;
        scheduleThreadSnapshot();
        setTimeout(() => {
          try {
            ensureInlineWasmSeed();
            let parsed = { found: false };
            if (inlineWasm.wasm_alloc_query && inlineWasm.wasm_query_out_ptr) {
              const enc = new TextEncoder().encode(loc.names);
              const qp = inlineWasm.wasm_alloc_query(enc.byteLength) >>> 0;
              new Uint8Array(inlineWasm.memory.buffer, qp, enc.byteLength).set(enc);
              let rlen = 0;
              if (loc.type === "LOCATE_STRUCTURE") {
                if (typeof inlineWasm.wasm_locate_structure_ex === "function") {
                  rlen = inlineWasm.wasm_locate_structure_ex(
                    loc.seedLo, loc.seedHi, loc.dim, enc.byteLength, loc.ox, loc.oy, loc.oz, loc.radius, loc.skipKnown ? 1 : 0
                  ) >>> 0;
                } else if (typeof inlineWasm.wasm_locate_structure === "function") {
                  rlen = inlineWasm.wasm_locate_structure(
                    loc.seedLo, loc.seedHi, loc.dim, enc.byteLength, loc.ox, loc.oy, loc.oz, loc.radius
                  ) >>> 0;
                }
              } else if (loc.type === "LOCATE_BIOME" && typeof inlineWasm.wasm_locate_biome === "function") {
                rlen = inlineWasm.wasm_locate_biome(
                  loc.seedLo, loc.seedHi, loc.dim, enc.byteLength, loc.ox, loc.oy, loc.oz, loc.radius, loc.hStep, loc.vStep
                ) >>> 0;
              }
              if (rlen > 0) {
                parsed = JSON.parse(new TextDecoder().decode(new Uint8Array(inlineWasm.memory.buffer, inlineWasm.wasm_query_out_ptr() >>> 0, rlen)));
              }
            }
            parsed.type = "LOCATE_RESULT";
            parsed.req_id = loc.reqId;
            if (loc.sessionEpoch === sessionEpoch && ws && ws.readyState === WebSocket.OPEN) {
              ws.send(JSON.stringify(parsed));
            }
          } catch (_) {
            if (loc.sessionEpoch === sessionEpoch && ws && ws.readyState === WebSocket.OPEN) {
              ws.send(JSON.stringify({ type: "LOCATE_RESULT", req_id: loc.reqId, found: false }));
            }
          } finally {
            inlineBusy = false;
            scheduleThreadSnapshot();
            drain();
          }
        }, 0);
        return;
      }
      const job = nextJobFor(0, !wsThrottled);
      if (!job) return;
      inlineBusy = true;
      scheduleThreadSnapshot();
      setTimeout(async () => {
        try {
          ensureInlineWasmSeed();
          if (job.isMapTile) {
            mapTileQueuedKeys.delete(job.mqk);
            if (typeof inlineWasm.wasm_render_map_tile === "function") {
              const tMap0 = performance.now();
              const sliceArg = job.sliceY == null ? -2147483648 : (job.sliceY | 0);
              const ptr = inlineWasm.wasm_render_map_tile(seedLo, seedHi, job.dim | 0, job.cx | 0, job.cz | 0, sliceArg) >>> 0;
              const mapMs = Math.max(1, performance.now() - tMap0);
              const mapCool = computeMobileCooldownMs(mapMs, false, true);
              if (mapCool > 0) inlineCooldownUntil = performance.now() + mapCool;
              const flags = typeof inlineWasm.wasm_map_tile_v2_flags === "function" ? (inlineWasm.wasm_map_tile_v2_flags() >>> 0) : 0;
              let structures = null;
              if ((flags & 1) !== 0 && typeof inlineWasm.wasm_chunk_structures_json === "function" && typeof inlineWasm.wasm_query_out_ptr === "function") {
                const slen = inlineWasm.wasm_chunk_structures_json(job.dim | 0, job.cx | 0, job.cz | 0) >>> 0;
                if (slen > 2 && slen <= 65536) {
                  try {
                    const sptr = inlineWasm.wasm_query_out_ptr() >>> 0;
                    structures = JSON.parse(new TextDecoder().decode(new Uint8Array(inlineWasm.memory.buffer, sptr, slen)));
                  } catch (_) {}
                }
              }
              const tileV2 = new Uint8Array(inlineWasm.memory.buffer, ptr, 2048).slice();
              self.postMessage(
                {
                  type: "MAP_TILE_READY",
                  dim: job.dim | 0,
                  cx: job.cx | 0,
                  cz: job.cz | 0,
                  sliceY: job.sliceY,
                  flags,
                  structures,
                  tileV2Buf: tileV2.buffer,
                },
                [tileV2.buffer]
              );
            }
            return;
          }
          const t0 = performance.now();
          let ptr;
          if (bedrockMode) {
            if (typeof inlineWasm.wasm_gen_chunk_bedrock !== "function") {
              throw new Error("wasm_gen_chunk_bedrock unavailable in loaded WASM module");
            }
            ptr = inlineWasm.wasm_gen_chunk_bedrock(seedLo, seedHi, job.cx, job.cz, 1, job.dim) >>> 0;
          } else {
            ptr = inlineWasm.wasm_generate_mcpz_chunk_dim(seedLo, seedHi, job.cx, job.cz, 1, job.dim) >>> 0;
          }
          const len = inlineWasm.wasm_last_len() >>> 0;
          const genMsInline = Math.max(0.001, performance.now() - t0);
          const genUs = Math.max(1, Math.round(genMsInline * 1000));
          const coolInline = computeMobileCooldownMs(genMsInline, Boolean(job.urgent), false);
          if (coolInline > 0) inlineCooldownUntil = performance.now() + coolInline;
          if (ptr === 0 || len < 12) {
            throw new Error(readWasmLastError(inlineWasm) || `WASM returned empty chunk frame (len=${len})`);
          }
          const upload = new Uint8Array(inlineWasm.memory.buffer, ptr, len).slice();
          if (mySessionEpoch === sessionEpoch) {
            queuedKeys.delete(job.qk);
          }
          if (mySessionEpoch !== sessionEpoch) return;
          if (job.isAudit) {
            if (job.mode === "full") {
              tagAsAuditFrame(upload.buffer, job.auditId);
              if (ws && ws.readyState === WebSocket.OPEN) ws.send(upload.buffer);
            } else {
              const sha256 = await computeCanonicalChunkSha256FromFrame(upload);
              if (mySessionEpoch !== sessionEpoch) return;
              cacheAuditFrame(job.auditId, upload.buffer);
              if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({
                  type: "AUDIT_RESULT",
                  audit_id: job.auditId,
                  dim: job.dim,
                  cx: job.cx,
                  cz: job.cz,
                  sha256,
                }));
              }
            }
          } else {
            new DataView(upload.buffer).setUint32(8, genUs >>> 0, false);
            const meta = extractChunkSummary(inlineWasm, upload, job.dim);
            handleChunkReady(upload.buffer, genUs, {
              workerId: 0,
              cx: job.cx,
              cz: job.cz,
              dim: job.dim,
              wireBytes: meta.wireBytes,
              avgY: meta.avgY,
              maxY: meta.maxY,
              hash: meta.hash,
              tileBuf: meta.tile512 ? meta.tile512.buffer : null,
              tileV2Buf: meta.tileV2 ? meta.tileV2.buffer : null,
              mapFlags: meta.mapFlags || 0,
            });
          }
        } catch (err) {
          if (job.isMapTile) {
            mapTileQueuedKeys.delete(job.mqk);
            self.postMessage({
              type: "MAP_TILE_FAILED",
              dim: job.dim | 0,
              cx: job.cx | 0,
              cz: job.cz | 0,
              sliceY: job.sliceY == null ? null : (job.sliceY | 0),
            });
          } else if (mySessionEpoch === sessionEpoch) {
            queuedKeys.delete(job.qk);
            if (!job.isAudit) notifyChunkDropped(job.dim, job.cx, job.cz);
          }
          self.postMessage({ type: "WORKER_ERROR", workerId: 0, error: String(err) });
        } finally {
          inlineBusy = false;
          scheduleThreadSnapshot();
          drain();
        }
      }, 0);
      return;
    }

    let dispatched = false;
    let earliestCoolDelay = Infinity;
    const nowPool = performance.now();
    for (let i = 0; i < pool.length; i++) {
      const slot = pool[i];
      if (!slot || !slot.ready || slot.busy) continue;
      if (slot.cooldownUntil > nowPool) {
        const rem = slot.cooldownUntil - nowPool;
        if (rem < earliestCoolDelay) earliestCoolDelay = rem;
        continue;
      }
      if (!wsThrottled && pendingVanillaSpawn) {
        pendingVanillaSpawn = false;
        slot.busy = true;
        slot.curKey = null;
        slot.curReqId = null;
        slot.curEpoch = sessionEpoch;
        slot.curJob = { isFindSpawn: true };
        slot.curChunk = "spawn";
        dispatched = true;
        slot.worker.postMessage({
          type: "FIND_SPAWN",
          sessionEpoch,
          seedLo,
          seedHi,
          levelTypeCode,
          generateStructures,
        });
        continue;
      }
      if (!wsThrottled && locateQueue.length > 0) {
        const loc = locateQueue.shift();
        slot.busy = true;
        slot.curKey = null;
        slot.curReqId = null;
        slot.curEpoch = sessionEpoch;
        slot.curJob = { isLocate: true, reqId: loc.reqId };
        slot.curChunk = loc.type === "LOCATE_BIOME" ? "biome" : "locate";
        dispatched = true;
        slot.worker.postMessage(loc);
        continue;
      }
      const job = nextJobFor(i, !wsThrottled, slot);
      if (!job) continue;
      slot.busy = true;
      const reqId = seq++;
      slot.curReqId = reqId;
      slot.curJob = job;
      slot.lastDim = job.dim | 0;
      slot.lastCx = job.cx | 0;
      slot.lastCz = job.cz | 0;
      slot.hasLast = true;
      dispatched = true;
      if (job.isMapTile) {
        slot.curKey = null;
        slot.curEpoch = sessionEpoch;
        slot.curChunk = `map ${job.cx},${job.cz}`;
        slot.worker.postMessage({
          type: "MAP_TILE",
          reqId,
          mapEpoch: job.mapEpoch,
          workerId: i,
          seedLo,
          seedHi,
          spawnX: knownSpawnX,
          spawnZ: knownSpawnZ,
          levelTypeCode,
          generateStructures,
          dim: job.dim,
          cx: job.cx,
          cz: job.cz,
          sliceY: job.sliceY,
        });
        continue;
      }
      slot.curKey = job.qk;
      slot.curEpoch = sessionEpoch;
      slot.curChunk = job.isAudit ? `audit ${job.cx},${job.cz}` : `${job.cx},${job.cz}`;
      inflightByReq.set(reqId, job.qk);
      slot.worker.postMessage(job.isAudit ? {
        type: "AUDIT",
        reqId,
        sessionEpoch,
        workerId: i,
        auditId: job.auditId,
        mode: job.mode,
        seedLo,
        seedHi,
        spawnX: knownSpawnX,
        spawnZ: knownSpawnZ,
        levelTypeCode,
        generateStructures,
        bedrockMode,
        chunkFormat: bedrockMode ? "mcpb" : "mcpz",
        cx: job.cx,
        cz: job.cz,
        dim: job.dim,
      } : {
        type: "GEN",
        reqId,
        sessionEpoch,
        workerId: i,
        seedLo,
        seedHi,
        spawnX: knownSpawnX,
        spawnZ: knownSpawnZ,
        levelTypeCode,
        generateStructures,
        bedrockMode,
        chunkFormat: bedrockMode ? "mcpb" : "mcpz",
        cx: job.cx,
        cz: job.cz,
        dim: job.dim,
      });
    }
    if (dispatched) scheduleThreadSnapshot();
    if (earliestCoolDelay < Infinity) scheduleCooldownWake(earliestCoolDelay);
  }

  function detachAndCloseWs(sock, code, reason) {
    if (!sock) return;
    sock.onopen = null;
    sock.onmessage = null;
    sock.onclose = null;
    sock.onerror = null;
    try {
      if (typeof code === "number") sock.close(code, reason || "");
      else sock.close();
    } catch (_) {
      try { sock.close(); } catch (_) {}
    }
  }

  function connectWs() {
    if (manualStop || !config) return;
    if (reconnectTimer) { clearTimeout(reconnectTimer); reconnectTimer = null; }
    if (pingTimer) { clearInterval(pingTimer); pingTimer = null; }
    if (ws) {
      const old = ws;
      ws = null;
      detachAndCloseWs(old);
    }

    emitStatus("connecting", "Connecting to Mauve server...");
    const sock = new WebSocket(config.wsUrl);
    ws = sock;
    sock.binaryType = "arraybuffer";

    sock.onopen = () => {
      if (ws !== sock) return;
      lastKeepaliveSentMs = Date.now();
      const hello = {
        type: "HELLO_TAB",
        player_name: config.playerName || "",
        threads: targetThreads,
      };
      if (config.token) hello.token = config.token;
      if (config.pairCode) hello.pair_code = config.pairCode;
      if (config.workerToken) hello.worker_token = config.workerToken;
      sock.send(JSON.stringify(hello));
      pingTimer = setInterval(() => {
        if (ws === sock && sock.readyState === WebSocket.OPEN) {
          lastKeepaliveSentMs = Date.now();
          sock.send(JSON.stringify({ type: "PING" }));
        }
      }, 5000);
    };

    sock.onmessage = async (ev) => {
      if (ws !== sock) return;
      if (typeof ev.data !== "string") return;
      let msg;
      try { msg = JSON.parse(ev.data); } catch (_) { return; }

      // Background-throttle-proof keepalive: incoming WS messages wake the worker even when
      // Chrome/Firefox/Safari throttle setInterval() in hidden/background tabs!
      if (msg.type === "SERVER_PING") {
        if (sock.readyState === WebSocket.OPEN) {
          lastKeepaliveSentMs = Date.now();
          sock.send(JSON.stringify({ type: "PONG" }));
        }
        return;
      }
      if (msg.type === "PONG") return;
      const nowMs = Date.now();
      if (nowMs - lastKeepaliveSentMs >= 5000 && sock.readyState === WebSocket.OPEN) {
        lastKeepaliveSentMs = nowMs;
        sock.send(JSON.stringify({ type: "PING" }));
      }

      if (msg.type === "AUTH_ERROR") {
        manualStop = true;
        emitStatus("error", `Authentication failed: ${msg.error || "unauthorized"}`);
        self.postMessage({ type: "PAIR_AUTH_REQUIRED", error: msg.error || "unauthorized" });
        if (ws === sock) ws = null;
        detachAndCloseWs(sock);
        return;
      }

      if (msg.type === "MOD_STATUS") {
        self.postMessage(msg);
        return;
      }

      if (msg.type === "TAB_REPLACED") {
        manualStop = true;
        self.postMessage(msg);
        if (ws === sock) ws = null;
        detachAndCloseWs(sock);
        return;
      }

      if (msg.type === "WELCOME_TAB") {
        // Reset reconnect backoff ONLY once WELCOME_TAB succeeds (not on bare TCP/WS open)
        reconnectDelayMs = 250;
        const nextWasmV = typeof msg.wasm_v === "string" ? msg.wasm_v : "";
        const nextBundleV = typeof msg.worldgen_v === "string" ? msg.worldgen_v : "";
        const nextDpUrl = (typeof msg.datapacks_url === "string" && msg.datapacks_url.startsWith("/")) ? msg.datapacks_url : "";
        const nextDpV = typeof msg.datapacks_v === "string" ? msg.datapacks_v : "";
        const nextBiomeReg = Array.isArray(msg.biome_registry) && msg.biome_registry.length > 0 ? msg.biome_registry : null;
        const nextBioKey = nextBiomeReg ? nextBiomeReg.join(",") : "";
        let nextBundleUrl = "/mauve-worldgen.bin";
        if (typeof msg.worldgen_url === "string" && msg.worldgen_url.startsWith("/")) {
          nextBundleUrl = msg.worldgen_url;
        } else if (config && config.wsUrl) {
          try {
            const wParam = new URL(config.wsUrl).searchParams.get("world");
            if (wParam && wParam !== "world") {
              nextBundleUrl = `/mauve-worldgen.bin?world=${encodeURIComponent(wParam)}`;
            }
          } catch (_) {}
        }
        if (bootPromise && (
          (nextWasmV && bootedWasmVersion !== nextWasmV) ||
          (nextBundleV && bootedWorldgenVersion !== nextBundleV) ||
          (bootedWorldgenUrl && bootedWorldgenUrl !== nextBundleUrl) ||
          (bootedDatapacksUrl !== nextDpUrl) ||
          (bootedDatapacksVersion !== nextDpV) ||
          (bootedBiomeRegistryKey !== nextBioKey)
        )) {
          resetWasmPoolForReload();
        }
        if (nextWasmV) wasmVersion = nextWasmV;
        if (nextBundleV) worldgenVersion = nextBundleV;
        worldgenUrl = nextBundleUrl;
        datapacksUrl = nextDpUrl;
        datapacksVersion = nextDpV;
        biomeRegistry = nextBiomeReg;
        biomeRegistryKey = nextBioKey;
        seedLo = msg.seed_lo >>> 0;
        seedHi = msg.seed_hi >>> 0;
        levelTypeCode = levelTypeToCode(msg.level_type);
        generateStructures = msg.generate_structures !== false;
        pendingVanillaSpawn = msg.needs_spawn === true;
        knownSpawnX = (!pendingVanillaSpawn && typeof msg.spawn_x === "number" && Number.isFinite(msg.spawn_x)) ? (msg.spawn_x | 0) : null;
        knownSpawnZ = (!pendingVanillaSpawn && typeof msg.spawn_z === "number" && Number.isFinite(msg.spawn_z)) ? (msg.spawn_z | 0) : null;
        bedrockMode = isBedrockChunkMode(msg.edition, msg.chunk_format || msg.chunkFormat);
        seedReady = true;
        // Bump sessionEpoch and clear any stale queues/caches from prior disconnected session/world;
        // in-flight compute jobs from the old epoch will be discarded upon completion.
        inGameLocked = true;
        sessionEpoch++;
        clearAllQueuesAndCaches();
        self.postMessage({
          type: "WELCOME_TAB",
          data: msg,
          poolSize: targetThreads,
        });
        self.postMessage({
          type: "WELCOME",
          playerName: msg.player_name,
          world: msg.world_id,
          edition: bedrockMode ? "bedrock" : (msg.edition || "java"),
          chunkFormat: bedrockMode ? "mcpb" : "mcpz",
          simDistance: msg.sim_distance,
          outerView: msg.outer_view,
          maxOuterView: msg.max_outer_view,
        });
        try {
          await ensureWasmBooted();
          if (ws !== sock) return;
          emitStatus("paired", `Paired as ${msg.player_name} on '${msg.world_id}'`);
          drain();
        } catch (err) {
          emitStatus("error", err.message || String(err));
          self.postMessage({ type: "WASM_ERROR", error: err.message || String(err) });
        }
      } else if (msg.type === "GEN_CHUNK") {
        enqueueChunk(msg.cx, msg.cz, msg.dim || 0, msg.urgent === true);
      } else if (msg.type === "LOCATE_STRUCTURE" || msg.type === "LOCATE_BIOME") {
        handleLocateRequest(msg);
      } else if (msg.type === "PLAYER_FOCUS") {
        applyPlayerFocus(msg);
      } else if (msg.type === "VIEW_RANGE_STATE") {
        self.postMessage({ type: "VIEW_RANGE_STATE", data: msg });
      } else if (msg.type === "AUDIT_CHUNK") {
        enqueueAudit(msg.audit_id, msg.cx, msg.cz, msg.dim || 0, msg.mode || "hash");
      } else if (msg.type === "GEN_CHUNKS" && Array.isArray(msg.chunks)) {
        for (const item of msg.chunks) {
          if (Array.isArray(item) && item.length >= 2) {
            const dimVal = item.length >= 4 ? (item[3] | 0) : (typeof item[2] === "number" ? (item[2] | 0) : 0);
            enqueueChunk(item[0], item[1], dimVal, msg.urgent === true);
          } else if (item && typeof item === "object") {
            enqueueChunk(item.cx, item.cz, item.dim || 0, msg.urgent === true);
          }
        }
      } else if (
        msg.type === "PLAYER_FAST_SYNC" ||
        msg.type === "TAB_TELEMETRY" ||
        msg.type === "PLAYER_POS" ||
        msg.type === "CHEST_SEARCH_RESULT" ||
        msg.type === "CHEST_HIGHLIGHT_STATE"
      ) {
        self.postMessage({ type: msg.type, data: msg });
      } else if (msg.type === "PAIR_AUTH_REQUIRED") {
        self.postMessage(msg);
      }
    };

    sock.onclose = (ev) => {
      if (ws !== sock) return;
      ws = null;
      if (pingTimer) { clearInterval(pingTimer); pingTimer = null; }
      self.postMessage({
        type: "WS_CLOSED",
        manual: manualStop,
        code: ev?.code || 0,
        reason: ev?.reason || "",
      });
      if (!manualStop) {
        const jitter = 0.8 + Math.random() * 0.4;
        const delay = Math.max(200, Math.round(reconnectDelayMs * jitter));
        emitStatus("reconnecting", `Disconnected (code ${ev?.code || 0}) — retrying in ${(delay / 1000).toFixed(2)}s...`);
        reconnectTimer = setTimeout(connectWs, delay);
        reconnectDelayMs = reconnectDelayMs < 1000 ? 1000 : Math.min(10000, Math.round(reconnectDelayMs * 1.5));
      }
    };

    sock.onerror = () => {};
  }

  self.onmessage = (ev) => {
    const m = ev.data;
    if (m.type === "START" || m.type === "RECONNECT") {
      manualStop = false;
      reconnectDelayMs = 250;
      if (typeof m.isMobile === "boolean") isMobile = m.isMobile;
      if (typeof m.hidden === "boolean") pageHidden = m.hidden;
      if (m.edition != null || m.chunkFormat != null || m.chunk_format != null) {
        bedrockMode = isBedrockChunkMode(m.edition, m.chunkFormat || m.chunk_format);
      }
      if (m.wsUrl) {
        config = {
          wsUrl: m.wsUrl,
          playerName: m.playerName || m.player || "",
          token: m.token || "",
          pairCode: m.pairCode || "",
          workerToken: m.workerToken || "",
        };
      }
      if (m.threads) {
        if (wasmModule && bundleTemplate && !inlineWasm) {
          resizePool(m.threads);
        } else {
          targetThreads = Math.max(1, Math.min(16, m.threads | 0));
        }
      }
      connectWs();
    } else if (m.type === "NUDGE_RECONNECT") {
      if (!manualStop && config && (!ws || ws.readyState === WebSocket.CLOSED || ws.readyState === WebSocket.CLOSING)) {
        reconnectDelayMs = 250;
        connectWs();
      } else if (!manualStop && ws && ws.readyState === WebSocket.OPEN) {
        lastKeepaliveSentMs = Date.now();
        ws.send(JSON.stringify({ type: "PING" }));
      }
    } else if (m.type === "TAB_CLOSING") {
      manualStop = true;
      if (reconnectTimer) { clearTimeout(reconnectTimer); reconnectTimer = null; }
      if (pingTimer) { clearInterval(pingTimer); pingTimer = null; }
      if (ws) {
        const old = ws;
        ws = null;
        // RFC 6455 private close code 4001 (browser JS WebSocket.close only allows 1000 or 3000-4999)
        detachAndCloseWs(old, 4001, "tab_closed");
      }
    } else if (m.type === "PAUSE_WS") {
      manualStop = true;
      inGameLocked = false;
      if (reconnectTimer) { clearTimeout(reconnectTimer); reconnectTimer = null; }
      if (pingTimer) { clearInterval(pingTimer); pingTimer = null; }
      if (ws) {
        const old = ws;
        ws = null;
        detachAndCloseWs(old, 1000, "world_sleeping");
      }
      emitStatus("exploring", "World sleeping — offline map active");
    } else if (m.type === "STOP" || m.type === "SET_OFFLINE") {
      manualStop = m.offline !== false;
      if (manualStop) {
        if (reconnectTimer) { clearTimeout(reconnectTimer); reconnectTimer = null; }
        if (pingTimer) { clearInterval(pingTimer); pingTimer = null; }
        const isTakeover = m.reason === "takeover";
        if (ws) {
          const old = ws;
          ws = null;
          detachAndCloseWs(old, isTakeover ? 4002 : 1000, isTakeover ? "tab_takeover" : "manual_pause");
        }
        self.postMessage({ type: "WS_CLOSED", manual: true, code: isTakeover ? 4002 : 1000, reason: isTakeover ? "tab_takeover" : "manual_pause" });
        emitStatus("idle", "Disconnected");
      } else {
        reconnectDelayMs = 250;
        connectWs();
      }
    } else if (m.type === "REPAIR_PLAYER") {
      manualStop = false;
      reconnectDelayMs = 250;
      config = {
        wsUrl: m.wsUrl || config?.wsUrl,
        playerName: m.playerName || m.player || "",
        token: m.token || "",
        pairCode: m.pairCode || "",
        workerToken: m.workerToken || "",
        threads: targetThreads,
      };
      connectWs();
    } else if (m.type === "SET_DATAPACKS") {
      const incoming = Array.isArray(m.datapacks) ? m.datapacks : [];
      localDatapacks = incoming
        .filter((b) => b && (b.byteLength > 0))
        .map((b) => (b instanceof Uint8Array ? b : new Uint8Array(b)));
      localDatapacksEpoch++;
      if (bootPromise) {
        resetWasmPoolForReload();
        ensureWasmBooted().then(() => {
          self.postMessage({ type: "DATAPACKS_RELOADED", count: localDatapacks.length });
          drain();
        }).catch((err) => {
          self.postMessage({ type: "WASM_ERROR", error: err?.message || String(err) });
        });
      }
    } else if (m.type === "BOOT_EXPLORER") {
      if (typeof m.isMobile === "boolean") isMobile = m.isMobile;
      if (typeof m.hidden === "boolean") pageHidden = m.hidden;
      const nextWasmV = typeof m.wasmVersion === "string" ? m.wasmVersion : "";
      const nextBundleV = typeof m.worldgenVersion === "string" ? m.worldgenVersion : "";
      const nextBundleUrl = (typeof m.worldgenUrl === "string" && m.worldgenUrl.startsWith("/"))
        ? m.worldgenUrl
        : "/mauve-worldgen.bin";
      const nextDpUrl = (typeof m.datapacksUrl === "string" && m.datapacksUrl.startsWith("/"))
        ? m.datapacksUrl
        : "";
      const nextDpV = typeof m.datapacksVersion === "string" ? m.datapacksVersion : "";
      const nextBiomeReg = Array.isArray(m.biomeRegistry) && m.biomeRegistry.length > 0 ? m.biomeRegistry : null;
      const nextBioKey = nextBiomeReg ? nextBiomeReg.join(",") : "";
      if (Array.isArray(m.datapacks)) {
        localDatapacks = m.datapacks
          .filter((b) => b && b.byteLength > 0)
          .map((b) => (b instanceof Uint8Array ? b : new Uint8Array(b)));
        localDatapacksEpoch++;
      }
      const wsActive = Boolean(ws && ws.readyState === WebSocket.OPEN);
      if (!wsActive) {
        inGameLocked = false;
        if (bootPromise && (
          (nextWasmV && bootedWasmVersion !== nextWasmV) ||
          (nextBundleV && bootedWorldgenVersion !== nextBundleV) ||
          (bootedWorldgenUrl && bootedWorldgenUrl !== nextBundleUrl) ||
          (bootedDatapacksUrl !== nextDpUrl) ||
          (bootedDatapacksVersion !== nextDpV) ||
          (bootedBiomeRegistryKey !== nextBioKey) ||
          (bootedLocalDatapacksEpoch !== localDatapacksEpoch)
        )) {
          resetWasmPoolForReload();
        }
        if (nextWasmV) wasmVersion = nextWasmV;
        if (nextBundleV) worldgenVersion = nextBundleV;
        worldgenUrl = nextBundleUrl;
        datapacksUrl = nextDpUrl;
        datapacksVersion = nextDpV;
        biomeRegistry = nextBiomeReg;
        biomeRegistryKey = nextBioKey;
        seedLo = m.seedLo >>> 0;
        seedHi = m.seedHi >>> 0;
        knownSpawnX = (typeof m.spawnX === "number" && Number.isFinite(m.spawnX)) ? (m.spawnX | 0) : null;
        knownSpawnZ = (typeof m.spawnZ === "number" && Number.isFinite(m.spawnZ)) ? (m.spawnZ | 0) : null;
        levelTypeCode = levelTypeToCode(m.levelType);
        generateStructures = m.generateStructures !== false;
        if (m.edition != null || m.chunkFormat != null || m.chunk_format != null) {
          bedrockMode = isBedrockChunkMode(m.edition, m.chunkFormat || m.chunk_format);
        }
        seedReady = true;
        clearMapTileQueues();
      }
      ensureWasmBooted().then(() => {
        self.postMessage({ type: "EXPLORER_READY", poolSize: targetThreads });
        drain();
      }).catch((err) => {
        self.postMessage({ type: "EXPLORER_ERROR", error: err?.message || String(err) });
      });
    } else if (m.type === "RENDER_MAP_TILES") {
      enqueueMapTiles(m.dim | 0, m.sliceY, m.chunks, m.replace === true);
    } else if (m.type === "CLEAR_MAP_TILES") {
      clearMapTileQueues();
    } else if (m.type === "SET_INGAME_LOCK") {
      inGameLocked = Boolean(m.locked);
      drain();
    } else if (m.type === "UPLOAD_SIM_CHUNKS") {
      if (inGameLocked || (ws && ws.readyState === WebSocket.OPEN)) return;
      if (typeof m.uploadUrl === "string" && m.uploadUrl.startsWith("/")) {
        simChunkUploadUrl = m.uploadUrl;
      }
      if (seedReady && Array.isArray(m.chunks)) {
        for (const item of m.chunks) {
          if (Array.isArray(item) && item.length >= 2) {
            enqueueChunk(item[0] | 0, item[1] | 0, 0, false);
          }
        }
      }
    } else if (m.type === "SET_VISIBILITY") {
      pageHidden = Boolean(m.hidden);
      if (pageHidden) {
        // Tab moved to background (user switched into Minecraft): clear pending UI cooldowns
        // so chunk streaming runs immediately at full speed.
        const now = performance.now();
        for (const s of pool) {
          if (s && s.cooldownUntil > now) s.cooldownUntil = 0;
        }
        if (inlineCooldownUntil > now) inlineCooldownUntil = 0;
        drain();
      } else {
        scheduleThreadSnapshot();
        drain();
      }
    } else if (m.type === "SET_INTERACTING") {
      const next = Boolean(m.interacting);
      const was = userInteracting;
      userInteracting = next;
      if (was && !next) {
        const now = performance.now();
        for (const s of pool) {
          if (s && s.cooldownUntil > now + 40) s.cooldownUntil = now + 20;
        }
        if (inlineCooldownUntil > now + 40) inlineCooldownUntil = now + 20;
        drain();
      }
    } else if (m.type === "SET_THREADS") {
      resizePool(m.threads);
    } else if (m.type === "SET_OUTER_VIEW" || m.type === "SET_VIEW_RANGE") {
      const r = (m.radius ?? m.chunks ?? 10) | 0;
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: "SET_OUTER_VIEW", radius: r }));
      }
    } else if (
      m.type === "CHEST_SEARCH" ||
      m.type === "CHEST_HIGHLIGHT" ||
      m.type === "CHEST_CLEAR_HIGHLIGHT"
    ) {
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify(m));
      }
    }
  };
}
