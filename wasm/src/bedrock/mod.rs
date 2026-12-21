//! Bedrock LevelDB-ready chunk format (`MCPB` v1) encoder, SubChunk v8 (`0x08`) XZY packer
//! with Layer-1 waterlogging split, pure-Rust SHA-256, and `MCBA` v1 audit trailer.
//!
//! Skips `light.rs` completely (Bedrock computes sky & block lighting client-side) while
//! reusing `horizon-world`'s `ProtoChunk`, 3×3 `OriginDelta` decoration, finalized structure
//! mobs, block entities, and structure starts.

pub mod biomes;
pub mod blocks;
pub mod entities;
pub mod features;

use crate::bedrock::biomes::{
    bedrock_bits_for_palette_len, encode_data3d, encode_data3d_with_tops, pack_xzy_words_le,
};
use crate::bedrock::blocks::{AuditBlockClass, BedrockBlockCache};
use crate::bedrock::entities::{
    encode_bedrock_entities_with_extras, encode_block_entities_0x31_with_extras,
    encode_hardcoded_spawn_areas_0x39,
};
use crate::bedrock::features::{BedrockChunkOverlay, build_bedrock_parity_overlay_with_tops};
use crate::bundle::WasmWorldgenBundle;
use horizon_world::{
    chunk::BlockSection,
    heightmap::HeightmapState,
    registry::BlockRegistry,
    worldgen::{generator::ProtoChunk, structure::start::StructureStart},
};
use std::sync::Arc;

pub const MCPB_MAGIC: &[u8; 4] = b"MCPB";
pub const MCPB_VERSION: u8 = 1;
pub const BEDROCK_CHUNK_VERSION: u8 = 40;
pub const BEDROCK_FINALIZED_DONE: u8 = 2;

pub const MCBA_MAGIC: &[u8; 4] = b"MCBA";
pub const MCBA_VERSION: u8 = 1;
pub const MCBA_TRAILER_LEN: usize = 61;

pub const MCPB_FLAG_HAS_DATA3D: u16 = 1 << 0;
pub const MCPB_FLAG_HAS_BLOCK_ENTITIES: u16 = 1 << 1;
pub const MCPB_FLAG_HAS_ENTITIES: u16 = 1 << 2;
pub const MCPB_FLAG_HAS_HARDCODED_SPAWNS: u16 = 1 << 3;
pub const MCPB_FLAG_HAS_STRUCTURE_START: u16 = 1 << 4;
pub const MCPB_FLAG_DECORATED: u16 = 1 << 5;
pub const MCPB_FLAG_HAS_AUDIT_TRAILER: u16 = 1 << 6;
pub const MCPB_FLAG_HAS_WATERLOGGED_LAYER: u16 = 1 << 7;

// ============================================================================
// Pure-Rust FIPS 180-4 SHA-256 (zero external crate dependencies)
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let compress = |h: &mut [u32; 8], block: &[u8; 64]| {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    };

    let mut off = 0usize;
    while off + 64 <= data.len() {
        let blk: &[u8; 64] = data[off..off + 64].try_into().unwrap();
        compress(&mut h, blk);
        off += 64;
    }

    let rem = &data[off..];
    let bit_len = (data.len() as u64) * 8;
    let mut tail = [0u8; 64];
    tail[..rem.len()].copy_from_slice(rem);
    tail[rem.len()] = 0x80;
    if rem.len() >= 56 {
        compress(&mut h, &tail);
        tail = [0u8; 64];
    }
    tail[56..64].copy_from_slice(&bit_len.to_be_bytes());
    compress(&mut h, &tail);

    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

// ============================================================================
// SubChunk v8 (`0x08`) Persistence Encoder with XZY Flip + Layer-1 Waterlogging
// ============================================================================

/// Audit statistics accumulated while encoding a Bedrock chunk's subchunks & block entities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BedrockAuditStats {
    pub diamond_ore: u16,
    pub emerald_ore: u16,
    pub ancient_debris: u16,
    pub spawners: u16,
    pub valuable_blocks: u16,
    pub loot_containers: u16,
    pub non_air_blocks: u32,
}

impl BedrockAuditStats {
    #[inline]
    fn add_class(&mut self, cls: AuditBlockClass, count: u32) {
        if cls != AuditBlockClass::Air {
            self.non_air_blocks = self.non_air_blocks.saturating_add(count);
        }
        let c16 = count.min(u16::MAX as u32) as u16;
        match cls {
            AuditBlockClass::DiamondOre => {
                self.diamond_ore = self.diamond_ore.saturating_add(c16);
            }
            AuditBlockClass::EmeraldOre => {
                self.emerald_ore = self.emerald_ore.saturating_add(c16);
            }
            AuditBlockClass::AncientDebris => {
                self.ancient_debris = self.ancient_debris.saturating_add(c16);
            }
            AuditBlockClass::Spawner => {
                self.spawners = self.spawners.saturating_add(c16);
            }
            AuditBlockClass::Valuable => {
                self.valuable_blocks = self.valuable_blocks.saturating_add(c16);
            }
            AuditBlockClass::Air | AuditBlockClass::Normal => {}
        }
    }
}

/// Converts a Java `YZX` cell index `(y << 8) | (z << 4) | x` into a Bedrock `XZY` cell index
/// `(x << 8) | (z << 4) | y`.
#[inline]
pub const fn java_yzx_to_bedrock_xzy(yzx: usize) -> usize {
    let x = yzx & 15;
    let z = (yzx >> 4) & 15;
    let y = (yzx >> 8) & 15;
    (x << 8) | (z << 4) | y
}

/// Encodes a single 16×16×16 `BlockSection` (in Java `YZX` order) into Bedrock **SubChunk v8**
/// (`0x08`) persistence format (`XZY` order, optional Layer 1 `minecraft:water` for waterlogged
/// blocks, Little-Endian NBT compound palette).
///
/// Returns `Ok(has_waterlogged_layer)` when the section contains non-air blocks, or `Ok(false)`
/// with `out` left empty if the section is 100% air (omitted from `MCPB` & LevelDB).
pub fn encode_subchunk_v8(
    section: &BlockSection,
    reg: &BlockRegistry,
    cache: &mut BedrockBlockCache,
    stats: &mut BedrockAuditStats,
    out: &mut Vec<u8>,
) -> bool {
    encode_subchunk_v8_with_overlay(Some(section), 0, None, reg, cache, stats, out)
}

/// Reusable scratch buffers for zero-allocation `MCPB` v1 chunk encoding across chunks.
pub struct BedrockEncodeScratch {
    pub sc_buf: Vec<u8>,
    pub data3d: Vec<u8>,
    pub be_bytes: Vec<u8>,
    pub hsa_bytes: Vec<u8>,
    pub pal0_ids: Vec<u32>,
    pub pal1_ids: Vec<u32>,
}

impl BedrockEncodeScratch {
    pub fn new() -> Self {
        Self {
            sc_buf: Vec::with_capacity(8192),
            data3d: Vec::with_capacity(2048),
            be_bytes: Vec::with_capacity(512),
            hsa_bytes: Vec::with_capacity(128),
            pal0_ids: Vec::with_capacity(64),
            pal1_ids: Vec::with_capacity(16),
        }
    }
}

impl Default for BedrockEncodeScratch {
    fn default() -> Self {
        Self::new()
    }
}

/// Fast palette-index interner by interned Bedrock `nbt_id` (zero `HashMap`, zero `Vec<u8>` clones).
#[inline]
fn intern_nbt_id(nbt_id: u32, pal_ids: &mut Vec<u32>) -> u16 {
    if let Some(pos) = pal_ids.iter().position(|&id| id == nbt_id) {
        pos as u16
    } else {
        let ni = pal_ids.len() as u16;
        pal_ids.push(nbt_id);
        ni
    }
}

/// Encodes a single 16×16×16 `BlockSection` with optional sparse `BedrockChunkOverlay`
/// (supporting fallen logs, swamp huge mushrooms, `minecraft:frame`, Swamp Hut potion cauldrons,
/// and dual-layer snow-logged flora alongside waterlogging in Layer 1).
///
/// Uses a zero-`HashMap`, zero-clone fast path via `BlockSection::raw_palette_parts()` +
/// `PackedStorage::unpack_into` + interned `nbt_id`s, then applies sparse overlay cells directly.
pub fn encode_subchunk_v8_with_overlay(
    section: Option<&BlockSection>,
    sec_idx: usize,
    overlay: Option<&BedrockChunkOverlay>,
    reg: &BlockRegistry,
    cache: &mut BedrockBlockCache,
    stats: &mut BedrockAuditStats,
    out: &mut Vec<u8>,
) -> bool {
    let mut pal0_ids = Vec::with_capacity(32);
    let mut pal1_ids = Vec::with_capacity(8);
    encode_subchunk_v8_with_overlay_scratch(
        section,
        sec_idx,
        overlay,
        reg,
        cache,
        stats,
        &mut pal0_ids,
        &mut pal1_ids,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
fn encode_subchunk_v8_with_overlay_scratch(
    section: Option<&BlockSection>,
    sec_idx: usize,
    overlay: Option<&BedrockChunkOverlay>,
    reg: &BlockRegistry,
    cache: &mut BedrockBlockCache,
    stats: &mut BedrockAuditStats,
    pal0_ids: &mut Vec<u32>,
    pal1_ids: &mut Vec<u32>,
    out: &mut Vec<u8>,
) -> bool {
    out.clear();
    let has_overlay = overlay.is_some_and(|ov| ov.section_has_edits(sec_idx));

    // Fast path 1: uniform single-state section with no overlay edits
    if !has_overlay {
        let Some(sec) = section else {
            return false;
        };
        if let Some(uniform_id) = sec.uniform_state() {
            let mapped = cache.get_or_map_id(reg, uniform_id.0);
            if mapped.is_air {
                return false;
            }
            stats.add_class(mapped.audit_class, 4096);

            out.push(8u8); // SubChunk v8
            out.push(if mapped.waterlogged { 2u8 } else { 1u8 });

            // Layer 0: bits=1 (128 zero u32s -> compresses to ~5 bytes in zlib, 100% BDS-safe!)
            out.push(1u8 << 1);
            out.resize(out.len() + 128 * 4, 0);
            out.extend_from_slice(&1i32.to_le_bytes());
            out.extend_from_slice(cache.nbt_bytes(mapped.nbt_id));

            if mapped.waterlogged {
                out.push(1u8 << 1);
                out.resize(out.len() + 128 * 4, 0);
                out.extend_from_slice(&1i32.to_le_bytes());
                out.extend_from_slice(&cache.water_source_nbt);
            }
            return mapped.waterlogged;
        }
    }

    // Fast path 2: map ONLY `pal.len()` unique section palette entries (typically 3–25) using
    // stack arrays (zero heap allocs for plen <= 256!), unpack local indices once, transpose
    // YZX -> XZY, and apply only the sparse overlay cells (typically 1–30) afterward!
    pal0_ids.clear();
    pal1_ids.clear();
    pal1_ids.push(cache.air_nbt_id);

    let mut xzy_layer0 = [0u16; 4096];
    let mut xzy_layer1 = [0u16; 4096];
    let mut sec_non_air: u32 = 0;
    let mut sec_l1_count: u32 = 0;
    let mut water_pal1_idx: Option<u16> = None;

    // Optional base-cell air tracking only needed when overlay edits cells in this section
    let mut base_is_air_xzy = [true; 4096];

    if let Some(sec) = section {
        let (pal, cnts, _, storage_opt) = sec.raw_palette_parts();
        if let Some(storage) = storage_opt {
            let plen = pal.len();
            let mut stack_pal0 = [0u16; 256];
            let mut stack_wl = [false; 256];
            let mut stack_air = [true; 256];
            let mut heap_pal0: Vec<u16> = Vec::new();
            let mut heap_wl: Vec<bool> = Vec::new();
            let mut heap_air: Vec<bool> = Vec::new();

            let (slot_to_pal0, slot_wl, slot_is_air): (&mut [u16], &mut [bool], &mut [bool]) =
                if plen <= 256 {
                    (
                        &mut stack_pal0[..plen],
                        &mut stack_wl[..plen],
                        &mut stack_air[..plen],
                    )
                } else {
                    heap_pal0.resize(plen, 0);
                    heap_wl.resize(plen, false);
                    heap_air.resize(plen, true);
                    (&mut heap_pal0, &mut heap_wl, &mut heap_air)
                };

            let mut base_any_wl = false;

            for (slot, (&st, &cnt)) in pal.iter().zip(cnts).enumerate() {
                if cnt == 0 {
                    continue;
                }
                let mapped = cache.get_or_map_id(reg, st.0);
                let p0 = intern_nbt_id(mapped.nbt_id, pal0_ids);
                slot_to_pal0[slot] = p0;
                slot_wl[slot] = mapped.waterlogged;
                slot_is_air[slot] = mapped.is_air;
                let cnt32 = u32::from(cnt);
                if !mapped.is_air {
                    sec_non_air += cnt32;
                }
                if mapped.waterlogged {
                    base_any_wl = true;
                    sec_l1_count += cnt32;
                }
                stats.add_class(mapped.audit_class, cnt32);
            }

            let mut local_yzx = [0u32; 4096];
            storage.unpack_into(&mut local_yzx);

            if !base_any_wl && !has_overlay {
                for y in 0..16usize {
                    let y_off = y << 8;
                    for z in 0..16usize {
                        let yz_off = y_off | (z << 4);
                        let z_xzy = z << 4;
                        for x in 0..16usize {
                            let slot = local_yzx[yz_off | x] as usize;
                            xzy_layer0[(x << 8) | z_xzy | y] = slot_to_pal0[slot];
                        }
                    }
                }
            } else {
                let w_idx = if base_any_wl {
                    *water_pal1_idx
                        .get_or_insert_with(|| intern_nbt_id(cache.water_source_nbt_id, pal1_ids))
                } else {
                    0
                };
                for y in 0..16usize {
                    let y_off = y << 8;
                    for z in 0..16usize {
                        let yz_off = y_off | (z << 4);
                        let z_xzy = z << 4;
                        for x in 0..16usize {
                            let slot = local_yzx[yz_off | x] as usize;
                            let xzy = (x << 8) | z_xzy | y;
                            xzy_layer0[xzy] = slot_to_pal0[slot];
                            if has_overlay {
                                base_is_air_xzy[xzy] = slot_is_air[slot];
                            }
                            if base_any_wl && slot_wl[slot] {
                                xzy_layer1[xzy] = w_idx;
                            }
                        }
                    }
                }
            }
        } else {
            // Uniform section that has overlay edits
            let uniform_id = pal
                .first()
                .copied()
                .unwrap_or(horizon_world::registry::BlockStateId(0));
            let mapped = cache.get_or_map_id(reg, uniform_id.0);
            let _ = intern_nbt_id(mapped.nbt_id, pal0_ids); // index 0
            if !mapped.is_air {
                sec_non_air = 4096;
                if has_overlay {
                    base_is_air_xzy.fill(false);
                }
            }
            stats.add_class(mapped.audit_class, 4096);
            if mapped.waterlogged {
                let w_idx = *water_pal1_idx
                    .get_or_insert_with(|| intern_nbt_id(cache.water_source_nbt_id, pal1_ids));
                xzy_layer1.fill(w_idx);
                sec_l1_count = 4096;
            }
        }
    } else {
        // Empty section (`None`) that received overlay edits: base is uniform air (palette index 0)
        pal0_ids.push(cache.air_nbt_id);
    }

    // Apply sparse overlay edits directly (only touches the 1–30 edited cells!)
    if has_overlay && let Some(ov) = overlay {
        for &xzy in ov.section_edit_cells(sec_idx) {
            if let Some(ov_l0) = ov.layer0.get(&(sec_idx, xzy)) {
                let l0_id = cache.intern_nbt(ov_l0);
                let is_air_override = l0_id == cache.air_nbt_id;
                let p0 = intern_nbt_id(l0_id, pal0_ids);
                xzy_layer0[xzy] = p0;

                let was_air = base_is_air_xzy[xzy];
                if was_air && !is_air_override {
                    sec_non_air += 1;
                    stats.non_air_blocks = stats.non_air_blocks.saturating_add(1);
                } else if !was_air && is_air_override {
                    sec_non_air = sec_non_air.saturating_sub(1);
                    stats.non_air_blocks = stats.non_air_blocks.saturating_sub(1);
                }

                let had_l1 = xzy_layer1[xzy] != 0;
                if let Some(ov_l1) = ov.layer1.get(&(sec_idx, xzy)) {
                    let l1_id = cache.intern_nbt(ov_l1);
                    let p1 = intern_nbt_id(l1_id, pal1_ids);
                    xzy_layer1[xzy] = p1;
                    if !had_l1 && p1 != 0 {
                        sec_l1_count += 1;
                    } else if had_l1 && p1 == 0 {
                        sec_l1_count = sec_l1_count.saturating_sub(1);
                    }
                } else if had_l1 {
                    xzy_layer1[xzy] = 0;
                    sec_l1_count = sec_l1_count.saturating_sub(1);
                }
            }
        }
    }

    if sec_non_air == 0 {
        return false;
    }

    let any_layer1 = sec_l1_count > 0;
    out.push(8u8); // SubChunk v8
    out.push(if any_layer1 { 2u8 } else { 1u8 });

    // Layer 0 (blocks)
    let bits0 = bedrock_bits_for_palette_len(pal0_ids.len());
    out.push(bits0 << 1); // bit 0 = 0 (persistence NBT palette)
    pack_xzy_words_le(&xzy_layer0, bits0, out);
    out.extend_from_slice(&(pal0_ids.len() as i32).to_le_bytes());
    for &id in pal0_ids.iter() {
        out.extend_from_slice(cache.nbt_bytes(id));
    }

    // Layer 1 (waterlogging & snow-logged flora co-location layer)
    if any_layer1 {
        let bits1 = bedrock_bits_for_palette_len(pal1_ids.len());
        out.push(bits1 << 1);
        pack_xzy_words_le(&xzy_layer1, bits1, out);
        out.extend_from_slice(&(pal1_ids.len() as i32).to_le_bytes());
        for &id in pal1_ids.iter() {
            out.extend_from_slice(cache.nbt_bytes(id));
        }
    }

    any_layer1
}

/// Core SubChunk v8 (`0x08`) encoder from a flat 4096-element Java `YZX` `BlockStateId` slice.
/// Separated so unit tests can directly verify `YZX -> XZY` flipping, deduplication,
/// Layer-1 waterlogging & snow-logging split, and bit-packing without requiring a full bundle.
pub fn encode_subchunk_v8_from_yzx(
    yzx_states: &[u32; 4096],
    reg: &BlockRegistry,
    cache: &mut BedrockBlockCache,
    stats: &mut BedrockAuditStats,
    out: &mut Vec<u8>,
) -> bool {
    encode_subchunk_v8_from_yzx_with_overlay(yzx_states, 0, None, reg, cache, stats, out)
}

pub fn encode_subchunk_v8_from_yzx_with_overlay(
    yzx_states: &[u32; 4096],
    sec_idx: usize,
    overlay: Option<&BedrockChunkOverlay>,
    reg: &BlockRegistry,
    cache: &mut BedrockBlockCache,
    stats: &mut BedrockAuditStats,
    out: &mut Vec<u8>,
) -> bool {
    out.clear();

    let mut pal0_ids: Vec<u32> = Vec::with_capacity(32);
    let mut pal1_ids: Vec<u32> = Vec::with_capacity(8);
    pal1_ids.push(cache.air_nbt_id);

    let mut xzy_layer0 = [0u16; 4096];
    let mut xzy_layer1 = [0u16; 4096];
    let mut any_non_air = false;
    let mut any_layer1 = false;
    let mut water_pal1_idx: Option<u16> = None;

    for y in 0..16usize {
        let y_off = y << 8;
        for z in 0..16usize {
            let yz_off = y_off | (z << 4);
            let z_xzy = z << 4;
            for x in 0..16usize {
                let xzy = (x << 8) | z_xzy | y;

                if let Some(ov) = overlay
                    && let Some(ov_l0) = ov.layer0.get(&(sec_idx, xzy))
                {
                    let l0_id = cache.intern_nbt(ov_l0);
                    let is_air_override = l0_id == cache.air_nbt_id;
                    let pal_idx = intern_nbt_id(l0_id, &mut pal0_ids);
                    xzy_layer0[xzy] = pal_idx;
                    if !is_air_override {
                        any_non_air = true;
                        stats.non_air_blocks = stats.non_air_blocks.saturating_add(1);
                    }
                    if let Some(ov_l1) = ov.layer1.get(&(sec_idx, xzy)) {
                        let l1_id = cache.intern_nbt(ov_l1);
                        let p1 = intern_nbt_id(l1_id, &mut pal1_ids);
                        if p1 != 0 {
                            any_layer1 = true;
                            xzy_layer1[xzy] = p1;
                        }
                    }
                    continue;
                }

                let st_raw = yzx_states[yz_off | x];
                let mapped = cache.get_or_map_id(reg, st_raw);
                let pal_idx = intern_nbt_id(mapped.nbt_id, &mut pal0_ids);

                if !mapped.is_air {
                    any_non_air = true;
                }
                stats.add_class(mapped.audit_class, 1);

                xzy_layer0[xzy] = pal_idx;
                if mapped.waterlogged {
                    let w_idx = *water_pal1_idx.get_or_insert_with(|| {
                        intern_nbt_id(cache.water_source_nbt_id, &mut pal1_ids)
                    });
                    any_layer1 = true;
                    xzy_layer1[xzy] = w_idx;
                }
            }
        }
    }

    if !any_non_air {
        return false;
    }

    out.push(8u8); // SubChunk v8
    out.push(if any_layer1 { 2u8 } else { 1u8 });

    // Layer 0 (blocks)
    let bits0 = bedrock_bits_for_palette_len(pal0_ids.len());
    out.push(bits0 << 1);
    pack_xzy_words_le(&xzy_layer0, bits0, out);
    out.extend_from_slice(&(pal0_ids.len() as i32).to_le_bytes());
    for &id in &pal0_ids {
        out.extend_from_slice(cache.nbt_bytes(id));
    }

    // Layer 1 (waterlogging & snow-logged flora co-location layer)
    if any_layer1 {
        let bits1 = bedrock_bits_for_palette_len(pal1_ids.len());
        out.push(bits1 << 1);
        pack_xzy_words_le(&xzy_layer1, bits1, out);
        out.extend_from_slice(&(pal1_ids.len() as i32).to_le_bytes());
        for &id in &pal1_ids {
            out.extend_from_slice(cache.nbt_bytes(id));
        }
    }

    any_layer1
}

// ============================================================================
// MCPB v1 Payload Assembler & Audit Trailer (`MCBA` v1)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpbDecodedHeader {
    pub version: u8,
    pub dim: u8,
    pub cx: i32,
    pub cz: i32,
    pub flags: u16,
    pub chunk_version: u8,
    pub finalized_state: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McbaTrailer {
    pub version: u8,
    pub proto_fnv: u32,
    pub canon_sha256: [u8; 32],
    pub stats: BedrockAuditStats,
}

impl McbaTrailer {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(MCBA_MAGIC);
        out.push(self.version);
        out.extend_from_slice(&self.proto_fnv.to_le_bytes());
        out.extend_from_slice(&self.canon_sha256);
        out.extend_from_slice(&self.stats.diamond_ore.to_le_bytes());
        out.extend_from_slice(&self.stats.emerald_ore.to_le_bytes());
        out.extend_from_slice(&self.stats.ancient_debris.to_le_bytes());
        out.extend_from_slice(&self.stats.spawners.to_le_bytes());
        out.extend_from_slice(&self.stats.valuable_blocks.to_le_bytes());
        out.extend_from_slice(&self.stats.loot_containers.to_le_bytes());
        out.extend_from_slice(&self.stats.non_air_blocks.to_le_bytes());
        out.extend_from_slice(&(MCBA_TRAILER_LEN as u32).to_le_bytes());
    }

    pub fn decode_and_verify(full_mcpb: &[u8]) -> Option<Self> {
        if full_mcpb.len() < 18 + MCBA_TRAILER_LEN {
            return None;
        }
        let start = full_mcpb.len() - MCBA_TRAILER_LEN;
        let t = &full_mcpb[start..];
        if &t[0..4] != MCBA_MAGIC || t[4] != MCBA_VERSION {
            return None;
        }
        let trailer_len = u32::from_le_bytes(t[57..61].try_into().ok()?) as usize;
        if trailer_len != MCBA_TRAILER_LEN {
            return None;
        }
        let proto_fnv = u32::from_le_bytes(t[5..9].try_into().ok()?);
        let mut canon_sha256 = [0u8; 32];
        canon_sha256.copy_from_slice(&t[9..41]);
        let expected_sha = sha256(&full_mcpb[..start]);
        if canon_sha256 != expected_sha {
            return None;
        }
        let stats = BedrockAuditStats {
            diamond_ore: u16::from_le_bytes(t[41..43].try_into().ok()?),
            emerald_ore: u16::from_le_bytes(t[43..45].try_into().ok()?),
            ancient_debris: u16::from_le_bytes(t[45..47].try_into().ok()?),
            spawners: u16::from_le_bytes(t[47..49].try_into().ok()?),
            valuable_blocks: u16::from_le_bytes(t[49..51].try_into().ok()?),
            loot_containers: u16::from_le_bytes(t[51..53].try_into().ok()?),
            non_air_blocks: u32::from_le_bytes(t[53..57].try_into().ok()?),
        };
        Some(Self {
            version: t[4],
            proto_fnv,
            canon_sha256,
            stats,
        })
    }
}

pub fn decode_mcpb_header(raw: &[u8]) -> Option<McpbDecodedHeader> {
    if raw.len() < 18 || &raw[0..4] != MCPB_MAGIC {
        return None;
    }
    Some(McpbDecodedHeader {
        version: raw[4],
        dim: raw[5],
        cx: i32::from_le_bytes(raw[6..10].try_into().ok()?),
        cz: i32::from_le_bytes(raw[10..14].try_into().ok()?),
        flags: u16::from_le_bytes(raw[14..16].try_into().ok()?),
        chunk_version: raw[16],
        finalized_state: raw[17],
    })
}

/// Encodes a decorated `ProtoChunk` (plus structure starts) into a complete uncompressed
/// **`MCPB` v1** binary payload ready for zlib compression and `MauveBedrockCodec` ingestion.
#[allow(clippy::too_many_arguments)]
pub fn encode_mcpb_v1(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    block_cache: &mut BedrockBlockCache,
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
    decorated: bool,
    proto_fnv: u32,
    starts: &[Arc<StructureStart>],
    out: &mut Vec<u8>,
) -> BedrockAuditStats {
    encode_mcpb_v1_with_hints(
        proto,
        bundle,
        block_cache,
        seed,
        dim,
        cx,
        cz,
        decorated,
        false,
        None,
        proto_fnv,
        starts,
        out,
    )
}

/// Fast-path `MCPB` v1 encoder accepting precomputed 256-column surface top-Y heights (`tops`)
/// and `is_flat` so we eliminate redundant 256×384 heightmap scans and per-subchunk `Vec` clones.
#[allow(clippy::too_many_arguments)]
pub fn encode_mcpb_v1_with_hints(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    block_cache: &mut BedrockBlockCache,
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
    decorated: bool,
    is_flat: bool,
    precomputed_tops: Option<&[i32; 256]>,
    proto_fnv: u32,
    starts: &[Arc<StructureStart>],
    out: &mut Vec<u8>,
) -> BedrockAuditStats {
    let mut scratch = BedrockEncodeScratch::new();
    encode_mcpb_v1_with_scratch(
        proto,
        bundle,
        block_cache,
        &mut scratch,
        seed,
        dim,
        cx,
        cz,
        decorated,
        is_flat,
        precomputed_tops,
        None,
        proto_fnv,
        starts,
        out,
    )
}

/// Zero-churn `MCPB` v1 encoder reusing caller-owned `BedrockEncodeScratch` buffers and optional
/// precomputed `sec_has_non_air` + `tops` across chunks.
#[allow(clippy::too_many_arguments)]
pub fn encode_mcpb_v1_with_scratch(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    block_cache: &mut BedrockBlockCache,
    scratch: &mut BedrockEncodeScratch,
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
    decorated: bool,
    is_flat: bool,
    precomputed_tops: Option<&[i32; 256]>,
    precomputed_sec_non_air: Option<&[bool; 24]>,
    proto_fnv: u32,
    starts: &[Arc<StructureStart>],
    out: &mut Vec<u8>,
) -> BedrockAuditStats {
    out.clear();
    let max_dim_sections = match dim {
        1 => 8,  // Bedrock Nether: Y=0..127 (subchunks 0..=7)
        2 => 16, // Bedrock End:    Y=0..255 (subchunks 0..=15)
        _ => 24, // Bedrock OW:     Y=-64..319 (subchunks -4..=19)
    };
    let num_sections = (proto.terrain.height() / 16).clamp(1, max_dim_sections) as usize;
    let min_y = proto.terrain.min_y();
    let min_y_sec = min_y >> 4;
    let reg = bundle.data.registry();
    let block_states = bundle.data.block_states();

    // Build deterministic Bedrock-only parity overlay (fallen logs, swamp huge mushrooms,
    // vined/dying trees, snow-logged flora, real ItemFrame/GlowItemFrame blocks+BEs,
    // Swamp Hut potion cauldrons, and initial passive biome mob herds!)
    let overlay = build_bedrock_parity_overlay_with_tops(
        proto,
        bundle,
        block_cache,
        seed,
        dim,
        cx,
        cz,
        decorated,
        is_flat,
        precomputed_tops,
        starts,
    );

    // Section occupancy summary for empty subchunk skipping (reuse caller's scan when supplied!)
    let mut sec_has_non_air = [false; 24];
    let mut sec_all_non_air = [false; 24];
    let mut top_non_air_sec: isize = -1;
    if let (Some(pre_non_air), Some(_)) = (precomputed_sec_non_air, precomputed_tops) {
        sec_has_non_air = *pre_non_air;
        for (sec, has_solid) in sec_has_non_air.iter_mut().enumerate().take(num_sections) {
            if overlay.section_has_edits(sec) {
                *has_solid = true;
            }
        }
    } else {
        for sec in 0..num_sections {
            if let Some(s) = proto.terrain.section(sec) {
                let (pal, cnts, _, _) = s.raw_palette_parts();
                let mut any_solid = false;
                let mut any_air = false;
                for (&st, &cnt) in pal.iter().zip(cnts) {
                    if cnt == 0 {
                        continue;
                    }
                    if block_states.get(st).is_air() {
                        any_air = true;
                    } else {
                        any_solid = true;
                    }
                }
                if overlay.section_has_edits(sec) {
                    any_solid = true;
                    any_air = true;
                }
                sec_has_non_air[sec] = any_solid;
                sec_all_non_air[sec] = any_solid && !any_air;
                if any_solid {
                    top_non_air_sec = sec as isize;
                }
            } else if overlay.section_has_edits(sec) {
                sec_has_non_air[sec] = true;
                top_non_air_sec = sec as isize;
            }
        }
    }

    // Reserve 18-byte MCPB header + 1-byte subchunk_count directly in `out`, writing all
    // SubChunks (`0x2F`) sequentially into `out` with zero per-subchunk Vec clones!
    out.reserve(32_768);
    out.extend_from_slice(&[0u8; 19]);

    // 1. SubChunks (`0x2F`)
    let mut stats = BedrockAuditStats::default();
    let mut subchunk_count: u8 = 0;
    let mut any_waterlogged_layer = false;
    for (sec, &has_solid) in sec_has_non_air.iter().enumerate().take(num_sections) {
        if !has_solid {
            continue;
        }
        let has_wl = encode_subchunk_v8_with_overlay_scratch(
            proto.terrain.section(sec),
            sec,
            Some(&overlay),
            reg,
            block_cache,
            &mut stats,
            &mut scratch.pal0_ids,
            &mut scratch.pal1_ids,
            &mut scratch.sc_buf,
        );
        if !scratch.sc_buf.is_empty() {
            if has_wl {
                any_waterlogged_layer = true;
            }
            let y_idx = (min_y_sec + sec as i32) as i8;
            out.push(y_idx as u8);
            out.extend_from_slice(&(scratch.sc_buf.len() as u32).to_le_bytes());
            out.extend_from_slice(&scratch.sc_buf);
            subchunk_count = subchunk_count.saturating_add(1);
        }
    }

    // 2. Data3D (`0x2B`) — reuse precomputed `tops` when available, then bump for overlay blocks
    if let Some(tops) = precomputed_tops {
        encode_data3d_with_tops(
            proto,
            &bundle.gen_biome_to_bedrock,
            num_sections,
            tops,
            &mut scratch.data3d,
        );
    } else {
        encode_data3d(
            proto,
            &bundle.data,
            &bundle.gen_biome_to_bedrock,
            num_sections,
            top_non_air_sec,
            &sec_has_non_air,
            &sec_all_non_air,
            &mut scratch.data3d,
        );
    }
    if scratch.data3d.len() >= 512 && !overlay.layer0.is_empty() {
        let max_h = (num_sections * 16) as i16;
        for (&(sec, xzy), nbt) in &overlay.layer0 {
            if nbt == &block_cache.air_nbt {
                continue;
            }
            let lx = (xzy >> 8) & 15;
            let lz = (xzy >> 4) & 15;
            let ly = xzy & 15;
            let h_rel = ((sec * 16 + ly + 1) as i16).clamp(0, max_h);
            let off = ((lz << 4) | lx) * 2;
            let cur = i16::from_le_bytes([scratch.data3d[off], scratch.data3d[off + 1]]);
            if h_rel > cur {
                scratch.data3d[off..off + 2].copy_from_slice(&h_rel.to_le_bytes());
            }
        }
    }

    // 3. BlockEntities (`0x31`) — merges translated Java BEs + Bedrock ItemFrame/Cauldron BEs
    let (be_count, loot_containers) = encode_block_entities_0x31_with_extras(
        proto,
        reg,
        &overlay.extra_bes,
        cx,
        cz,
        &mut scratch.be_bytes,
    );
    stats.loot_containers = loot_containers;

    // 4. Entities (`digp` / `actorprefix`) — merges Java structure mobs + Bedrock passive biome mobs!
    let entities =
        encode_bedrock_entities_with_extras(proto, &overlay.extra_mobs, seed, dim, cx, cz);

    // 5. HardcodedSpawnAreas (`0x39`)
    let hsa_count = encode_hardcoded_spawn_areas_0x39(starts, cx, cz, &mut scratch.hsa_bytes);

    // Build flags bitmask & patch 18-byte MCPB header + subchunk_count in-place
    let has_structure_start = !proto.own_starts().is_empty() || !proto.structures().is_empty();
    let mut flags = MCPB_FLAG_HAS_AUDIT_TRAILER;
    if !scratch.data3d.is_empty() {
        flags |= MCPB_FLAG_HAS_DATA3D;
    }
    if be_count > 0 && !scratch.be_bytes.is_empty() {
        flags |= MCPB_FLAG_HAS_BLOCK_ENTITIES;
    }
    if !entities.is_empty() {
        flags |= MCPB_FLAG_HAS_ENTITIES;
    }
    if hsa_count > 0 && !scratch.hsa_bytes.is_empty() {
        flags |= MCPB_FLAG_HAS_HARDCODED_SPAWNS;
    }
    if has_structure_start {
        flags |= MCPB_FLAG_HAS_STRUCTURE_START;
    }
    if decorated {
        flags |= MCPB_FLAG_DECORATED;
    }
    if any_waterlogged_layer {
        flags |= MCPB_FLAG_HAS_WATERLOGGED_LAYER;
    }

    out[0..4].copy_from_slice(MCPB_MAGIC);
    out[4] = MCPB_VERSION;
    out[5] = dim;
    out[6..10].copy_from_slice(&cx.to_le_bytes());
    out[10..14].copy_from_slice(&cz.to_le_bytes());
    out[14..16].copy_from_slice(&flags.to_le_bytes());
    out[16] = BEDROCK_CHUNK_VERSION;
    out[17] = BEDROCK_FINALIZED_DONE;
    out[18] = subchunk_count;

    // Section 2: Data3D (`0x2B`)
    out.extend_from_slice(&(scratch.data3d.len() as u32).to_le_bytes());
    out.extend_from_slice(&scratch.data3d);

    // Section 3: BlockEntities (`0x31`)
    out.extend_from_slice(&be_count.to_le_bytes());
    out.extend_from_slice(&(scratch.be_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&scratch.be_bytes);

    // Section 4: Entities (`digp` / `actorprefix`)
    out.extend_from_slice(&(entities.len() as u16).to_le_bytes());
    for (uid, nbt) in &entities {
        out.extend_from_slice(&uid.to_le_bytes());
        out.extend_from_slice(&(nbt.len() as u32).to_le_bytes());
        out.extend_from_slice(nbt);
    }

    // Section 5: HardcodedSpawnAreas (`0x39`)
    out.extend_from_slice(&(scratch.hsa_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&scratch.hsa_bytes);

    // Section 6: Canonical SHA-256 & Audit Trailer (`MCBA` v1, 61 bytes)
    let canon_sha256 = sha256(out);
    let trailer = McbaTrailer {
        version: MCBA_VERSION,
        proto_fnv,
        canon_sha256,
        stats,
    };
    trailer.encode(out);
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bedrock::biomes::{
        encode_data3d_biome_section, encode_data3d_biome_sections, java_biome_to_bedrock_id,
    };
    use crate::bedrock::blocks::{
        BEDROCK_BLOCK_VERSION, TAG_COMPOUND, TAG_END, TAG_INT, TAG_STRING,
        map_java_state_to_bedrock,
    };
    use crate::bedrock::entities::{
        HSA_NETHER_FORTRESS, HSA_OCEAN_MONUMENT, HSA_PILLAGER_OUTPOST, HSA_SWAMP_HUT,
        HardcodedSpawnArea, encode_hsa_slice, map_java_entity_id_to_bedrock,
        map_java_loot_table_to_bedrock, structure_name_to_hsa_type,
    };

    #[test]
    fn sha256_matches_fips_test_vectors() {
        let to_hex = |b: [u8; 32]| -> String { b.iter().map(|x| format!("{x:02x}")).collect() };
        assert_eq!(
            to_hex(sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            to_hex(sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            to_hex(sha256(
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
            )),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn yzx_to_xzy_index_flip_is_exact_bijection() {
        let mut seen = [false; 4096];
        for y in 0..16usize {
            for z in 0..16usize {
                for x in 0..16usize {
                    let yzx = (y << 8) | (z << 4) | x;
                    let xzy = java_yzx_to_bedrock_xzy(yzx);
                    assert_eq!(xzy, (x << 8) | (z << 4) | y);
                    assert!(!seen[xzy]);
                    seen[xzy] = true;
                }
            }
        }
        assert!(seen.iter().all(|&v| v));
    }

    #[test]
    fn bedrock_block_mapping_handles_waterlogging_slabs_stairs_torches_and_fallback() {
        // 1. Waterlogged oak stairs (top, east) -> weirdo_direction=0, upside_down_bit=1, waterlogged=true
        let stairs = map_java_state_to_bedrock(
            "minecraft:oak_stairs",
            &[
                ("facing".into(), "east".into()),
                ("half".into(), "top".into()),
                ("waterlogged".into(), "true".into()),
            ],
        );
        assert!(stairs.waterlogged);
        assert!(!stairs.is_air);
        // Verify LE NBT starts with TAG_Compound "" + TAG_String "name" = "minecraft:oak_stairs"
        assert_eq!(stairs.nbt[0], TAG_COMPOUND);
        assert_eq!(&stairs.nbt[1..3], &[0, 0]);
        assert_eq!(stairs.nbt[3], TAG_STRING);
        // Verify version integer 18168865 (0x01153C21) is encoded in little-endian before final TAG_End
        let n = stairs.nbt.len();
        assert_eq!(stairs.nbt[n - 1], TAG_END);
        assert_eq!(
            i32::from_le_bytes(stairs.nbt[n - 5..n - 1].try_into().unwrap()),
            BEDROCK_BLOCK_VERSION
        );
        assert!(
            stairs
                .nbt
                .windows(b"weirdo_direction".len())
                .any(|w| w == b"weirdo_direction")
        );
        assert!(
            stairs
                .nbt
                .windows(b"upside_down_bit".len())
                .any(|w| w == b"upside_down_bit")
        );

        // 2. Double slab -> *_double_slab
        let dslab = map_java_state_to_bedrock(
            "minecraft:stone_brick_slab",
            &[
                ("type".into(), "double".into()),
                ("waterlogged".into(), "false".into()),
            ],
        );
        assert!(!dslab.waterlogged);
        assert!(
            dslab
                .nbt
                .windows(b"minecraft:stone_brick_double_slab".len())
                .any(|w| w == b"minecraft:stone_brick_double_slab")
        );

        // 3. Cobblestone stairs quirk -> minecraft:stone_stairs; stone_stairs -> minecraft:normal_stone_stairs
        let cobble_st = map_java_state_to_bedrock("minecraft:cobblestone_stairs", &[]);
        assert!(
            cobble_st
                .nbt
                .windows(b"minecraft:stone_stairs".len())
                .any(|w| w == b"minecraft:stone_stairs")
        );
        let smooth_st = map_java_state_to_bedrock("minecraft:stone_stairs", &[]);
        assert!(
            smooth_st
                .nbt
                .windows(b"minecraft:normal_stone_stairs".len())
                .any(|w| w == b"minecraft:normal_stone_stairs")
        );

        // 4. Seagrass & Kelp automatically set Layer-1 waterlogged=true even without Java waterlogged prop!
        let sg = map_java_state_to_bedrock("minecraft:seagrass", &[]);
        assert!(sg.waterlogged);
        let kp = map_java_state_to_bedrock("minecraft:kelp_plant", &[]);
        assert!(kp.waterlogged);

        // 5. Wall torch flips facing direction (Java facing=north -> Bedrock attached south)
        let wt =
            map_java_state_to_bedrock("minecraft:wall_torch", &[("facing".into(), "north".into())]);
        assert!(
            wt.nbt
                .windows(b"minecraft:torch".len())
                .any(|w| w == b"minecraft:torch")
        );
        assert!(wt.nbt.windows(b"south".len()).any(|w| w == b"south"));

        // 6. Unknown future block uses safe fallback and still honors waterlogged=true
        let fut = map_java_state_to_bedrock(
            "minecraft:future_coral_fence",
            &[("waterlogged".into(), "true".into())],
        );
        assert!(fut.waterlogged);
        assert_eq!(fut.nbt[0], TAG_COMPOUND);
        assert_eq!(fut.nbt[fut.nbt.len() - 1], TAG_END);

        // 7. cave_air / void_air collapse to minecraft:air
        let ca = map_java_state_to_bedrock("minecraft:cave_air", &[]);
        assert!(ca.is_air);
        assert!(
            ca.nbt
                .windows(b"minecraft:air".len())
                .any(|w| w == b"minecraft:air")
        );
    }

    #[test]
    fn bedrock_block_mapping_matches_bds_1_26_71_registry_parity() {
        let has_str = |buf: &[u8], s: &str| buf.windows(s.len()).any(|w| w == s.as_bytes());

        // Azalea tree parity (fixes brown info_update blocks inside azalea canopies & roots!)
        let fl = map_java_state_to_bedrock(
            "minecraft:flowering_azalea_leaves",
            &[
                ("persistent".into(), "false".into()),
                ("distance".into(), "2".into()),
            ],
        );
        assert!(has_str(&fl.nbt, "minecraft:azalea_leaves_flowered"));
        assert!(!has_str(&fl.nbt, "minecraft:flowering_azalea_leaves"));
        assert!(has_str(&fl.nbt, "persistent_bit"));
        assert!(has_str(&fl.nbt, "update_bit"));

        let rd = map_java_state_to_bedrock("minecraft:rooted_dirt", &[]);
        assert!(has_str(&rd.nbt, "minecraft:dirt_with_roots"));
        assert!(!has_str(&rd.nbt, "minecraft:rooted_dirt"));

        // Village / structure naming quirks
        let beet = map_java_state_to_bedrock("minecraft:beetroots", &[("age".into(), "3".into())]);
        assert!(has_str(&beet.nbt, "minecraft:beetroot"));
        assert!(!has_str(&beet.nbt, "minecraft:beetroots"));

        let jack = map_java_state_to_bedrock(
            "minecraft:jack_o_lantern",
            &[("facing".into(), "east".into())],
        );
        assert!(has_str(&jack.nbt, "minecraft:lit_pumpkin"));
        assert!(has_str(&jack.nbt, "minecraft:cardinal_direction"));

        let sea_l = map_java_state_to_bedrock("minecraft:sea_lantern", &[]);
        assert!(has_str(&sea_l.nbt, "minecraft:sea_lantern"));
        assert!(!has_str(&sea_l.nbt, "hanging"));

        let sslab =
            map_java_state_to_bedrock("minecraft:stone_slab", &[("type".into(), "top".into())]);
        assert!(has_str(&sslab.nbt, "minecraft:normal_stone_slab"));
        let sdslab =
            map_java_state_to_bedrock("minecraft:stone_slab", &[("type".into(), "double".into())]);
        assert!(has_str(&sdslab.nbt, "minecraft:normal_stone_double_slab"));

        let ccdslab = map_java_state_to_bedrock(
            "minecraft:waxed_oxidized_cut_copper_slab",
            &[("type".into(), "double".into())],
        );
        assert!(has_str(
            &ccdslab.nbt,
            "minecraft:waxed_oxidized_double_cut_copper_slab"
        ));

        let dos = map_java_state_to_bedrock(
            "minecraft:dark_oak_sign",
            &[("rotation".into(), "4".into())],
        );
        assert!(has_str(&dos.nbt, "minecraft:darkoak_standing_sign"));
        let dows = map_java_state_to_bedrock(
            "minecraft:dark_oak_wall_sign",
            &[("facing".into(), "north".into())],
        );
        assert!(has_str(&dows.nbt, "minecraft:darkoak_wall_sign"));

        let esbs = map_java_state_to_bedrock(
            "minecraft:end_stone_brick_stairs",
            &[
                ("facing".into(), "west".into()),
                ("shape".into(), "inner_left".into()),
            ],
        );
        assert!(has_str(&esbs.nbt, "minecraft:end_brick_stairs"));
        assert!(has_str(&esbs.nbt, "minecraft:corner"));
        assert!(has_str(&esbs.nbt, "inner_left"));

        let pbs = map_java_state_to_bedrock("minecraft:prismarine_brick_stairs", &[]);
        assert!(has_str(&pbs.nbt, "minecraft:prismarine_bricks_stairs"));

        let lggt = map_java_state_to_bedrock(
            "minecraft:light_gray_glazed_terracotta",
            &[("facing".into(), "south".into())],
        );
        assert!(has_str(&lggt.nbt, "minecraft:silver_glazed_terracotta"));

        let fs = map_java_state_to_bedrock("minecraft:frogspawn", &[]);
        assert!(has_str(&fs.nbt, "minecraft:frog_spawn"));

        // Dripstone & 26.3 sulfur_spike `tip_merge` -> `merge`
        let pd = map_java_state_to_bedrock(
            "minecraft:pointed_dripstone",
            &[
                ("thickness".into(), "tip_merge".into()),
                ("vertical_direction".into(), "down".into()),
            ],
        );
        assert!(has_str(&pd.nbt, "merge"));
        assert!(!has_str(&pd.nbt, "tip_merge"));
        let sp = map_java_state_to_bedrock(
            "minecraft:sulfur_spike",
            &[
                ("thickness".into(), "tip_merge".into()),
                ("vertical_direction".into(), "up".into()),
            ],
        );
        assert!(has_str(&sp.nbt, "minecraft:sulfur_spike"));
        assert!(has_str(&sp.nbt, "merge"));

        // Stems must NOT get pillar_axis!
        let ms = map_java_state_to_bedrock("minecraft:melon_stem", &[("age".into(), "5".into())]);
        assert!(has_str(&ms.nbt, "growth"));
        assert!(has_str(&ms.nbt, "facing_direction"));
        assert!(!has_str(&ms.nbt, "pillar_axis"));
        let ams = map_java_state_to_bedrock(
            "minecraft:attached_pumpkin_stem",
            &[("facing".into(), "east".into())],
        );
        assert!(has_str(&ams.nbt, "minecraft:pumpkin_stem"));
        assert!(has_str(&ams.nbt, "facing_direction"));

        // Chiseled bookshelf / loom / decorated_pot / poplar_door / observer / potted_sapling
        let cb = map_java_state_to_bedrock(
            "minecraft:chiseled_bookshelf",
            &[
                ("facing".into(), "north".into()),
                ("slot_0_occupied".into(), "true".into()),
            ],
        );
        assert!(has_str(&cb.nbt, "books_stored"));
        assert!(!has_str(&cb.nbt, "minecraft:cardinal_direction"));

        let pdoor = map_java_state_to_bedrock(
            "minecraft:poplar_door",
            &[
                ("facing".into(), "south".into()),
                ("half".into(), "lower".into()),
            ],
        );
        assert!(has_str(&pdoor.nbt, "minecraft:poplar_door"));
        assert!(has_str(&pdoor.nbt, "minecraft:cardinal_direction"));
        // Java facing=south (closed slab on NORTH edge) -> Bedrock cardinal_direction="west" (verified live BDS 1.26.71.1)
        assert!(has_str(&pdoor.nbt, "west"));
        let sdoor_e = map_java_state_to_bedrock(
            "minecraft:spruce_door",
            &[
                ("facing".into(), "east".into()),
                ("half".into(), "lower".into()),
            ],
        );
        assert!(has_str(&sdoor_e.nbt, "south"));
        let sdoor_n = map_java_state_to_bedrock(
            "minecraft:spruce_door",
            &[
                ("facing".into(), "north".into()),
                ("half".into(), "lower".into()),
            ],
        );
        assert!(has_str(&sdoor_n.nbt, "east"));
        let sdoor_w = map_java_state_to_bedrock(
            "minecraft:spruce_door",
            &[
                ("facing".into(), "west".into()),
                ("half".into(), "lower".into()),
            ],
        );
        assert!(has_str(&sdoor_w.nbt, "north"));

        let obs =
            map_java_state_to_bedrock("minecraft:observer", &[("facing".into(), "up".into())]);
        assert!(has_str(&obs.nbt, "minecraft:facing_direction"));

        let pot = map_java_state_to_bedrock("minecraft:potted_oak_sapling", &[]);
        assert!(has_str(&pot.nbt, "minecraft:flower_pot"));

        // Skulls, vines, chains, shelves, pale garden & 26.3 blocks
        let sk = map_java_state_to_bedrock(
            "minecraft:skeleton_wall_skull",
            &[("facing".into(), "west".into())],
        );
        assert!(has_str(&sk.nbt, "minecraft:skeleton_skull"));
        let tv = map_java_state_to_bedrock("minecraft:twisting_vines_plant", &[]);
        assert!(has_str(&tv.nbt, "minecraft:twisting_vines"));
        assert!(has_str(&tv.nbt, "twisting_vines_age"));
        let sm = map_java_state_to_bedrock(
            "minecraft:shelf_mushroom",
            &[
                ("age".into(), "1".into()),
                ("facing".into(), "north".into()),
            ],
        );
        assert!(has_str(&sm.nbt, "minecraft:shelf_mushroom"));
        assert!(has_str(&sm.nbt, "growth"));
        assert!(has_str(&sm.nbt, "minecraft:cardinal_direction"));
        let ch = map_java_state_to_bedrock("minecraft:iron_chain", &[("axis".into(), "x".into())]);
        assert!(has_str(&ch.nbt, "pillar_axis"));
        let lb = map_java_state_to_bedrock("minecraft:light", &[("level".into(), "12".into())]);
        assert!(has_str(&lb.nbt, "minecraft:light_block_12"));
    }

    #[test]
    fn subchunk_v8_bitpacking_and_layer1_waterlogging_split() {
        // Build a minimal BlockRegistry with 4 states: air, stone, waterlogged oak_stairs, diamond_ore
        let states_json = r#"{
            "states": [
                [true,  false, false, false, {"id": "minecraft:air"}],
                [false, false, true,  true,  {"id": "minecraft:stone"}],
                [false, true,  true,  true,  {"id": "minecraft:oak_stairs", "properties": {"facing": "east", "half": "bottom", "waterlogged": "true"}}],
                [false, false, true,  true,  {"id": "minecraft:diamond_ore"}]
            ],
            "defaults": {
                "minecraft:air": 0,
                "minecraft:stone": 1,
                "minecraft:oak_stairs": 2,
                "minecraft:diamond_ore": 3
            }
        }"#;
        let reg = BlockRegistry::from_facts_json_bytes(states_json.as_bytes())
            .unwrap()
            .0;

        // Place:
        // - (x=3, y=5, z=7) -> waterlogged oak_stairs (state 2)
        // - (x=1, y=2, z=3) -> diamond_ore (state 3)
        // - (x=0, y=0, z=0) -> stone (state 1)
        let mut yzx = [0u32; 4096];
        yzx[0] = 1;
        yzx[(5 << 8) | (7 << 4) | 3] = 2;
        yzx[(2 << 8) | (3 << 4) | 1] = 3;

        let mut cache = BedrockBlockCache::new();
        let mut stats = BedrockAuditStats::default();
        let mut out = Vec::new();
        let has_wl = encode_subchunk_v8_from_yzx(&yzx, &reg, &mut cache, &mut stats, &mut out);

        assert!(has_wl, "expected Layer 1 waterlogging split");
        assert_eq!(stats.diamond_ore, 1);
        assert_eq!(stats.non_air_blocks, 3);

        // Verify SubChunk v8 header
        assert_eq!(out[0], 8, "SubChunk version must be 8");
        assert_eq!(out[1], 2, "storage_count must be 2 (Layer 0 + Layer 1)");

        // Layer 0: 4 unique states -> bits = 2 -> header = (2 << 1) | 0 = 0x04
        assert_eq!(
            out[2], 0x04,
            "Layer 0 header must be persistence 2-bit (0x04)"
        );
        // 4096 / (32/2) = 256 words = 1024 bytes at out[3..1027]
        let words0_start = 3usize;
        let read_idx = |buf: &[u8], start: usize, bits: usize, xzy: usize| -> u32 {
            let per_word = 32 / bits;
            let w_idx = xzy / per_word;
            let lane = xzy % per_word;
            let word = u32::from_le_bytes(
                buf[start + w_idx * 4..start + w_idx * 4 + 4]
                    .try_into()
                    .unwrap(),
            );
            (word >> (lane * bits)) & ((1u32 << bits) - 1)
        };
        let pal0_len = i32::from_le_bytes(
            out[words0_start + 1024..words0_start + 1028]
                .try_into()
                .unwrap(),
        );
        assert_eq!(pal0_len, 4);

        // Check XZY positions in Layer 0!
        // (x=0, y=0, z=0) -> xzy=0 -> palette index 0 (stone, first seen at y=0,z=0,x=0)
        assert_eq!(read_idx(&out, words0_start, 2, 0), 0);
        // (x=1, y=0, z=0) -> air -> palette index 1
        assert_eq!(read_idx(&out, words0_start, 2, 1 << 8), 1);
        // (x=1, y=2, z=3) -> diamond_ore -> palette index 2 (seen at y=2 before y=5!)
        assert_eq!(read_idx(&out, words0_start, 2, (1 << 8) | (3 << 4) | 2), 2);
        // (x=3, y=5, z=7) -> oak_stairs -> palette index 3
        assert_eq!(read_idx(&out, words0_start, 2, (3 << 8) | (7 << 4) | 5), 3);

        // Skip 4 LE NBT compounds to reach Layer 1!
        fn skip_le_compound(buf: &[u8], mut p: usize) -> usize {
            assert_eq!(buf[p], TAG_COMPOUND);
            p += 1;
            let nlen = u16::from_le_bytes([buf[p], buf[p + 1]]) as usize;
            p += 2 + nlen;
            skip_le_compound_body(buf, p)
        }
        fn skip_le_compound_body(buf: &[u8], mut p: usize) -> usize {
            loop {
                let tid = buf[p];
                p += 1;
                if tid == TAG_END {
                    return p;
                }
                let klen = u16::from_le_bytes([buf[p], buf[p + 1]]) as usize;
                p += 2 + klen;
                p = match tid {
                    1 => p + 1,
                    2 => p + 2,
                    3 | 5 => p + 4,
                    4 | 6 => p + 8,
                    TAG_STRING => {
                        let slen = u16::from_le_bytes([buf[p], buf[p + 1]]) as usize;
                        p + 2 + slen
                    }
                    TAG_COMPOUND => skip_le_compound_body(buf, p),
                    _ => panic!("unexpected tag {tid}"),
                };
            }
        }

        let mut cur = words0_start + 1028;
        for _ in 0..4 {
            cur = skip_le_compound(&out, cur);
        }

        // Verify Layer 1 header = 0x02 (bits=1, persistence=0)
        assert_eq!(
            out[cur], 0x02,
            "Layer 1 header must be 1-bit persistence (0x02)"
        );
        let words1_start = cur + 1;
        // ONLY (x=3, y=5, z=7) -> xzy = (3<<8)|(7<<4)|5 should have Layer 1 index = 1 (water)!
        let wl_xzy = (3 << 8) | (7 << 4) | 5;
        for xzy in 0..4096usize {
            let v = read_idx(&out, words1_start, 1, xzy);
            if xzy == wl_xzy {
                assert_eq!(v, 1, "waterlogged cell must have Layer 1 = minecraft:water");
            } else {
                assert_eq!(
                    v, 0,
                    "non-waterlogged cell must have Layer 1 = minecraft:air"
                );
            }
        }
        let pal1_len = i32::from_le_bytes(
            out[words1_start + 512..words1_start + 516]
                .try_into()
                .unwrap(),
        );
        assert_eq!(pal1_len, 2);
        let after_l1 = skip_le_compound(&out, skip_le_compound(&out, words1_start + 516));
        assert_eq!(
            after_l1,
            out.len(),
            "SubChunk v8 stream must terminate cleanly"
        );
        let _ = TAG_INT;
    }

    /// Parses a `Data3D` biome payload (bytes after the 512B heightmap), returns the decoded
    /// section header bytes, and asserts that NO `0xFF` section ever precedes a non-`0xFF` section.
    fn parse_and_assert_no_interior_0xff(biome_bytes: &[u8]) -> Vec<u8> {
        let mut pos = 0usize;
        let mut headers = Vec::new();
        let mut saw_0xff = false;
        while pos < biome_bytes.len() {
            let hdr = biome_bytes[pos];
            pos += 1;
            headers.push(hdr);
            if hdr == 0xFF {
                saw_0xff = true;
                continue;
            }
            assert!(
                !saw_0xff,
                "Data3D emitted a non-0xFF biome section (0x{hdr:02x}) after a 0xFF section — stock BDS SIGSEGVs on interior 0xFF!"
            );
            assert_eq!(
                hdr & 1,
                1,
                "Data3D biome header must have bit 0 = 1, got 0x{hdr:02x}"
            );
            let bits = hdr >> 1;
            if bits == 0 {
                assert!(pos + 4 <= biome_bytes.len(), "truncated uniform biome i32");
                pos += 4;
            } else {
                assert!(
                    matches!(bits, 1 | 2 | 3 | 4 | 5 | 6 | 8 | 16),
                    "invalid Data3D bits={bits}"
                );
                let per_word = 32 / (bits as usize);
                let words = 4096_usize.div_ceil(per_word);
                pos += words * 4;
                assert!(pos + 4 <= biome_bytes.len(), "truncated palette len");
                let pal_len =
                    i32::from_le_bytes(biome_bytes[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                assert!(pal_len >= 1 && pos + pal_len * 4 <= biome_bytes.len());
                pos += pal_len * 4;
            }
        }
        assert_eq!(pos, biome_bytes.len());
        headers
    }

    #[test]
    fn data3d_biome_encoding_explicit_uniform_no_interior_0xff_and_multi_xzy() {
        // Verify key Bedrock biome numeric IDs
        assert_eq!(java_biome_to_bedrock_id("minecraft:plains"), 1);
        assert_eq!(java_biome_to_bedrock_id("minecraft:nether_wastes"), 8);
        assert_eq!(java_biome_to_bedrock_id("minecraft:the_end"), 9);
        assert_eq!(java_biome_to_bedrock_id("minecraft:soul_sand_valley"), 178);
        assert_eq!(java_biome_to_bedrock_id("minecraft:crimson_forest"), 179);
        assert_eq!(java_biome_to_bedrock_id("minecraft:warped_forest"), 180);
        assert_eq!(java_biome_to_bedrock_id("minecraft:basalt_deltas"), 181);
        assert_eq!(java_biome_to_bedrock_id("minecraft:lush_caves"), 187);
        assert_eq!(java_biome_to_bedrock_id("minecraft:deep_dark"), 190);
        assert_eq!(java_biome_to_bedrock_id("minecraft:mangrove_swamp"), 191);
        assert_eq!(java_biome_to_bedrock_id("minecraft:cherry_grove"), 192);
        assert_eq!(java_biome_to_bedrock_id("minecraft:pale_garden"), 193);

        // 1. Uniform section -> `0x01` + `biome_id: i32 LE` (5 bytes total, matching real BDS 1.26.71.1!)
        let q_lush = [187i32; 64];
        let mut buf = Vec::new();
        encode_data3d_biome_section(&q_lush, &mut buf);
        assert_eq!(buf, vec![0x01, 0xBB, 0x00, 0x00, 0x00]);

        // 2. Regression test for BDS 1.26.71.1 SIGSEGV (#18):
        //    Repeated identical uniform sections (sec 4..7 = biome 187) followed by mixed section
        //    (sec 8 = [187, 193]) MUST emit explicit `0x01 + biome_id` — NEVER interior `0xFF`!
        let mut q_mix_187_193 = [187i32; 64];
        q_mix_187_193[63] = 193;
        let q_pale = [193i32; 64];
        let mut full_24 = [[1i32; 64]; 24];
        full_24[4..=7].fill(q_lush);
        full_24[8] = q_mix_187_193;
        full_24[9..24].fill(q_pale);
        let mut stream = Vec::new();
        encode_data3d_biome_sections(&full_24, &mut stream);
        let headers = parse_and_assert_no_interior_0xff(&stream);
        assert_eq!(headers.len(), 24);
        assert!(
            headers.iter().all(|&h| h != 0xFF),
            "no 0xFF should be emitted"
        );
        assert_eq!(headers[4], 0x01);
        assert_eq!(headers[5], 0x01);
        assert_eq!(headers[6], 0x01);
        assert_eq!(headers[7], 0x01);
        assert_eq!(headers[8], 0x03);
        assert_eq!(headers[9], 0x01);

        // 3. Multi-biome section (2 biomes) -> header `0x03` (`(1<<1)|1`), 512B words, pal_len=2, 2*i32 LE
        let mut q_mix = [1i32; 64]; // plains
        q_mix[(3 << 4) | (2 << 2) | 1] = 192; // quart (qx=1, qy=3, qz=2) -> x=4..7, y=12..15, z=8..11 = cherry_grove
        let mut buf3 = Vec::new();
        encode_data3d_biome_section(&q_mix, &mut buf3);
        assert_eq!(buf3[0], 0x03);
        assert_eq!(buf3.len(), 1 + 512 + 4 + 8);
        let pal_len = i32::from_le_bytes(buf3[513..517].try_into().unwrap());
        assert_eq!(pal_len, 2);
        assert_eq!(i32::from_le_bytes(buf3[517..521].try_into().unwrap()), 1);
        assert_eq!(i32::from_le_bytes(buf3[521..525].try_into().unwrap()), 192);
        // Check that (x=5, z=9, y=13) has palette index 1 in XZY bit-packed words!
        let xzy = (5 << 8) | (9 << 4) | 13;
        let word = u32::from_le_bytes(
            buf3[1 + (xzy / 32) * 4..1 + (xzy / 32) * 4 + 4]
                .try_into()
                .unwrap(),
        );
        assert_eq!((word >> (xzy % 32)) & 1, 1);
    }

    #[test]
    fn hardcoded_spawn_areas_and_loot_entity_mappings() {
        assert_eq!(
            structure_name_to_hsa_type("minecraft:fortress"),
            Some(HSA_NETHER_FORTRESS)
        );
        assert_eq!(
            structure_name_to_hsa_type("minecraft:swamp_hut"),
            Some(HSA_SWAMP_HUT)
        );
        assert_eq!(
            structure_name_to_hsa_type("minecraft:monument"),
            Some(HSA_OCEAN_MONUMENT)
        );
        assert_eq!(
            structure_name_to_hsa_type("minecraft:pillager_outpost"),
            Some(HSA_PILLAGER_OUTPOST)
        );
        assert_eq!(structure_name_to_hsa_type("minecraft:village_plains"), None);

        let areas = vec![
            HardcodedSpawnArea {
                min: [0, 48, 0],
                max: [15, 72, 15],
                area_type: HSA_NETHER_FORTRESS,
            },
            HardcodedSpawnArea {
                min: [-32, 39, 16],
                max: [25, 61, 73],
                area_type: HSA_OCEAN_MONUMENT,
            },
        ];
        let mut out = Vec::new();
        encode_hsa_slice(&areas, &mut out);
        assert_eq!(out.len(), 4 + 2 * 25);
        assert_eq!(i32::from_le_bytes(out[0..4].try_into().unwrap()), 2);
        assert_eq!(out[4 + 24], HSA_NETHER_FORTRESS);
        assert_eq!(out[4 + 25 + 24], HSA_OCEAN_MONUMENT);

        // Verified loot table & actor ID mappings
        assert_eq!(
            map_java_loot_table_to_bedrock("minecraft:chests/buried_treasure"),
            "loot_tables/chests/buriedtreasure.json"
        );
        assert_eq!(
            map_java_loot_table_to_bedrock("minecraft:chests/shipwreck_map"),
            "loot_tables/chests/shipwreck.json"
        );
        assert_eq!(
            map_java_loot_table_to_bedrock("minecraft:chests/simple_dungeon"),
            "loot_tables/chests/simple_dungeon.json"
        );
        assert_eq!(
            map_java_loot_table_to_bedrock("minecraft:archaeology/desert_pyramid"),
            "loot_tables/entities/desert_pyramid_brushable_block.json"
        );
        assert_eq!(
            map_java_entity_id_to_bedrock("minecraft:vindicator"),
            "minecraft:vindicator"
        );
        assert_eq!(
            map_java_entity_id_to_bedrock("minecraft:snow_golem"),
            "minecraft:snow_golem"
        );
        assert_eq!(
            map_java_entity_id_to_bedrock("minecraft:villager"),
            "minecraft:villager_v2"
        );
        assert_eq!(
            map_java_entity_id_to_bedrock("minecraft:zombified_piglin"),
            "minecraft:zombie_pigman"
        );
    }

    #[test]
    fn mcpb_header_and_mcba_trailer_roundtrip_and_tamper_detection() {
        let mut raw = Vec::new();
        // Minimal valid MCPB v1 payload: 18B header + 0 subchunks + 0 data3d + 0 BE + 0 ents + 0 hsa
        raw.extend_from_slice(MCPB_MAGIC);
        raw.push(MCPB_VERSION);
        raw.push(0u8); // Overworld
        raw.extend_from_slice(&(-7i32).to_le_bytes());
        raw.extend_from_slice(&(13i32).to_le_bytes());
        raw.extend_from_slice(&(MCPB_FLAG_HAS_AUDIT_TRAILER | MCPB_FLAG_DECORATED).to_le_bytes());
        raw.push(BEDROCK_CHUNK_VERSION);
        raw.push(BEDROCK_FINALIZED_DONE);
        raw.push(0u8); // subchunk_count = 0
        raw.extend_from_slice(&0u32.to_le_bytes()); // data3d_len = 0
        raw.extend_from_slice(&0u16.to_le_bytes()); // be_count = 0
        raw.extend_from_slice(&0u32.to_le_bytes()); // be_len = 0
        raw.extend_from_slice(&0u16.to_le_bytes()); // entity_count = 0
        raw.extend_from_slice(&0u32.to_le_bytes()); // hsa_len = 0

        let canon_sha256 = sha256(&raw);
        let stats = BedrockAuditStats {
            diamond_ore: 6,
            emerald_ore: 1,
            ancient_debris: 0,
            spawners: 1,
            valuable_blocks: 2,
            loot_containers: 2,
            non_air_blocks: 31_415,
        };
        let trailer = McbaTrailer {
            version: MCBA_VERSION,
            proto_fnv: 0xDEAD_BEEF,
            canon_sha256,
            stats,
        };
        trailer.encode(&mut raw);

        let hdr = decode_mcpb_header(&raw).expect("valid MCPB header");
        assert_eq!(hdr.version, 1);
        assert_eq!(hdr.dim, 0);
        assert_eq!(hdr.cx, -7);
        assert_eq!(hdr.cz, 13);
        assert_eq!(hdr.chunk_version, 40);
        assert_eq!(hdr.finalized_state, 2);

        let decoded = McbaTrailer::decode_and_verify(&raw).expect("valid MCBA trailer");
        assert_eq!(decoded, trailer);

        // Tampering with even 1 byte of the payload MUST fail SHA-256 verification!
        let mut tampered = raw.clone();
        tampered[6] ^= 0x01;
        assert!(McbaTrailer::decode_and_verify(&tampered).is_none());
    }

    #[test]
    fn bedrock_bitpacking_widths_3_5_6_8_16_match_aligned_word_counts() {
        for (pal_len, expected_bits, expected_words) in [
            (1usize, 1u8, 128usize),
            (2, 1, 128),
            (3, 2, 256),
            (4, 2, 256),
            (5, 3, 410), // floor(32/3)=10, ceil(4096/10)=410
            (8, 3, 410),
            (9, 4, 512),
            (16, 4, 512),
            (17, 5, 683), // floor(32/5)=6, ceil(4096/6)=683
            (32, 5, 683),
            (33, 6, 820), // floor(32/6)=5, ceil(4096/5)=820
            (64, 6, 820),
            (65, 8, 1024), // 7 is skipped!
            (256, 8, 1024),
            (257, 16, 2048),
        ] {
            let bits = bedrock_bits_for_palette_len(pal_len);
            assert_eq!(bits, expected_bits, "palette_len={pal_len}");
            let mut idx = [0u16; 4096];
            for (i, slot) in idx.iter_mut().enumerate() {
                *slot = (i % pal_len) as u16;
            }
            let mut bytes = Vec::new();
            pack_xzy_words_le(&idx, bits, &mut bytes);
            assert_eq!(bytes.len(), expected_words * 4, "bits={bits}");

            // Unpack and verify every single one of the 4096 cells
            let b = bits as usize;
            let per_word = 32 / b;
            let mask = (1u32 << b) - 1;
            for i in 0..4096 {
                let w = u32::from_le_bytes(
                    bytes[(i / per_word) * 4..(i / per_word) * 4 + 4]
                        .try_into()
                        .unwrap(),
                );
                let got = (w >> ((i % per_word) * b)) & mask;
                assert_eq!(got, idx[i] as u32, "mismatch at bits={bits} i={i}");
            }
        }
    }

    #[test]
    fn all_67_vanilla_biomes_map_to_valid_bedrock_ids() {
        const VANILLA_BIOMES: [&str; 67] = [
            "ocean",
            "plains",
            "desert",
            "windswept_hills",
            "forest",
            "taiga",
            "swamp",
            "river",
            "nether_wastes",
            "the_end",
            "frozen_ocean",
            "frozen_river",
            "snowy_plains",
            "mushroom_fields",
            "beach",
            "jungle",
            "sparse_jungle",
            "deep_ocean",
            "stony_shore",
            "snowy_beach",
            "birch_forest",
            "dark_forest",
            "snowy_taiga",
            "old_growth_pine_taiga",
            "windswept_forest",
            "savanna",
            "savanna_plateau",
            "badlands",
            "wooded_badlands",
            "warm_ocean",
            "lukewarm_ocean",
            "cold_ocean",
            "deep_lukewarm_ocean",
            "deep_cold_ocean",
            "deep_frozen_ocean",
            "bamboo_jungle",
            "sunflower_plains",
            "windswept_gravelly_hills",
            "flower_forest",
            "ice_spikes",
            "old_growth_birch_forest",
            "old_growth_spruce_taiga",
            "windswept_savanna",
            "eroded_badlands",
            "soul_sand_valley",
            "crimson_forest",
            "warped_forest",
            "basalt_deltas",
            "jagged_peaks",
            "frozen_peaks",
            "snowy_slopes",
            "grove",
            "meadow",
            "lush_caves",
            "dripstone_caves",
            "stony_peaks",
            "deep_dark",
            "mangrove_swamp",
            "cherry_grove",
            "pale_garden",
            "small_end_islands",
            "end_midlands",
            "end_highlands",
            "end_barrens",
            "the_void",
            "deep_warm_ocean",
            "minecraft:plains",
        ];
        for b in VANILLA_BIOMES {
            let id = java_biome_to_bedrock_id(b);
            assert!(
                (0..=193).contains(&id),
                "biome {b} mapped to out-of-range id {id}"
            );
        }
    }

    #[test]
    fn block_entities_and_entities_encode_valid_bedrock_le_nbt() {
        use crate::bedrock::entities::{
            encode_bedrock_entities_from_slice, encode_block_entities_0x31_from_slice,
        };
        use horizon_world::nbt::{Compound as JavaNbtCompound, Tag as JavaNbtTag};

        // Build Chest BE with Buried Treasure loot table, Spawner BE with Vindicator, Brushable Sand BE
        let mut chest_nbt = JavaNbtCompound::new();
        chest_nbt.insert("id".into(), JavaNbtTag::String("minecraft:chest".into()));
        chest_nbt.insert(
            "LootTable".into(),
            JavaNbtTag::String("minecraft:chests/buried_treasure".into()),
        );
        chest_nbt.insert("LootTableSeed".into(), JavaNbtTag::Long(987654321));

        let mut spawner_ent = JavaNbtCompound::new();
        spawner_ent.insert(
            "id".into(),
            JavaNbtTag::String("minecraft:vindicator".into()),
        );
        let mut spawn_data = JavaNbtCompound::new();
        spawn_data.insert("entity".into(), JavaNbtTag::Compound(spawner_ent));
        let mut spawner_nbt = JavaNbtCompound::new();
        spawner_nbt.insert(
            "id".into(),
            JavaNbtTag::String("minecraft:mob_spawner".into()),
        );
        spawner_nbt.insert("SpawnData".into(), JavaNbtTag::Compound(spawn_data));

        let mut sand_nbt = JavaNbtCompound::new();
        sand_nbt.insert(
            "LootTable".into(),
            JavaNbtTag::String("minecraft:archaeology/desert_pyramid".into()),
        );

        // Build Vindicator structure entity with iron_axe equipment + Swamp Hut all_black Cat
        let mut vind = JavaNbtCompound::new();
        vind.insert(
            "id".into(),
            JavaNbtTag::String("minecraft:vindicator".into()),
        );
        vind.insert(
            "Pos".into(),
            JavaNbtTag::List(vec![
                JavaNbtTag::Double(4.5f64.to_bits()),
                JavaNbtTag::Double(65.0f64.to_bits()),
                JavaNbtTag::Double(5.5f64.to_bits()),
            ]),
        );
        let mut axe = JavaNbtCompound::new();
        axe.insert("id".into(), JavaNbtTag::String("minecraft:iron_axe".into()));
        axe.insert("count".into(), JavaNbtTag::Int(1));
        let mut eq = JavaNbtCompound::new();
        eq.insert("mainhand".into(), JavaNbtTag::Compound(axe));
        vind.insert("equipment".into(), JavaNbtTag::Compound(eq));

        let mut cat = JavaNbtCompound::new();
        cat.insert("id".into(), JavaNbtTag::String("minecraft:cat".into()));
        cat.insert(
            "Pos".into(),
            JavaNbtTag::List(vec![
                JavaNbtTag::Double(2.5f64.to_bits()),
                JavaNbtTag::Double(64.0f64.to_bits()),
                JavaNbtTag::Double(3.5f64.to_bits()),
            ]),
        );
        cat.insert(
            "variant".into(),
            JavaNbtTag::String("minecraft:all_black".into()),
        );

        let bes = vec![
            ([4, 64, 5], chest_nbt),
            ([6, 30, 7], spawner_nbt),
            ([8, 63, 9], sand_nbt),
        ];

        let mut be_out = Vec::new();
        let (be_cnt, loot_cnt) = encode_block_entities_0x31_from_slice(
            &bes,
            |bx, by, bz| match (bx, by, bz) {
                (4, 64, 5) => "minecraft:chest",
                (6, 30, 7) => "minecraft:spawner",
                (8, 63, 9) => "minecraft:suspicious_sand",
                _ => "minecraft:air",
            },
            0,
            0,
            &mut be_out,
        );
        assert_eq!(be_cnt, 3);
        assert_eq!(loot_cnt, 2);
        assert!(
            be_out
                .windows(b"loot_tables/chests/buriedtreasure.json".len())
                .any(|w| w == b"loot_tables/chests/buriedtreasure.json")
        );
        assert!(
            be_out
                .windows(b"minecraft:vindicator".len())
                .any(|w| w == b"minecraft:vindicator")
        );
        assert!(
            be_out
                .windows(b"loot_tables/entities/desert_pyramid_brushable_block.json".len())
                .any(|w| w == b"loot_tables/entities/desert_pyramid_brushable_block.json")
        );

        let ents = encode_bedrock_entities_from_slice(&[vind, cat], 42, 0, 0, 0);
        assert_eq!(ents.len(), 2);
        assert_ne!(ents[0].0, ents[1].0, "actor_uids must be distinct");
        assert!(
            ents[0].0 > 0 && ents[1].0 > 0,
            "actor_uids must be positive"
        );
        // Sorted by identifier: cat comes before vindicator
        assert!(
            ents[0]
                .1
                .windows(b"minecraft:cat".len())
                .any(|w| w == b"minecraft:cat")
        );
        assert!(
            ents[1]
                .1
                .windows(b"minecraft:vindicator".len())
                .any(|w| w == b"minecraft:vindicator")
        );
        assert!(
            ents[1]
                .1
                .windows(b"minecraft:iron_axe".len())
                .any(|w| w == b"minecraft:iron_axe")
        );
    }

    #[test]
    fn real_bundle_generates_valid_mcpb_overworld_nether_and_end_frames() {
        use flate2::read::{GzDecoder, ZlibDecoder};
        use std::io::Read;

        let candidates = [
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../cache/mauve-worldgen.bin.gz"
            ),
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../mauve/cache/mauve-worldgen.bin.gz"
            ),
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../mauve-server/cache/mauve-worldgen.bin.gz"
            ),
        ];
        let Some(gz_path) = candidates.iter().find(|p| std::path::Path::new(p).exists()) else {
            return;
        };
        let gz = std::fs::read(gz_path).unwrap();
        let mut dec = GzDecoder::new(&gz[..]);
        let mut raw_bundle = Vec::new();
        dec.read_to_end(&mut raw_bundle).unwrap();
        let bundle = WasmWorldgenBundle::from_bundle_bytes(&raw_bundle).unwrap();
        let mut state = crate::WasmSeedState::new_with_spawn(bundle, 12345, Some([0, 0])).unwrap();
        let mut raw_buf = Vec::new();
        let mut frame = Vec::new();
        let mut tile = [0u8; 512];

        // Unsupported dim=3 rejected cleanly
        assert_eq!(
            state.generate_bedrock_upload_frame_dim(0, 0, true, 3, &mut raw_buf, &mut frame, None),
            0
        );
        assert!(frame.is_empty());

        for (dim, expected_magic) in [(0u8, b"MCPB"), (1u8, b"MCBN"), (2u8, b"MCBE")] {
            let fnv = state.generate_bedrock_upload_frame_dim(
                0,
                0,
                true,
                dim,
                &mut raw_buf,
                &mut frame,
                Some(&mut tile),
            );
            assert_ne!(fnv, 0);
            assert!(frame.len() > 280);
            assert_eq!(&frame[12..16], expected_magic);
            let uncomp_len = u32::from_be_bytes(frame[276..280].try_into().unwrap()) as usize;

            let mut zdec = ZlibDecoder::new(&frame[280..]);
            let mut inflated = Vec::new();
            zdec.read_to_end(&mut inflated).unwrap();
            assert_eq!(inflated.len(), uncomp_len);

            let hdr = decode_mcpb_header(&inflated).expect("valid MCPB header");
            assert_eq!(hdr.version, 1);
            assert_eq!(hdr.dim, dim);
            assert_eq!(hdr.cx, 0);
            assert_eq!(hdr.cz, 0);
            assert_eq!(hdr.chunk_version, 40);
            assert_eq!(hdr.finalized_state, 2);
            assert_ne!(hdr.flags & MCPB_FLAG_HAS_DATA3D, 0);
            assert_ne!(hdr.flags & MCPB_FLAG_HAS_AUDIT_TRAILER, 0);

            let trailer = McbaTrailer::decode_and_verify(&inflated).expect("valid MCBA SHA-256");
            assert_eq!(trailer.proto_fnv, fnv);
            assert!(trailer.stats.non_air_blocks > 0);

            // Walk past subchunks and assert Data3D has zero interior 0xFF sections
            let mut p = 18usize;
            let sc_cnt = inflated[p] as usize;
            p += 1;
            for _ in 0..sc_cnt {
                p += 1; // y_idx
                let slen = u32::from_le_bytes(inflated[p..p + 4].try_into().unwrap()) as usize;
                p += 4 + slen;
            }
            let d3_len = u32::from_le_bytes(inflated[p..p + 4].try_into().unwrap()) as usize;
            p += 4;
            assert!(
                d3_len > 512,
                "Data3D must contain 512B heightmap + biome sections"
            );
            let headers = parse_and_assert_no_interior_0xff(&inflated[p + 512..p + d3_len]);
            let expected_secs = match dim {
                0 => 24,
                1 => 8,
                _ => 16,
            };
            assert_eq!(headers.len(), expected_secs);
            assert!(headers.iter().all(|&h| h != 0xFF));
        }
    }
}
