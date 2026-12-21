//! Mauve Multi-Threaded Browser-Tab Rust-WASM 1:1 Mojang 1.18.2–26.3+ Worldgen Co-Processor.
//!
//! Powered directly by `horizon-world::worldgen::OverworldGenerator` compiled to `wasm32-unknown-unknown`:
//!   - 100% 1:1 Mojang Overworld, Nether, The End, Superflat, Large Biomes, and Amplified
//!     generation (6D multi-noise biomes, full density router DAG, flooded/lava aquifers,
//!     `Beardifier`, `MaterialSurface`, cave/canyon carvers, full 3×3 decoration, finalized
//!     structure mobs, block entities, structure starts, heightmaps, and exact directional Mojang lighting).
//!   - Offloaded 1:1 vanilla `/locate structure` (Eyes of Ender, Cartographer Explorer Maps,
//!     Dolphin Treasure) and `/locate biome` (`findClosestBiome3d`) queries.
//!   - Pure, order-independent `OriginDelta` cross-chunk assembly with conflict-free priority
//!     tiers, exact `LeavesBlock` distance relaxation, and smooth bounded LRU cache eviction.

#![allow(static_mut_refs)]

pub mod bedrock;
pub mod java;
pub mod locate;
pub mod map;

pub use java::{bundle, datapack, decorate, light, wire};

pub use bundle::{
    WIRE_FLAG_BIOMES_4096, WIRE_FLAG_FIXED_SIZE_LONGS, WIRE_FLAG_NBT_NAMED_ROOT,
    WIRE_FLAG_SECTION_FLUID_CNT, WasmWorldgenBundle,
};
pub use wire::{McpvTrailer, compute_undecorated_proto_fnv, read_varint, write_varint};

use decorate::{CachedProto, DecorateScratch, OriginDelta};
use flate2::{Compress, Compression, FlushCompress, Status};
use horizon_core::position::ChunkPos;
use horizon_world::{
    heightmap::HeightmapState,
    nbt::{
        Compound as NbtCompound, JavaString, Limits as NbtLimits, Tag as NbtTag,
        write_network as nbt_write_network,
    },
    worldgen::{
        generator::{FlatSettings, GeneratorWorker, OverworldGenerator, ProtoChunk, StructureMobs},
        structure::legacy::PieceRandom,
    },
};
use light::LightScratch;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub const NUM_SECTIONS: usize = 24;
pub const TOTAL_BLOCKS: usize = NUM_SECTIONS * 4096;
pub const MIN_Y: i32 = -64;
pub const WORLD_HEIGHT: i32 = 384;

pub const LEVEL_TYPE_NORMAL: u32 = 0;
pub const LEVEL_TYPE_FLAT: u32 = 1;
pub const LEVEL_TYPE_LARGE_BIOMES: u32 = 2;
pub const LEVEL_TYPE_AMPLIFIED: u32 = 3;

fn preset_name_for_level_type(level_type: u32) -> &'static str {
    match level_type {
        LEVEL_TYPE_FLAT => "minecraft:flat",
        LEVEL_TYPE_LARGE_BIOMES => "minecraft:large_biomes",
        LEVEL_TYPE_AMPLIFIED => "minecraft:amplified",
        _ => "minecraft:normal",
    }
}

/// Exact Minecraft 26.3 Classic Superflat preset (`data/minecraft/worldgen/world_preset/flat.json`).
fn classic_flat_settings() -> FlatSettings {
    FlatSettings {
        layers: vec![
            ("minecraft:bedrock".to_string(), 1),
            ("minecraft:dirt".to_string(), 2),
            ("minecraft:grass_block".to_string(), 1),
        ],
        biome: "minecraft:plains".to_string(),
        structure_overrides: Some(vec![
            "minecraft:strongholds".to_string(),
            "minecraft:villages".to_string(),
        ]),
        features: false,
        lakes: false,
    }
}

/// Encodes an entity or block-entity NBT compound for the `MCPE` trailer using the target
/// Minecraft version's native wire NBT framing:
/// - `1.20.2+` (`named_root == false`): nameless root compound (`0x0A ...`)
/// - `1.18.2–1.20.1` (`named_root == true`, `WIRE_FLAG_NBT_NAMED_ROOT`): named empty root (`0x0A 0x00 0x00 ...`)
fn encode_mcpe_compound(compound: &NbtCompound, named_root: bool) -> Option<Vec<u8>> {
    let bytes = nbt_write_network(&NbtTag::Compound(compound.clone()), NbtLimits::saved()).ok()?;
    if named_root && !bytes.is_empty() && bytes[0] == 0x0A {
        let mut named = Vec::with_capacity(bytes.len() + 2);
        named.push(0x0A);
        named.push(0x00);
        named.push(0x00);
        named.extend_from_slice(&bytes[1..]);
        Some(named)
    } else {
        Some(bytes)
    }
}

/// Deterministic, zero-filesystem `StructureMobs` finalizer for WASM worldgen.
///
/// Mirrors vanilla `Mob.finalizeSpawn(..., MobSpawnType.STRUCTURE, ...)` for structure-placed
/// mobs flagged with `horizon:finalize` (Woodland Mansion vindicators/evokers, Bastion piglins
/// & piglin brutes, Ocean Ruin drowned, Swamp Hut witches & black cats, Village villagers,
/// Pillager Outpost pillagers, etc.) using the region's deterministic `PieceRandom`.
struct WasmStructureMobs {
    protocol_version: u32,
}

impl WasmStructureMobs {
    fn new(protocol_version: u32) -> Self {
        Self { protocol_version }
    }

    fn villager_type_for_biome(biome: &str) -> &'static str {
        match biome.strip_prefix("minecraft:").unwrap_or(biome) {
            "badlands" | "desert" | "eroded_badlands" | "wooded_badlands" => "minecraft:desert",
            "bamboo_jungle" | "jungle" | "sparse_jungle" => "minecraft:jungle",
            "savanna_plateau" | "savanna" | "windswept_savanna" => "minecraft:savanna",
            "deep_frozen_ocean" | "frozen_ocean" | "frozen_river" | "ice_spikes"
            | "snowy_beach" | "snowy_taiga" | "snowy_plains" | "grove" | "snowy_slopes"
            | "frozen_peaks" | "jagged_peaks" => "minecraft:snow",
            "swamp" | "mangrove_swamp" => "minecraft:swamp",
            "old_growth_spruce_taiga"
            | "old_growth_pine_taiga"
            | "windswept_gravelly_hills"
            | "windswept_hills"
            | "taiga"
            | "windswept_forest" => "minecraft:taiga",
            _ => "minecraft:plains",
        }
    }

    fn set_equipment_if_empty(&self, nbt: &mut NbtCompound, slot: &str, item_id: &str) {
        if self.protocol_version >= 770 {
            // MC 1.21.5+ (Protocol >= 770): `equipment` compound (`mainhand`, `offhand`, `head`, `chest`, `legs`, `feet`)
            let k_eq = JavaString::from("equipment");
            let k_slot = JavaString::from(slot);
            if let Some(NbtTag::Compound(eq)) = nbt.get_mut(&k_eq) {
                eq.entry(k_slot).or_insert_with(|| {
                    let mut item = NbtCompound::new();
                    item.insert("id".into(), NbtTag::String(item_id.into()));
                    item.insert("count".into(), NbtTag::Int(1));
                    NbtTag::Compound(item)
                });
            } else {
                let mut item = NbtCompound::new();
                item.insert("id".into(), NbtTag::String(item_id.into()));
                item.insert("count".into(), NbtTag::Int(1));
                let mut eq = NbtCompound::new();
                eq.insert(k_slot, NbtTag::Compound(item));
                nbt.insert(k_eq, NbtTag::Compound(eq));
            }
        } else {
            // MC 1.18.2–1.21.4 (Protocol < 770): `HandItems` / `ArmorItems` lists
            let (list_key, idx, len) = match slot {
                "mainhand" => ("HandItems", 0usize, 2usize),
                "offhand" => ("HandItems", 1, 2),
                "feet" => ("ArmorItems", 0, 4),
                "legs" => ("ArmorItems", 1, 4),
                "chest" => ("ArmorItems", 2, 4),
                "head" => ("ArmorItems", 3, 4),
                _ => return,
            };
            let key = JavaString::from(list_key);
            if !matches!(nbt.get(&key), Some(NbtTag::List(_))) {
                let empty = vec![NbtTag::Compound(NbtCompound::new()); len];
                nbt.insert(key.clone(), NbtTag::List(empty));
            }
            if let Some(NbtTag::List(list)) = nbt.get_mut(&key) {
                while list.len() < len {
                    list.push(NbtTag::Compound(NbtCompound::new()));
                }
                if matches!(&list[idx], NbtTag::Compound(c) if c.is_empty()) {
                    let mut item = NbtCompound::new();
                    item.insert("id".into(), NbtTag::String(item_id.into()));
                    item.insert("Count".into(), NbtTag::Byte(1));
                    list[idx] = NbtTag::Compound(item);
                }
            }
        }
    }
}

impl StructureMobs for WasmStructureMobs {
    fn finalize(
        &self,
        nbt: &mut NbtCompound,
        biome: &str,
        structures: &[String],
        random: &mut dyn PieceRandom,
    ) -> bool {
        // Strip legacy template-only keys no modern entity loads (mirrors Horizon's StructureMobFinalizer).
        for key in [
            "CatType",
            "OwnerUUID",
            "Riches",
            "Willing",
            "food_level",
            "lastRestock",
        ] {
            nbt.remove(&JavaString::from(key));
        }

        let raw_id = match nbt.get(&JavaString::from("id")) {
            Some(NbtTag::String(s)) => s.to_string_lossy(),
            _ => return true,
        };
        let short_id = raw_id.strip_prefix("minecraft:").unwrap_or(&raw_id);

        match short_id {
            "vindicator" => {
                self.set_equipment_if_empty(nbt, "mainhand", "minecraft:iron_axe");
            }
            "piglin_brute" => {
                self.set_equipment_if_empty(nbt, "mainhand", "minecraft:golden_axe");
            }
            "piglin" => {
                let is_baby = matches!(nbt.get(&JavaString::from("IsBaby")), Some(NbtTag::Byte(1)));
                if !is_baby {
                    for (slot, item) in [
                        ("head", "minecraft:golden_helmet"),
                        ("chest", "minecraft:golden_chestplate"),
                        ("legs", "minecraft:golden_leggings"),
                        ("feet", "minecraft:golden_boots"),
                    ] {
                        if random.float() < 0.1 {
                            self.set_equipment_if_empty(nbt, slot, item);
                        }
                    }
                }
            }
            "pillager" => {
                self.set_equipment_if_empty(nbt, "mainhand", "minecraft:crossbow");
            }
            "wither_skeleton" => {
                self.set_equipment_if_empty(nbt, "mainhand", "minecraft:stone_sword");
            }
            "skeleton" | "stray" | "bogged" | "parched" => {
                self.set_equipment_if_empty(nbt, "mainhand", "minecraft:bow");
            }
            "drowned" => {
                if f64::from(random.float()) > 0.9 {
                    let weapon = if random.int(16) < 10 {
                        "minecraft:trident"
                    } else {
                        "minecraft:fishing_rod"
                    };
                    self.set_equipment_if_empty(nbt, "mainhand", weapon);
                }
                if random.float() < 0.03 {
                    self.set_equipment_if_empty(nbt, "offhand", "minecraft:nautilus_shell");
                }
            }
            "villager" | "zombie_villager" => {
                let vtype = Self::villager_type_for_biome(biome);
                let k_vd = JavaString::from("VillagerData");
                if let Some(NbtTag::Compound(vd)) = nbt.get_mut(&k_vd) {
                    vd.insert("type".into(), NbtTag::String(vtype.into()));
                    vd.entry("profession".into())
                        .or_insert_with(|| NbtTag::String("minecraft:none".into()));
                    vd.entry("level".into()).or_insert(NbtTag::Int(1));
                } else {
                    let mut vd = NbtCompound::new();
                    vd.insert("type".into(), NbtTag::String(vtype.into()));
                    vd.insert("profession".into(), NbtTag::String("minecraft:none".into()));
                    vd.insert("level".into(), NbtTag::Int(1));
                    nbt.insert(k_vd, NbtTag::Compound(vd));
                }
            }
            "cat" => {
                const CAT_VARIANTS: [&str; 11] = [
                    "minecraft:tabby",
                    "minecraft:black",
                    "minecraft:red",
                    "minecraft:siamese",
                    "minecraft:british_shorthair",
                    "minecraft:calico",
                    "minecraft:persian",
                    "minecraft:ragdoll",
                    "minecraft:white",
                    "minecraft:jellie",
                    "minecraft:all_black",
                ];
                let in_swamp_hut = structures
                    .iter()
                    .any(|s| s == "minecraft:swamp_hut" || s == "swamp_hut");
                let variant = if in_swamp_hut {
                    "minecraft:all_black"
                } else {
                    let idx = (random.int(CAT_VARIANTS.len() as i32) as usize) % CAT_VARIANTS.len();
                    CAT_VARIANTS[idx]
                };
                nbt.insert("variant".into(), NbtTag::String(variant.into()));
            }
            "witch" => {
                nbt.insert("CanJoinRaid".into(), NbtTag::Byte(1));
            }
            "sheep" => {
                if !nbt.contains_key(&JavaString::from("Color")) {
                    let roll = random.int(100);
                    let color: i8 = if roll < 5 {
                        15 // black
                    } else if roll < 10 {
                        7 // gray
                    } else if roll < 15 {
                        8 // light_gray
                    } else if roll < 18 {
                        12 // brown
                    } else if random.int(500) == 0 {
                        6 // pink
                    } else {
                        0 // white
                    };
                    nbt.insert("Color".into(), NbtTag::Byte(color));
                }
            }
            "horse" if !nbt.contains_key(&JavaString::from("Variant")) => {
                let color = random.int(7) & 0xFF;
                let markings = random.int(5) & 0xFF;
                nbt.insert("Variant".into(), NbtTag::Int(color | (markings << 8)));
            }
            _ => {}
        }
        true
    }
}

/// Seed-bound generator + per-thread worker state (Overworld eager; Nether & End lazy).
pub struct WasmSeedState {
    pub bundle: Arc<WasmWorldgenBundle>,
    pub seed: i64,
    pub level_type: u32,
    pub generate_structures: bool,
    structure_mobs: Arc<dyn StructureMobs>,
    pub generator: OverworldGenerator,
    pub worker: GeneratorWorker,
    nether_gen: Option<OverworldGenerator>,
    nether_worker: Option<GeneratorWorker>,
    end_gen: Option<OverworldGenerator>,
    end_worker: Option<GeneratorWorker>,
    /// Strictly undecorated `ProtoChunk`s (never mutated after `generate_proto`).
    proto_caches: [HashMap<(i32, i32), CachedProto>; 3],
    /// Pure per-origin decoration deltas (`(ox, oz) -> OriginDelta`).
    origin_deltas: [HashMap<(i32, i32), OriginDelta>; 3],
    /// Assembled decorated chunks kept briefly for cross-border lighting & leaf neighbor reads.
    decorated_caches: [HashMap<(i32, i32), (ProtoChunk, u64)>; 3],
    access_clock: u64,
    decorate_scratch: DecorateScratch,
    light_scratch: Option<LightScratch>,
    bedrock_block_cache: Option<bedrock::blocks::BedrockBlockCache>,
    bedrock_scratch: Option<bedrock::BedrockEncodeScratch>,
    zlib_fast: Compress,
}

/// Appends an RFC 1950 zlib (`Compression::fast()`) stream of `input` onto `out` using a reused
/// `flate2::Compress` instance (eliminating the ~260 KiB deflate state malloc/zero/free per chunk!).
fn compress_zlib_fast_into(
    comp: &mut Compress,
    input: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), String> {
    comp.reset();
    let mut in_off = 0usize;
    let mut stalled_buf_errs = 0u32;
    // Fast-path reserve: compressed chunks are typically 15–35% of raw size
    out.reserve((input.len() / 2).max(4096) + 64);
    loop {
        let before_in = comp.total_in() as usize;
        let before_out = out.len();
        if out.capacity() - out.len() < 4096 {
            out.reserve(8192);
        }
        match comp.compress_vec(&input[in_off..], out, FlushCompress::Finish) {
            Ok(Status::StreamEnd) => return Ok(()),
            Ok(Status::Ok) => {
                let consumed = (comp.total_in() as usize).saturating_sub(before_in);
                in_off += consumed;
                stalled_buf_errs = 0;
                out.reserve(8192);
            }
            Ok(Status::BufError) => {
                let consumed = (comp.total_in() as usize).saturating_sub(before_in);
                in_off += consumed;
                let made_progress = consumed > 0 || out.len() > before_out;
                if made_progress {
                    stalled_buf_errs = 0;
                } else {
                    stalled_buf_errs += 1;
                    if stalled_buf_errs > 4 {
                        return Err("zlib compression stalled on BufError".to_owned());
                    }
                }
                let grow = (out.capacity() - out.len()).max(8192) + 8192;
                out.reserve(grow);
            }
            Err(e) => return Err(format!("zlib compression error: {e}")),
        }
    }
}

impl WasmSeedState {
    pub fn new(bundle: Arc<WasmWorldgenBundle>, seed: i64) -> Result<Self, String> {
        Self::new_with_world_settings(bundle, seed, LEVEL_TYPE_NORMAL, true, None)
    }

    pub fn new_with_spawn(
        bundle: Arc<WasmWorldgenBundle>,
        seed: i64,
        known_spawn: Option<[i32; 2]>,
    ) -> Result<Self, String> {
        Self::new_with_world_settings(bundle, seed, LEVEL_TYPE_NORMAL, true, known_spawn)
    }

    pub fn new_with_world_settings(
        bundle: Arc<WasmWorldgenBundle>,
        seed: i64,
        level_type: u32,
        generate_structures: bool,
        known_spawn: Option<[i32; 2]>,
    ) -> Result<Self, String> {
        let lt = level_type.min(LEVEL_TYPE_AMPLIFIED);
        let generator = if lt == LEVEL_TYPE_FLAT {
            OverworldGenerator::flat(
                bundle.data.clone(),
                seed,
                &classic_flat_settings(),
                generate_structures,
            )
            .map_err(|e| e.to_string())?
        } else {
            OverworldGenerator::for_world_with_settings_and_spawn(
                bundle.data.clone(),
                seed,
                preset_name_for_level_type(lt),
                "minecraft:overworld",
                generate_structures,
                None,
                known_spawn,
            )
            .map_err(|e| e.to_string())?
        };
        let structure_mobs: Arc<dyn StructureMobs> =
            Arc::new(WasmStructureMobs::new(bundle.protocol_version));
        let mut worker = generator.worker();
        worker.set_structure_mobs(structure_mobs.clone());
        Ok(Self {
            bundle,
            seed,
            level_type: lt,
            generate_structures,
            structure_mobs,
            generator,
            worker,
            nether_gen: None,
            nether_worker: None,
            end_gen: None,
            end_worker: None,
            proto_caches: [HashMap::with_capacity(256), HashMap::new(), HashMap::new()],
            origin_deltas: [HashMap::with_capacity(256), HashMap::new(), HashMap::new()],
            decorated_caches: [HashMap::with_capacity(128), HashMap::new(), HashMap::new()],
            access_clock: 0,
            decorate_scratch: DecorateScratch::new(),
            light_scratch: None,
            bedrock_block_cache: None,
            bedrock_scratch: None,
            zlib_fast: Compress::new(Compression::fast(), true),
        })
    }

    fn ensure_dim_initialized(&mut self, dim: u8) -> Result<(), String> {
        match dim {
            1 if self.nether_worker.is_none() => {
                let g = OverworldGenerator::for_world_with_settings(
                    self.bundle.data.clone(),
                    self.seed,
                    "minecraft:normal",
                    "minecraft:the_nether",
                    self.generate_structures,
                    None,
                )
                .map_err(|e| format!("Nether generator init failed: {e}"))?;
                let mut w = g.worker();
                w.set_structure_mobs(self.structure_mobs.clone());
                self.nether_gen = Some(g);
                self.nether_worker = Some(w);
            }
            2 if self.end_worker.is_none() => {
                let g = OverworldGenerator::for_world_with_settings(
                    self.bundle.data.clone(),
                    self.seed,
                    "minecraft:normal",
                    "minecraft:the_end",
                    self.generate_structures,
                    None,
                )
                .map_err(|e| format!("End generator init failed: {e}"))?;
                let mut w = g.worker();
                w.set_structure_mobs(self.structure_mobs.clone());
                self.end_gen = Some(g);
                self.end_worker = Some(w);
            }
            _ => {}
        }
        Ok(())
    }

    fn worker_for_dim(&mut self, dim: u8) -> &mut GeneratorWorker {
        debug_assert!(dim <= 2);
        let _ = self.ensure_dim_initialized(dim);
        match dim {
            1 => self.nether_worker.as_mut().unwrap(),
            2 => self.end_worker.as_mut().unwrap(),
            _ => &mut self.worker,
        }
    }

    fn release_dim_starts(&mut self, dim_idx: usize) {
        match dim_idx {
            1 => {
                if let Some(g) = &self.nether_gen {
                    g.release_idle_starts();
                }
            }
            2 => {
                if let Some(g) = &self.end_gen {
                    g.release_idle_starts();
                }
            }
            _ => self.generator.release_idle_starts(),
        }
    }

    pub fn spawn_position(&self) -> [i32; 2] {
        self.generator.spawn_position().unwrap_or([0, 0])
    }

    pub fn locate_structure_json(
        &mut self,
        dim: u8,
        names_csv: &str,
        origin: [i32; 3],
        radius_chunks: i32,
    ) -> String {
        self.locate_structure_json_ex(dim, names_csv, origin, radius_chunks, false)
    }

    pub fn locate_structure_json_ex(
        &mut self,
        dim: u8,
        names_csv: &str,
        origin: [i32; 3],
        radius_chunks: i32,
        skip_known: bool,
    ) -> String {
        if dim > 2 {
            return "{\"found\":false}".to_owned();
        }
        let dim_idx = dim as usize;
        let known: Option<HashSet<(i32, i32)>> = if skip_known {
            Some(self.decorated_caches[dim_idx].keys().copied().collect())
        } else {
            None
        };
        let worker = self.worker_for_dim(dim);
        locate::locate_structure_json(
            worker,
            names_csv,
            origin,
            radius_chunks,
            skip_known,
            known.as_ref(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn locate_biome_json(
        &mut self,
        dim: u8,
        names_csv: &str,
        origin: [i32; 3],
        radius_blocks: i32,
        h_step: i32,
        v_step: i32,
    ) -> String {
        let (min_y, max_y) = match dim {
            0 => (-64, 320),
            1 => (0, 128),
            2 => (0, 256),
            _ => return "{\"found\":false}".to_owned(),
        };
        let worker = self.worker_for_dim(dim);
        locate::locate_biome_json(
            worker,
            names_csv,
            origin,
            radius_blocks,
            h_step,
            v_step,
            min_y,
            max_y,
        )
    }

    pub fn sample_minimap_tile(&mut self, cx: i32, cz: i32, out_tile: &mut [u8; 512]) {
        let sea_u8 = (self.generator.sea_level() - 1 - MIN_Y).clamp(0, 255) as u8;
        if self
            .worker
            .minimap_tile_heights_biomes(cx, cz, &self.bundle.gen_biome_to_net, sea_u8, out_tile)
            .is_ok()
        {
            return;
        }
        out_tile[..256].fill(127);
        out_tile[256..].fill(0);
    }

    /// Render a 2048-byte true-color cartographic or Y-slice (`slice_y != i32::MIN`) map tile.
    /// Runs full 3×3 chunk decoration (`assemble_decorated_chunk`) so villages, temples, ruined
    /// portals, fortresses, end cities, mineshafts, and trees appear directly on the Field Book
    /// map (and caches the decorated chunk so Y-slice scrubbing stays instant).
    pub fn render_map_tile_v2(
        &mut self,
        dim: u8,
        cx: i32,
        cz: i32,
        slice_y: i32,
        out: &mut [u8; 2048],
    ) -> u32 {
        if dim > 2 {
            out.fill(0);
            return 0;
        }
        let dim_idx = dim as usize;
        if self.ensure_dim_initialized(dim).is_err() {
            out.fill(0);
            return 0;
        }
        if let Some((proto, ts)) = self.decorated_caches[dim_idx].get_mut(&(cx, cz)) {
            self.access_clock += 1;
            *ts = self.access_clock;
            let has_struct = !proto.own_starts().is_empty();
            return map::render_map_tile_v2_from_proto(
                &self.bundle,
                proto,
                dim,
                cx,
                cz,
                slice_y,
                has_struct,
                true,
                out,
            );
        }

        if decorate::evict_caches_if_needed(
            &mut self.proto_caches[dim_idx],
            &mut self.origin_deltas[dim_idx],
            &mut self.decorated_caches[dim_idx],
            cx,
            cz,
        ) {
            self.release_dim_starts(dim_idx);
        }

        let worker = match dim {
            1 => self.nether_worker.as_mut().unwrap(),
            2 => self.end_worker.as_mut().unwrap(),
            _ => &mut self.worker,
        };
        let (assembled, _snap_copy, all_ok) = decorate::assemble_decorated_chunk(
            &self.bundle,
            worker,
            &mut self.proto_caches[dim_idx],
            &mut self.origin_deltas[dim_idx],
            &self.decorated_caches[dim_idx],
            &mut self.decorate_scratch,
            &mut self.access_clock,
            cx,
            cz,
        );
        let has_struct = !assembled.own_starts().is_empty();
        let flags = map::render_map_tile_v2_from_proto(
            &self.bundle,
            &assembled,
            dim,
            cx,
            cz,
            slice_y,
            has_struct,
            all_ok,
            out,
        );
        self.access_clock += 1;
        self.decorated_caches[dim_idx].insert((cx, cz), (assembled, self.access_clock));
        flags
    }

    /// Returns compact JSON array of structure starts (`own_starts`) originating in cached chunk `(dim, cx, cz)`.
    pub fn chunk_structures_json(&self, dim: u8, cx: i32, cz: i32) -> String {
        if dim > 2 {
            return "[]".to_owned();
        }
        let dim_idx = dim as usize;
        let proto = self.decorated_caches[dim_idx]
            .get(&(cx, cz))
            .map(|(p, _)| p)
            .or_else(|| {
                self.proto_caches[dim_idx]
                    .get(&(cx, cz))
                    .map(|cp| &cp.proto)
            });
        let Some(proto) = proto else {
            return "[]".to_owned();
        };
        let starts = proto.own_starts();
        if starts.is_empty() {
            return "[]".to_owned();
        }
        let mut out = String::with_capacity(starts.len() * 96 + 4);
        out.push('[');
        for (idx, s) in starts.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let bb = &s.bounding_box;
            let valid_bb = bb.min[0] <= bb.max[0] && bb.min[2] <= bb.max[2];
            let x = if valid_bb {
                (bb.min[0] + bb.max[0]) / 2
            } else {
                s.chunk.x * 16 + 8
            };
            let z = if valid_bb {
                (bb.min[2] + bb.max[2]) / 2
            } else {
                s.chunk.z * 16 + 8
            };
            let (min_y, max_y, y) = if bb.min[1] <= bb.max[1] {
                (bb.min[1], bb.max[1], (bb.min[1] + bb.max[1]) / 2)
            } else {
                (64, 64, 64)
            };
            out.push_str("{\"id\":\"");
            for ch in s.name.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    c if (c as u32) >= 0x20 => out.push(c),
                    _ => {}
                }
            }
            out.push_str(&format!(
                "\",\"cx\":{},\"cz\":{},\"x\":{},\"y\":{},\"z\":{},\"min_y\":{},\"max_y\":{}}}",
                s.chunk.x, s.chunk.z, x, y, z, min_y, max_y
            ));
        }
        out.push(']');
        out
    }

    pub fn generate_packed_chunk(
        &mut self,
        cx: i32,
        cz: i32,
        sec_buf: &mut Vec<u8>,
        out: &mut Vec<u8>,
        out_surf_biomes: Option<&mut [u8; 256]>,
    ) -> u32 {
        self.generate_packed_chunk_with_mode(cx, cz, true, sec_buf, out, out_surf_biomes)
    }

    pub fn generate_packed_chunk_with_mode(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        sec_buf: &mut Vec<u8>,
        out: &mut Vec<u8>,
        out_surf_biomes: Option<&mut [u8; 256]>,
    ) -> u32 {
        self.generate_packed_chunk_with_mode_dim(
            cx,
            cz,
            include_preview,
            0,
            sec_buf,
            out,
            out_surf_biomes,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn generate_packed_chunk_with_mode_dim(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        dim: u8,
        sec_buf: &mut Vec<u8>,
        out: &mut Vec<u8>,
        mut out_surf_biomes: Option<&mut [u8; 256]>,
    ) -> u32 {
        sec_buf.clear();
        out.clear();
        if dim > 2 {
            // Reject unsupported dimension indices cleanly instead of mixing End cache with Overworld worker.
            return 0;
        }
        if sec_buf.capacity() < 24576 {
            sec_buf.reserve(24576);
        }
        if out.capacity() < 28672 {
            out.reserve(28672);
        }

        let pos = ChunkPos::new(cx, cz);
        let dim_idx = dim as usize;
        if self.ensure_dim_initialized(dim).is_err() {
            return 0;
        }

        let mut decorated_in_wasm = false;
        let mut save_decorated_for_light = false;

        let (mut proto, (world_surface_wg, ocean_floor_wg, postprocessing, fnv)) =
            if include_preview {
                if decorate::evict_caches_if_needed(
                    &mut self.proto_caches[dim_idx],
                    &mut self.origin_deltas[dim_idx],
                    &mut self.decorated_caches[dim_idx],
                    cx,
                    cz,
                ) {
                    self.release_dim_starts(dim_idx);
                }

                let worker = match dim {
                    1 => self.nether_worker.as_mut().unwrap(),
                    2 => self.end_worker.as_mut().unwrap(),
                    _ => &mut self.worker,
                };
                let (assembled, snap_copy, all_ok) = decorate::assemble_decorated_chunk(
                    &self.bundle,
                    worker,
                    &mut self.proto_caches[dim_idx],
                    &mut self.origin_deltas[dim_idx],
                    &self.decorated_caches[dim_idx],
                    &mut self.decorate_scratch,
                    &mut self.access_clock,
                    cx,
                    cz,
                );
                decorated_in_wasm = all_ok;
                save_decorated_for_light = true;
                (assembled, snap_copy)
            } else {
                let p = self
                    .worker_for_dim(dim)
                    .generate_proto(pos)
                    .expect("Generator::generate_proto failed");
                let snap = decorate::snapshot_undecorated(&p);
                (p, snap)
            };

        let num_sections = (proto.terrain.height() / 16).clamp(1, 24) as usize;
        let min_y = proto.terrain.min_y();
        let has_structure_start = !proto.own_starts().is_empty() || !proto.structures().is_empty();

        let raw_biomes = if !self.bundle.net_biome_is_injective {
            let mut vec = Vec::with_capacity(num_sections);
            for sec in 0..num_sections {
                if let Some(bsec) = proto.biomes().section(sec) {
                    vec.push(std::array::from_fn(|i| bsec[i].0 as u16));
                } else {
                    vec.push([0u16; 64]);
                }
            }
            Some(vec)
        } else {
            None
        };

        // Fallback preview only if `decorate` failed on an older bundle
        let air_raw = self.bundle.air_id.0;
        let mut air_reverts = Vec::new();
        let mut state_reverts = Vec::new();
        if include_preview && !decorated_in_wasm {
            let mut raw_reverts = self
                .worker_for_dim(dim)
                .preview_structures_in_chunk(&mut proto);
            if dim == 0 {
                decorate::paint_passthrough_canopy_trees(
                    &self.bundle,
                    self.seed,
                    cx,
                    cz,
                    &mut proto,
                    &mut raw_reverts,
                );
            }
            for (cell_idx, old_state) in raw_reverts {
                if old_state.0 == air_raw {
                    air_reverts.push(cell_idx);
                } else {
                    state_reverts.push((cell_idx, old_state.0));
                }
            }
        }

        // Section occupancy summary for O(1) empty-sky skipping
        let block_states = self.bundle.data.block_states();
        let mut sec_has_non_air = [false; 24];
        let mut sec_all_non_air = [false; 24];
        let mut top_non_air_sec: isize = -1;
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
                sec_has_non_air[sec] = any_solid;
                sec_all_non_air[sec] = any_solid && !any_air;
                if any_solid {
                    top_non_air_sec = sec as isize;
                }
            }
        }

        // Extract 256-column minimap heights & surface network biomes
        let mut surface_heights = [0u8; 256];
        if dim == 1 && top_non_air_sec >= 0 {
            let max_scan_y = ((num_sections as i32) * 16 - 1).min(118);
            for lz in 0..16usize {
                for lx in 0..16usize {
                    let col_idx = (lz << 4) | lx;
                    let mut seen_air = false;
                    let mut floor_y = 120i32;
                    for y in (0..=max_scan_y).rev() {
                        let sec = (y >> 4) as usize;
                        let ly = (y & 15) as usize;
                        let is_air = proto
                            .terrain
                            .section(sec)
                            .and_then(|s| s.get((ly << 8) | col_idx).ok())
                            .is_none_or(|st| block_states.get(st).is_air());
                        if !seen_air {
                            if is_air {
                                seen_air = true;
                            }
                        } else if !is_air {
                            floor_y = y;
                            break;
                        }
                    }
                    surface_heights[col_idx] = floor_y.clamp(0, 255) as u8;
                    if let Some(sb) = out_surf_biomes.as_deref_mut() {
                        let bio = proto.biome_id_at(
                            cx * 16 + lx as i32,
                            floor_y.min(118),
                            cz * 16 + lz as i32,
                        );
                        let net_bio = self
                            .bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(35);
                        sb[col_idx] = net_bio.min(255) as u8;
                    }
                }
            }
        } else if top_non_air_sec >= 0 {
            let start_sec = top_non_air_sec as usize;
            for lz in 0..16usize {
                for lx in 0..16usize {
                    let col_idx = (lz << 4) | lx;
                    let mut top_y = min_y;
                    'scan: for sec in (0..=start_sec).rev() {
                        if !sec_has_non_air[sec] {
                            continue;
                        }
                        if sec_all_non_air[sec] {
                            top_y = min_y + (sec as i32) * 16 + 15;
                            break 'scan;
                        }
                        if let Some(s) = proto.terrain.section(sec) {
                            let col_off = (lz << 4) | lx;
                            for ly in (0..16usize).rev() {
                                if let Ok(st) = s.get((ly << 8) | col_off)
                                    && !block_states.get(st).is_air()
                                {
                                    top_y = min_y + (sec as i32) * 16 + (ly as i32);
                                    break 'scan;
                                }
                            }
                        }
                    }
                    // Wire-compatible 280-byte MCPZ header stores 256 `u8` heights relative to `min_y`
                    // (0..=255, with 255 representing `>= min_y + 255`, i.e. Y >= 191 in Overworld).
                    surface_heights[col_idx] = (top_y - min_y).clamp(0, 255) as u8;
                    if let Some(sb) = out_surf_biomes.as_deref_mut() {
                        let bio =
                            proto.biome_id_at(cx * 16 + lx as i32, top_y, cz * 16 + lz as i32);
                        let net_bio = self
                            .bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0);
                        sb[col_idx] = net_bio.min(255) as u8;
                    }
                }
            }
        } else if let Some(sb) = out_surf_biomes {
            for lz in 0..16usize {
                for lx in 0..16usize {
                    let bio = proto.biome_id_at(cx * 16 + lx as i32, min_y, cz * 16 + lz as i32);
                    sb[(lz << 4) | lx] = self
                        .bundle
                        .gen_biome_to_net
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or(0)
                        .min(255) as u8;
                }
            }
        }

        // Pack all chunk sections according to target Minecraft 1.18.2–26.4+ `wire_flags`
        let wire_flags = self.bundle.wire_flags;
        let write_fluid_cnt = (wire_flags & WIRE_FLAG_SECTION_FLUID_CNT) != 0;
        let fixed_longs = (wire_flags & WIRE_FLAG_FIXED_SIZE_LONGS) != 0;
        let biomes_4096 =
            (wire_flags & WIRE_FLAG_BIOMES_4096) != 0 || self.bundle.protocol_version >= 778;
        let direct_block_bits = self.bundle.direct_block_bits as usize;
        let mut fallback_states = [0u32; 4096];
        let mut pal_vec: Vec<u32> = Vec::with_capacity(64);
        let mut idx_buf = [0u16; 4096];
        let mut bidx_4096 = [0u16; 4096];
        let mut pal_map: HashMap<u32, u16> = HashMap::new();

        for sec in 0..num_sections {
            if let Some(s) = proto.terrain.section(sec) {
                let (pal, cnts, free, storage_opt) = s.raw_palette_parts();
                let mut non_empty: i16 = 0;
                let mut fluid_cnt: i16 = 0;
                for (&st, &cnt) in pal.iter().zip(cnts) {
                    if cnt == 0 {
                        continue;
                    }
                    let props = block_states.get(st);
                    if !props.is_air() {
                        non_empty = non_empty.saturating_add(cnt as i16);
                    }
                    if write_fluid_cnt && props.has_fluid() {
                        fluid_cnt = fluid_cnt.saturating_add(cnt as i16);
                    }
                }
                sec_buf.extend_from_slice(&non_empty.to_be_bytes());
                if write_fluid_cnt {
                    sec_buf.extend_from_slice(&fluid_cnt.to_be_bytes());
                }

                if storage_opt.is_none() {
                    sec_buf.push(0);
                    write_varint(sec_buf, pal.first().map_or(air_raw, |st| st.0));
                    if !fixed_longs {
                        sec_buf.push(0); // VarInt(0) empty long[] in 1.18.0-1.21.4
                    }
                } else if let Some(storage) = storage_opt
                    && free.is_empty()
                    && (2..=256).contains(&pal.len())
                    && storage.bits() as usize
                        == ((usize::BITS - (pal.len() - 1).leading_zeros()) as usize).clamp(4, 8)
                {
                    sec_buf.push(storage.bits());
                    write_varint(sec_buf, pal.len() as u32);
                    for &entry in pal {
                        write_varint(sec_buf, entry.0);
                    }
                    if !fixed_longs {
                        write_varint(sec_buf, storage.words().len() as u32);
                    }
                    sec_buf.reserve(storage.words().len() * 8);
                    for &word in storage.words() {
                        sec_buf.extend_from_slice(&word.to_be_bytes());
                    }
                } else {
                    s.fill_states(&mut fallback_states);
                    pal_vec.clear();
                    pal_map.clear();
                    let mut last_state = u32::MAX;
                    let mut last_idx = 0u16;
                    for (i, &st_raw) in fallback_states.iter().enumerate() {
                        if st_raw == last_state {
                            idx_buf[i] = last_idx;
                        } else if pal_vec.len() >= 24 {
                            let idx = if let Some(&found) = pal_map.get(&st_raw) {
                                found
                            } else {
                                let new_idx = pal_vec.len() as u16;
                                pal_vec.push(st_raw);
                                pal_map.insert(st_raw, new_idx);
                                new_idx
                            };
                            last_state = st_raw;
                            last_idx = idx;
                            idx_buf[i] = idx;
                        } else if let Some(pos_idx) = pal_vec.iter().position(|&p| p == st_raw) {
                            last_state = st_raw;
                            last_idx = pos_idx as u16;
                            idx_buf[i] = last_idx;
                        } else {
                            let new_idx = pal_vec.len() as u16;
                            pal_vec.push(st_raw);
                            if pal_vec.len() == 24 {
                                for (k, &v) in pal_vec.iter().enumerate() {
                                    pal_map.insert(v, k as u16);
                                }
                            }
                            last_state = st_raw;
                            last_idx = new_idx;
                            idx_buf[i] = new_idx;
                        }
                    }

                    if pal_vec.len() <= 1 {
                        sec_buf.push(0);
                        write_varint(sec_buf, pal_vec.first().copied().unwrap_or(air_raw));
                        if !fixed_longs {
                            sec_buf.push(0);
                        }
                    } else if pal_vec.len() <= 256 {
                        let needed = (usize::BITS - (pal_vec.len() - 1).leading_zeros()) as usize;
                        let bits = needed.clamp(4, 8);
                        sec_buf.push(bits as u8);
                        write_varint(sec_buf, pal_vec.len() as u32);
                        for &entry in &pal_vec {
                            write_varint(sec_buf, entry);
                        }
                        if !fixed_longs {
                            let vpl = 64 / bits;
                            let num_longs = 4096_usize.div_ceil(vpl);
                            write_varint(sec_buf, num_longs as u32);
                        }
                        wire::pack_u16_indices_be(sec_buf, &idx_buf, bits);
                    } else {
                        sec_buf.push(direct_block_bits as u8);
                        if !fixed_longs {
                            let vpl = 64 / direct_block_bits;
                            let num_longs = 4096_usize.div_ceil(vpl);
                            write_varint(sec_buf, num_longs as u32);
                        }
                        wire::pack_u32_values_be(sec_buf, &fallback_states, direct_block_bits);
                    }
                }
            } else {
                sec_buf.extend_from_slice(&0i16.to_be_bytes());
                if write_fluid_cnt {
                    sec_buf.extend_from_slice(&0i16.to_be_bytes());
                }
                sec_buf.push(0);
                write_varint(sec_buf, air_raw);
                if !fixed_longs {
                    sec_buf.push(0);
                }
            }

            // Biomes PalettedContainer (`4x4x4 = 64` entries)
            let mut net_bios = [0u16; 64];
            let mut bpal = [0u16; 64];
            let mut bpal_len = 0usize;
            let mut bidx = [0u16; 64];
            let mut last_nb = u16::MAX;
            let mut last_bi = 0u16;
            let bsec_opt = proto.biomes().section(sec);
            for i in 0..64 {
                let raw_b = bsec_opt.map_or(0usize, |bs| bs[i].0 as usize);
                let nb = self
                    .bundle
                    .gen_biome_to_net
                    .get(raw_b)
                    .copied()
                    .unwrap_or(0);
                net_bios[i] = nb;
                if nb == last_nb {
                    bidx[i] = last_bi;
                } else if let Some(p) = bpal[..bpal_len].iter().position(|&x| x == nb) {
                    last_nb = nb;
                    last_bi = p as u16;
                    bidx[i] = last_bi;
                } else {
                    let ni = bpal_len as u16;
                    bpal[bpal_len] = nb;
                    bpal_len += 1;
                    last_nb = nb;
                    last_bi = ni;
                    bidx[i] = ni;
                }
            }

            if bpal_len <= 1 {
                sec_buf.push(0);
                write_varint(sec_buf, u32::from(if bpal_len == 1 { bpal[0] } else { 0 }));
                if !fixed_longs {
                    sec_buf.push(0);
                }
            } else if biomes_4096 {
                // MC 26.4+ (proto >= 778): Strategy.createForBiomes uses bitsPerAxis=4 (16x16x16 = 4096
                // entries in YZX order) with indirect palettes 1..=8 bits.
                for y in 0..16usize {
                    let qy = (y >> 2) << 4;
                    let y_off = y << 8;
                    for z in 0..16usize {
                        let qyz = qy | ((z >> 2) << 2);
                        let yz_off = y_off | (z << 4);
                        for x in 0..16usize {
                            bidx_4096[yz_off | x] = bidx[qyz | (x >> 2)];
                        }
                    }
                }
                let needed = (usize::BITS - (bpal_len - 1).leading_zeros()) as usize;
                let bits = needed.clamp(1, 8);
                sec_buf.push(bits as u8);
                write_varint(sec_buf, bpal_len as u32);
                for &entry in &bpal[..bpal_len] {
                    write_varint(sec_buf, u32::from(entry));
                }
                if !fixed_longs {
                    let vpl = 64 / bits;
                    let num_longs = 4096_usize.div_ceil(vpl);
                    write_varint(sec_buf, num_longs as u32);
                }
                wire::pack_u16_indices_be(sec_buf, &bidx_4096, bits);
            } else if bpal_len <= 8 {
                let needed = (usize::BITS - (bpal_len - 1).leading_zeros()) as usize;
                let bits = needed.clamp(1, 3);
                sec_buf.push(bits as u8);
                write_varint(sec_buf, bpal_len as u32);
                for &entry in &bpal[..bpal_len] {
                    write_varint(sec_buf, u32::from(entry));
                }
                if !fixed_longs {
                    let vpl = 64 / bits;
                    let num_longs = 64_usize.div_ceil(vpl);
                    write_varint(sec_buf, num_longs as u32);
                }
                wire::pack_u16_indices_be(sec_buf, &bidx, bits);
            } else {
                let bits = self.bundle.net_biome_bits as usize;
                sec_buf.push(bits as u8);
                if !fixed_longs {
                    let vpl = 64 / bits;
                    let num_longs = 64_usize.div_ceil(vpl);
                    write_varint(sec_buf, num_longs as u32);
                }
                wire::pack_u16_indices_be(sec_buf, &net_bios, bits);
            }
        }

        // Assemble `[b"MCP2"][fnv:u32][surface_heights:256B][ChunkData][McpvTrailer][MCPL][MCPE][MCPS]`
        out.extend_from_slice(b"MCP2");
        out.extend_from_slice(&fnv.to_be_bytes());
        out.extend_from_slice(&surface_heights);

        wire::encode_client_heightmaps(
            &proto,
            &self.bundle,
            num_sections,
            top_non_air_sec,
            &sec_has_non_air,
            out,
        );
        write_varint(out, sec_buf.len() as u32);
        out.extend_from_slice(sec_buf);
        wire::encode_visual_block_entities(&proto, &self.bundle, cx, cz, out);

        let trailer = McpvTrailer {
            has_structure_start,
            air_reverts,
            state_reverts,
            world_surface_wg,
            ocean_floor_wg,
            postprocessing,
            raw_biomes,
        };
        trailer.encode(out);

        if include_preview {
            let worker = match dim {
                1 => self.nether_worker.as_mut().unwrap(),
                2 => self.end_worker.as_mut().unwrap(),
                _ => &mut self.worker,
            };
            let light_scratch = self.light_scratch.get_or_insert_with(LightScratch::new);
            light::compute_and_encode_chunk_light(
                light_scratch,
                &self.bundle.light_table,
                &self.bundle.delta_priority,
                worker,
                &proto,
                &self.decorated_caches[dim_idx],
                &mut self.proto_caches[dim_idx],
                &self.origin_deltas[dim_idx],
                self.access_clock,
                cx,
                cz,
                num_sections,
                dim == 0,
                self.bundle.protocol_version as i32,
            );
            if !light_scratch.wire.is_empty() {
                out.extend_from_slice(b"MCPL");
                out.extend_from_slice(&(light_scratch.wire.len() as u32).to_be_bytes());
                out.extend_from_slice(&light_scratch.wire);
            }
            if !proto.entities.is_empty() || !proto.block_entities.is_empty() {
                let named_root = (self.bundle.wire_flags & WIRE_FLAG_NBT_NAMED_ROOT) != 0;
                let mut mcpe = Vec::with_capacity(256);
                mcpe.push(1u8); // MCPE v1
                let mut enc_entities: Vec<Vec<u8>> =
                    Vec::with_capacity(proto.entities.len().min(128));
                for ent in &proto.entities {
                    if enc_entities.len() >= 128 {
                        break;
                    }
                    if let Some(bytes) = encode_mcpe_compound(ent, named_root) {
                        enc_entities.push(bytes);
                    }
                }
                write_varint(&mut mcpe, enc_entities.len() as u32);
                for b in &enc_entities {
                    write_varint(&mut mcpe, b.len() as u32);
                    mcpe.extend_from_slice(b);
                }
                let mut enc_bes: Vec<([i32; 3], Vec<u8>)> =
                    Vec::with_capacity(proto.block_entities.len().min(256));
                for (bpos, bnbt) in &proto.block_entities {
                    if enc_bes.len() >= 256 {
                        break;
                    }
                    if let Some(bytes) = encode_mcpe_compound(bnbt, named_root) {
                        enc_bes.push((*bpos, bytes));
                    }
                }
                write_varint(&mut mcpe, enc_bes.len() as u32);
                for (bpos, b) in &enc_bes {
                    mcpe.extend_from_slice(&bpos[0].to_be_bytes());
                    mcpe.extend_from_slice(&bpos[1].to_be_bytes());
                    mcpe.extend_from_slice(&bpos[2].to_be_bytes());
                    write_varint(&mut mcpe, b.len() as u32);
                    mcpe.extend_from_slice(b);
                }
                out.extend_from_slice(b"MCPE");
                out.extend_from_slice(&(mcpe.len() as u32).to_be_bytes());
                out.extend_from_slice(&mcpe);
            }
            if self.generate_structures && has_structure_start {
                let (refs, own_starts) = self.worker_for_dim(dim).references_and_starts(pos);
                let mut seen: Vec<(&str, i32, i32)> = Vec::new();
                let mut all_starts = Vec::new();
                for s in own_starts.iter().chain(refs.iter()) {
                    let key = (s.name.as_str(), s.chunk.x, s.chunk.z);
                    if !seen.contains(&key) {
                        seen.push(key);
                        all_starts.push(s.clone());
                    }
                }
                all_starts.sort_by(|a, b| {
                    a.name
                        .cmp(&b.name)
                        .then_with(|| a.chunk.x.cmp(&b.chunk.x))
                        .then_with(|| a.chunk.z.cmp(&b.chunk.z))
                });
                if !all_starts.is_empty() {
                    let c_min_x = cx * 16;
                    let c_max_x = c_min_x + 15;
                    let c_min_z = cz * 16;
                    let c_max_z = c_min_z + 15;
                    let mut mcps = Vec::with_capacity(128);
                    mcps.push(1u8); // MCPS v1
                    write_varint(&mut mcps, all_starts.len().min(32) as u32);
                    for s in all_starts.iter().take(32) {
                        let name_bytes = s.name.as_bytes();
                        write_varint(&mut mcps, name_bytes.len() as u32);
                        mcps.extend_from_slice(name_bytes);
                        mcps.extend_from_slice(&s.chunk.x.to_be_bytes());
                        mcps.extend_from_slice(&s.chunk.z.to_be_bytes());
                        let is_own = s.chunk.x == cx && s.chunk.z == cz;
                        mcps.push(if is_own { 1u8 } else { 0u8 });

                        let mut umin = [i32::MAX; 3];
                        let mut umax = [i32::MIN; 3];
                        let mut piece_boxes: Vec<([i32; 3], [i32; 3])> = Vec::new();
                        for p in &s.pieces {
                            let pb = p.bounding_box();
                            for k in 0..3 {
                                if pb.min[k] < umin[k] {
                                    umin[k] = pb.min[k];
                                }
                                if pb.max[k] > umax[k] {
                                    umax[k] = pb.max[k];
                                }
                            }
                            let overlaps = pb.max[0] >= c_min_x
                                && pb.min[0] <= c_max_x
                                && pb.max[2] >= c_min_z
                                && pb.min[2] <= c_max_z;
                            if is_own || overlaps {
                                piece_boxes.push((pb.min, pb.max));
                            }
                        }
                        if umin[0] == i32::MAX {
                            umin = s.bounding_box.min;
                            umax = s.bounding_box.max;
                        }
                        for v in [umin[0], umin[1], umin[2], umax[0], umax[1], umax[2]] {
                            mcps.extend_from_slice(&v.to_be_bytes());
                        }
                        let pc = piece_boxes.len().min(if is_own { 1024 } else { 128 });
                        write_varint(&mut mcps, pc as u32);
                        for (pmin, pmax) in piece_boxes.iter().take(pc) {
                            for v in [pmin[0], pmin[1], pmin[2], pmax[0], pmax[1], pmax[2]] {
                                mcps.extend_from_slice(&v.to_be_bytes());
                            }
                        }
                    }
                    out.extend_from_slice(b"MCPS");
                    out.extend_from_slice(&(mcps.len() as u32).to_be_bytes());
                    out.extend_from_slice(&mcps);
                }
            }
        }
        if save_decorated_for_light {
            self.access_clock += 1;
            self.decorated_caches[dim_idx].insert((cx, cz), (proto, self.access_clock));
        }
        fnv
    }

    #[allow(clippy::too_many_arguments)]
    pub fn generate_mcpz_upload_frame(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        sec_buf: &mut Vec<u8>,
        mcp2_buf: &mut Vec<u8>,
        raw_pkt_buf: &mut Vec<u8>,
        mcpz_out: &mut Vec<u8>,
        out_tile: Option<&mut [u8; 512]>,
    ) -> u32 {
        self.generate_mcpz_upload_frame_dim(
            cx,
            cz,
            include_preview,
            0,
            sec_buf,
            mcp2_buf,
            raw_pkt_buf,
            mcpz_out,
            out_tile,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn generate_mcpz_upload_frame_dim(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        dim: u8,
        sec_buf: &mut Vec<u8>,
        mcp2_buf: &mut Vec<u8>,
        raw_pkt_buf: &mut Vec<u8>,
        mcpz_out: &mut Vec<u8>,
        out_tile: Option<&mut [u8; 512]>,
    ) -> u32 {
        if dim > 2 {
            mcpz_out.clear();
            return 0;
        }
        let mut surf_biomes = [0u8; 256];
        let want_tile = out_tile.is_some();
        let fnv = self.generate_packed_chunk_with_mode_dim(
            cx,
            cz,
            include_preview,
            dim,
            sec_buf,
            mcp2_buf,
            if want_tile {
                Some(&mut surf_biomes)
            } else {
                None
            },
        );
        if mcp2_buf.len() < 264 {
            mcpz_out.clear();
            return 0;
        }
        if let Some(tile) = out_tile {
            tile[..256].copy_from_slice(&mcp2_buf[8..264]);
            tile[256..].copy_from_slice(&surf_biomes);
        }

        let body = &mcp2_buf[264..];
        let uncomp_len = 9 + body.len();
        raw_pkt_buf.clear();
        raw_pkt_buf.reserve(uncomp_len);
        raw_pkt_buf.push(0x2E);
        raw_pkt_buf.extend_from_slice(&cx.to_be_bytes());
        raw_pkt_buf.extend_from_slice(&cz.to_be_bytes());
        raw_pkt_buf.extend_from_slice(body);

        let magic: &[u8; 4] = match dim {
            1 => b"MCPN",
            2 => b"MCPE",
            _ => b"MCPZ",
        };
        mcpz_out.clear();
        mcpz_out.reserve(280 + 4096);
        mcpz_out.extend_from_slice(&cx.to_be_bytes());
        mcpz_out.extend_from_slice(&cz.to_be_bytes());
        mcpz_out.extend_from_slice(&0u32.to_be_bytes()); // gen_us filled in-place by worker.js
        mcpz_out.extend_from_slice(magic);
        mcpz_out.extend_from_slice(&fnv.to_be_bytes());
        mcpz_out.extend_from_slice(&mcp2_buf[8..264]);
        mcpz_out.extend_from_slice(&(uncomp_len as u32).to_be_bytes());

        if compress_zlib_fast_into(&mut self.zlib_fast, raw_pkt_buf, mcpz_out).is_err() {
            mcpz_out.clear();
            return 0;
        }
        fnv
    }

    /// Generates an uncompressed Bedrock LevelDB-ready `MCPB` v1 chunk payload (reusing
    /// `horizon-world`'s `ProtoChunk` + 3×3 decoration + finalized structure mobs, and skipping
    /// `light.rs` completely because Bedrock computes lighting client-side).
    ///
    /// Also extracts 256-column surface heights (relative to `min_y`) and optional surface biome
    /// IDs so the Field Book minimap & 280-byte WS transport header work identically to Java.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_mcpb_chunk_dim(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        dim: u8,
        mcpb_out: &mut Vec<u8>,
        out_surface_heights: &mut [u8; 256],
        mut out_surf_biomes: Option<&mut [u8; 256]>,
    ) -> u32 {
        mcpb_out.clear();
        out_surface_heights.fill(0);
        if dim > 2 {
            return 0;
        }
        let pos = ChunkPos::new(cx, cz);
        let dim_idx = dim as usize;
        if self.ensure_dim_initialized(dim).is_err() {
            return 0;
        }

        let mut decorated_in_wasm = false;
        let mut save_decorated = false;

        let (mut proto, (_, _, _, fnv)) = if include_preview {
            if decorate::evict_caches_if_needed(
                &mut self.proto_caches[dim_idx],
                &mut self.origin_deltas[dim_idx],
                &mut self.decorated_caches[dim_idx],
                cx,
                cz,
            ) {
                self.release_dim_starts(dim_idx);
            }
            let worker = match dim {
                1 => self.nether_worker.as_mut().unwrap(),
                2 => self.end_worker.as_mut().unwrap(),
                _ => &mut self.worker,
            };
            let (assembled, snap_copy, all_ok) = decorate::assemble_decorated_chunk(
                &self.bundle,
                worker,
                &mut self.proto_caches[dim_idx],
                &mut self.origin_deltas[dim_idx],
                &self.decorated_caches[dim_idx],
                &mut self.decorate_scratch,
                &mut self.access_clock,
                cx,
                cz,
            );
            decorated_in_wasm = all_ok;
            save_decorated = true;
            (assembled, snap_copy)
        } else {
            let p = self
                .worker_for_dim(dim)
                .generate_proto(pos)
                .expect("Generator::generate_proto failed");
            let snap = decorate::snapshot_undecorated(&p);
            (p, snap)
        };

        // Fallback preview if `decorate` failed on an older bundle
        if include_preview && !decorated_in_wasm {
            let mut raw_reverts = self
                .worker_for_dim(dim)
                .preview_structures_in_chunk(&mut proto);
            if dim == 0 {
                decorate::paint_passthrough_canopy_trees(
                    &self.bundle,
                    self.seed,
                    cx,
                    cz,
                    &mut proto,
                    &mut raw_reverts,
                );
            }
        }

        // Extract 256-column surface heights & biomes for 280B header + minimap radar
        let num_sections = (proto.terrain.height() / 16).clamp(1, 24) as usize;
        let min_y = proto.terrain.min_y();
        let block_states = self.bundle.data.block_states();
        let mut sec_has_non_air = [false; 24];
        let mut sec_all_non_air = [false; 24];
        let mut top_non_air_sec: isize = -1;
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
                sec_has_non_air[sec] = any_solid;
                sec_all_non_air[sec] = any_solid && !any_air;
                if any_solid {
                    top_non_air_sec = sec as isize;
                }
            }
        }
        let mut world_tops = [i32::MIN; 256];
        let mut have_world_tops = false;
        if dim == 1 && top_non_air_sec >= 0 {
            let max_scan_y = ((num_sections as i32) * 16 - 1).min(118);
            for lz in 0..16usize {
                for lx in 0..16usize {
                    let col_idx = (lz << 4) | lx;
                    let mut seen_air = false;
                    let mut floor_y = 120i32;
                    for y in (0..=max_scan_y).rev() {
                        let sec = (y >> 4) as usize;
                        let ly = (y & 15) as usize;
                        let is_air = proto
                            .terrain
                            .section(sec)
                            .and_then(|s| s.get((ly << 8) | col_idx).ok())
                            .is_none_or(|st| block_states.get(st).is_air());
                        if !seen_air {
                            if is_air {
                                seen_air = true;
                            }
                        } else if !is_air {
                            floor_y = y;
                            break;
                        }
                    }
                    out_surface_heights[col_idx] = floor_y.clamp(0, 255) as u8;
                    if let Some(sb) = out_surf_biomes.as_deref_mut() {
                        let bio = proto.biome_id_at(
                            cx * 16 + lx as i32,
                            floor_y.min(118),
                            cz * 16 + lz as i32,
                        );
                        sb[col_idx] = self
                            .bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(35)
                            .min(255) as u8;
                    }
                }
            }
        } else if top_non_air_sec >= 0 {
            have_world_tops = true;
            let start_sec = top_non_air_sec as usize;
            for lz in 0..16usize {
                for lx in 0..16usize {
                    let col_idx = (lz << 4) | lx;
                    let mut top_y = i32::MIN;
                    'scan: for sec in (0..=start_sec).rev() {
                        if !sec_has_non_air[sec] {
                            continue;
                        }
                        if sec_all_non_air[sec] {
                            top_y = min_y + (sec as i32) * 16 + 15;
                            break 'scan;
                        }
                        if let Some(s) = proto.terrain.section(sec) {
                            for ly in (0..16usize).rev() {
                                if let Ok(st) = s.get((ly << 8) | col_idx)
                                    && !block_states.get(st).is_air()
                                {
                                    top_y = min_y + (sec as i32) * 16 + (ly as i32);
                                    break 'scan;
                                }
                            }
                        }
                    }
                    world_tops[col_idx] = top_y;
                    let clamped_top = if top_y == i32::MIN { min_y } else { top_y };
                    out_surface_heights[col_idx] = (clamped_top - min_y).clamp(0, 255) as u8;
                    if let Some(sb) = out_surf_biomes.as_deref_mut() {
                        let bio = proto.biome_id_at(
                            cx * 16 + lx as i32,
                            clamped_top,
                            cz * 16 + lz as i32,
                        );
                        sb[col_idx] = self
                            .bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0)
                            .min(255) as u8;
                    }
                }
            }
        }

        // Gather structure starts overlapping `(cx, cz)` for HardcodedSpawnAreas (`0x39`)
        let has_structure_start = !proto.own_starts().is_empty() || !proto.structures().is_empty();
        let all_starts = if self.generate_structures && has_structure_start {
            let (refs, own_starts) = self.worker_for_dim(dim).references_and_starts(pos);
            let mut seen: Vec<(String, i32, i32)> = Vec::new();
            let mut merged = Vec::new();
            for s in own_starts.iter().chain(refs.iter()) {
                let key = (s.name.clone(), s.chunk.x, s.chunk.z);
                if !seen.contains(&key) {
                    seen.push(key);
                    merged.push(s.clone());
                }
            }
            merged
        } else {
            Vec::new()
        };

        let cache = self
            .bedrock_block_cache
            .get_or_insert_with(bedrock::blocks::BedrockBlockCache::new);
        let b_scratch = self
            .bedrock_scratch
            .get_or_insert_with(bedrock::BedrockEncodeScratch::new);
        let _stats = bedrock::encode_mcpb_v1_with_scratch(
            &proto,
            &self.bundle,
            cache,
            b_scratch,
            self.seed,
            dim,
            cx,
            cz,
            decorated_in_wasm,
            self.level_type == LEVEL_TYPE_FLAT,
            if have_world_tops {
                Some(&world_tops)
            } else {
                None
            },
            if have_world_tops {
                Some(&sec_has_non_air)
            } else {
                None
            },
            fnv,
            &all_starts,
            mcpb_out,
        );

        // Cache decorated ProtoChunk for adjacent leaf relaxation & instant Field Book map tiles
        // (zero lighting computed!)
        if save_decorated {
            self.access_clock += 1;
            self.decorated_caches[dim_idx].insert((cx, cz), (proto, self.access_clock));
        }
        fnv
    }

    /// Generates a complete 280-byte WebSocket upload frame (`MCPB`/`MCBN`/`MCBE`) containing
    /// a zlib-compressed `MCPB` v1 Bedrock chunk payload.
    #[allow(clippy::too_many_arguments)]
    pub fn generate_bedrock_upload_frame_dim(
        &mut self,
        cx: i32,
        cz: i32,
        include_preview: bool,
        dim: u8,
        raw_mcpb_buf: &mut Vec<u8>,
        frame_out: &mut Vec<u8>,
        out_tile: Option<&mut [u8; 512]>,
    ) -> u32 {
        if dim > 2 {
            frame_out.clear();
            return 0;
        }
        let mut surface_heights = [0u8; 256];
        let mut surf_biomes = [0u8; 256];
        let want_tile = out_tile.is_some();
        let fnv = self.generate_mcpb_chunk_dim(
            cx,
            cz,
            include_preview,
            dim,
            raw_mcpb_buf,
            &mut surface_heights,
            if want_tile {
                Some(&mut surf_biomes)
            } else {
                None
            },
        );
        if raw_mcpb_buf.is_empty() {
            frame_out.clear();
            return 0;
        }
        if let Some(tile) = out_tile {
            tile[..256].copy_from_slice(&surface_heights);
            tile[256..].copy_from_slice(&surf_biomes);
        }

        let uncomp_len = raw_mcpb_buf.len();
        let magic: &[u8; 4] = match dim {
            1 => b"MCBN",
            2 => b"MCBE",
            _ => b"MCPB",
        };
        frame_out.clear();
        frame_out.reserve(280 + 4096);
        frame_out.extend_from_slice(&cx.to_be_bytes());
        frame_out.extend_from_slice(&cz.to_be_bytes());
        frame_out.extend_from_slice(&0u32.to_be_bytes()); // gen_us filled in-place by worker
        frame_out.extend_from_slice(magic);
        frame_out.extend_from_slice(&fnv.to_be_bytes());
        frame_out.extend_from_slice(&surface_heights);
        frame_out.extend_from_slice(&(uncomp_len as u32).to_be_bytes());

        if compress_zlib_fast_into(&mut self.zlib_fast, raw_mcpb_buf, frame_out).is_err() {
            frame_out.clear();
            return 0;
        }
        fnv
    }
}

// ============================================================================
// Browser WebWorker C ABI (`wasm32-unknown-unknown`)
// ============================================================================

#[cfg(target_arch = "wasm32")]
static mut BUNDLE_UPLOAD_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut DATAPACK_UPLOAD_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut STAGED_DATAPACK_BLOBS: Vec<Vec<u8>> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut STAGED_BIOME_REGISTRY: Option<Vec<String>> = None;
#[cfg(target_arch = "wasm32")]
static mut CACHED_BUNDLE: Option<Arc<WasmWorldgenBundle>> = None;
#[cfg(target_arch = "wasm32")]
static mut CACHED_SEED_STATE: Option<WasmSeedState> = None;
#[cfg(target_arch = "wasm32")]
static mut OUT_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut SEC_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut RAW_PKT_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut MCPZ_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut QUERY_IN_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut QUERY_OUT_BUF: Vec<u8> = Vec::new();
#[cfg(target_arch = "wasm32")]
static mut LAST_LEN: usize = 0;
#[cfg(target_arch = "wasm32")]
static mut LAST_HASH: u32 = 0;
#[cfg(target_arch = "wasm32")]
static mut LAST_SPAWN_Z: i32 = 0;
#[cfg(target_arch = "wasm32")]
static mut LAST_SURF_BIOMES: [u8; 256] = [0u8; 256];
#[cfg(target_arch = "wasm32")]
static mut MINIMAP_TILE_BUF: [u8; 512] = [0u8; 512];
#[cfg(target_arch = "wasm32")]
static mut MAP_TILE_V2_BUF: [u8; 2048] = [0u8; 2048];
#[cfg(target_arch = "wasm32")]
static mut LAST_MAP_TILE_FLAGS: u32 = 0;
#[cfg(target_arch = "wasm32")]
static mut LAST_ERROR_LEN: usize = 0;
#[cfg(target_arch = "wasm32")]
static mut TARGET_LEVEL_TYPE: u32 = LEVEL_TYPE_NORMAL;
#[cfg(target_arch = "wasm32")]
static mut TARGET_GEN_STRUCTURES: bool = true;

#[cfg(target_arch = "wasm32")]
const MAX_WASM_BUNDLE_BYTES: usize = 256 * 1024 * 1024;
#[cfg(target_arch = "wasm32")]
const MAX_WASM_QUERY_BYTES: usize = 4 * 1024 * 1024;
#[cfg(target_arch = "wasm32")]
const MAX_WASM_CHUNK_COORD: i32 = 2_000_000;

#[cfg(target_arch = "wasm32")]
fn record_wasm_error(msg: &str) {
    unsafe {
        QUERY_OUT_BUF.clear();
        QUERY_OUT_BUF.extend_from_slice(msg.as_bytes());
        LAST_ERROR_LEN = QUERY_OUT_BUF.len();
    }
}

#[cfg(target_arch = "wasm32")]
fn clear_wasm_error() {
    unsafe {
        LAST_ERROR_LEN = 0;
    }
}

#[cfg(target_arch = "wasm32")]
fn try_ensure_wasm_seed_state_with_spawn(
    seed_lo: u32,
    seed_hi: u32,
    known_spawn: Option<[i32; 2]>,
) -> Result<&'static mut WasmSeedState, String> {
    let seed = ((u64::from(seed_hi) << 32) | u64::from(seed_lo)) as i64;
    unsafe {
        let lt = TARGET_LEVEL_TYPE;
        let gen_struct = TARGET_GEN_STRUCTURES;
        let matches = CACHED_SEED_STATE.as_ref().is_some_and(|s| {
            s.seed == seed && s.level_type == lt && s.generate_structures == gen_struct
        });
        if !matches {
            let bundle = CACHED_BUNDLE
                .as_ref()
                .ok_or_else(|| {
                    "wasm_init_worldgen_bundle must be called before seed initialization".to_owned()
                })?
                .clone();
            let st =
                WasmSeedState::new_with_world_settings(bundle, seed, lt, gen_struct, known_spawn)?;
            CACHED_SEED_STATE = Some(st);
        }
        CACHED_SEED_STATE
            .as_mut()
            .ok_or_else(|| "seed state unavailable".to_owned())
    }
}

#[cfg(target_arch = "wasm32")]
fn ensure_wasm_seed_state_with_spawn(
    seed_lo: u32,
    seed_hi: u32,
    known_spawn: Option<[i32; 2]>,
) -> &'static mut WasmSeedState {
    try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, known_spawn)
        .expect("failed to initialize WASM seed state")
}

#[cfg(target_arch = "wasm32")]
fn ensure_wasm_seed_state(seed_lo: u32, seed_hi: u32) -> &'static mut WasmSeedState {
    ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, None)
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc_bundle(len: usize) -> *mut u8 {
    clear_wasm_error();
    if len == 0 || len > MAX_WASM_BUNDLE_BYTES {
        record_wasm_error("bundle allocation size out of bounds");
        return std::ptr::null_mut();
    }
    unsafe {
        BUNDLE_UPLOAD_BUF = vec![0u8; len];
        BUNDLE_UPLOAD_BUF.as_mut_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_clear_datapacks() {
    clear_wasm_error();
    unsafe {
        DATAPACK_UPLOAD_BUF = Vec::new();
        STAGED_DATAPACK_BLOBS.clear();
        STAGED_BIOME_REGISTRY = None;
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc_datapack(len: usize) -> *mut u8 {
    clear_wasm_error();
    if len == 0 || len > MAX_WASM_BUNDLE_BYTES {
        record_wasm_error("datapack allocation size out of bounds");
        return std::ptr::null_mut();
    }
    unsafe {
        DATAPACK_UPLOAD_BUF = vec![0u8; len];
        DATAPACK_UPLOAD_BUF.as_mut_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_add_datapack(len: usize) -> u32 {
    clear_wasm_error();
    unsafe {
        let mut blob = std::mem::take(&mut DATAPACK_UPLOAD_BUF);
        blob.truncate(len);
        if blob.len() < 4 {
            record_wasm_error("datapack payload too short");
            return 0;
        }
        STAGED_DATAPACK_BLOBS.push(blob);
        1
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_set_biome_registry_json(len: usize) -> u32 {
    clear_wasm_error();
    unsafe {
        let slice = &QUERY_IN_BUF[..len.min(QUERY_IN_BUF.len())];
        let Ok(json) = std::str::from_utf8(slice) else {
            record_wasm_error("biome registry JSON is not valid UTF-8");
            return 0;
        };
        match datapack::parse_biome_registry_json(json) {
            Ok(list) => {
                STAGED_BIOME_REGISTRY = if list.is_empty() { None } else { Some(list) };
                1
            }
            Err(err) => {
                record_wasm_error(&err);
                0
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_datapack_info_json() -> usize {
    unsafe {
        QUERY_OUT_BUF.clear();
        if let Some(bundle) = CACHED_BUNDLE.as_ref() {
            QUERY_OUT_BUF.extend_from_slice(bundle.datapack_info_json.as_bytes());
        } else {
            QUERY_OUT_BUF.extend_from_slice(
                b"{\"packs\":[],\"files_read\":0,\"templates_read\":0,\"custom_biomes\":0,\"total_biomes\":0,\"warnings\":[]}",
            );
        }
        QUERY_OUT_BUF.len()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_init_worldgen_bundle(len: usize) -> u32 {
    clear_wasm_error();
    unsafe {
        let slice = &BUNDLE_UPLOAD_BUF[..len.min(BUNDLE_UPLOAD_BUF.len())];
        let staged_blobs = std::mem::take(&mut STAGED_DATAPACK_BLOBS);
        let biome_order = STAGED_BIOME_REGISTRY.take();
        let target_pack_format = bundle::peek_bundle_pack_format(slice);
        let mut overrides = horizon_world::worldgen::overrides::WorldgenOverrides::default();
        let mut dp_stats = datapack::DatapackLoadStats::default();
        let mut dp_err: Option<String> = None;
        for (idx, blob) in staged_blobs.iter().enumerate() {
            let label = format!("datapack_{}", idx + 1);
            if let Err(err) = datapack::load_datapack_bytes_for_format(
                &label,
                blob,
                target_pack_format,
                &mut overrides,
                &mut dp_stats,
            ) {
                dp_err = Some(err);
                break;
            }
        }
        drop(staged_blobs);
        if let Some(err) = dp_err {
            BUNDLE_UPLOAD_BUF = Vec::new();
            CACHED_BUNDLE = None;
            CACHED_SEED_STATE = None;
            record_wasm_error(&err);
            return 0;
        }
        let parsed = WasmWorldgenBundle::from_bundle_bytes_with_datapacks(
            slice,
            &overrides,
            biome_order.as_deref(),
            &dp_stats,
        );
        BUNDLE_UPLOAD_BUF = Vec::new();
        match parsed {
            Ok(bundle) => {
                CACHED_BUNDLE = Some(bundle);
                CACHED_SEED_STATE = None;
                QUERY_OUT_BUF.clear();
                LAST_ERROR_LEN = 0;
                1
            }
            Err(err) => {
                CACHED_BUNDLE = None;
                CACHED_SEED_STATE = None;
                record_wasm_error(&err);
                0
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_last_error_len() -> usize {
    unsafe { LAST_ERROR_LEN }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_bundle_protocol_version() -> u32 {
    unsafe { CACHED_BUNDLE.as_ref().map_or(0, |b| b.protocol_version) }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_bundle_wire_flags() -> u32 {
    unsafe { CACHED_BUNDLE.as_ref().map_or(0, |b| b.wire_flags) }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_init_seed(seed_lo: u32, seed_hi: u32) {
    clear_wasm_error();
    if let Err(err) = try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, None) {
        record_wasm_error(&err);
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_init_world_settings(
    seed_lo: u32,
    seed_hi: u32,
    level_type: u32,
    generate_structures: u32,
) {
    clear_wasm_error();
    unsafe {
        TARGET_LEVEL_TYPE = level_type.min(LEVEL_TYPE_AMPLIFIED);
        TARGET_GEN_STRUCTURES = generate_structures != 0;
    }
    if let Err(err) = try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, None) {
        record_wasm_error(&err);
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_init_seed_with_spawn(
    seed_lo: u32,
    seed_hi: u32,
    spawn_x: i32,
    spawn_z: i32,
) {
    clear_wasm_error();
    if let Err(err) = try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, Some([spawn_x, spawn_z])) {
        record_wasm_error(&err);
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_init_world_settings_with_spawn(
    seed_lo: u32,
    seed_hi: u32,
    level_type: u32,
    generate_structures: u32,
    spawn_x: i32,
    spawn_z: i32,
) {
    clear_wasm_error();
    unsafe {
        TARGET_LEVEL_TYPE = level_type.min(LEVEL_TYPE_AMPLIFIED);
        TARGET_GEN_STRUCTURES = generate_structures != 0;
    }
    if let Err(err) = try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, Some([spawn_x, spawn_z])) {
        record_wasm_error(&err);
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_find_spawn_x(seed_lo: u32, seed_hi: u32) -> i32 {
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    let [sx, sz] = state.spawn_position();
    unsafe {
        LAST_SPAWN_Z = sz;
    }
    sx
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_find_spawn_z() -> i32 {
    unsafe { LAST_SPAWN_Z }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc_query(len: usize) -> *mut u8 {
    clear_wasm_error();
    if len > MAX_WASM_QUERY_BYTES {
        record_wasm_error("query allocation size out of bounds");
        return std::ptr::null_mut();
    }
    unsafe {
        QUERY_IN_BUF.resize(len, 0);
        QUERY_IN_BUF.as_mut_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_locate_structure(
    seed_lo: u32,
    seed_hi: u32,
    dim: u32,
    query_len: usize,
    ox: i32,
    oy: i32,
    oz: i32,
    radius_chunks: i32,
) -> usize {
    wasm_locate_structure_ex(
        seed_lo,
        seed_hi,
        dim,
        query_len,
        ox,
        oy,
        oz,
        radius_chunks,
        0,
    )
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_locate_structure_ex(
    seed_lo: u32,
    seed_hi: u32,
    dim: u32,
    query_len: usize,
    ox: i32,
    oy: i32,
    oz: i32,
    radius_chunks: i32,
    skip_known: u32,
) -> usize {
    if dim > 2 {
        unsafe {
            QUERY_OUT_BUF.clear();
            QUERY_OUT_BUF.extend_from_slice(b"{\"found\":false}");
            return QUERY_OUT_BUF.len();
        }
    }
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    unsafe {
        let qbytes = &QUERY_IN_BUF[..query_len.min(QUERY_IN_BUF.len())];
        let qstr = std::str::from_utf8(qbytes).unwrap_or("");
        let json = state.locate_structure_json_ex(
            dim as u8,
            qstr,
            [ox, oy, oz],
            radius_chunks,
            skip_known != 0,
        );
        QUERY_OUT_BUF.clear();
        QUERY_OUT_BUF.extend_from_slice(json.as_bytes());
        QUERY_OUT_BUF.len()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_locate_biome(
    seed_lo: u32,
    seed_hi: u32,
    dim: u32,
    query_len: usize,
    ox: i32,
    oy: i32,
    oz: i32,
    radius_blocks: i32,
    h_step: i32,
    v_step: i32,
) -> usize {
    if dim > 2 {
        unsafe {
            QUERY_OUT_BUF.clear();
            QUERY_OUT_BUF.extend_from_slice(b"{\"found\":false}");
            return QUERY_OUT_BUF.len();
        }
    }
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    unsafe {
        let qbytes = &QUERY_IN_BUF[..query_len.min(QUERY_IN_BUF.len())];
        let qstr = std::str::from_utf8(qbytes).unwrap_or("");
        let json =
            state.locate_biome_json(dim as u8, qstr, [ox, oy, oz], radius_blocks, h_step, v_step);
        QUERY_OUT_BUF.clear();
        QUERY_OUT_BUF.extend_from_slice(json.as_bytes());
        QUERY_OUT_BUF.len()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_query_out_ptr() -> *const u8 {
    unsafe { QUERY_OUT_BUF.as_ptr() }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_sample_minimap_tile(
    seed_lo: u32,
    seed_hi: u32,
    cx: i32,
    cz: i32,
) -> *const u8 {
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    unsafe {
        state.sample_minimap_tile(cx, cz, &mut MINIMAP_TILE_BUF);
        MINIMAP_TILE_BUF.as_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_generate_chunk(seed_lo: u32, seed_hi: u32, cx: i32, cz: i32) -> *const u8 {
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    unsafe {
        let fnv = state.generate_packed_chunk(
            cx,
            cz,
            &mut SEC_BUF,
            &mut OUT_BUF,
            Some(&mut LAST_SURF_BIOMES),
        );
        LAST_LEN = OUT_BUF.len();
        LAST_HASH = fnv;
        OUT_BUF.as_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_generate_mcpz_chunk(
    seed_lo: u32,
    seed_hi: u32,
    cx: i32,
    cz: i32,
    include_preview: u32,
) -> *const u8 {
    wasm_generate_mcpz_chunk_dim(seed_lo, seed_hi, cx, cz, include_preview, 0)
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_generate_mcpz_chunk_dim(
    seed_lo: u32,
    seed_hi: u32,
    cx: i32,
    cz: i32,
    include_preview: u32,
    dim: u32,
) -> *const u8 {
    clear_wasm_error();
    if dim > 2
        || !(-MAX_WASM_CHUNK_COORD..=MAX_WASM_CHUNK_COORD).contains(&cx)
        || !(-MAX_WASM_CHUNK_COORD..=MAX_WASM_CHUNK_COORD).contains(&cz)
    {
        unsafe {
            MCPZ_BUF.clear();
            LAST_LEN = 0;
            LAST_HASH = 0;
        }
        record_wasm_error(if dim > 2 {
            "unsupported dimension index (expected 0..=2)"
        } else {
            "chunk coordinate out of supported bounds"
        });
        return std::ptr::null();
    }
    let state = match try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, None) {
        Ok(s) => s,
        Err(err) => {
            unsafe {
                MCPZ_BUF.clear();
                LAST_LEN = 0;
                LAST_HASH = 0;
            }
            record_wasm_error(&err);
            return std::ptr::null();
        }
    };
    unsafe {
        let fnv = state.generate_mcpz_upload_frame_dim(
            cx,
            cz,
            include_preview != 0,
            dim as u8,
            &mut SEC_BUF,
            &mut OUT_BUF,
            &mut RAW_PKT_BUF,
            &mut MCPZ_BUF,
            Some(&mut MINIMAP_TILE_BUF),
        );
        LAST_LEN = MCPZ_BUF.len();
        LAST_HASH = fnv;
        if include_preview != 0 {
            // Also populate the 2048-byte true-color MAP_TILE_V2 directly from the cached chunk (O(1) hit!)
            LAST_MAP_TILE_FLAGS =
                state.render_map_tile_v2(dim as u8, cx, cz, i32::MIN, &mut MAP_TILE_V2_BUF);
        } else {
            LAST_MAP_TILE_FLAGS = 0;
        }
        if MCPZ_BUF.is_empty() {
            record_wasm_error("failed to generate or compress MCPZ chunk");
            return std::ptr::null();
        }
        MCPZ_BUF.as_ptr()
    }
}

/// Generates a Bedrock LevelDB-ready `MCPB` v1 chunk wrapped in Mauve's 280-byte WS frame
/// (`MCPB`/`MCBN`/`MCBE` + zlib payload), skipping Java lighting computation completely.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_gen_chunk_bedrock(
    seed_lo: u32,
    seed_hi: u32,
    cx: i32,
    cz: i32,
    include_preview: u32,
    dim: u32,
) -> *const u8 {
    clear_wasm_error();
    if dim > 2
        || !(-MAX_WASM_CHUNK_COORD..=MAX_WASM_CHUNK_COORD).contains(&cx)
        || !(-MAX_WASM_CHUNK_COORD..=MAX_WASM_CHUNK_COORD).contains(&cz)
    {
        unsafe {
            MCPZ_BUF.clear();
            LAST_LEN = 0;
            LAST_HASH = 0;
        }
        record_wasm_error(if dim > 2 {
            "unsupported dimension index (expected 0..=2)"
        } else {
            "chunk coordinate out of supported bounds"
        });
        return std::ptr::null();
    }
    let state = match try_ensure_wasm_seed_state_with_spawn(seed_lo, seed_hi, None) {
        Ok(s) => s,
        Err(err) => {
            unsafe {
                MCPZ_BUF.clear();
                LAST_LEN = 0;
                LAST_HASH = 0;
            }
            record_wasm_error(&err);
            return std::ptr::null();
        }
    };
    unsafe {
        let fnv = state.generate_bedrock_upload_frame_dim(
            cx,
            cz,
            include_preview != 0,
            dim as u8,
            &mut RAW_PKT_BUF,
            &mut MCPZ_BUF,
            Some(&mut MINIMAP_TILE_BUF),
        );
        LAST_LEN = MCPZ_BUF.len();
        LAST_HASH = fnv;
        if include_preview != 0 {
            // Populate the 2048-byte true-color MAP_TILE_V2 directly from the cached chunk (O(1) hit!)
            LAST_MAP_TILE_FLAGS =
                state.render_map_tile_v2(dim as u8, cx, cz, i32::MIN, &mut MAP_TILE_V2_BUF);
        } else {
            LAST_MAP_TILE_FLAGS = 0;
        }
        if MCPZ_BUF.is_empty() {
            record_wasm_error("failed to generate or compress MCPB chunk");
            return std::ptr::null();
        }
        MCPZ_BUF.as_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_render_map_tile(
    seed_lo: u32,
    seed_hi: u32,
    dim: u32,
    cx: i32,
    cz: i32,
    slice_y: i32,
) -> *const u8 {
    if dim > 2 {
        unsafe {
            MAP_TILE_V2_BUF.fill(0);
            LAST_MAP_TILE_FLAGS = 0;
            return MAP_TILE_V2_BUF.as_ptr();
        }
    }
    let state = ensure_wasm_seed_state(seed_lo, seed_hi);
    unsafe {
        LAST_MAP_TILE_FLAGS =
            state.render_map_tile_v2(dim as u8, cx, cz, slice_y, &mut MAP_TILE_V2_BUF);
        MAP_TILE_V2_BUF.as_ptr()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_map_tile_v2_ptr() -> *const u8 {
    unsafe { MAP_TILE_V2_BUF.as_ptr() }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_map_tile_v2_flags() -> u32 {
    unsafe { LAST_MAP_TILE_FLAGS }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_chunk_structures_json(dim: u32, cx: i32, cz: i32) -> usize {
    unsafe {
        QUERY_OUT_BUF.clear();
        if dim <= 2
            && let Some(state) = CACHED_SEED_STATE.as_ref()
        {
            let json = state.chunk_structures_json(dim as u8, cx, cz);
            QUERY_OUT_BUF.extend_from_slice(json.as_bytes());
        } else {
            QUERY_OUT_BUF.extend_from_slice(b"[]");
        }
        QUERY_OUT_BUF.len()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_biome_names_json() -> usize {
    unsafe {
        QUERY_OUT_BUF.clear();
        if let Some(bundle) = CACHED_BUNDLE.as_ref() {
            let json = map::build_biome_names_json(bundle);
            QUERY_OUT_BUF.extend_from_slice(json.as_bytes());
        } else {
            QUERY_OUT_BUF.extend_from_slice(b"{}");
        }
        QUERY_OUT_BUF.len()
    }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_minimap_tile_ptr() -> *const u8 {
    unsafe { MINIMAP_TILE_BUF.as_ptr() }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_last_biomes_ptr() -> *const u8 {
    unsafe { LAST_SURF_BIOMES.as_ptr() }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_last_len() -> usize {
    unsafe { LAST_LEN }
}

#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn wasm_last_checksum() -> u32 {
    unsafe { LAST_HASH }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::random::LegacyRandom;

    #[test]
    fn wasm_structure_mobs_finalizes_vanilla_gear_and_variants() {
        let mobs_263 = WasmStructureMobs::new(777);
        let mut rng = LegacyRandom::new(42);

        // Woodland Mansion Vindicator receives iron axe in 26.3 `equipment` compound
        let mut vind = NbtCompound::new();
        vind.insert("id".into(), NbtTag::String("minecraft:vindicator".into()));
        assert!(mobs_263.finalize(&mut vind, "minecraft:dark_forest", &[], &mut rng));
        let eq = vind.get(&JavaString::from("equipment")).unwrap();
        let mh = eq.get("mainhand").unwrap();
        assert!(
            matches!(mh.get("id"), Some(NbtTag::String(s)) if s.to_string_lossy() == "minecraft:iron_axe")
        );

        // Swamp Hut Cat becomes `minecraft:all_black`
        let mut cat = NbtCompound::new();
        cat.insert("id".into(), NbtTag::String("minecraft:cat".into()));
        cat.insert("CatType".into(), NbtTag::Int(1));
        assert!(mobs_263.finalize(
            &mut cat,
            "minecraft:swamp",
            &["minecraft:swamp_hut".to_owned()],
            &mut rng
        ));
        assert!(!cat.contains_key(&JavaString::from("CatType")));
        assert!(matches!(
            cat.get(&JavaString::from("variant")),
            Some(NbtTag::String(s)) if s.to_string_lossy() == "minecraft:all_black"
        ));

        // Desert Village Villager gets `minecraft:desert` outfit
        let mut vil = NbtCompound::new();
        vil.insert("id".into(), NbtTag::String("minecraft:villager".into()));
        assert!(mobs_263.finalize(&mut vil, "minecraft:desert", &[], &mut rng));
        let vd = vil.get(&JavaString::from("VillagerData")).unwrap();
        assert!(
            matches!(vd.get("type"), Some(NbtTag::String(s)) if s.to_string_lossy() == "minecraft:desert")
        );

        // Legacy protocol (< 770) uses `HandItems` instead of `equipment`
        let mobs_121 = WasmStructureMobs::new(767);
        let mut brute = NbtCompound::new();
        brute.insert("id".into(), NbtTag::String("minecraft:piglin_brute".into()));
        assert!(mobs_121.finalize(&mut brute, "minecraft:nether_wastes", &[], &mut rng));
        assert!(brute.contains_key(&JavaString::from("HandItems")));
        assert!(!brute.contains_key(&JavaString::from("equipment")));
    }

    #[test]
    fn real_bundles_generate_valid_263_and_legacy_light_bitsets() {
        use flate2::read::GzDecoder;
        use std::io::Read;
        use std::path::Path;

        let load_gz = |path: &str| -> Option<Arc<WasmWorldgenBundle>> {
            let p = Path::new(path);
            if !p.is_file() {
                return None;
            }
            let file = std::fs::File::open(p).ok()?;
            let mut dec = GzDecoder::new(file);
            let mut raw = Vec::new();
            dec.read_to_end(&mut raw).ok()?;
            Some(WasmWorldgenBundle::from_bundle_bytes(&raw).expect("bundle parse failed"))
        };

        fn find_mcpl(blob: &[u8]) -> Option<&[u8]> {
            for i in (0..blob.len().saturating_sub(8)).rev() {
                if &blob[i..i + 4] == b"MCPL" {
                    let len = u32::from_be_bytes(blob[i + 4..i + 8].try_into().unwrap()) as usize;
                    if i + 8 + len <= blob.len() {
                        return Some(&blob[i + 8..i + 8 + len]);
                    }
                }
            }
            None
        }

        // 1. Test MC 26.3 bundle (protocol 777) + registry leak dedup + multi-dim + locate skip
        let p263 = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../cache/mauve-worldgen.bin.gz"
        );
        if let Some(b1) = load_gz(p263) {
            assert_eq!(b1.protocol_version, 777);
            let b2 = load_gz(p263).unwrap();
            assert!(
                std::ptr::eq(b1.data.registry(), b2.data.registry()),
                "repeated bundle loads must reuse deduplicated &'static BlockRegistry"
            );

            let mut state = WasmSeedState::new_with_spawn(b1, 12345, Some([0, 0])).unwrap();
            let mut sec_buf = Vec::new();
            let mut out = Vec::new();

            // Invalid dim=3 rejected cleanly
            assert_eq!(
                state.generate_packed_chunk_with_mode_dim(
                    0,
                    0,
                    true,
                    3,
                    &mut sec_buf,
                    &mut out,
                    None
                ),
                0
            );
            assert!(out.is_empty());

            // Overworld chunk produces MCPL with ByteBufCodecs.BIT_SET (byte_len <= 4 LE bytes)
            let fnv0 = state.generate_packed_chunk_with_mode_dim(
                0,
                0,
                true,
                0,
                &mut sec_buf,
                &mut out,
                None,
            );
            assert_ne!(fnv0, 0);
            let mcpl = find_mcpl(&out).expect("missing MCPL in 26.3 chunk");
            let mut cur = mcpl;
            let sky_byte_len = read_varint(&mut cur).unwrap() as usize;
            assert!(
                (1..=4).contains(&sky_byte_len),
                "26.3 sky_mask should be 1..=4 LE bytes, got {sky_byte_len}"
            );

            // Nether & End chunks succeed cleanly
            let fnv1 = state.generate_packed_chunk_with_mode_dim(
                0,
                0,
                true,
                1,
                &mut sec_buf,
                &mut out,
                None,
            );
            assert_ne!(fnv1, 0);
            assert!(find_mcpl(&out).is_some());
            let fnv2 = state.generate_packed_chunk_with_mode_dim(
                0,
                0,
                true,
                2,
                &mut sec_buf,
                &mut out,
                None,
            );
            assert_ne!(fnv2, 0);
            assert!(find_mcpl(&out).is_some());

            // Locate structure with skip_known skips an explicitly listed chunk
            let first = state.locate_structure_json_ex(
                0,
                "minecraft:ruined_portal",
                [0, 64, 0],
                100,
                false,
            );
            assert!(
                first.contains("\"found\":true"),
                "expected ruined_portal near origin: {first}"
            );
            // Extract x and z to skip that exact chunk
            let extract_i32 = |s: &str, key: &str| -> i32 {
                let idx = s.find(key).unwrap() + key.len();
                let rest = &s[idx..];
                let end = rest
                    .find(|c: char| !c.is_ascii_digit() && c != '-')
                    .unwrap_or(rest.len());
                rest[..end].parse::<i32>().unwrap()
            };
            let fx = extract_i32(&first, "\"x\":");
            let fz = extract_i32(&first, "\"z\":");
            let query_skip = format!("minecraft:ruined_portal|{}:{}", fx >> 4, fz >> 4);
            let second = state.locate_structure_json_ex(0, &query_skip, [0, 64, 0], 100, true);
            assert!(
                second.contains("\"found\":true"),
                "expected second ruined_portal: {second}"
            );
            assert_ne!(
                first, second,
                "skip_known must skip the first ruined_portal!"
            );
        }

        // 2. Test MC 1.21.1 legacy bundle (protocol 767 < 777) BitSet encoding (FriendlyByteBuf.writeBitSet)
        let p121 = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../cache/mauve-worldgen-1.21.1.bin.gz"
        );
        if let Some(b121) = load_gz(p121) {
            assert!(b121.protocol_version < 777);
            let mut state = WasmSeedState::new_with_spawn(b121, 12345, Some([0, 0])).unwrap();
            let mut sec_buf = Vec::new();
            let mut out = Vec::new();
            let fnv = state.generate_packed_chunk_with_mode_dim(
                0,
                0,
                true,
                0,
                &mut sec_buf,
                &mut out,
                None,
            );
            assert_ne!(fnv, 0);
            let mcpl = find_mcpl(&out).expect("missing MCPL in 1.21.1 chunk");
            let mut cur = mcpl;
            // Read all 4 BitSets in FriendlyByteBuf.writeBitSet format: VarInt(longCount) + BE longs
            for _ in 0..4 {
                let long_cnt = read_varint(&mut cur).expect("bad bitset varint") as usize;
                assert!(long_cnt <= 1, "expected 0 or 1 long, got {long_cnt}");
                if long_cnt == 1 {
                    let word = u64::from_be_bytes(cur[..8].try_into().unwrap());
                    cur = &cur[8..];
                    assert_ne!(word, 0);
                }
            }
            let sky_arrays = read_varint(&mut cur).expect("sky array count");
            assert!(sky_arrays > 0 && sky_arrays <= 26);
        }
    }

    #[test]
    fn real_bundle_renders_true_color_surface_water_and_cave_slices() {
        use flate2::read::GzDecoder;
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
        ];
        let Some(gz_path) = candidates.iter().find(|p| std::path::Path::new(p).exists()) else {
            return;
        };
        let gz = std::fs::read(gz_path).unwrap();
        let mut dec = GzDecoder::new(&gz[..]);
        let mut raw = Vec::new();
        dec.read_to_end(&mut raw).unwrap();
        let bundle = WasmWorldgenBundle::from_bundle_bytes(&raw).unwrap();

        // 1. Exact biome names JSON contains expected vanilla biomes
        let bio_json = map::build_biome_names_json(&bundle);
        assert!(
            bio_json.contains("\"Plains\""),
            "expected Plains in biome JSON"
        );
        assert!(
            bio_json.contains("\"Cherry Grove\""),
            "expected Cherry Grove in biome JSON"
        );

        let mut state = WasmSeedState::new_with_spawn(bundle, 424242, Some([0, 0])).unwrap();
        let mut tile = [0u8; 2048];

        // 2. Overworld Surface mode produces varied non-zero RGB + valid heights (and finds water across nearby chunks)
        let mut saw_water = false;
        let mut saw_solid = false;
        let mut distinct_colors = std::collections::HashSet::new();
        for cx in -2..=2 {
            let _flags = state.render_map_tile_v2(0, cx, 0, i32::MIN, &mut tile);
            for i in 0..256 {
                let kind = tile[i * 4 + 3];
                let rgb = (tile[i * 4], tile[i * 4 + 1], tile[i * 4 + 2]);
                distinct_colors.insert(rgb);
                if kind == map::MAP_KIND_WATER {
                    saw_water = true;
                    // Water depth meta must be 1..=63
                    let depth = tile[1792 + i];
                    assert!(
                        (1..=63).contains(&depth),
                        "expected valid water depth, got {depth}"
                    );
                } else if kind == map::MAP_KIND_SOLID {
                    saw_solid = true;
                }
            }
        }
        assert!(saw_solid, "expected solid surface pixels in Overworld");
        assert!(
            distinct_colors.len() >= 4,
            "expected rich varied block colors, got {}",
            distinct_colors.len()
        );
        let _ = saw_water; // seed-dependent within 5 chunks; bathymetry itself is also unit-tested in map.rs

        // 3. Y-Slice Cave Explorer mode at Y=16 produces cut solid walls (253) AND open cave/ore/fluid variety
        let mut saw_cut_wall = false;
        let mut saw_open_cave = false;
        for cx in -2..=2 {
            state.render_map_tile_v2(0, cx, 0, 16, &mut tile);
            for i in 0..256 {
                let kind = tile[i * 4 + 3];
                if kind == map::MAP_KIND_CUT_WALL {
                    saw_cut_wall = true;
                } else if kind == map::MAP_KIND_SOLID
                    || kind == map::MAP_KIND_WATER
                    || kind == map::MAP_KIND_EMISSIVE
                {
                    saw_open_cave = true;
                }
            }
        }
        assert!(
            saw_cut_wall,
            "Y=16 slice must show solid rock cross-section walls"
        );
        assert!(
            saw_open_cave,
            "Y=16 slice across 5 chunks must expose underground caves/aquifers"
        );

        // 4. Nether & End surface modes succeed without panicking
        state.render_map_tile_v2(1, 0, 0, i32::MIN, &mut tile);
        assert!(
            tile[..1024].iter().any(|&b| b != 0),
            "Nether tile must render non-empty pixels"
        );
        state.render_map_tile_v2(2, 0, 0, i32::MIN, &mut tile);
        let has_end_pixels = (0..256).any(|i| {
            tile[i * 4 + 3] == map::MAP_KIND_SOLID || tile[i * 4 + 3] == map::MAP_KIND_VOID
        });
        assert!(has_end_pixels, "End tile must render island/void pixels");
    }

    #[test]
    fn mcpe_compound_emits_native_named_root_when_flag_set() {
        let mut comp = NbtCompound::new();
        comp.insert(
            JavaString::from("id"),
            NbtTag::String(JavaString::from("minecraft:villager")),
        );

        let nameless = encode_mcpe_compound(&comp, false).expect("nameless encode");
        assert_eq!(nameless[0], 0x0A);
        // First byte after 0x0A is TAG_String (8), NOT 0x00 0x00
        assert_eq!(nameless[1], 8);

        let named = encode_mcpe_compound(&comp, true).expect("named encode");
        assert_eq!(named.len(), nameless.len() + 2);
        assert_eq!(&named[..3], &[0x0A, 0x00, 0x00]);
        assert_eq!(&named[3..], &nameless[1..]);

        // Empty compound also works cleanly for both modes
        let empty = NbtCompound::new();
        let empty_nameless = encode_mcpe_compound(&empty, false).unwrap();
        let empty_named = encode_mcpe_compound(&empty, true).unwrap();
        assert_eq!(empty_nameless, vec![0x0A, 0x00]);
        assert_eq!(empty_named, vec![0x0A, 0x00, 0x00, 0x00]);
    }

    type TestBlockEntry<'a> = (&'a str, &'a [(&'a str, &'a str)], u8, u8, u8);

    fn build_test_registry_and_props(
        entries: &[TestBlockEntry<'_>],
    ) -> (horizon_world::registry::BlockRegistry, Vec<u8>) {
        use horizon_world::{DATA_VERSION, nbt::Tag, registry::BlockRegistry};
        let mut states = Vec::with_capacity(entries.len());
        let mut defaults = NbtCompound::new();
        let mut props_bin = Vec::new();
        let mut defs: std::collections::BTreeMap<&str, u8> = std::collections::BTreeMap::new();
        for (idx, &(name, kvs, def_flags, _, _)) in entries.iter().enumerate() {
            let mut st = NbtCompound::new();
            st.insert(JavaString::from("id"), Tag::String(JavaString::from(name)));
            if !kvs.is_empty() {
                let mut props = NbtCompound::new();
                for &(k, v) in kvs {
                    props.insert(JavaString::from(k), Tag::String(JavaString::from(v)));
                }
                st.insert(JavaString::from("properties"), Tag::Compound(props));
            }
            states.push(Tag::Compound(st));
            defaults
                .entry(JavaString::from(name))
                .or_insert(Tag::Int(idx as i32));
            defs.entry(name).or_insert(def_flags);
        }
        let mut root = NbtCompound::new();
        root.insert(JavaString::from("DataVersion"), Tag::Int(DATA_VERSION));
        root.insert(JavaString::from("states"), Tag::List(states));
        root.insert(JavaString::from("defaults"), Tag::Compound(defaults));
        let reg = BlockRegistry::from_nbt(&Tag::Compound(root)).expect("test registry");

        props_bin.extend_from_slice(&(defs.len() as u32).to_le_bytes());
        for (name, f) in defs {
            props_bin.extend_from_slice(&(name.len() as u16).to_le_bytes());
            props_bin.extend_from_slice(name.as_bytes());
            props_bin.push(f);
        }
        props_bin.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for &(_, _, _, st_flags, _) in entries {
            props_bin.push(st_flags);
        }
        for &(_, _, _, _, face_mask) in entries {
            props_bin.push(face_mask);
        }
        (reg, props_bin)
    }

    #[test]
    fn block_placement_succeeds_without_pale_moss_carpet() {
        use horizon_world::{
            block_placement::BlockPlacementBindings, block_properties::BlockPropertiesRegistry,
        };
        use std::collections::BTreeSet;

        // Minimal pre-1.21.4 registry: NO minecraft:pale_moss_carpet!
        let (reg, props_bin) = build_test_registry_and_props(&[
            ("minecraft:air", &[], 0, 2, 0),
            ("minecraft:cave_air", &[], 0, 2, 0),
            ("minecraft:void_air", &[], 0, 2, 0),
            ("minecraft:stone", &[], 17, 25, 63),
            ("minecraft:water", &[("level", "0")], 12, 6, 0),
            ("minecraft:lava", &[("level", "0")], 12, 6, 0),
        ]);
        assert!(reg.default_state("minecraft:pale_moss_carpet").is_none());
        let mut cur = props_bin.as_slice();
        let props = BlockPropertiesRegistry::decode_binary(&reg, &mut cur).expect("props");
        let bindings =
            BlockPlacementBindings::new(&reg, &props, &BTreeSet::new(), &BTreeSet::new())
                .expect("BlockPlacementBindings must succeed without pale_moss_carpet");
        assert_eq!(bindings.registry().len(), 6);
    }

    #[test]
    fn native_264_large_speleothem_and_crevasse_decode_and_place() {
        use horizon_core::random::XoroshiroRandom;
        use horizon_world::{
            block_placement::BlockPlacementBindings,
            block_properties::BlockPropertiesRegistry,
            heightmap::HeightmapType,
            registry::BlockStateId,
            worldgen::{
                anchor::WorldGenerationContext,
                block_feature::FeatureBlockBindings,
                feature::{FeatureBlocks, FeatureWorld},
                feature_graph::FeatureDefinition,
                placement::{PlacementContext, PlacementQueryError},
                state_provider::{StateProviderBindings, StateProviderCatalog},
            },
        };
        use std::collections::{BTreeMap, BTreeSet};

        // Mini 26.4 registry with packed_ice, brittle_ice, ice, water, lava, stone, air
        let (reg, props_bin) = build_test_registry_and_props(&[
            ("minecraft:air", &[], 0, 2, 0),
            ("minecraft:cave_air", &[], 0, 2, 0),
            ("minecraft:void_air", &[], 0, 2, 0),
            ("minecraft:stone", &[], 17, 25, 63),
            ("minecraft:packed_ice", &[], 17, 25, 63),
            ("minecraft:ice", &[], 17, 25, 63),
            ("minecraft:brittle_ice", &[("age", "0")], 17, 25, 63),
            ("minecraft:water", &[("level", "0")], 12, 6, 0),
            ("minecraft:lava", &[("level", "0")], 12, 6, 0),
        ]);
        let mut cur = props_bin.as_slice();
        let props = BlockPropertiesRegistry::decode_binary(&reg, &mut cur).expect("props");
        let tags = BTreeMap::from([
            (
                "minecraft:base_stone_overworld".into(),
                vec!["minecraft:stone".into()],
            ),
            (
                "minecraft:large_icicle_replaceable".into(),
                vec!["minecraft:stone".into(), "minecraft:packed_ice".into()],
            ),
            (
                "minecraft:ice_crevasse_replaceables".into(),
                vec!["minecraft:packed_ice".into(), "minecraft:ice".into()],
            ),
            (
                "minecraft:blocks_fluid_flow".into(),
                vec![
                    "minecraft:stone".into(),
                    "minecraft:packed_ice".into(),
                    "minecraft:ice".into(),
                ],
            ),
        ]);
        let integers = BTreeSet::from([
            ("minecraft:brittle_ice".into(), "age".into()),
            ("minecraft:water".into(), "level".into()),
            ("minecraft:lava".into(), "level".into()),
        ]);
        let sp_bindings = StateProviderBindings::new(&reg, integers.clone(), &tags)
            .expect("sp")
            .with_block_properties(&props)
            .expect("sp props");
        let placement =
            BlockPlacementBindings::new(&reg, &props, &BTreeSet::new(), &BTreeSet::new())
                .expect("placement");
        let catalog = StateProviderCatalog::from_resources(&BTreeMap::new()).expect("catalog");
        let f_bindings = FeatureBlockBindings::with_tags(&reg, integers, &tags)
            .expect("fb")
            .with_block_properties(&props)
            .expect("fb props")
            .with_state_providers(sp_bindings, catalog, placement)
            .expect("fb sp");

        // 1. Decode & place 26.4 minecraft:large_speleothem with base_block = minecraft:packed_ice
        let large_icicle_json = r##"{
            "type": "minecraft:large_speleothem",
            "base_block": "minecraft:packed_ice",
            "replaceable_blocks": "#minecraft:large_icicle_replaceable",
            "column_radius": 3,
            "height_scale": 1.2,
            "max_column_radius_to_cave_height_ratio": 0.5,
            "stalactite_bluntness": 0.5,
            "stalagmite_bluntness": 0.5,
            "wind_speed": 0.0,
            "min_radius_for_wind": 4,
            "min_bluntness_for_wind": 0.6
        }"##;
        let large_icicle = FeatureDefinition::from_json_with_blocks(large_icicle_json, &f_bindings)
            .expect("26.4 large_speleothem must decode natively");

        // 2. Decode & place 26.4 minecraft:crevasse
        let crevasse_json = r##"{
            "type": "minecraft:crevasse",
            "max_width": 4,
            "max_length": 16,
            "min_footprint": 4,
            "cursor_surface_search_range": 8,
            "column_surface_search_range": 8,
            "twistiness": 4.0,
            "tapering": 0.6,
            "turn_factor": 0.05,
            "carve_depth": 6,
            "fill_depth": 3,
            "surface_block": { "id": "minecraft:brittle_ice", "properties": { "age": "0" } },
            "fill_block": { "id": "minecraft:water", "properties": { "level": "0" } },
            "carvable_blocks": { "type": "minecraft:matching_block_tag", "tag": "minecraft:ice_crevasse_replaceables" },
            "acceptable_barrier": { "type": "minecraft:matching_block_tag", "tag": "minecraft:blocks_fluid_flow" }
        }"##;
        let crevasse = FeatureDefinition::from_json_with_blocks(crevasse_json, &f_bindings)
            .expect("26.4 crevasse must decode natively");

        struct MiniWorld {
            blocks: BTreeMap<[i32; 3], BlockStateId>,
            default_air: BlockStateId,
            default_stone: BlockStateId,
            tag_sets: BTreeMap<String, BTreeSet<BlockStateId>>,
        }
        impl MiniWorld {
            fn get(&self, p: [i32; 3]) -> BlockStateId {
                *self.blocks.get(&p).unwrap_or(if p[1] <= 0 {
                    &self.default_stone
                } else {
                    &self.default_air
                })
            }
        }
        impl FeatureWorld for MiniWorld {
            type Error = std::convert::Infallible;
            fn block(&mut self, pos: [i32; 3]) -> Result<BlockStateId, Self::Error> {
                Ok(self.get(pos))
            }
            fn set_block(
                &mut self,
                pos: [i32; 3],
                state: BlockStateId,
                _flags: i32,
            ) -> Result<bool, Self::Error> {
                self.blocks.insert(pos, state);
                Ok(true)
            }
        }
        impl PlacementContext for MiniWorld {
            fn block_state(&mut self, pos: [i32; 3]) -> Result<BlockStateId, PlacementQueryError> {
                Ok(self.get(pos))
            }
            fn block_matches_tag(
                &mut self,
                pos: [i32; 3],
                tag: &str,
            ) -> Result<bool, PlacementQueryError> {
                let st = self.get(pos);
                Ok(self.tag_sets.get(tag).is_some_and(|s| s.contains(&st)))
            }
            fn generation(&self) -> WorldGenerationContext {
                WorldGenerationContext {
                    min_y: -64,
                    height: 384,
                    sea_level: 63,
                }
            }
            fn min_y(&mut self) -> Result<i32, PlacementQueryError> {
                Ok(-64)
            }
            fn max_y(&mut self) -> Result<i32, PlacementQueryError> {
                Ok(319)
            }
            fn height(
                &mut self,
                _kind: HeightmapType,
                _x: i32,
                _z: i32,
            ) -> Result<i32, PlacementQueryError> {
                Ok(80)
            }
        }

        let tag_sets = BTreeMap::from([
            (
                "minecraft:ice_crevasse_replaceables".into(),
                BTreeSet::from([BlockStateId(4), BlockStateId(5)]),
            ),
            (
                "minecraft:blocks_fluid_flow".into(),
                BTreeSet::from([BlockStateId(3), BlockStateId(4), BlockStateId(5)]),
            ),
        ]);

        // Place large_icicle in a stone cave (floor y=10, ceiling y=30) -> must place packed_ice (id 4)!
        let mut cave = MiniWorld {
            blocks: BTreeMap::new(),
            default_air: BlockStateId(0),
            default_stone: BlockStateId(3),
            tag_sets: tag_sets.clone(),
        };
        for x in -12..=12 {
            for z in -12..=12 {
                for y in 0..=40 {
                    let st = if y <= 10 || y >= 30 {
                        BlockStateId(3)
                    } else {
                        BlockStateId(0)
                    };
                    cave.blocks.insert([x, y, z], st);
                }
            }
        }
        let fblocks = FeatureBlocks {
            air: BlockStateId(0),
            stone: BlockStateId(3),
            cobblestone: BlockStateId(3),
            end_stone: BlockStateId(3),
            obsidian: BlockStateId(3),
        };
        let mut rng = XoroshiroRandom::new(12345);
        assert!(
            large_icicle
                .place(&mut cave, &mut rng, [0, 20, 0], fblocks)
                .unwrap()
        );
        let packed_ice_placed = cave
            .blocks
            .values()
            .filter(|&&s| s == BlockStateId(4))
            .count();
        assert!(
            packed_ice_placed > 10,
            "large_speleothem must place packed_ice base_block, placed {packed_ice_placed}"
        );

        // Place crevasse on a flat packed_ice slab (y=1..=20, air above y=20) -> must place brittle_ice + water + air!
        let mut glacier = MiniWorld {
            blocks: BTreeMap::new(),
            default_air: BlockStateId(0),
            default_stone: BlockStateId(3),
            tag_sets,
        };
        for x in -24..=24 {
            for z in -24..=24 {
                for y in 1..=20 {
                    glacier.blocks.insert([x, y, z], BlockStateId(4));
                }
            }
        }
        let mut rng2 = XoroshiroRandom::new(54321);
        assert!(
            crevasse
                .place(&mut glacier, &mut rng2, [0, 20, 0], fblocks)
                .unwrap()
        );
        let brittle_placed = glacier
            .blocks
            .values()
            .filter(|&&s| s == BlockStateId(6))
            .count();
        let water_placed = glacier
            .blocks
            .values()
            .filter(|&&s| s == BlockStateId(7))
            .count();
        let air_carved = (15..20)
            .flat_map(|y| (-16..=16).flat_map(move |x| (-16..=16).map(move |z| [x, y, z])))
            .filter(|p| glacier.get(*p) == BlockStateId(0))
            .count();
        assert!(
            brittle_placed >= 4,
            "crevasse must cap surface with brittle_ice, got {brittle_placed}"
        );
        assert!(
            water_placed >= 4,
            "crevasse must fill bottom with water, got {water_placed}"
        );
        assert!(
            air_carved >= 4,
            "crevasse must carve air gap below brittle_ice, got {air_carved}"
        );
    }

    #[test]
    fn terralith_datapack_loads_and_generates_custom_biomes() {
        use flate2::read::GzDecoder;
        use std::io::Read;
        use std::path::Path;

        let Ok(zip_path) = std::env::var("MAUVE_TEST_TERRALITH_ZIP") else {
            return;
        };
        if !Path::new(&zip_path).is_file() {
            return;
        }
        let bundle_candidates = [
            concat!(env!("CARGO_MANIFEST_DIR"), "/../cache/mauve-worldgen.bin.gz"),
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../mauve-server/cache/mauve-worldgen.bin.gz"
            ),
        ];
        let Some(bundle_path) = bundle_candidates.iter().find(|p| Path::new(p).is_file()) else {
            panic!("missing base mauve-worldgen.bin.gz bundle for Terralith test");
        };

        let mut dec = GzDecoder::new(std::fs::File::open(bundle_path).unwrap());
        let mut raw_bundle = Vec::new();
        dec.read_to_end(&mut raw_bundle).unwrap();

        let zip_bytes = std::fs::read(&zip_path).unwrap();
        let mut ov = horizon_world::worldgen::overrides::WorldgenOverrides::default();
        let mut stats = datapack::DatapackLoadStats::default();
        datapack::load_datapack_bytes("terralith", &zip_bytes, &mut ov, &mut stats)
            .expect("Terralith ZIP load failed");
        eprintln!(
            "[TERRALITH] Loaded {} worldgen JSONs, {} NBT templates ({:.2} MiB uncompressed)",
            stats.files_read,
            stats.templates_read,
            stats.total_bytes as f64 / (1024.0 * 1024.0)
        );
        assert!(stats.files_read > 1000);
        assert!(stats.templates_read > 100);

        let bundle = WasmWorldgenBundle::from_bundle_bytes_with_datapacks(
            &raw_bundle,
            &ov,
            None,
            &stats,
        )
        .expect("WasmWorldgenBundle with Terralith failed");
        let custom_biomes: Vec<_> = bundle
            .data
            .biome_names()
            .iter()
            .filter(|b| b.starts_with("terralith:"))
            .collect();
        eprintln!(
            "[TERRALITH] Total biomes={}, custom terralith biomes={}, warnings={}",
            bundle.data.biome_names().len(),
            custom_biomes.len(),
            bundle.data.warnings().len()
        );
        if !bundle.data.warnings().is_empty() {
            for w in bundle.data.warnings().iter().take(10) {
                eprintln!("[TERRALITH WARN] {w}");
            }
        }
        assert!(
            custom_biomes.len() >= 80,
            "expected >= 80 Terralith custom biomes, got {}",
            custom_biomes.len()
        );

        let mut state = WasmSeedState::new_with_spawn(bundle.clone(), 424242, Some([0, 0]))
            .expect("OverworldGenerator with Terralith failed");

        let mut sec_buf = Vec::new();
        let mut mcp2_buf = Vec::new();
        let mut raw_pkt = Vec::new();
        let mut mcpz = Vec::new();
        let mut tile512 = [0u8; 512];
        let mut tile_v2 = [0u8; 2048];
        let mut seen_biomes = HashSet::new();
        let mut custom_hits = 0usize;

        // Sample chunks across a wider grid to hit diverse Terralith biomes & verify decoration + lighting + MCPZ + map tiles
        for &(cx, cz) in &[
            (0, 0),
            (1, 0),
            (0, 1),
            (16, 16),
            (-24, 32),
            (48, -16),
            (-64, -48),
            (80, 40),
        ] {
            let fnv = state.generate_mcpz_upload_frame_dim(
                cx,
                cz,
                true,
                0,
                &mut sec_buf,
                &mut mcp2_buf,
                &mut raw_pkt,
                &mut mcpz,
                Some(&mut tile512),
            );
            assert!(fnv != 0 && mcpz.len() > 280, "chunk ({cx},{cz}) failed");
            let flags = state.render_map_tile_v2(0, cx, cz, i32::MIN, &mut tile_v2);
            assert!((flags & map::MAP_TILE_FLAG_DECORATED) != 0, "chunk ({cx},{cz}) not decorated!");
            for &bnet in &tile512[256..] {
                if let Some(name) = bundle.data.biome_names().get(bnet as usize) {
                    if name.starts_with("terralith:") {
                        custom_hits += 1;
                    }
                    seen_biomes.insert(name.to_string());
                }
            }
        }
        eprintln!(
            "[TERRALITH] Sampled {} unique biomes ({} custom columns): {:?}",
            seen_biomes.len(),
            custom_hits,
            seen_biomes
        );
        assert!(
            custom_hits > 0,
            "expected at least one Terralith custom biome column across sampled chunks!"
        );

        // Locate a Terralith custom biome & custom structure, and generate the structure chunk!
        let loc_bio = state.locate_biome_json(
            0,
            "terralith:alpine_grove,terralith:forested_highlands,terralith:volcanic_crater,terralith:sakura_grove",
            [0, 80, 0],
            4096,
            32,
            64,
        );
        eprintln!("[TERRALITH] locate_biome -> {loc_bio}");
        assert!(loc_bio.contains("\"found\":true"), "locate_biome failed: {loc_bio}");

        let loc_struct = state.locate_structure_json(
            0,
            "terralith:fortified_village,terralith:spire,terralith:underground_cabin,terralith:fortified_desert_village,terralith:glacial_hut",
            [0, 64, 0],
            64,
        );
        eprintln!("[TERRALITH] locate_structure -> {loc_struct}");
        assert!(
            loc_struct.contains("\"found\":true"),
            "locate_structure failed: {loc_struct}"
        );
        // Extract x/z of the located Terralith structure and generate its decorated chunk!
        let parse_coord = |key: &str| -> i32 {
            let pat = format!("\"{key}\":");
            let idx = loc_struct.find(&pat).unwrap() + pat.len();
            let rest = &loc_struct[idx..];
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '-')
                .unwrap_or(rest.len());
            rest[..end].parse::<i32>().unwrap()
        };
        let sx = parse_coord("x") >> 4;
        let sz = parse_coord("z") >> 4;
        let sfnv = state.generate_mcpz_upload_frame_dim(
            sx,
            sz,
            true,
            0,
            &mut sec_buf,
            &mut mcp2_buf,
            &mut raw_pkt,
            &mut mcpz,
            Some(&mut tile512),
        );
        assert!(sfnv != 0 && mcpz.len() > 280, "Terralith structure chunk ({sx},{sz}) failed");
        let sjson = state.chunk_structures_json(0, sx, sz);
        eprintln!("[TERRALITH] chunk ({sx},{sz}) structures -> {sjson}");

        // Verify Nether & End still work cleanly with Terralith loaded
        for dim in [1u8, 2u8] {
            let dfnv = state.generate_mcpz_upload_frame_dim(
                0,
                0,
                true,
                dim,
                &mut sec_buf,
                &mut mcp2_buf,
                &mut raw_pkt,
                &mut mcpz,
                None,
            );
            assert!(dfnv != 0 && mcpz.len() > 280, "dim {dim} failed under Terralith");
        }

        // Verify Bedrock MCPB encoding works cleanly on a Terralith Overworld chunk
        let mut mcpb_raw = Vec::new();
        let mut mcpb_frame = Vec::new();
        let bfnv = state.generate_bedrock_upload_frame_dim(
            0,
            0,
            true,
            0,
            &mut mcpb_raw,
            &mut mcpb_frame,
            Some(&mut tile512),
        );
        assert!(bfnv != 0 && mcpb_frame.len() > 280 && &mcpb_frame[12..16] == b"MCPB");

        // Verify server_biome_order remapping maps Terralith biomes to exact server network IDs
        let mut reversed_order: Vec<String> = bundle
            .data
            .biome_names()
            .iter()
            .rev()
            .map(|s| s.to_string())
            .collect();
        let last_name = reversed_order[0].clone();
        reversed_order.push("custom:extra_dummy".to_owned());
        let remapped = WasmWorldgenBundle::from_bundle_bytes_with_datapacks(
            &raw_bundle,
            &ov,
            Some(&reversed_order),
            &stats,
        )
        .expect("remapped Terralith bundle failed");
        let gen_idx = remapped
            .data
            .biome_names()
            .iter()
            .position(|b| b.as_ref() == last_name.as_str())
            .unwrap();
        assert_eq!(remapped.gen_biome_to_net[gen_idx], 0);
        let names_json = map::build_biome_names_json(&remapped);
        assert!(names_json.contains("\"0\":"));
    }
}
