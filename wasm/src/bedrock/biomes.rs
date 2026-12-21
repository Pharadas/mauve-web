//! Java -> Bedrock numeric biome ID mapping (all 67 vanilla biomes) and `Data3D` (`0x2B`)
//! LevelDB heightmap + 3D paletted biome serializer.
//!
//! Verified against real `bedrock-server-1.26.71.1` LevelDB records:
//! - Heightmap: 512 bytes (`256 * i16 LE`), indexed `(z << 4) | x`, storing `top_y - min_y + 1`
//!   (or `0` if empty column).
//! - Biome sections (bottom-to-top, `num_sections` sections: 24 OW / 8 Nether / 16 End):
//!   - Every section is written explicitly (never interior `0xFF`, because stock BDS 1.26.71.1
//!     treats `0xFF` as a pruned trailing `nullptr` slot and SIGSEGVs if any non-`0xFF` section
//!     follows a `0xFF` section).
//!   - `0x01` (`(0 << 1) | 1`): single uniform biome -> followed immediately by `biome_id: i32 LE`
//!     (no word array and no palette count).
//!   - `(bits << 1) | 1` (`bits ∈ {1, 2, 3, 4, 5, 6, 8, 16}`): packed `u32 LE` words in Bedrock
//!     `XZY` order `(x << 8) | (z << 4) | y`, followed by `palette_len: i32 LE` and `palette_len`
//!     entries of `i32 LE` Bedrock biome IDs.

use horizon_world::{
    heightmap::HeightmapState,
    worldgen::generator::{GeneratorData, ProtoChunk},
};

/// Maps a Java vanilla biome resource location (with or without `"minecraft:"` prefix)
/// to its official Bedrock Edition numeric biome ID (`biome_id_map.json`).
pub fn java_biome_to_bedrock_id(name: &str) -> i32 {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    match short {
        // Core Overworld (0..39)
        "ocean" => 0,
        "plains" => 1,
        "desert" => 2,
        "windswept_hills" => 3,
        "forest" => 4,
        "taiga" => 5,
        "swamp" => 6,
        "river" => 7,
        "nether_wastes" => 8,
        "the_end" | "small_end_islands" | "end_midlands" | "end_highlands" | "end_barrens" => 9,
        "frozen_ocean" => 46,
        "frozen_river" => 11,
        "snowy_plains" => 12,
        "mushroom_fields" => 14,
        "beach" => 16,
        "jungle" => 21,
        "sparse_jungle" => 23,
        "deep_ocean" => 24,
        "stony_shore" => 25,
        "snowy_beach" => 26,
        "birch_forest" => 27,
        "dark_forest" => 29,
        "snowy_taiga" => 30,
        "old_growth_pine_taiga" => 32,
        "windswept_forest" => 34,
        "savanna" => 35,
        "savanna_plateau" => 36,
        "badlands" => 37,
        "wooded_badlands" => 38,

        // Aquatic & Bamboo (40..48)
        "warm_ocean" => 40,
        "deep_warm_ocean" => 41,
        "lukewarm_ocean" => 42,
        "deep_lukewarm_ocean" => 43,
        "cold_ocean" => 44,
        "deep_cold_ocean" => 45,
        "deep_frozen_ocean" => 47,
        "bamboo_jungle" => 48,

        // Mutated variants (128+)
        "sunflower_plains" => 129,
        "windswept_gravelly_hills" => 131,
        "flower_forest" => 132,
        "ice_spikes" => 140,
        "old_growth_birch_forest" => 155,
        "old_growth_spruce_taiga" => 160,
        "windswept_savanna" => 163,
        "eroded_badlands" => 165,

        // 1.16 Nether biomes (178..181)
        "soul_sand_valley" | "soulsand_valley" => 178,
        "crimson_forest" => 179,
        "warped_forest" => 180,
        "basalt_deltas" => 181,

        // 1.18–1.21.4 Caves, Cliffs, Wild, Trails & Pale Garden (182..193)
        "jagged_peaks" => 182,
        "frozen_peaks" => 183,
        "snowy_slopes" => 184,
        "grove" => 185,
        "meadow" => 186,
        "lush_caves" => 187,
        "dripstone_caves" => 188,
        "stony_peaks" => 189,
        "deep_dark" => 190,
        "mangrove_swamp" => 191,
        "cherry_grove" => 192,
        "pale_garden" => 193,

        // Void & unknown fallback -> plains (1)
        "the_void" => 1,
        _ => 1,
    }
}

/// Climate- and name-aware fallback mapping for custom datapack biomes (Terralith, Incendium,
/// Stellarity, CliffTree, WWOO, etc.) so Bedrock clients receive authentic sky/grass/weather
/// and passive mob spawns instead of mapping every custom biome to plains.
pub fn custom_java_biome_to_bedrock_id(name: &str, biome_json: &str) -> i32 {
    if name.starts_with("minecraft:") || !name.contains(':') {
        return java_biome_to_bedrock_id(name);
    }
    let path = name
        .split_once(':')
        .map_or(name, |(_, p)| p)
        .to_ascii_lowercase();

    // Dimension-specific custom biomes first
    if path.contains("nether")
        || path.contains("infernal")
        || path.contains("ash_barrens")
        || path.contains("withered")
        || path.contains("toxic_heap")
        || path.contains("quartz_flats")
        || path.contains("crimson")
        || path.contains("warped")
        || path.contains("soul_")
        || path.contains("basalt")
        || path.contains("magma")
    {
        if path.contains("crimson") || path.contains("scarlet") || path.contains("weeping") {
            return 179; // crimson_forest
        }
        if path.contains("warped") || path.contains("toxic") {
            return 180; // warped_forest
        }
        if path.contains("soul") || path.contains("withered") || path.contains("ash") {
            return 178; // soul_sand_valley
        }
        if path.contains("basalt") || path.contains("volcan") || path.contains("magma") {
            return 181; // basalt_deltas
        }
        return 8; // nether_wastes
    }
    if path.contains("end_")
        || path.contains("_end")
        || path.contains("void")
        || path.contains("chorus")
        || path.contains("astral")
        || path.contains("starlight")
        || path.contains("crystal_crags")
        || path.contains("shadow")
    {
        return 9; // the_end
    }

    // Caves & underground
    if path.contains("deep_dark") || path.contains("sculk") {
        return 190;
    }
    if path.contains("lush") || path.contains("underground_jungle") {
        return 187;
    }
    if path.contains("dripstone") || path.contains("mantle") || path.contains("cave") || path.contains("granite") || path.contains("diorite") || path.contains("andesite") || path.contains("tuff") {
        return 188;
    }

    // Oceans, rivers, beaches
    if path.contains("ocean") || path.contains("sea") || path.contains("coral") || path.contains("reef") || path.contains("lagoon") {
        if path.contains("frozen") || path.contains("ice") || path.contains("glacial") {
            return 47;
        }
        if path.contains("warm") || path.contains("coral") || path.contains("tropical") {
            return 40;
        }
        if path.contains("cold") {
            return 44;
        }
        return if path.contains("deep") { 24 } else { 0 };
    }
    if path.contains("river") || path.contains("creek") || path.contains("stream") {
        return if path.contains("frozen") || path.contains("ice") { 11 } else { 7 };
    }
    if path.contains("beach") || path.contains("shore") || path.contains("coast") || path.contains("cove") {
        if path.contains("snow") || path.contains("frozen") {
            return 26;
        }
        if path.contains("stony") || path.contains("gravel") || path.contains("rock") || path.contains("cliff") {
            return 25;
        }
        return 16;
    }

    // Distinct Overworld biome families
    if path.contains("cherry") || path.contains("sakura") || path.contains("blossom") {
        return 192; // cherry_grove
    }
    if path.contains("pale") {
        return 193; // pale_garden
    }
    if path.contains("mangrove") || path.contains("bayou") {
        return 191; // mangrove_swamp
    }
    if path.contains("swamp") || path.contains("marsh") || path.contains("bog") || path.contains("mire") || path.contains("fen") || path.contains("wetland") {
        return 6; // swamp
    }
    if path.contains("mushroom") || path.contains("fungal") || path.contains("mycel") {
        return 14; // mushroom_fields
    }
    if path.contains("badlands") || path.contains("mesa") || path.contains("bryce") || path.contains("canyon") || path.contains("red_rock") || path.contains("terracotta") || path.contains("painted") {
        return if path.contains("wooded") { 38 } else { 37 };
    }
    if path.contains("desert") || path.contains("dune") || path.contains("oasis") || path.contains("sand") || path.contains("arid") {
        return 2; // desert
    }
    if path.contains("jungle") || path.contains("rainforest") || path.contains("tropical") {
        return if path.contains("bamboo") { 48 } else { 21 };
    }
    if path.contains("savanna") || path.contains("steppe") || path.contains("brushland") || path.contains("shrub") || path.contains("outback") {
        return if path.contains("plateau") || path.contains("highland") { 36 } else { 35 };
    }
    if path.contains("ice") || path.contains("glacier") || path.contains("glacial") || path.contains("frozen") {
        return if path.contains("peak") || path.contains("mountain") { 183 } else { 140 };
    }
    if path.contains("snow") || path.contains("winter") || path.contains("tundra") || path.contains("frost") || path.contains("siberian") || path.contains("arctic") {
        if path.contains("taiga") || path.contains("pine") || path.contains("spruce") || path.contains("forest") {
            return 30; // snowy_taiga
        }
        if path.contains("slope") || path.contains("peak") || path.contains("mountain") || path.contains("alpine") {
            return 184; // snowy_slopes
        }
        return 12; // snowy_plains
    }
    if path.contains("volcan") || path.contains("caldera") || path.contains("stony_peak") || path.contains("crag") || path.contains("slate") {
        return 189; // stony_peaks
    }
    if path.contains("peak") || path.contains("alpine") || path.contains("mountain") || path.contains("cliff") {
        return 182; // jagged_peaks
    }
    if path.contains("birch") || path.contains("aspen") {
        return 27; // birch_forest
    }
    if path.contains("dark") || path.contains("spooky") || path.contains("haunted") || path.contains("moonlight") {
        return 29; // dark_forest
    }
    if path.contains("taiga") || path.contains("pine") || path.contains("spruce") || path.contains("redwood") || path.contains("sequoia") || path.contains("shield") || path.contains("boreal") {
        return 5; // taiga
    }
    if path.contains("meadow") || path.contains("lavender") || path.contains("blooming") || path.contains("flower") || path.contains("valley") || path.contains("orchard") {
        return 186; // meadow
    }
    if path.contains("grove") {
        return 185; // grove
    }
    if path.contains("forest") || path.contains("wood") || path.contains("autumn") || path.contains("maple") || path.contains("thicket") {
        return 4; // forest
    }
    if path.contains("hill") || path.contains("highland") || path.contains("ridge") || path.contains("plateau") {
        return 3; // windswept_hills
    }

    // Climate-based fallback parsed directly from biome JSON `temperature` & `has_precipitation`
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(biome_json) {
        let temp = v.get("temperature").and_then(|t| t.as_f64()).unwrap_or(0.8);
        let precip = v
            .get("has_precipitation")
            .and_then(|p| p.as_bool())
            .unwrap_or(true);
        if temp <= 0.15 {
            return 12; // snowy_plains
        }
        if temp <= 0.35 {
            return 5; // taiga
        }
        if !precip && temp >= 1.5 {
            return 2; // desert
        }
        if !precip && temp >= 1.0 {
            return 35; // savanna
        }
    }
    1 // plains
}

/// Precomputes `gen_biome_id -> bedrock_biome_id` for every biome registered in `GeneratorData`.
pub fn build_gen_biome_to_bedrock(data: &GeneratorData) -> Vec<i32> {
    data.biome_names()
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let json = data.biome_json(horizon_world::worldgen::biome::BiomeId(i as u32));
            custom_java_biome_to_bedrock_id(name, json)
        })
        .collect()
}

/// Returns the smallest valid Bedrock `PalettedStorage` bit width (`1, 2, 3, 4, 5, 6, 8, 16`)
/// capable of indexing `palette_len` entries (`palette_len >= 1`).
#[inline]
pub fn bedrock_bits_for_palette_len(palette_len: usize) -> u8 {
    match palette_len {
        0..=2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=32 => 5,
        33..=64 => 6,
        65..=256 => 8,
        _ => 16,
    }
}

/// Packs 4096 palette indices (already in Bedrock `XZY` order `(x << 8) | (z << 4) | y`)
/// into aligned 32-bit little-endian words (no entry crosses a 32-bit word boundary).
pub fn pack_xzy_words_le(indices: &[u16; 4096], bits: u8, out: &mut Vec<u8>) {
    debug_assert!(matches!(bits, 1 | 2 | 3 | 4 | 5 | 6 | 8 | 16));
    let b = bits as usize;
    let per_word = 32 / b;
    let num_words = 4096_usize.div_ceil(per_word);
    out.reserve(num_words * 4);
    let mask = (1u32 << b) - 1;
    let mut i = 0usize;
    while i < 4096 {
        let end = (i + per_word).min(4096);
        let mut word = 0u32;
        let mut shift = 0usize;
        for &idx in &indices[i..end] {
            word |= (u32::from(idx) & mask) << shift;
            shift += b;
        }
        out.extend_from_slice(&word.to_le_bytes());
        i += per_word;
    }
}

/// Encodes a single 16×16×16 biome section into `Data3D` format given its 4×4×4 Java quart
/// biomes (`64` entries in Java `YZX` quart order: `(qy << 4) | (qz << 2) | qx`).
///
/// Expands each 4×4×4 quart cell across its 4×4×4 block cube in Bedrock `XZY` order
/// `(x << 8) | (z << 4) | y`! Always writes an explicit palette (`0x01` for uniform or
/// `(bits << 1) | 1` for multi-biome) — never `0xFF` — so stock BDS never sees a `nullptr`
/// interior biome subchunk.
pub fn encode_data3d_biome_section(quart_bedrock_ids: &[i32; 64], out: &mut Vec<u8>) {
    // Build compact palette of unique Bedrock biome IDs in this subchunk.
    let mut palette = [0i32; 64];
    let mut pal_len = 0usize;
    let mut quart_idx = [0u16; 64];
    for i in 0..64 {
        let bid = quart_bedrock_ids[i];
        if let Some(pos) = palette[..pal_len].iter().position(|&x| x == bid) {
            quart_idx[i] = pos as u16;
        } else {
            let idx = pal_len as u16;
            palette[pal_len] = bid;
            pal_len += 1;
            quart_idx[i] = idx;
        }
    }

    if pal_len <= 1 {
        // Uniform single-biome subchunk (matches real BDS 1.26.71.1: `0x01` + `biome_id: i32 LE`)
        out.push(0x01);
        out.extend_from_slice(&palette[0].to_le_bytes());
        return;
    }

    // Expand 4x4x4 quart indices into 4096 block indices in Bedrock XZY order: `(x << 8) | (z << 4) | y`.
    let mut xzy_idx = [0u16; 4096];
    for x in 0..16usize {
        let qx = x >> 2;
        let x_off = x << 8;
        for z in 0..16usize {
            let qz = (z >> 2) << 2;
            let xz_off = x_off | (z << 4);
            for y in 0..16usize {
                let qy = (y >> 2) << 4;
                xzy_idx[xz_off | y] = quart_idx[qy | qz | qx];
            }
        }
    }

    let bits = bedrock_bits_for_palette_len(pal_len);
    out.push((bits << 1) | 1); // bit 0 = 1 for Data3D runtime/numeric biome palette
    pack_xzy_words_le(&xzy_idx, bits, out);
    out.extend_from_slice(&(pal_len as i32).to_le_bytes());
    for &bid in &palette[..pal_len] {
        out.extend_from_slice(&bid.to_le_bytes());
    }
}

/// Encodes a full bottom-to-top sequence of `Data3D` 3D biome sections without ever emitting
/// interior `0xFF` entries.
pub fn encode_data3d_biome_sections(sections: &[[i32; 64]], out: &mut Vec<u8>) {
    for quart_ids in sections {
        encode_data3d_biome_section(quart_ids, out);
    }
}

/// Encodes the complete Bedrock LevelDB `Data3D` (`0x2B`) blob for `proto`:
/// 512-byte heightmap + `num_sections` paletted 3D biome sections (bottom-to-top).
#[allow(clippy::too_many_arguments)]
pub fn encode_data3d(
    proto: &ProtoChunk,
    data: &GeneratorData,
    gen_biome_to_bedrock: &[i32],
    num_sections: usize,
    top_non_air_sec: isize,
    sec_has_non_air: &[bool; 24],
    sec_all_non_air: &[bool; 24],
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(512 + num_sections * 16);

    // 1. 512-byte heightmap: 256 * i16 LE in `(z << 4) | x` order, relative to `min_y`.
    let block_states = data.block_states();
    let max_h = (num_sections * 16) as i16;
    let mut heightmap = [0i16; 256];
    if top_non_air_sec >= 0 {
        let start_sec = (top_non_air_sec as usize).min(num_sections.saturating_sub(1));
        for lz in 0..16usize {
            for lx in 0..16usize {
                let col_idx = (lz << 4) | lx;
                let mut h_rel = 0i16;
                'scan: for sec in (0..=start_sec).rev() {
                    if !sec_has_non_air[sec] {
                        continue;
                    }
                    if sec_all_non_air[sec] {
                        h_rel = ((sec + 1) * 16) as i16;
                        break 'scan;
                    }
                    if let Some(s) = proto.terrain.section(sec) {
                        for ly in (0..16usize).rev() {
                            if let Ok(st) = s.get((ly << 8) | col_idx)
                                && !block_states.get(st).is_air()
                            {
                                h_rel = (sec * 16 + ly + 1) as i16;
                                break 'scan;
                            }
                        }
                    }
                }
                heightmap[col_idx] = h_rel.clamp(0, max_h);
            }
        }
    }
    for &h in &heightmap {
        out.extend_from_slice(&h.to_le_bytes());
    }

    // 2. 3D Paletted Biomes per section (bottom-to-top), always explicit (never interior 0xFF).
    for sec in 0..num_sections {
        let mut cur_quarts = [1i32; 64]; // fallback: plains (1)
        if let Some(bsec) = proto.biomes().section(sec) {
            for i in 0..64 {
                cur_quarts[i] = gen_biome_to_bedrock
                    .get(bsec[i].0 as usize)
                    .copied()
                    .unwrap_or(1);
            }
        }
        encode_data3d_biome_section(&cur_quarts, out);
    }
}

/// Fast-path `Data3D` (`0x2B`) encoder reusing precomputed 256-column world top-Y heights
/// (`tops[(lz << 4) | lx]`, `i32::MIN` when empty) so the chunk is never heightmap-scanned twice.
pub fn encode_data3d_with_tops(
    proto: &ProtoChunk,
    gen_biome_to_bedrock: &[i32],
    num_sections: usize,
    tops: &[i32; 256],
    out: &mut Vec<u8>,
) {
    out.clear();
    out.reserve(512 + num_sections * 16);

    let min_y = proto.terrain.min_y();
    let max_h = (num_sections * 16) as i16;
    for &top_y in tops {
        let h_rel: i16 = if top_y == i32::MIN {
            0
        } else {
            (top_y - min_y + 1).clamp(0, i32::from(max_h)) as i16
        };
        out.extend_from_slice(&h_rel.to_le_bytes());
    }

    for sec in 0..num_sections {
        let mut cur_quarts = [1i32; 64];
        if let Some(bsec) = proto.biomes().section(sec) {
            for i in 0..64 {
                cur_quarts[i] = gen_biome_to_bedrock
                    .get(bsec[i].0 as usize)
                    .copied()
                    .unwrap_or(1);
            }
        }
        encode_data3d_biome_section(&cur_quarts, out);
    }
}
