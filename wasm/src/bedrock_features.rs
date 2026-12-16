//! Vanilla Bedrock worldgen parity overlay (`MCPB` v1 only; Java `MCPZ` stays 100% untouched).
//!
//! Deterministically seeded strictly from `(seed, dim, cx, cz)` so `MauveChunkAuditor` canonical
//! SHA-256 hashes remain 100% identical across all peers and workers. Every block state, Layer-1
//! co-location rule, and BlockEntity schema is verified live against stock `bedrock_server 1.26.71.1`:
//!
//! 1. **Fallen Logs / Fallen Trees**: Upright 1–2 block stump + 1 air gap + 3–7 block horizontal
//!    trunk (`pillar_axis: "x"|"z"`), mushrooms on top, side vines (`vine_direction_bits`), moss /
//!    snow cover where biome-appropriate, strictly on solid natural ground and outside structures.
//! 2. **Swamp Huge Mushrooms & Vined/Dying Trees**: Bedrock-exclusive huge red & brown mushrooms
//!    in Swamps (`minecraft:mushroom_stem` + `red_mushroom_block` / `brown_mushroom_block` with
//!    `huge_mushroom_bits`), plus draped vined/dying tree trunks in Forest/Taiga/Dark Forest/Jungle/Swamp.
//! 3. **Snow-Logged Flora (SubChunk Layer 0 + Layer 1)**: Verified live on BDS 1.26.71.1 —
//!    Layer 0 = `minecraft:snow_layer { covered_bit: 1b, height: 0 }`, Layer 1 = snow-loggable
//!    1-block flora (`short_grass`, `fern`, small flowers, mushrooms, `sweet_berry_bush`, `deadbush`).
//! 4. **Real Bedrock `ItemFrame` / `GlowItemFrame` Blocks + BlockEntities (`0x31`)**: Converts Java
//!    `item_frame` / `glow_item_frame` entities (including End City ship Elytras!) into real Bedrock
//!    `minecraft:frame` / `minecraft:glow_frame` blocks + `ItemFrame` / `GlowItemFrame` BEs.
//! 5. **Swamp Hut Potion Cauldrons**: Upgrades Swamp Hut cauldrons into filled Bedrock potion
//!    cauldrons (`cauldron_liquid: "water", fill_level: 2|4|6`) + `Cauldron` BlockEntity (`PotionId`,
//!    `PotionType: 0s`) matching vanilla Bedrock Witch Hut potion probabilities.

use crate::bedrock_blocks::{
    BedrockBlockCache, cauldron_block_nbt, frame_block_nbt, huge_mushroom_block_nbt, log_block_nbt,
    simple_block_nbt, snow_layer_block_nbt, vine_block_nbt,
};
use crate::bedrock_entities::{
    encode_cauldron_be_nbt, encode_item_frame_be_nbt, is_java_item_frame_entity,
};
use crate::bundle::WasmWorldgenBundle;
use horizon_world::{
    heightmap::HeightmapState,
    nbt::{Compound as JavaNbtCompound, JavaString, Tag as JavaNbtTag},
    registry::BlockRegistry,
    worldgen::{generator::ProtoChunk, structure::start::StructureStart},
};
use std::collections::HashMap;
use std::sync::Arc;

// ============================================================================
// Deterministic SplitMix64 PRNG (100% order-independent per `(seed, dim, cx, cz)`)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct ChunkRng(u64);

impl ChunkRng {
    pub fn new(seed: i64, dim: u8, cx: i32, cz: i32, salt: u64) -> Self {
        let mut s = (seed as u64) ^ salt;
        s = s.wrapping_add((u64::from(dim) << 56) ^ 0x9E37_79B9_7F4A_7C15);
        s ^= (cx as u32 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        s = s.rotate_left(27) ^ (cz as u32 as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
        let mut rng = Self(s);
        // Warm up 2 rounds for avalanche across adjacent chunk coordinates
        let _ = rng.next_u64();
        let _ = rng.next_u64();
        rng
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() % (bound as u64)) as usize
    }

    #[inline]
    pub fn range_inclusive(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            return lo;
        }
        lo + self.next_usize(hi - lo + 1)
    }

    #[inline]
    pub fn chance_pct(&mut self, pct: u32) -> bool {
        (self.next_u64() % 100) < u64::from(pct)
    }
}

// ============================================================================
// Sparse Bedrock Chunk Overlay (zero ProtoChunk mutation)
// ============================================================================

/// Sparse Bedrock-only Layer-0 / Layer-1 block overrides & extra Bedrock BlockEntities (`0x31`).
#[derive(Default)]
pub struct BedrockChunkOverlay {
    /// Bitmask of sections (`0..24`) containing any Layer-0 or Layer-1 override.
    pub edited_sec_mask: u32,
    /// `(sec, xzy_cell) -> Bedrock LE-NBT` for Layer 0 (blocks).
    pub layer0: HashMap<(usize, usize), Vec<u8>>,
    /// `(sec, xzy_cell) -> Bedrock LE-NBT` for Layer 1 (extra co-located block: water or snow-logged plant).
    pub layer1: HashMap<(usize, usize), Vec<u8>>,
    /// Extra Bedrock-native BlockEntities (`0x31`): `(world_pos, le_nbt_bytes, is_loot_or_high_value)`.
    pub extra_bes: Vec<([i32; 3], Vec<u8>, bool)>,
    min_y: i32,
    num_sections: usize,
}

impl BedrockChunkOverlay {
    pub fn new(min_y: i32, num_sections: usize) -> Self {
        Self {
            edited_sec_mask: 0,
            layer0: HashMap::new(),
            layer1: HashMap::new(),
            extra_bes: Vec::new(),
            min_y,
            num_sections,
        }
    }

    #[inline]
    pub fn section_has_edits(&self, sec: usize) -> bool {
        sec < 32 && (self.edited_sec_mask & (1u32 << sec)) != 0
    }

    #[inline]
    fn to_sec_xzy(&self, lx: usize, world_y: i32, lz: usize) -> Option<(usize, usize)> {
        if lx >= 16 || lz >= 16 {
            return None;
        }
        let rel_y = world_y - self.min_y;
        if rel_y < 0 || rel_y >= (self.num_sections as i32) * 16 {
            return None;
        }
        let sec = (rel_y >> 4) as usize;
        let ly = (rel_y & 15) as usize;
        let xzy = (lx << 8) | (lz << 4) | ly;
        Some((sec, xzy))
    }

    pub fn set_layer0(&mut self, lx: usize, world_y: i32, lz: usize, nbt: Vec<u8>) {
        if let Some((sec, xzy)) = self.to_sec_xzy(lx, world_y, lz) {
            self.edited_sec_mask |= 1u32 << sec;
            self.layer0.insert((sec, xzy), nbt);
        }
    }

    pub fn set_layer0_and_layer1(
        &mut self,
        lx: usize,
        world_y: i32,
        lz: usize,
        l0_nbt: Vec<u8>,
        l1_nbt: Vec<u8>,
    ) {
        if let Some((sec, xzy)) = self.to_sec_xzy(lx, world_y, lz) {
            self.edited_sec_mask |= 1u32 << sec;
            self.layer0.insert((sec, xzy), l0_nbt);
            self.layer1.insert((sec, xzy), l1_nbt);
        }
    }

    #[inline]
    pub fn has_layer0_override(&self, lx: usize, world_y: i32, lz: usize) -> bool {
        self.to_sec_xzy(lx, world_y, lz)
            .is_some_and(|k| self.layer0.contains_key(&k))
    }
}

// ============================================================================
// Structure Avoidance & Block Classification Helpers
// ============================================================================

#[derive(Clone, Copy)]
struct StructBox {
    min_x: i32,
    min_y: i32,
    min_z: i32,
    max_x: i32,
    max_y: i32,
    max_z: i32,
}

impl StructBox {
    #[inline]
    fn contains_padded(&self, x: i32, y: i32, z: i32, pad: i32) -> bool {
        x >= self.min_x - pad
            && x <= self.max_x + pad
            && y >= self.min_y - pad
            && y <= self.max_y + pad
            && z >= self.min_z - pad
            && z <= self.max_z + pad
    }
}

fn collect_structure_boxes(starts: &[Arc<StructureStart>], cx: i32, cz: i32) -> Vec<StructBox> {
    let c_min_x = cx * 16 - 2;
    let c_max_x = cx * 16 + 17;
    let c_min_z = cz * 16 - 2;
    let c_max_z = cz * 16 + 17;
    let mut boxes = Vec::new();
    for s in starts {
        if s.pieces.is_empty() {
            let bb = &s.bounding_box;
            if bb.min[0] <= bb.max[0]
                && bb.max[0] >= c_min_x
                && bb.min[0] <= c_max_x
                && bb.max[2] >= c_min_z
                && bb.min[2] <= c_max_z
            {
                boxes.push(StructBox {
                    min_x: bb.min[0],
                    min_y: bb.min[1],
                    min_z: bb.min[2],
                    max_x: bb.max[0],
                    max_y: bb.max[1],
                    max_z: bb.max[2],
                });
            }
        } else {
            for p in &s.pieces {
                let pb = p.bounding_box();
                if pb.max[0] >= c_min_x
                    && pb.min[0] <= c_max_x
                    && pb.max[2] >= c_min_z
                    && pb.min[2] <= c_max_z
                {
                    boxes.push(StructBox {
                        min_x: pb.min[0],
                        min_y: pb.min[1],
                        min_z: pb.min[2],
                        max_x: pb.max[0],
                        max_y: pb.max[1],
                        max_z: pb.max[2],
                    });
                }
            }
        }
    }
    boxes
}

#[inline]
fn in_any_structure(boxes: &[StructBox], wx: i32, wy: i32, wz: i32) -> bool {
    boxes.iter().any(|b| b.contains_padded(wx, wy, wz, 1))
}

#[inline]
fn block_name_at<'a>(
    proto: &ProtoChunk,
    reg: &'a BlockRegistry,
    lx: usize,
    world_y: i32,
    lz: usize,
) -> &'a str {
    let min_y = proto.terrain.min_y();
    let max_y = min_y + proto.terrain.height();
    if world_y < min_y || world_y >= max_y {
        return "minecraft:air";
    }
    let st = proto.terrain.block(lx as i32, world_y, lz as i32);
    reg.state(st).map_or("minecraft:air", |s| s.name.as_str())
}

#[inline]
fn is_natural_soil(name: &str) -> bool {
    matches!(
        name,
        "minecraft:grass_block"
            | "minecraft:dirt"
            | "minecraft:podzol"
            | "minecraft:coarse_dirt"
            | "minecraft:rooted_dirt"
            | "minecraft:moss_block"
            | "minecraft:pale_moss_block"
            | "minecraft:mud"
    )
}

#[inline]
fn is_replaceable_surface(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air"
            | "minecraft:cave_air"
            | "minecraft:void_air"
            | "minecraft:short_grass"
            | "minecraft:fern"
            | "minecraft:snow"
            | "minecraft:dead_bush"
            | "minecraft:leaf_litter"
            | "minecraft:pink_petals"
            | "minecraft:wildflowers"
            | "minecraft:moss_carpet"
            | "minecraft:pale_moss_carpet"
            | "minecraft:dandelion"
            | "minecraft:poppy"
            | "minecraft:blue_orchid"
            | "minecraft:allium"
            | "minecraft:azure_bluet"
            | "minecraft:red_tulip"
            | "minecraft:orange_tulip"
            | "minecraft:white_tulip"
            | "minecraft:pink_tulip"
            | "minecraft:oxeye_daisy"
            | "minecraft:cornflower"
            | "minecraft:lily_of_the_valley"
            | "minecraft:red_mushroom"
            | "minecraft:brown_mushroom"
    )
}

#[inline]
fn is_air_like(name: &str) -> bool {
    matches!(name, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

/// Returns `true` for Bedrock 1.26.71.1 snow-loggable 1-block flora (aligned with
/// `MauveBedrockCodec.ALLOWED_LAYER1_BLOCKS` — verified live on `bedrock_server 1.26.71.1`!).
#[inline]
pub fn is_snow_loggable_flora(java_name: &str) -> bool {
    matches!(
        java_name,
        "minecraft:short_grass"
            | "minecraft:fern"
            | "minecraft:dandelion"
            | "minecraft:poppy"
            | "minecraft:blue_orchid"
            | "minecraft:allium"
            | "minecraft:azure_bluet"
            | "minecraft:red_tulip"
            | "minecraft:orange_tulip"
            | "minecraft:white_tulip"
            | "minecraft:pink_tulip"
            | "minecraft:oxeye_daisy"
            | "minecraft:cornflower"
            | "minecraft:lily_of_the_valley"
            | "minecraft:red_mushroom"
            | "minecraft:brown_mushroom"
            | "minecraft:sweet_berry_bush"
            | "minecraft:dead_bush"
    )
}

#[inline]
pub fn is_snowy_bedrock_biome(biome_id: i32) -> bool {
    matches!(
        biome_id,
        12  // snowy_plains
        | 26 // snowy_beach
        | 30 // snowy_taiga
        | 140 // ice_spikes
        | 182 // jagged_peaks
        | 183 // frozen_peaks
        | 184 // snowy_slopes
        | 185 // grove
    )
}

/// Computes the highest non-air block Y for each `(lz << 4) | lx` column (or `i32::MIN` if empty).
fn compute_surface_top_y(proto: &ProtoChunk, bundle: &WasmWorldgenBundle) -> [i32; 256] {
    let mut tops = [i32::MIN; 256];
    let num_sections = (proto.terrain.height() / 16).clamp(1, 24) as usize;
    let min_y = proto.terrain.min_y();
    let block_states = bundle.data.block_states();

    let mut sec_non_air = [false; 24];
    let mut top_sec: isize = -1;
    for sec in 0..num_sections {
        if let Some(s) = proto.terrain.section(sec) {
            let (pal, cnts, _, _) = s.raw_palette_parts();
            if pal
                .iter()
                .zip(cnts)
                .any(|(&st, &cnt)| cnt > 0 && !block_states.get(st).is_air())
            {
                sec_non_air[sec] = true;
                top_sec = sec as isize;
            }
        }
    }
    if top_sec < 0 {
        return tops;
    }

    for lz in 0..16usize {
        for lx in 0..16usize {
            let col = (lz << 4) | lx;
            'scan: for sec in (0..=(top_sec as usize)).rev() {
                if !sec_non_air[sec] {
                    continue;
                }
                if let Some(s) = proto.terrain.section(sec) {
                    for ly in (0..16usize).rev() {
                        if let Ok(st) = s.get((ly << 8) | col)
                            && !block_states.get(st).is_air()
                        {
                            tops[col] = min_y + (sec as i32) * 16 + (ly as i32);
                            break 'scan;
                        }
                    }
                }
            }
        }
    }
    tops
}

/// Finds ground Y below leaves/canopy for `(lx, lz)` starting from `top_y` downward.
fn find_ground_y(
    proto: &ProtoChunk,
    reg: &BlockRegistry,
    lx: usize,
    lz: usize,
    top_y: i32,
) -> Option<i32> {
    if top_y == i32::MIN {
        return None;
    }
    let min_y = proto.terrain.min_y();
    let mut y = top_y;
    let limit = (top_y - 24).max(min_y);
    while y >= limit {
        let name = block_name_at(proto, reg, lx, y, lz);
        if is_natural_soil(name) {
            return Some(y);
        }
        if !is_replaceable_surface(name)
            && !name.ends_with("_leaves")
            && name != "minecraft:vine"
            && name != "minecraft:snow_block"
        {
            return None;
        }
        y -= 1;
    }
    None
}

// ============================================================================
// Pass 1: Real Bedrock `ItemFrame` / `GlowItemFrame` Conversion
// ============================================================================

fn get_nbt_str(c: &JavaNbtCompound, key: &str) -> Option<String> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::String(s)) => Some(s.to_string_lossy()),
        _ => None,
    }
}

fn get_nbt_i32(c: &JavaNbtCompound, key: &str) -> Option<i32> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::Int(v)) => Some(*v),
        Some(JavaNbtTag::Byte(v)) => Some(i32::from(*v)),
        Some(JavaNbtTag::Short(v)) => Some(i32::from(*v)),
        _ => None,
    }
}

fn get_nbt_f32(c: &JavaNbtCompound, key: &str) -> Option<f32> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::Float(bits)) => Some(f32::from_bits(*bits)),
        Some(JavaNbtTag::Double(bits)) => Some(f64::from_bits(*bits) as f32),
        _ => None,
    }
}

/// Converts Java `item_frame` / `glow_item_frame` entities (such as End City ship Elytras!)
/// into real Bedrock `minecraft:frame` / `minecraft:glow_frame` Layer-0 blocks + `ItemFrame` /
/// `GlowItemFrame` BlockEntities (`0x31`).
pub fn convert_item_frame_entities(
    entities: &[JavaNbtCompound],
    cx: i32,
    cz: i32,
    overlay: &mut BedrockChunkOverlay,
) -> usize {
    let mut converted = 0usize;
    for ent in entities {
        if converted >= 8 {
            break; // Respect MauveBedrockCodec max 8 ItemFrames/chunk
        }
        let Some(raw_id) = get_nbt_str(ent, "id") else {
            continue;
        };
        if !is_java_item_frame_entity(&raw_id) {
            continue;
        }
        let is_glow = raw_id.strip_prefix("minecraft:").unwrap_or(&raw_id) == "glow_item_frame";

        // Resolve tile coordinates (`TileX/Y/Z` preferred, else floored `Pos`)
        let (bx, by, bz) = if let (Some(tx), Some(ty), Some(tz)) = (
            get_nbt_i32(ent, "TileX"),
            get_nbt_i32(ent, "TileY"),
            get_nbt_i32(ent, "TileZ"),
        ) {
            (tx, ty, tz)
        } else if let Some(JavaNbtTag::List(pos)) = ent.get(&JavaString::from("Pos")) {
            if pos.len() < 3 {
                continue;
            }
            let coord = |t: &JavaNbtTag| -> Option<i32> {
                match t {
                    JavaNbtTag::Double(bits) => Some(f64::from_bits(*bits).floor() as i32),
                    JavaNbtTag::Float(bits) => Some(f32::from_bits(*bits).floor() as i32),
                    _ => None,
                }
            };
            let (Some(px), Some(py), Some(pz)) = (coord(&pos[0]), coord(&pos[1]), coord(&pos[2]))
            else {
                continue;
            };
            (px, py, pz)
        } else {
            continue;
        };

        if (bx >> 4) != cx || (bz >> 4) != cz {
            continue;
        }
        let lx = (bx & 15) as usize;
        let lz = (bz & 15) as usize;

        // Java `Facing` (0=down,1=up,2=north,3=south,4=west,5=east) matches Bedrock `facing_direction`!
        let facing = get_nbt_i32(ent, "Facing").unwrap_or(2).clamp(0, 5);
        let item_id = ent.get(&JavaString::from("Item")).and_then(|t| match t {
            JavaNbtTag::Compound(ic) => get_nbt_str(ic, "id"),
            _ => None,
        });
        let is_map = item_id
            .as_deref()
            .is_some_and(|s| s.ends_with("filled_map") || s.ends_with(":map"));
        let rot = get_nbt_i32(ent, "ItemRotation").unwrap_or(0) as i8;
        let drop_chance = get_nbt_f32(ent, "ItemDropChance").unwrap_or(1.0);

        overlay.set_layer0(lx, by, lz, frame_block_nbt(is_glow, facing, is_map));
        let be_nbt = encode_item_frame_be_nbt(is_glow, [bx, by, bz], item_id.as_deref(), rot, drop_chance);
        overlay
            .extra_bes
            .push(([bx, by, bz], be_nbt, item_id.is_some()));
        converted += 1;
    }
    converted
}

// ============================================================================
// Pass 2: Swamp Hut Potion Cauldrons
// ============================================================================

/// Deterministically selects a vanilla Bedrock Swamp Hut cauldron `(PotionId, fill_level)`
/// matching Bedrock's exact Witch Hut potion distribution:
/// 25% Healing (21), 25% Poison (25), 15% Swiftness (14), 10% Slowness (17),
/// 10% Weakness (34), 10% Strength (31), 3% Water Breathing (19), 2% Fire Resistance (12).
pub fn roll_swamp_hut_cauldron_potion(rng: &mut ChunkRng) -> (i16, i32) {
    let roll = rng.next_usize(100);
    let potion_id: i16 = if roll < 25 {
        21 // Healing
    } else if roll < 50 {
        25 // Poison
    } else if roll < 65 {
        14 // Swiftness
    } else if roll < 75 {
        17 // Slowness
    } else if roll < 85 {
        34 // Weakness
    } else if roll < 95 {
        31 // Strength
    } else if roll < 98 {
        19 // Water Breathing
    } else {
        12 // Fire Resistance
    };
    let fill_level = match rng.next_usize(3) {
        0 => 2, // 1/3 full
        1 => 4, // 2/3 full
        _ => 6, // full
    };
    (potion_id, fill_level)
}

fn populate_swamp_hut_cauldrons(
    proto: &ProtoChunk,
    reg: &BlockRegistry,
    starts: &[Arc<StructureStart>],
    cx: i32,
    cz: i32,
    rng: &mut ChunkRng,
    overlay: &mut BedrockChunkOverlay,
) {
    let c_min_x = cx * 16;
    let c_max_x = c_min_x + 15;
    let c_min_z = cz * 16;
    let c_max_z = c_min_z + 15;
    let min_y = proto.terrain.min_y();
    let max_y = min_y + proto.terrain.height() - 1;

    for s in starts {
        let short = s.name.strip_prefix("minecraft:").unwrap_or(&s.name);
        if short != "swamp_hut" {
            continue;
        }
        let mut bb = s.bounding_box;
        if !s.pieces.is_empty() {
            let mut umin = [i32::MAX; 3];
            let mut umax = [i32::MIN; 3];
            for p in &s.pieces {
                let pb = p.bounding_box();
                for k in 0..3 {
                    if pb.min[k] < umin[k] { umin[k] = pb.min[k]; }
                    if pb.max[k] > umax[k] { umax[k] = pb.max[k]; }
                }
            }
            if umin[0] <= umax[0] {
                bb.min = umin;
                bb.max = umax;
            }
        }
        let x0 = bb.min[0].max(c_min_x);
        let x1 = bb.max[0].min(c_max_x);
        let z0 = bb.min[2].max(c_min_z);
        let z1 = bb.max[2].min(c_max_z);
        let y0 = bb.min[1].max(min_y);
        let y1 = bb.max[1].min(max_y);
        if x0 > x1 || z0 > z1 || y0 > y1 {
            continue;
        }
        for wy in y0..=y1 {
            for wz in z0..=z1 {
                for wx in x0..=x1 {
                    let lx = (wx - c_min_x) as usize;
                    let lz = (wz - c_min_z) as usize;
                    if block_name_at(proto, reg, lx, wy, lz) == "minecraft:cauldron" {
                        let (potion_id, fill_level) = roll_swamp_hut_cauldron_potion(rng);
                        overlay.set_layer0(lx, wy, lz, cauldron_block_nbt("water", fill_level));
                        let be_nbt = encode_cauldron_be_nbt([wx, wy, wz], potion_id, 0);
                        overlay.extra_bes.push(([wx, wy, wz], be_nbt, false));
                    }
                }
            }
        }
    }
}

// ============================================================================
// Pass 3: Fallen Logs / Fallen Trees (Signature Bedrock Feature)
// ============================================================================

#[derive(Clone, Copy)]
struct FallenTreeSpec {
    log_primary: &'static str,
    log_secondary: Option<&'static str>,
    min_len: usize,
    max_len: usize,
    chance_pct: u32,
    allow_mushrooms: bool,
    allow_vines: bool,
    allow_moss: bool,
    allow_snow: bool,
}

fn fallen_tree_spec_for_biome(bedrock_biome_id: i32) -> Option<FallenTreeSpec> {
    match bedrock_biome_id {
        // Forest, Flower Forest, Windswept Forest
        4 | 132 | 34 => Some(FallenTreeSpec {
            log_primary: "minecraft:oak_log",
            log_secondary: Some("minecraft:birch_log"),
            min_len: 4,
            max_len: 6,
            chance_pct: 30,
            allow_mushrooms: true,
            allow_vines: true,
            allow_moss: false,
            allow_snow: false,
        }),
        // Birch Forest, Old Growth Birch Forest
        27 | 155 => Some(FallenTreeSpec {
            log_primary: "minecraft:birch_log",
            log_secondary: None,
            min_len: 5,
            max_len: 7,
            chance_pct: 32,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: false,
            allow_snow: false,
        }),
        // Taiga
        5 => Some(FallenTreeSpec {
            log_primary: "minecraft:spruce_log",
            log_secondary: None,
            min_len: 5,
            max_len: 7,
            chance_pct: 30,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: false,
            allow_snow: false,
        }),
        // Old Growth Pine / Spruce Taiga
        32 | 160 => Some(FallenTreeSpec {
            log_primary: "minecraft:spruce_log",
            log_secondary: None,
            min_len: 5,
            max_len: 7,
            chance_pct: 35,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: true,
            allow_snow: false,
        }),
        // Snowy Taiga
        30 => Some(FallenTreeSpec {
            log_primary: "minecraft:spruce_log",
            log_secondary: None,
            min_len: 5,
            max_len: 7,
            chance_pct: 28,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: false,
            allow_snow: true,
        }),
        // Jungle, Sparse Jungle, Bamboo Jungle
        21 | 23 | 48 => Some(FallenTreeSpec {
            log_primary: "minecraft:jungle_log",
            log_secondary: None,
            min_len: 4,
            max_len: 7,
            chance_pct: 30,
            allow_mushrooms: true,
            allow_vines: true,
            allow_moss: false,
            allow_snow: false,
        }),
        // Dark Forest
        29 => Some(FallenTreeSpec {
            log_primary: "minecraft:dark_oak_log",
            log_secondary: None,
            min_len: 4,
            max_len: 6,
            chance_pct: 32,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: false,
            allow_snow: false,
        }),
        // Swamp
        6 => Some(FallenTreeSpec {
            log_primary: "minecraft:oak_log",
            log_secondary: None,
            min_len: 4,
            max_len: 6,
            chance_pct: 28,
            allow_mushrooms: true,
            allow_vines: true,
            allow_moss: false,
            allow_snow: false,
        }),
        // Pale Garden
        193 => Some(FallenTreeSpec {
            log_primary: "minecraft:pale_oak_log",
            log_secondary: None,
            min_len: 4,
            max_len: 6,
            chance_pct: 24,
            allow_mushrooms: true,
            allow_vines: false,
            allow_moss: false,
            allow_snow: false,
        }),
        _ => None,
    }
}

/// Vine direction bit pointing FROM `(vx, vz)` TOWARD adjacent `(tx, tz)`:
/// Bedrock `vine_direction_bits`: `south=1, west=2, north=4, east=8`.
#[inline]
fn vine_bits_toward(vx: i32, vz: i32, tx: i32, tz: i32) -> i32 {
    if tz > vz {
        1 // target is to the SOUTH
    } else if tx < vx {
        2 // target is to the WEST
    } else if tz < vz {
        4 // target is to the NORTH
    } else if tx > vx {
        8 // target is to the EAST
    } else {
        0
    }
}

#[allow(clippy::too_many_arguments)]
fn place_fallen_log(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    tops: &[i32; 256],
    struct_boxes: &[StructBox],
    cx: i32,
    cz: i32,
    rng: &mut ChunkRng,
    overlay: &mut BedrockChunkOverlay,
) -> bool {
    let reg = bundle.data.registry();
    let sample_top = tops[(8 << 4) | 8];
    if sample_top == i32::MIN {
        return false;
    }
    let gen_bio = proto.biome_id_at(cx * 16 + 8, sample_top, cz * 16 + 8);
    let bed_bio = bundle
        .gen_biome_to_bedrock
        .get(gen_bio.0 as usize)
        .copied()
        .unwrap_or(1);
    let Some(spec) = fallen_tree_spec_for_biome(bed_bio) else {
        return false;
    };
    if !rng.chance_pct(spec.chance_pct) {
        return false;
    }

    let log_name = match spec.log_secondary {
        Some(sec) if rng.chance_pct(25) => sec,
        _ => spec.log_primary,
    };
    let use_vines = spec.allow_vines && log_name != "minecraft:birch_log";

    let dirs: [(i32, i32, &str); 4] = [(1, 0, "x"), (-1, 0, "x"), (0, 1, "z"), (0, -1, "z")];
    let max_y = proto.terrain.min_y() + proto.terrain.height() - 3;

    // Try up to 8 candidate placements strictly inside `1..=14`
    for _ in 0..8 {
        let (dx, dz, axis) = dirs[rng.next_usize(4)];
        let log_len = rng.range_inclusive(spec.min_len, spec.max_len);
        let stump_h = if rng.chance_pct(30) { 2 } else { 1 };
        let total_span = (log_len + 2) as i32; // stump(0) + gap(1) + log(2..2+log_len)

        // Pick starting `(sx, sz)` so every block `[0..total_span)` remains inside `1..=14`
        let (sx_lo, sx_hi) = if dx > 0 {
            (1i32, (15 - total_span).max(1))
        } else if dx < 0 {
            (total_span.min(14), 14i32)
        } else {
            (1i32, 14i32)
        };
        let (sz_lo, sz_hi) = if dz > 0 {
            (1i32, (15 - total_span).max(1))
        } else if dz < 0 {
            (total_span.min(14), 14i32)
        } else {
            (1i32, 14i32)
        };
        if sx_lo > sx_hi || sz_lo > sz_hi {
            continue;
        }
        let sx = rng.range_inclusive(sx_lo as usize, sx_hi as usize) as i32;
        let sz = rng.range_inclusive(sz_lo as usize, sz_hi as usize) as i32;

        let Some(ground_y) = find_ground_y(proto, reg, sx as usize, sz as usize, tops[((sz as usize) << 4) | (sx as usize)]) else {
            continue;
        };
        let base_y = ground_y + 1;
        if base_y <= proto.terrain.min_y() + 1 || base_y >= max_y {
            continue;
        }

        // Validate every cell along stump + gap + horizontal log
        let mut valid = true;
        for step in 0..total_span {
            let lx = (sx + dx * step) as usize;
            let lz = (sz + dz * step) as usize;
            let wx = cx * 16 + lx as i32;
            let wz = cz * 16 + lz as i32;

            if in_any_structure(struct_boxes, wx, base_y, wz) {
                valid = false;
                break;
            }
            if overlay.has_layer0_override(lx, base_y, lz) {
                valid = false;
                break;
            }
            // Stump (step 0) and every horizontal log (step >= 2) MUST rest on solid natural ground!
            if step != 1 {
                let under = block_name_at(proto, reg, lx, base_y - 1, lz);
                if !is_natural_soil(under) {
                    valid = false;
                    break;
                }
            }
            // Target cell must be replaceable (never overwrite standing trees, stone hills, or water)
            let at_cell = block_name_at(proto, reg, lx, base_y, lz);
            if !is_replaceable_surface(at_cell) {
                valid = false;
                break;
            }
            if step == 0 && stump_h == 2 {
                let above = block_name_at(proto, reg, lx, base_y + 1, lz);
                if !is_replaceable_surface(above) || in_any_structure(struct_boxes, wx, base_y + 1, wz) {
                    valid = false;
                    break;
                }
            }
        }
        if !valid {
            continue;
        }

        // Commit fallen tree!
        let vertical_log = log_block_nbt(log_name, "y");
        let horiz_log = log_block_nbt(log_name, axis);

        // 1. Stump (height 1 or 2)
        for h in 0..stump_h {
            overlay.set_layer0(sx as usize, base_y + h as i32, sz as usize, vertical_log.clone());
        }

        // 2. Gap at step 1: clear any grass/snow cleanly to air if replaceable non-air
        let gap_x = (sx + dx) as usize;
        let gap_z = (sz + dz) as usize;
        if !is_air_like(block_name_at(proto, reg, gap_x, base_y, gap_z)) {
            overlay.set_layer0(gap_x, base_y, gap_z, simple_block_nbt("minecraft:air"));
        }

        // 3. Horizontal trunk (steps 2..total_span) + Bedrock embellishments
        let (px, pz) = if dx != 0 { (0i32, 1i32) } else { (1i32, 0i32) };
        for step in 2..total_span {
            let lx = sx + dx * step;
            let lz = sz + dz * step;
            overlay.set_layer0(lx as usize, base_y, lz as usize, horiz_log.clone());

            // Top embellishments (mushrooms, moss carpet, snow)
            let above_name = block_name_at(proto, reg, lx as usize, base_y + 1, lz as usize);
            if is_air_like(above_name) && !overlay.has_layer0_override(lx as usize, base_y + 1, lz as usize) {
                if spec.allow_mushrooms && rng.chance_pct(24) {
                    let mush = if rng.chance_pct(50) {
                        "minecraft:red_mushroom"
                    } else {
                        "minecraft:brown_mushroom"
                    };
                    overlay.set_layer0(lx as usize, base_y + 1, lz as usize, simple_block_nbt(mush));
                } else if spec.allow_moss && rng.chance_pct(35) {
                    overlay.set_layer0(
                        lx as usize,
                        base_y + 1,
                        lz as usize,
                        simple_block_nbt("minecraft:moss_carpet"),
                    );
                } else if spec.allow_snow && rng.chance_pct(65) {
                    overlay.set_layer0(
                        lx as usize,
                        base_y + 1,
                        lz as usize,
                        snow_layer_block_nbt(0, false),
                    );
                }
            }

            // Side vines draped along horizontal log (oak in Forest/Swamp, jungle in Jungle)
            if use_vines {
                for sign in [-1i32, 1i32] {
                    if !rng.chance_pct(50) {
                        continue;
                    }
                    let vx = lx + px * sign;
                    let vz = lz + pz * sign;
                    if !(0..16).contains(&vx) || !(0..16).contains(&vz) {
                        continue;
                    }
                    let wx = cx * 16 + vx;
                    let wz = cz * 16 + vz;
                    if in_any_structure(struct_boxes, wx, base_y, wz) {
                        continue;
                    }
                    if is_air_like(block_name_at(proto, reg, vx as usize, base_y, vz as usize))
                        && !overlay.has_layer0_override(vx as usize, base_y, vz as usize)
                    {
                        let bits = vine_bits_toward(vx, vz, lx, lz);
                        if bits != 0 {
                            overlay.set_layer0(vx as usize, base_y, vz as usize, vine_block_nbt(bits));
                        }
                    }
                }
            }
        }
        return true;
    }
    false
}

// ============================================================================
// Pass 4: Swamp Huge Mushrooms & Vined / Dying Trees
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn place_swamp_huge_mushroom(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    tops: &[i32; 256],
    struct_boxes: &[StructBox],
    cx: i32,
    cz: i32,
    rng: &mut ChunkRng,
    overlay: &mut BedrockChunkOverlay,
) -> bool {
    let reg = bundle.data.registry();
    let sample_top = tops[(8 << 4) | 8];
    if sample_top == i32::MIN {
        return false;
    }
    let gen_bio = proto.biome_id_at(cx * 16 + 8, sample_top, cz * 16 + 8);
    let bed_bio = bundle
        .gen_biome_to_bedrock
        .get(gen_bio.0 as usize)
        .copied()
        .unwrap_or(1);
    if bed_bio != 6 {
        return false; // Swamp only
    }
    if !rng.chance_pct(32) {
        return false;
    }

    let is_red = rng.chance_pct(45);
    let stem_h = rng.range_inclusive(4, 6) as i32;
    let max_y = proto.terrain.min_y() + proto.terrain.height() - 2;

    // Keep center strictly within `3..=12` so full 5×5 brown cap stays inside `[1..=14]`
    for _ in 0..6 {
        let sx = rng.range_inclusive(3, 12) as i32;
        let sz = rng.range_inclusive(3, 12) as i32;
        let Some(ground_y) = find_ground_y(proto, reg, sx as usize, sz as usize, tops[((sz as usize) << 4) | (sx as usize)]) else {
            continue;
        };
        let base_y = ground_y + 1;
        if base_y + stem_h + 1 >= max_y {
            continue;
        }
        let under = block_name_at(proto, reg, sx as usize, ground_y, sz as usize);
        if !matches!(
            under,
            "minecraft:grass_block" | "minecraft:dirt" | "minecraft:mud" | "minecraft:podzol"
        ) {
            continue;
        }

        // Verify stem column & cap clearance + structure avoidance
        let cap_rad = if is_red { 1i32 } else { 2i32 };
        let cap_y_lo = if is_red { base_y + stem_h - 3 } else { base_y + stem_h };
        let cap_y_hi = base_y + stem_h;
        let mut clear = true;
        for h in 0..stem_h {
            let y = base_y + h;
            if in_any_structure(struct_boxes, cx * 16 + sx, y, cz * 16 + sz)
                || overlay.has_layer0_override(sx as usize, y, sz as usize)
                || !is_replaceable_surface(block_name_at(proto, reg, sx as usize, y, sz as usize))
            {
                clear = false;
                break;
            }
        }
        if !clear {
            continue;
        }
        'cap_chk: for y in cap_y_lo..=cap_y_hi {
            for dz in -cap_rad..=cap_rad {
                for dx in -cap_rad..=cap_rad {
                    if !is_red && dx.abs() == 2 && dz.abs() == 2 {
                        continue;
                    }
                    let lx = (sx + dx) as usize;
                    let lz = (sz + dz) as usize;
                    if in_any_structure(struct_boxes, cx * 16 + sx + dx, y, cz * 16 + sz + dz)
                        || overlay.has_layer0_override(lx, y, lz)
                        || !is_replaceable_surface(block_name_at(proto, reg, lx, y, lz))
                    {
                        clear = false;
                        break 'cap_chk;
                    }
                }
            }
        }
        if !clear {
            continue;
        }

        // Place stem
        let stem_nbt = huge_mushroom_block_nbt("minecraft:mushroom_stem", 10);
        for h in 0..stem_h {
            overlay.set_layer0(sx as usize, base_y + h, sz as usize, stem_nbt.clone());
        }

        // Place cap with accurate Bedrock `huge_mushroom_bits`
        if is_red {
            // Top 3×3 cap at `base_y + stem_h`
            for dz in -1..=1i32 {
                for dx in -1..=1i32 {
                    let bits = match (dx, dz) {
                        (-1, -1) => 1,
                        (0, -1) => 2,
                        (1, -1) => 3,
                        (-1, 0) => 4,
                        (0, 0) => 5,
                        (1, 0) => 6,
                        (-1, 1) => 7,
                        (0, 1) => 8,
                        (1, 1) => 9,
                        _ => 14,
                    };
                    overlay.set_layer0(
                        (sx + dx) as usize,
                        base_y + stem_h,
                        (sz + dz) as usize,
                        huge_mushroom_block_nbt("minecraft:red_mushroom_block", bits),
                    );
                }
            }
            // Side skirt walls (`base_y + stem_h - 3 ..= base_y + stem_h - 1`)
            for y in (base_y + stem_h - 3)..(base_y + stem_h) {
                for dz in -1..=1i32 {
                    for dx in -1..=1i32 {
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        if dx.abs() == 1 && dz.abs() == 1 {
                            continue; // hollow corners on vanilla red cap skirt
                        }
                        let bits = match (dx, dz) {
                            (0, -1) => 2,
                            (-1, 0) => 4,
                            (1, 0) => 6,
                            (0, 1) => 8,
                            _ => 14,
                        };
                        overlay.set_layer0(
                            (sx + dx) as usize,
                            y,
                            (sz + dz) as usize,
                            huge_mushroom_block_nbt("minecraft:red_mushroom_block", bits),
                        );
                    }
                }
            }
        } else {
            // Classic 5×5 rounded flat brown cap (21 blocks)
            let y = base_y + stem_h;
            for dz in -2..=2i32 {
                for dx in -2..=2i32 {
                    if dx.abs() == 2 && dz.abs() == 2 {
                        continue;
                    }
                    let bits = match (dx, dz) {
                        (-2, -1) | (-1, -2) => 1,
                        (0, -2) => 2,
                        (2, -1) | (1, -2) => 3,
                        (-2, 0) => 4,
                        (2, 0) => 6,
                        (-2, 1) | (-1, 2) => 7,
                        (0, 2) => 8,
                        (2, 1) | (1, 2) => 9,
                        _ => 5, // inner top
                    };
                    overlay.set_layer0(
                        (sx + dx) as usize,
                        y,
                        (sz + dz) as usize,
                        huge_mushroom_block_nbt("minecraft:brown_mushroom_block", bits),
                    );
                }
            }
        }
        return true;
    }
    false
}

/// Drapes vines on 1 existing standing tree trunk in Forest/Taiga/Dark Forest/Jungle/Swamp
/// (~18% of chunks) to match Vanilla Bedrock's signature vined/dying trees.
#[allow(clippy::too_many_arguments)]
fn apply_vined_dying_tree(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    tops: &[i32; 256],
    struct_boxes: &[StructBox],
    cx: i32,
    cz: i32,
    rng: &mut ChunkRng,
    overlay: &mut BedrockChunkOverlay,
) -> bool {
    let reg = bundle.data.registry();
    let sample_top = tops[(8 << 4) | 8];
    if sample_top == i32::MIN {
        return false;
    }
    let gen_bio = proto.biome_id_at(cx * 16 + 8, sample_top, cz * 16 + 8);
    let bed_bio = bundle
        .gen_biome_to_bedrock
        .get(gen_bio.0 as usize)
        .copied()
        .unwrap_or(1);
    if !matches!(bed_bio, 4 | 5 | 6 | 21 | 29 | 32 | 160) {
        return false;
    }
    if !rng.chance_pct(20) {
        return false;
    }

    // Collect candidate standing trunks inside `1..=14`
    let mut trunks: Vec<(usize, i32, usize)> = Vec::new();
    for lz in 1..15usize {
        for lx in 1..15usize {
            let top = tops[(lz << 4) | lx];
            if top == i32::MIN {
                continue;
            }
            let min_scan = (top - 16).max(proto.terrain.min_y() + 1);
            for y in min_scan..=top {
                let name = block_name_at(proto, reg, lx, y, lz);
                if matches!(
                    name,
                    "minecraft:oak_log"
                        | "minecraft:spruce_log"
                        | "minecraft:dark_oak_log"
                        | "minecraft:jungle_log"
                ) && is_natural_soil(block_name_at(proto, reg, lx, y - 1, lz))
                    && !in_any_structure(struct_boxes, cx * 16 + lx as i32, y, cz * 16 + lz as i32)
                {
                    trunks.push((lx, y, lz));
                    break;
                }
            }
        }
    }
    if trunks.is_empty() {
        return false;
    }
    let (tx, base_y, tz) = trunks[rng.next_usize(trunks.len())];
    let mut placed_any = false;
    let max_y = proto.terrain.min_y() + proto.terrain.height() - 1;
    for h in 0..8i32 {
        let y = base_y + h;
        if y >= max_y {
            break;
        }
        let tname = block_name_at(proto, reg, tx, y, tz);
        if !tname.ends_with("_log") {
            break;
        }
        for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let vx = (tx as i32 + dx) as usize;
            let vz = (tz as i32 + dz) as usize;
            if in_any_structure(struct_boxes, cx * 16 + vx as i32, y, cz * 16 + vz as i32) {
                continue;
            }
            if is_air_like(block_name_at(proto, reg, vx, y, vz))
                && !overlay.has_layer0_override(vx, y, vz)
            {
                let bits = vine_bits_toward(vx as i32, vz as i32, tx as i32, tz as i32);
                overlay.set_layer0(vx, y, vz, vine_block_nbt(bits));
                placed_any = true;
            }
        }
    }
    placed_any
}

// ============================================================================
// Pass 5: Snow-Logged Flora (Layer 0 = `snow_layer{covered_bit:1b}`, Layer 1 = Plant)
// ============================================================================

/// Converts sky-exposed snow-loggable 1-block flora in snowy Bedrock biomes into real BDS
/// 1.26.71.1 snow-logged blocks:
/// - **Layer 0**: `minecraft:snow_layer { covered_bit: 1b, height: 0 }`
/// - **Layer 1**: the plant's mapped Bedrock NBT (`minecraft:short_grass`, `minecraft:fern`, etc.)
fn apply_snow_logged_flora(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    block_cache: &mut BedrockBlockCache,
    tops: &[i32; 256],
    struct_boxes: &[StructBox],
    cx: i32,
    cz: i32,
    overlay: &mut BedrockChunkOverlay,
) -> usize {
    let reg = bundle.data.registry();
    let snow_covered_nbt = snow_layer_block_nbt(0, true);
    let mut count = 0usize;

    for lz in 0..16usize {
        for lx in 0..16usize {
            let top_y = tops[(lz << 4) | lx];
            if top_y == i32::MIN {
                continue;
            }
            if overlay.has_layer0_override(lx, top_y, lz) {
                continue;
            }
            let wx = cx * 16 + lx as i32;
            let wz = cz * 16 + lz as i32;
            if in_any_structure(struct_boxes, wx, top_y, wz) {
                continue;
            }
            let gen_bio = proto.biome_id_at(wx, top_y, wz);
            let bed_bio = bundle
                .gen_biome_to_bedrock
                .get(gen_bio.0 as usize)
                .copied()
                .unwrap_or(1);
            if !is_snowy_bedrock_biome(bed_bio) {
                continue;
            }
            let st = proto.terrain.block(lx as i32, top_y, lz as i32);
            let name = reg.state(st).map_or("", |s| s.name.as_str());
            if !is_snow_loggable_flora(name) {
                continue;
            }
            let plant_nbt = block_cache.get_or_map(reg, st.0).nbt.clone();
            overlay.set_layer0_and_layer1(lx, top_y, lz, snow_covered_nbt.clone(), plant_nbt);
            count += 1;
        }
    }
    count
}

// ============================================================================
// Main Entry Point (called solely by `bedrock::encode_mcpb_v1`)
// ============================================================================

/// Builds the complete deterministic Bedrock parity overlay for `(seed, dim, cx, cz)`.
/// Java `MCPZ` never invokes this module.
#[allow(clippy::too_many_arguments)]
pub fn build_bedrock_parity_overlay(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    block_cache: &mut BedrockBlockCache,
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
    decorated: bool,
    starts: &[Arc<StructureStart>],
) -> BedrockChunkOverlay {
    let min_y = proto.terrain.min_y();
    let num_sections = (proto.terrain.height() / 16).clamp(1, 24) as usize;
    let mut overlay = BedrockChunkOverlay::new(min_y, num_sections);

    // Pass 1: Real Bedrock ItemFrame / GlowItemFrame conversion (ALL dimensions — End City Elytras!)
    if !proto.entities.is_empty() {
        let _ = convert_item_frame_entities(&proto.entities, cx, cz, &mut overlay);
    }

    if dim != 0 || !decorated {
        return overlay;
    }

    let reg = bundle.data.registry();

    // Pass 2: Swamp Hut Potion Cauldrons
    if !starts.is_empty() {
        let mut cauldron_rng = ChunkRng::new(seed, dim, cx, cz, 0xCA01_D204_BEEF_1111);
        populate_swamp_hut_cauldrons(proto, reg, starts, cx, cz, &mut cauldron_rng, &mut overlay);
    }

    let tops = compute_surface_top_y(proto, bundle);
    let struct_boxes = collect_structure_boxes(starts, cx, cz);

    // Pass 3: Fallen Logs / Fallen Trees
    let mut log_rng = ChunkRng::new(seed, dim, cx, cz, 0xFA11_E410_6733_2222);
    let _ = place_fallen_log(
        proto,
        bundle,
        &tops,
        &struct_boxes,
        cx,
        cz,
        &mut log_rng,
        &mut overlay,
    );

    // Pass 4a: Swamp Huge Mushrooms
    let mut mush_rng = ChunkRng::new(seed, dim, cx, cz, 0x57A9_B540_0000_3333);
    let _ = place_swamp_huge_mushroom(
        proto,
        bundle,
        &tops,
        &struct_boxes,
        cx,
        cz,
        &mut mush_rng,
        &mut overlay,
    );

    // Pass 4b: Vined / Dying Trees
    let mut vine_rng = ChunkRng::new(seed, dim, cx, cz, 0xD1E0_77EE_5555_4444);
    let _ = apply_vined_dying_tree(
        proto,
        bundle,
        &tops,
        &struct_boxes,
        cx,
        cz,
        &mut vine_rng,
        &mut overlay,
    );

    // Pass 5: Snow-Logged Flora (Layer 0 = snow_layer{covered_bit:1b}, Layer 1 = plant)
    let _ = apply_snow_logged_flora(
        proto,
        bundle,
        block_cache,
        &tops,
        &struct_boxes,
        cx,
        cz,
        &mut overlay,
    );

    overlay
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bedrock::{BedrockAuditStats, encode_subchunk_v8_from_yzx_with_overlay};
    use crate::bedrock_blocks::{TAG_COMPOUND, TAG_END, TAG_STRING, map_java_state_to_bedrock};
    use crate::bedrock_entities::{
        encode_bedrock_entities_from_slice, encode_block_entities_0x31_from_slice_with_extras,
    };

    #[test]
    fn item_frame_entities_convert_to_bedrock_blocks_and_bes_without_armor_stands() {
        let mut elytra_item = JavaNbtCompound::new();
        elytra_item.insert("id".into(), JavaNbtTag::String("minecraft:elytra".into()));
        elytra_item.insert("count".into(), JavaNbtTag::Int(1));

        let mut frame_ent = JavaNbtCompound::new();
        frame_ent.insert("id".into(), JavaNbtTag::String("minecraft:item_frame".into()));
        frame_ent.insert("TileX".into(), JavaNbtTag::Int(20)); // chunk cx=1, lx=4
        frame_ent.insert("TileY".into(), JavaNbtTag::Int(80)); // sec=(80 - (-64))/16 = 9, ly=0
        frame_ent.insert("TileZ".into(), JavaNbtTag::Int(-11)); // chunk cz=-1, lz=5
        frame_ent.insert("Facing".into(), JavaNbtTag::Byte(3)); // south
        frame_ent.insert("ItemRotation".into(), JavaNbtTag::Byte(2)); // 90.0 deg
        frame_ent.insert("Item".into(), JavaNbtTag::Compound(elytra_item));

        let mut map_item = JavaNbtCompound::new();
        map_item.insert("id".into(), JavaNbtTag::String("minecraft:filled_map".into()));
        map_item.insert("Count".into(), JavaNbtTag::Byte(1));

        let mut glow_ent = JavaNbtCompound::new();
        glow_ent.insert("id".into(), JavaNbtTag::String("minecraft:glow_item_frame".into()));
        glow_ent.insert("TileX".into(), JavaNbtTag::Int(21));
        glow_ent.insert("TileY".into(), JavaNbtTag::Int(80));
        glow_ent.insert("TileZ".into(), JavaNbtTag::Int(-11));
        glow_ent.insert("Facing".into(), JavaNbtTag::Byte(1)); // up
        glow_ent.insert("Item".into(), JavaNbtTag::Compound(map_item));

        let ents = vec![frame_ent, glow_ent];
        let mut overlay = BedrockChunkOverlay::new(-64, 24);
        let converted = convert_item_frame_entities(&ents, 1, -1, &mut overlay);
        assert_eq!(converted, 2);
        assert!(overlay.section_has_edits(9));
        assert_eq!(overlay.extra_bes.len(), 2);

        // Verify Layer-0 blocks are real minecraft:frame and minecraft:glow_frame
        let f0 = overlay.layer0.get(&(9, (4 << 8) | (5 << 4) | 0)).unwrap();
        assert!(f0.windows(b"minecraft:frame".len()).any(|w| w == b"minecraft:frame"));
        assert!(f0.windows(b"facing_direction".len()).any(|w| w == b"facing_direction"));
        let f1 = overlay.layer0.get(&(9, (5 << 8) | (5 << 4) | 0)).unwrap();
        assert!(f1.windows(b"minecraft:glow_frame".len()).any(|w| w == b"minecraft:glow_frame"));

        // Verify 0x31 BEs contain ItemFrame+elytra and GlowItemFrame+filled_map
        let mut be_out = Vec::new();
        let (be_cnt, loot_cnt) = encode_block_entities_0x31_from_slice_with_extras(
            &[],
            |_, _, _| "minecraft:air",
            &overlay.extra_bes,
            1,
            -1,
            &mut be_out,
        );
        assert_eq!(be_cnt, 2);
        assert_eq!(loot_cnt, 2);
        assert!(be_out.windows(b"ItemFrame".len()).any(|w| w == b"ItemFrame"));
        assert!(be_out.windows(b"GlowItemFrame".len()).any(|w| w == b"GlowItemFrame"));
        assert!(be_out.windows(b"minecraft:elytra".len()).any(|w| w == b"minecraft:elytra"));
        assert!(be_out.windows(b"minecraft:filled_map".len()).any(|w| w == b"minecraft:filled_map"));

        // Verify NO fake minecraft:armor_stand actors are emitted!
        let actors = encode_bedrock_entities_from_slice(&ents, 42, 2, 1, -1);
        assert!(actors.is_empty(), "item_frame/glow_item_frame must NOT emit armor_stand actors");
    }

    #[test]
    fn snow_logged_flora_and_waterlogged_stairs_coexist_in_subchunk_v8_layer1() {
        let states_json = r#"{
            "states": [
                [true,  false, false, false, {"id": "minecraft:air"}],
                [false, false, true,  true,  {"id": "minecraft:grass_block"}],
                [false, true,  true,  true,  {"id": "minecraft:oak_stairs", "properties": {"facing": "east", "half": "bottom", "waterlogged": "true"}}],
                [false, false, false, false, {"id": "minecraft:short_grass"}],
                [false, false, false, false, {"id": "minecraft:poppy"}]
            ],
            "defaults": {
                "minecraft:air": 0,
                "minecraft:grass_block": 1,
                "minecraft:oak_stairs": 2,
                "minecraft:short_grass": 3,
                "minecraft:poppy": 4
            }
        }"#;
        let reg = BlockRegistry::from_facts_json_bytes(states_json.as_bytes()).unwrap().0;

        let mut yzx = [0u32; 4096];
        yzx[(0 << 8) | (0 << 4) | 0] = 1; // grass_block
        yzx[(1 << 8) | (2 << 4) | 3] = 2; // waterlogged oak_stairs at (x=3, y=1, z=2)
        yzx[(1 << 8) | (4 << 4) | 5] = 3; // short_grass at (x=5, y=1, z=4)
        yzx[(1 << 8) | (6 << 4) | 7] = 4; // poppy at (x=7, y=1, z=6)

        // Overlay snow-logging at (x=5, y=1, z=4) and (x=7, y=1, z=6):
        // Layer 0 = snow_layer{covered_bit: 1b, height: 0}, Layer 1 = short_grass / poppy!
        let mut overlay = BedrockChunkOverlay::new(0, 16);
        overlay.set_layer0_and_layer1(5, 1, 4, snow_layer_block_nbt(0, true), simple_block_nbt("minecraft:short_grass"));
        overlay.set_layer0_and_layer1(7, 1, 6, snow_layer_block_nbt(0, true), simple_block_nbt("minecraft:poppy"));

        let mut cache = BedrockBlockCache::new();
        let mut stats = BedrockAuditStats::default();
        let mut out = Vec::new();
        let has_l1 = encode_subchunk_v8_from_yzx_with_overlay(
            &yzx,
            0,
            Some(&overlay),
            &reg,
            &mut cache,
            &mut stats,
            &mut out,
        );
        assert!(has_l1);
        assert_eq!(out[0], 8);
        assert_eq!(out[1], 2);

        // Verify SubChunk blob contains snow_layer + covered_bit in Layer 0, AND water + short_grass + poppy in Layer 1!
        assert!(out.windows(b"minecraft:snow_layer".len()).any(|w| w == b"minecraft:snow_layer"));
        assert!(out.windows(b"covered_bit".len()).any(|w| w == b"covered_bit"));
        assert!(out.windows(b"minecraft:water".len()).any(|w| w == b"minecraft:water"));
        assert!(out.windows(b"minecraft:short_grass".len()).any(|w| w == b"minecraft:short_grass"));
        assert!(out.windows(b"minecraft:poppy".len()).any(|w| w == b"minecraft:poppy"));

        // Walk the exact SubChunk v8 structure to verify 0 trailing bytes & valid Layer 1 palette size = 4 (air, water, short_grass, poppy)
        fn skip_compound(buf: &[u8], mut p: usize) -> usize {
            assert_eq!(buf[p], TAG_COMPOUND);
            p += 1;
            let nlen = u16::from_le_bytes([buf[p], buf[p + 1]]) as usize;
            p += 2 + nlen;
            skip_body(buf, p)
        }
        fn skip_body(buf: &[u8], mut p: usize) -> usize {
            loop {
                let tid = buf[p];
                p += 1;
                if tid == TAG_END { return p; }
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
                    TAG_COMPOUND => skip_body(buf, p),
                    _ => panic!("unexpected tag {tid}"),
                };
            }
        }
        let mut p = 2usize;
        let mut pal_lens = Vec::new();
        for _ in 0..2 {
            let hdr = out[p];
            p += 1;
            assert_eq!(hdr & 1, 0);
            let bits = (hdr >> 1) as usize;
            let pw = 32 / bits;
            let nw = (4096 + pw - 1) / pw;
            p += nw * 4;
            let plen = i32::from_le_bytes(out[p..p + 4].try_into().unwrap()) as usize;
            p += 4;
            pal_lens.push(plen);
            for _ in 0..plen {
                p = skip_compound(&out, p);
            }
        }
        assert_eq!(p, out.len());
        assert_eq!(pal_lens[1], 4, "Layer 1 must have [air, water, short_grass, poppy]");
    }

    #[test]
    fn swamp_hut_cauldron_potions_and_fallen_tree_specs_are_valid_and_deterministic() {
        let mut r1 = ChunkRng::new(12345, 0, -4, 9, 0xCA01_D204_BEEF_1111);
        let mut r2 = ChunkRng::new(12345, 0, -4, 9, 0xCA01_D204_BEEF_1111);
        for _ in 0..200 {
            let (pid1, fill1) = roll_swamp_hut_cauldron_potion(&mut r1);
            let (pid2, fill2) = roll_swamp_hut_cauldron_potion(&mut r2);
            assert_eq!((pid1, fill1), (pid2, fill2), "must be 100% deterministic");
            assert!(
                matches!(pid1, 12 | 14 | 17 | 19 | 21 | 25 | 31 | 34),
                "unexpected potion_id {pid1}"
            );
            assert!(matches!(fill1, 2 | 4 | 6));
        }

        // Verify Cauldron block + BE encoding
        let cb = cauldron_block_nbt("water", 4);
        assert!(cb.windows(b"cauldron_liquid".len()).any(|w| w == b"cauldron_liquid"));
        assert!(cb.windows(b"fill_level".len()).any(|w| w == b"fill_level"));
        let cbe = encode_cauldron_be_nbt([10, 66, -20], 21, 0);
        assert!(cbe.windows(b"Cauldron".len()).any(|w| w == b"Cauldron"));
        assert!(cbe.windows(b"PotionId".len()).any(|w| w == b"PotionId"));
        assert!(cbe.windows(b"PotionType".len()).any(|w| w == b"PotionType"));

        // Verify fallen tree specs across all forest/taiga/jungle/swamp/dark_forest/pale_garden biomes
        for (biome_id, expected_log) in [
            (4, "minecraft:oak_log"),
            (132, "minecraft:oak_log"),
            (34, "minecraft:oak_log"),
            (27, "minecraft:birch_log"),
            (155, "minecraft:birch_log"),
            (5, "minecraft:spruce_log"),
            (32, "minecraft:spruce_log"),
            (160, "minecraft:spruce_log"),
            (30, "minecraft:spruce_log"),
            (21, "minecraft:jungle_log"),
            (23, "minecraft:jungle_log"),
            (48, "minecraft:jungle_log"),
            (29, "minecraft:dark_oak_log"),
            (6, "minecraft:oak_log"),
            (193, "minecraft:pale_oak_log"),
        ] {
            let spec = fallen_tree_spec_for_biome(biome_id)
                .unwrap_or_else(|| panic!("missing fallen tree spec for biome {biome_id}"));
            assert_eq!(spec.log_primary, expected_log);
            assert!(spec.min_len >= 3 && spec.max_len <= 7);
        }
        assert!(fallen_tree_spec_for_biome(2).is_none()); // desert has no fallen logs
        assert!(fallen_tree_spec_for_biome(0).is_none()); // ocean has no fallen logs

        // Verify vine direction bits point toward log on all 4 sides
        assert_eq!(vine_bits_toward(5, 4, 5, 5), 1); // north of log -> south bit (1)
        assert_eq!(vine_bits_toward(6, 5, 5, 5), 2); // east of log -> west bit (2)
        assert_eq!(vine_bits_toward(5, 6, 5, 5), 4); // south of log -> north bit (4)
        assert_eq!(vine_bits_toward(4, 5, 5, 5), 8); // west of log -> east bit (8)

        // Verify huge mushroom block mapping includes huge_mushroom_bits
        let red_cap = map_java_state_to_bedrock(
            "minecraft:red_mushroom_block",
            &[("up".into(), "true".into()), ("north".into(), "true".into())],
        );
        assert!(red_cap.nbt.windows(b"huge_mushroom_bits".len()).any(|w| w == b"huge_mushroom_bits"));
        let stem = map_java_state_to_bedrock("minecraft:mushroom_stem", &[]);
        assert!(stem.nbt.windows(b"huge_mushroom_bits".len()).any(|w| w == b"huge_mushroom_bits"));

        // Verify snowy biomes & snow-loggable flora allowlist
        assert!(is_snowy_bedrock_biome(30)); // snowy_taiga
        assert!(is_snowy_bedrock_biome(12)); // snowy_plains
        assert!(!is_snowy_bedrock_biome(1)); // plains
        assert!(is_snow_loggable_flora("minecraft:short_grass"));
        assert!(is_snow_loggable_flora("minecraft:fern"));
        assert!(is_snow_loggable_flora("minecraft:poppy"));
        assert!(!is_snow_loggable_flora("minecraft:tall_grass")); // 2-block plants are NOT snow-logged
    }
}
