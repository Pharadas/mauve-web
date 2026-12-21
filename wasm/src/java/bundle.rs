//! Seed-independent Minecraft 26.3 worldgen bundle, exact Mojang lighting table (`MLGT` v2),
//! `BLOCK_ENTITY_TYPE` network IDs, delta precedence classes, and leaf-distance lookup tables.

use crate::java::datapack::DatapackLoadStats;
use horizon_world::{
    registry::{BlockRegistry, BlockStateId},
    worldgen::{generator::GeneratorData, overrides::WorldgenOverrides},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// Packed `u16` light properties per `BlockStateId`:
/// - bits `0..4`:   `lightEmission` (`0..=15`)
/// - bits `4..8`:   `lightDampening` (`0..=15`)
/// - bit  `8`:      `propagatesSkylightDown`
/// - bit  `9`:      `useShapeForLightOcclusion`
/// - bits `10..16`: 6-bit directional full-face occlusion mask (`DOWN, UP, NORTH, SOUTH, WEST, EAST`)
#[inline]
pub fn light_emission(packed: u16) -> u8 {
    (packed & 0x0F) as u8
}

#[inline]
pub fn light_dampening(packed: u16) -> u8 {
    ((packed >> 4) & 0x0F) as u8
}

#[inline]
pub fn propagates_skylight_down(packed: u16) -> bool {
    (packed & (1 << 8)) != 0
}

#[inline]
pub fn use_shape_for_occlusion(packed: u16) -> bool {
    (packed & (1 << 9)) != 0
}

/// Direction ordinal order matching Mojang `Direction.values()`:
/// `0=DOWN, 1=UP, 2=NORTH, 3=SOUTH, 4=WEST, 5=EAST`.
#[inline]
pub fn face_occludes(packed: u16, dir_ordinal: usize) -> bool {
    (packed & (1 << (10 + dir_ordinal))) != 0
}

/// Precomputed lookup tables for fast post-assembly `LeavesBlock` distance relaxation.
pub struct LeafDistanceTable {
    /// `true` for any block in `#minecraft:prevents_nearby_leaf_decay` (logs/stems/wood).
    pub prevents_decay: Vec<bool>,
    /// `1..=7` for non-persistent leaves; `0` for non-leaves or `persistent=true` leaves.
    pub leaf_distance: Vec<u8>,
    /// For non-persistent leaves: index into `groups`; `u16::MAX` otherwise.
    pub leaf_group: Vec<u16>,
    /// For each leaf group `(block_name, waterlogged)`: `[state_d1, state_d2, ..., state_d7]`.
    pub groups: Vec<[u32; 7]>,
}

impl LeafDistanceTable {
    fn build(data: &GeneratorData) -> Self {
        let reg = data.registry();
        let n = reg.len();
        let mut prevents_decay = vec![false; n];
        let mut leaf_distance = vec![0u8; n];
        let mut leaf_group = vec![u16::MAX; n];
        let mut groups: Vec<[u32; 7]> = Vec::new();
        let mut group_map: HashMap<(String, String), u16> = HashMap::new();

        for i in 0..n {
            let Some(st) = reg.state(BlockStateId(i as u32)) else {
                continue;
            };
            let name = st.name.as_str();
            let short_name = name.strip_prefix("minecraft:").unwrap_or(name);
            if name.ends_with("_log")
                || name.ends_with("_wood")
                || short_name == "crimson_stem"
                || short_name == "warped_stem"
                || short_name == "stripped_crimson_stem"
                || short_name == "stripped_warped_stem"
                || name.ends_with("_hyphae")
            {
                prevents_decay[i] = true;
            }
            if !name.ends_with("_leaves") {
                continue;
            }
            let mut dist: u8 = 0;
            let mut persistent = false;
            let mut waterlogged = String::new();
            for (k, v) in &st.properties {
                match k.as_str() {
                    "distance" => dist = v.parse::<u8>().unwrap_or(0),
                    "persistent" => persistent = v == "true",
                    "waterlogged" => waterlogged = v.clone(),
                    _ => {}
                }
            }
            if (1..=7).contains(&dist) {
                leaf_distance[i] = dist;
                if !persistent {
                    let key = (st.name.clone(), waterlogged);
                    let gidx = *group_map.entry(key).or_insert_with(|| {
                        let id = groups.len() as u16;
                        groups.push([i as u32; 7]);
                        id
                    });
                    leaf_group[i] = gidx;
                    groups[gidx as usize][(dist - 1) as usize] = i as u32;
                }
            }
        }
        Self {
            prevents_decay,
            leaf_distance,
            leaf_group,
            groups,
        }
    }

    #[inline]
    pub fn with_distance(&self, state_raw: u32, dist: u8) -> u32 {
        let g = self
            .leaf_group
            .get(state_raw as usize)
            .copied()
            .unwrap_or(u16::MAX);
        if g == u16::MAX || !(1..=7).contains(&dist) {
            return state_raw;
        }
        self.groups[g as usize][(dist - 1) as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BiomeTreeStyle {
    None,
    SparseOak,
    ForestOakBirch,
    Birch,
    DarkOak,
    PaleOak,
    Spruce,
    Jungle,
    Acacia,
    Cherry,
    SwampOak,
    Mangrove,
}

pub(crate) struct TreePalette {
    pub oak: (BlockStateId, BlockStateId),
    pub birch: (BlockStateId, BlockStateId),
    pub spruce: (BlockStateId, BlockStateId),
    pub dark_oak: (BlockStateId, BlockStateId),
    pub pale_oak: (BlockStateId, BlockStateId),
    pub jungle: (BlockStateId, BlockStateId),
    pub acacia: (BlockStateId, BlockStateId),
    pub cherry: (BlockStateId, BlockStateId),
    pub mangrove: (BlockStateId, BlockStateId),
    soil_states: [Option<BlockStateId>; 8],
}

impl TreePalette {
    fn from_registry(reg: &BlockRegistry) -> Self {
        let get = |name: &str, fallback: BlockStateId| reg.default_state(name).unwrap_or(fallback);
        let oak_log = reg
            .default_state("minecraft:oak_log")
            .unwrap_or(BlockStateId(0));
        let oak_leaves = reg.default_state("minecraft:oak_leaves").unwrap_or(oak_log);
        Self {
            oak: (oak_log, oak_leaves),
            birch: (
                get("minecraft:birch_log", oak_log),
                get("minecraft:birch_leaves", oak_leaves),
            ),
            spruce: (
                get("minecraft:spruce_log", oak_log),
                get("minecraft:spruce_leaves", oak_leaves),
            ),
            dark_oak: (
                get("minecraft:dark_oak_log", oak_log),
                get("minecraft:dark_oak_leaves", oak_leaves),
            ),
            pale_oak: (
                get("minecraft:pale_oak_log", oak_log),
                get("minecraft:pale_oak_leaves", oak_leaves),
            ),
            jungle: (
                get("minecraft:jungle_log", oak_log),
                get("minecraft:jungle_leaves", oak_leaves),
            ),
            acacia: (
                get("minecraft:acacia_log", oak_log),
                get("minecraft:acacia_leaves", oak_leaves),
            ),
            cherry: (
                get("minecraft:cherry_log", oak_log),
                get("minecraft:cherry_leaves", oak_leaves),
            ),
            mangrove: (
                get("minecraft:mangrove_log", oak_log),
                get("minecraft:mangrove_leaves", oak_leaves),
            ),
            soil_states: [
                reg.default_state("minecraft:grass_block"),
                reg.default_state("minecraft:podzol"),
                reg.default_state("minecraft:mycelium"),
                reg.default_state("minecraft:dirt"),
                reg.default_state("minecraft:coarse_dirt"),
                reg.default_state("minecraft:rooted_dirt"),
                reg.default_state("minecraft:mud"),
                reg.default_state("minecraft:moss_block"),
            ],
        }
    }

    #[inline]
    pub(crate) fn is_soil(&self, state: BlockStateId) -> bool {
        self.soil_states.contains(&Some(state))
    }
}

fn classify_biome_tree_style(name: &str) -> (BiomeTreeStyle, u8) {
    match name {
        "minecraft:forest" | "minecraft:flower_forest" | "minecraft:windswept_forest" => {
            (BiomeTreeStyle::ForestOakBirch, 7)
        }
        "minecraft:birch_forest" | "minecraft:old_growth_birch_forest" => {
            (BiomeTreeStyle::Birch, 7)
        }
        "minecraft:dark_forest" => (BiomeTreeStyle::DarkOak, 10),
        "minecraft:pale_garden" => (BiomeTreeStyle::PaleOak, 10),
        "minecraft:taiga"
        | "minecraft:snowy_taiga"
        | "minecraft:old_growth_pine_taiga"
        | "minecraft:old_growth_spruce_taiga"
        | "minecraft:grove" => (BiomeTreeStyle::Spruce, 7),
        "minecraft:jungle" | "minecraft:bamboo_jungle" => (BiomeTreeStyle::Jungle, 10),
        "minecraft:sparse_jungle" => (BiomeTreeStyle::Jungle, 4),
        "minecraft:savanna" | "minecraft:savanna_plateau" | "minecraft:windswept_savanna" => {
            (BiomeTreeStyle::Acacia, 2)
        }
        "minecraft:cherry_grove" => (BiomeTreeStyle::Cherry, 5),
        "minecraft:swamp" => (BiomeTreeStyle::SwampOak, 4),
        "minecraft:mangrove_swamp" => (BiomeTreeStyle::Mangrove, 8),
        "minecraft:wooded_badlands" => (BiomeTreeStyle::SparseOak, 3),
        "minecraft:plains" | "minecraft:sunflower_plains" | "minecraft:meadow" => {
            (BiomeTreeStyle::SparseOak, 1)
        }
        _ => (BiomeTreeStyle::None, 0),
    }
}

/// Priority tier (`0..=5`) for conflict-free `OriginDelta` cross-chunk merging:
/// prevents lower-priority neighbor underground-stone blobs (`gravel`, `granite`, `diorite`,
/// `andesite`, `tuff`, `dirt`) from overwriting geodes, ores, logs, or structures placed by
/// earlier decoration origins, and prevents neighbor foliage from overwriting logs or structures.
fn build_delta_priority(data: &GeneratorData) -> Vec<u8> {
    let reg = data.registry();
    let states = data.block_states();
    let n = reg.len();
    let mut prio = Vec::with_capacity(n);
    for i in 0..n {
        let id = BlockStateId(i as u32);
        let gs = states.get(id);
        if gs.air {
            // Air only appears in an `OriginDelta` when `decorate` actively carved a solid block
            // (geode hollow, mineshaft corridor, dungeon room, village house interior, lake).
            // Tier 4 beats bulk stone/gravel blobs (1), foliage (2), and ores (3), while yielding
            // to structure walls, chests, and spawners (5).
            prio.push(4);
            continue;
        }
        let name = reg.state(id).map_or("", |s| s.name.as_str());
        let p = match name {
            // Tier 0: ephemeral / replaceable ground cover
            "minecraft:snow"
            | "minecraft:short_grass"
            | "minecraft:tall_grass"
            | "minecraft:fern"
            | "minecraft:large_fern"
            | "minecraft:dead_bush"
            | "minecraft:seagrass"
            | "minecraft:tall_seagrass"
            | "minecraft:kelp"
            | "minecraft:kelp_plant"
            | "minecraft:leaf_litter"
            | "minecraft:pink_petals"
            | "minecraft:wildflowers"
            | "minecraft:moss_carpet"
            | "minecraft:pale_moss_carpet"
            | "minecraft:glow_lichen"
            | "minecraft:vine" => 0,

            // Tier 1: bulk underground rock blobs / terrain filler (`UNDERGROUND_ORES` stone variants)
            "minecraft:stone"
            | "minecraft:granite"
            | "minecraft:diorite"
            | "minecraft:andesite"
            | "minecraft:tuff"
            | "minecraft:dirt"
            | "minecraft:coarse_dirt"
            | "minecraft:gravel"
            | "minecraft:sand"
            | "minecraft:red_sand"
            | "minecraft:netherrack"
            | "minecraft:soul_sand"
            | "minecraft:soul_soil"
            | "minecraft:end_stone"
            | "minecraft:water"
            | "minecraft:lava"
            | "minecraft:magma_block" => 1,

            // Tier 4: Amethyst geodes (Step 2 LOCAL_MODIFICATIONS) & Tree trunks/roots
            "minecraft:amethyst_block"
            | "minecraft:budding_amethyst"
            | "minecraft:calcite"
            | "minecraft:smooth_basalt"
            | "minecraft:amethyst_cluster"
            | "minecraft:large_amethyst_bud"
            | "minecraft:medium_amethyst_bud"
            | "minecraft:small_amethyst_bud"
            | "minecraft:mangrove_roots"
            | "minecraft:muddy_mangrove_roots"
            | "minecraft:obsidian"
            | "minecraft:crying_obsidian"
            | "minecraft:bedrock" => 4,

            // Tier 5: High-value structure, container, and architectural blocks (Steps 3-5)
            // Beats neighbor foliage (2), ores (3), and carved air (4) so neighbor origins never
            // punch holes in Bastions, Ancient Cities, Trial Chambers, Desert Pyramids, Villages,
            // Strongholds, Jungle Temples, Nether Fortresses, Igloos, or End Cities.
            "minecraft:spawner"
            | "minecraft:trial_spawner"
            | "minecraft:vault"
            | "minecraft:chest"
            | "minecraft:trapped_chest"
            | "minecraft:ender_chest"
            | "minecraft:barrel"
            | "minecraft:decorated_pot"
            | "minecraft:suspicious_sand"
            | "minecraft:suspicious_gravel"
            | "minecraft:bookshelf"
            | "minecraft:chiseled_bookshelf"
            | "minecraft:lectern"
            | "minecraft:brewing_stand"
            | "minecraft:enchanting_table"
            | "minecraft:bell"
            | "minecraft:end_portal_frame"
            | "minecraft:end_portal"
            | "minecraft:end_gateway"
            | "minecraft:gilded_blackstone"
            | "minecraft:gold_block"
            | "minecraft:diamond_block"
            | "minecraft:iron_block"
            | "minecraft:emerald_block"
            | "minecraft:lodestone"
            | "minecraft:cobblestone"
            | "minecraft:mossy_cobblestone"
            | "minecraft:cobweb"
            | "minecraft:rail"
            | "minecraft:chain"
            | "minecraft:iron_bars"
            | "minecraft:torch"
            | "minecraft:wall_torch"
            | "minecraft:soul_torch"
            | "minecraft:soul_wall_torch"
            | "minecraft:copper_torch"
            | "minecraft:copper_wall_torch"
            | "minecraft:redstone_torch"
            | "minecraft:redstone_wall_torch"
            | "minecraft:lantern"
            | "minecraft:soul_lantern"
            | "minecraft:copper_lantern"
            | "minecraft:campfire"
            | "minecraft:soul_campfire"
            | "minecraft:sandstone"
            | "minecraft:smooth_sandstone"
            | "minecraft:red_sandstone"
            | "minecraft:smooth_red_sandstone"
            | "minecraft:blackstone"
            | "minecraft:basalt"
            | "minecraft:deepslate"
            | "minecraft:reinforced_deepslate"
            | "minecraft:terracotta"
            | "minecraft:hay_block"
            | "minecraft:farmland"
            | "minecraft:dirt_path"
            | "minecraft:furnace"
            | "minecraft:blast_furnace"
            | "minecraft:smoker"
            | "minecraft:crafting_table"
            | "minecraft:cartography_table"
            | "minecraft:fletching_table"
            | "minecraft:smithing_table"
            | "minecraft:grindstone"
            | "minecraft:loom"
            | "minecraft:stonecutter"
            | "minecraft:composter"
            | "minecraft:cauldron"
            | "minecraft:anvil"
            | "minecraft:chipped_anvil"
            | "minecraft:damaged_anvil"
            | "minecraft:tnt"
            | "minecraft:dispenser"
            | "minecraft:dropper"
            | "minecraft:hopper"
            | "minecraft:piston"
            | "minecraft:sticky_piston"
            | "minecraft:observer"
            | "minecraft:repeater"
            | "minecraft:comparator"
            | "minecraft:redstone_lamp"
            | "minecraft:redstone_wire"
            | "minecraft:lever"
            | "minecraft:tripwire_hook"
            | "minecraft:tripwire"
            | "minecraft:copper_block"
            | "minecraft:copper_bulb"
            | "minecraft:copper_grate"
            | "minecraft:end_rod"
            | "minecraft:bone_block"
            | "minecraft:packed_ice"
            | "minecraft:blue_ice"
            | "minecraft:nether_wart"
            | "minecraft:ladder" => 5,

            _ if name.ends_with("_leaves") => 2,
            _ if name.ends_with("_ore")
                || name == "minecraft:ancient_debris"
                || name == "minecraft:raw_iron_block"
                || name == "minecraft:raw_copper_block"
                || name == "minecraft:moss_block"
                || name == "minecraft:clay"
                || name == "minecraft:sculk"
                || name == "minecraft:sculk_catalyst"
                || name == "minecraft:sculk_sensor"
                || name == "minecraft:sculk_shrieker"
                || name == "minecraft:dripstone_block"
                || name == "minecraft:pointed_dripstone" =>
            {
                3
            }
            _ if name.ends_with("_log")
                || name.ends_with("_wood")
                || name.ends_with("_stem")
                || name.ends_with("_hyphae") =>
            {
                4
            }
            _ if name.ends_with("_planks")
                || name.ends_with("_bricks")
                || name.ends_with("_brick_stairs")
                || name.ends_with("_brick_slab")
                || name.ends_with("_brick_wall")
                || name.ends_with("_stairs")
                || name.ends_with("_slab")
                || name.ends_with("_fence")
                || name.ends_with("_fence_gate")
                || name.ends_with("_wall")
                || name.ends_with("_door")
                || name.ends_with("_trapdoor")
                || name.ends_with("_sign")
                || name.ends_with("_banner")
                || name.ends_with("_bed")
                || name.ends_with("_carpet")
                || name.ends_with("_wool")
                || name.ends_with("_terracotta")
                || name.ends_with("_glass")
                || name.ends_with("_glass_pane")
                || name.ends_with("_pressure_plate")
                || name.ends_with("_button")
                || name.starts_with("minecraft:polished_")
                || name.starts_with("minecraft:chiseled_")
                || name.starts_with("minecraft:cut_")
                || name.starts_with("minecraft:purpur_")
                || name.starts_with("minecraft:prismarine")
                || name.starts_with("minecraft:dark_prismarine")
                || name.starts_with("minecraft:sea_lantern")
                || name.starts_with("minecraft:waxed_")
                || name.starts_with("minecraft:oxidized_")
                || name.starts_with("minecraft:weathered_")
                || name.starts_with("minecraft:exposed_") =>
            {
                5
            }
            _ => 2,
        };
        prio.push(p);
    }
    prio
}

/// Multi-version Minecraft `1.18.2`–`26.3+` chunk wire format capability flags (stored in `MLGT` v3).
pub const WIRE_FLAG_HEIGHTMAPS_BINARY: u32 = 1 << 0; // 1.21.5+ (proto >= 770)
pub const WIRE_FLAG_NBT_NAMED_ROOT: u32 = 1 << 1; // 1.18.0-1.20.1 (proto <= 763)
pub const WIRE_FLAG_FIXED_SIZE_LONGS: u32 = 1 << 2; // 1.21.5+ (proto >= 770)
pub const WIRE_FLAG_SECTION_FLUID_CNT: u32 = 1 << 3; // 26.1+ (proto >= 775)
pub const WIRE_FLAG_LIGHT_TRUST_EDGES: u32 = 1 << 4; // 1.18.0-1.19.4 (proto <= 762)
pub const WIRE_FLAG_BIOMES_4096: u32 = 1 << 5; // 26.4+ (proto >= 778): 16x16x16 per-block biomes

pub const WIRE_FLAGS_26_3: u32 =
    WIRE_FLAG_HEIGHTMAPS_BINARY | WIRE_FLAG_FIXED_SIZE_LONGS | WIRE_FLAG_SECTION_FLUID_CNT;

/// Parsed footer from `MLGT` v2 (26.3 default) or `MLGT` v3 (multi-version 1.18.2+).
struct MlgtExt {
    light_table: Vec<u16>,
    be_types: HashMap<String, u32>,
    protocol_version: u32,
    wire_flags: u32,
}

/// Peeks the target Minecraft datapack `pack_format` directly from the `MLGT` v3 footer
/// of a raw `HWGB` bundle without decoding the entire bundle yet.
pub fn peek_bundle_pack_format(bytes: &[u8]) -> u32 {
    if bytes.len() >= 17 && &bytes[bytes.len() - 5..] == b"MLGT\x03" {
        let proto = u32::from_le_bytes(
            bytes[bytes.len() - 17..bytes.len() - 13]
                .try_into()
                .unwrap_or([0; 4]),
        );
        return crate::java::datapack::pack_format_for_protocol(proto);
    }
    crate::java::datapack::DEFAULT_PACK_FORMAT_26_3
}

/// Parses Mauve's optional `MLGT` v2/v3 footer appended to HWGB bundles by `MauveWorldgenBuilder`.
///
/// Returns `Ok(None)` when the bundle has no `MLGT` footer (legacy HWGB bundle), `Ok(Some(_))`
/// when a valid v2/v3 footer is decoded, and `Err(_)` if an `MLGT` footer marker is present but
/// malformed, truncated, or overflows bounds.
fn parse_mlgt_footer(bytes: &[u8], expected_states: usize) -> Result<Option<MlgtExt>, String> {
    if bytes.len() < 13 {
        return Ok(None);
    }
    let tail = &bytes[bytes.len() - 5..];
    if &tail[..4] != b"MLGT" {
        return Ok(None);
    }
    let ver = tail[4];
    if ver != 2 && ver != 3 {
        return Err(format!("unsupported MLGT footer version {ver}"));
    }
    let ext_len = u32::from_le_bytes(
        bytes[bytes.len() - 9..bytes.len() - 5]
            .try_into()
            .map_err(|_| "invalid MLGT length header".to_owned())?,
    ) as usize;
    let total_footer = ext_len
        .checked_add(9)
        .ok_or_else(|| "MLGT footer length overflow".to_owned())?;
    if bytes.len() < total_footer {
        return Err("truncated MLGT footer".to_owned());
    }
    let mut cur = &bytes[bytes.len() - total_footer..bytes.len() - 9];
    let get_u32 = |c: &mut &[u8]| -> Result<u32, String> {
        if c.len() < 4 {
            return Err("truncated MLGT u32 field".to_owned());
        }
        let v = u32::from_le_bytes(c[..4].try_into().unwrap());
        *c = &c[4..];
        Ok(v)
    };
    let get_u16 = |c: &mut &[u8]| -> Result<u16, String> {
        if c.len() < 2 {
            return Err("truncated MLGT u16 field".to_owned());
        }
        let v = u16::from_le_bytes(c[..2].try_into().unwrap());
        *c = &c[2..];
        Ok(v)
    };

    let state_count = get_u32(&mut cur)? as usize;
    let light_bytes = state_count
        .checked_mul(2)
        .ok_or_else(|| "MLGT state_count byte-size overflow".to_owned())?;
    let min_light_and_be = light_bytes
        .checked_add(4)
        .ok_or_else(|| "MLGT state_count header overflow".to_owned())?;
    if state_count != expected_states || cur.len() < min_light_and_be {
        return Err(format!(
            "invalid MLGT light table size (got {state_count}, expected {expected_states})"
        ));
    }
    let mut light_table = Vec::with_capacity(state_count);
    for _ in 0..state_count {
        light_table.push(get_u16(&mut cur)?);
    }

    let be_count = get_u32(&mut cur)? as usize;
    // Each BE type entry encodes at least `id: u32` (4B) + `slen: u16` (2B) = 6 bytes.
    if be_count > cur.len() / 6 {
        return Err(format!(
            "truncated MLGT block entity table (count={be_count})"
        ));
    }
    let mut be_types = HashMap::with_capacity(be_count);
    for _ in 0..be_count {
        let id = get_u32(&mut cur)?;
        let slen = get_u16(&mut cur)? as usize;
        if cur.len() < slen {
            return Err("truncated MLGT block entity name".to_owned());
        }
        let name = std::str::from_utf8(&cur[..slen])
            .map_err(|_| "invalid UTF-8 in MLGT block entity name".to_owned())?
            .to_owned();
        cur = &cur[slen..];
        be_types.insert(name, id);
    }

    let (protocol_version, wire_flags) = if ver >= 3 {
        if cur.len() < 8 {
            return Err("truncated MLGT v3 protocol header".to_owned());
        }
        let pv = get_u32(&mut cur)?;
        let wf = get_u32(&mut cur)?;
        (pv, wf)
    } else {
        (777, WIRE_FLAGS_26_3)
    };

    Ok(Some(MlgtExt {
        light_table,
        be_types,
        protocol_version,
        wire_flags,
    }))
}

/// Fallback heuristic light table used only when loading an older HWGB bundle lacking `MLGT` v2/v3.
fn build_fallback_light_table(data: &GeneratorData) -> Vec<u16> {
    let reg = data.registry();
    let states = data.block_states();
    let n = reg.len();
    let mut table = Vec::with_capacity(n);
    for i in 0..n {
        let id = BlockStateId(i as u32);
        let gs = states.get(id);
        let st = reg.state(id);
        let name = st.map_or("", |s| s.name.as_str());
        let prop = |key: &str| -> Option<&str> {
            st.and_then(|s| {
                s.properties
                    .iter()
                    .find(|(k, _)| k.as_str() == key)
                    .map(|(_, v)| v.as_str())
            })
        };
        let is_lit = prop("lit") == Some("true") || prop("berries") == Some("true");

        let emit: u16 =
            match name {
                "minecraft:lava"
                | "minecraft:lava_cauldron"
                | "minecraft:fire"
                | "minecraft:glowstone"
                | "minecraft:sea_lantern"
                | "minecraft:lantern"
                | "minecraft:jack_o_lantern"
                | "minecraft:shroomlight"
                | "minecraft:beacon"
                | "minecraft:conduit"
                | "minecraft:end_gateway"
                | "minecraft:end_portal"
                | "minecraft:ochre_froglight"
                | "minecraft:verdant_froglight"
                | "minecraft:pearlescent_froglight" => 15,
                "minecraft:campfire"
                | "minecraft:redstone_lamp"
                | "minecraft:copper_bulb"
                | "minecraft:waxed_copper_bulb" => {
                    if is_lit {
                        15
                    } else {
                        0
                    }
                }
                "minecraft:exposed_copper_bulb" | "minecraft:waxed_exposed_copper_bulb" => {
                    if is_lit { 12 } else { 0 }
                }
                "minecraft:weathered_copper_bulb" | "minecraft:waxed_weathered_copper_bulb" => {
                    if is_lit {
                        8
                    } else {
                        0
                    }
                }
                "minecraft:oxidized_copper_bulb" | "minecraft:waxed_oxidized_copper_bulb" => {
                    if is_lit {
                        4
                    } else {
                        0
                    }
                }
                "minecraft:torch"
                | "minecraft:wall_torch"
                | "minecraft:end_rod"
                | "minecraft:copper_torch"
                | "minecraft:copper_wall_torch" => 14,
                "minecraft:cave_vines" | "minecraft:cave_vines_plant" => {
                    if is_lit {
                        14
                    } else {
                        0
                    }
                }
                "minecraft:furnace" | "minecraft:blast_furnace" | "minecraft:smoker" => {
                    if is_lit {
                        13
                    } else {
                        0
                    }
                }
                "minecraft:nether_portal" => 11,
                "minecraft:crying_obsidian"
                | "minecraft:soul_fire"
                | "minecraft:soul_torch"
                | "minecraft:soul_wall_torch"
                | "minecraft:soul_lantern" => 10,
                "minecraft:soul_campfire" => {
                    if is_lit {
                        10
                    } else {
                        0
                    }
                }
                "minecraft:redstone_ore" | "minecraft:deepslate_redstone_ore" => {
                    if is_lit {
                        9
                    } else {
                        0
                    }
                }
                "minecraft:trial_spawner" => match prop("trial_spawner_state") {
                    Some("inactive") => 0,
                    Some("active" | "waiting_for_reward_ejection" | "ejecting_reward") => 8,
                    _ => 4,
                },
                "minecraft:vault" => match prop("vault_state") {
                    Some("active" | "unlocking" | "ejecting") => 12,
                    _ => 6,
                },
                "minecraft:glow_lichen"
                | "minecraft:ender_chest"
                | "minecraft:enchanting_table" => 7,
                "minecraft:redstone_torch" | "minecraft:redstone_wall_torch" => {
                    if is_lit {
                        7
                    } else {
                        0
                    }
                }
                "minecraft:sea_pickle" => {
                    if prop("waterlogged") == Some("true") {
                        let pickles = prop("pickles")
                            .and_then(|v| v.parse::<u16>().ok())
                            .unwrap_or(1)
                            .clamp(1, 4);
                        3 + 3 * pickles
                    } else {
                        0
                    }
                }
                "minecraft:sculk_catalyst" => 6,
                "minecraft:amethyst_cluster" => 5,
                "minecraft:large_amethyst_bud" => 4,
                "minecraft:magma_block" => 3,
                "minecraft:medium_amethyst_bud" | "minecraft:firefly_bush" => 2,
                "minecraft:brown_mushroom"
                | "minecraft:brewing_stand"
                | "minecraft:dragon_egg"
                | "minecraft:end_portal_frame"
                | "minecraft:sculk_sensor"
                | "minecraft:calibrated_sculk_sensor"
                | "minecraft:small_amethyst_bud" => 1,
                "minecraft:respawn_anchor" => match prop("charges") {
                    Some("1") => 3,
                    Some("2") => 7,
                    Some("3") => 11,
                    Some("4") => 15,
                    _ => 0,
                },
                "minecraft:light" => prop("level")
                    .and_then(|v| v.parse::<u16>().ok())
                    .unwrap_or(15)
                    .min(15),
                _ if name == "minecraft:candle" || name.ends_with("_candle") => {
                    if is_lit {
                        let count = prop("candles")
                            .and_then(|v| v.parse::<u16>().ok())
                            .unwrap_or(1)
                            .clamp(1, 4);
                        3 * count
                    } else {
                        0
                    }
                }
                _ if name == "minecraft:candle_cake" || name.ends_with("_candle_cake") => {
                    if is_lit { 3 } else { 0 }
                }
                _ if name.ends_with("_copper_lantern") || name == "minecraft:copper_lantern" => 15,
                _ => 0,
            };

        let (damp, prop_sky): (u16, bool) = if gs.air {
            (0, true)
        } else if name == "minecraft:tinted_glass" {
            (15, false)
        } else if gs.fluid
            || name == "minecraft:ice"
            || name == "minecraft:frosted_ice"
            || name == "minecraft:cobweb"
            || name == "minecraft:slime_block"
            || name == "minecraft:honey_block"
            || name.ends_with("_leaves")
        {
            (1, false)
        } else if !gs.motion
            || name.ends_with("glass")
            || name.ends_with("glass_pane")
            || name.ends_with("_fence")
            || name.ends_with("_fence_gate")
            || name.ends_with("_wall")
            || name.ends_with("_door")
            || name.ends_with("_trapdoor")
            || name.ends_with("_slab")
            || name.ends_with("_stairs")
            || name.ends_with("_sign")
            || name.ends_with("_banner")
            || name.ends_with("_bed")
            || name.ends_with("_carpet")
            || name == "minecraft:spawner"
            || name == "minecraft:trial_spawner"
            || name == "minecraft:vault"
            || name == "minecraft:chest"
            || name == "minecraft:trapped_chest"
            || name == "minecraft:ender_chest"
            || name == "minecraft:iron_bars"
            || name == "minecraft:chain"
            || name == "minecraft:bamboo"
            || name == "minecraft:cactus"
            || name == "minecraft:snow"
            || name == "minecraft:farmland"
            || name == "minecraft:dirt_path"
        {
            (0, true)
        } else {
            (15, false)
        };

        table.push((emit & 0x0F) | ((damp & 0x0F) << 4) | if prop_sky { 1 << 8 } else { 0 });
    }
    table
}

/// Seed-independent worldgen bundle shared across worker invocations.
pub struct WasmWorldgenBundle {
    pub data: Arc<GeneratorData>,
    pub gen_biome_to_net: Vec<u16>,
    pub gen_biome_to_bedrock: Vec<i32>,
    pub net_biome_bits: u8,
    pub direct_block_bits: u8,
    pub net_biome_is_injective: bool,
    pub air_id: BlockStateId,
    pub(crate) tree_palette: TreePalette,
    pub(crate) biome_trees: Vec<(BiomeTreeStyle, u8)>,
    /// Exact Mojang packed light properties per `BlockStateId` (`MLGT` v2/v3 or fallback).
    pub light_table: Vec<u16>,
    /// Exact Mojang `BLOCK_ENTITY_TYPE` network IDs (e.g. `"minecraft:mob_spawner" -> 9`).
    pub be_type_ids: HashMap<String, u32>,
    /// Target Minecraft protocol version (e.g. `758` for 1.18.2, `767` for 1.21.1, `777` for 26.3).
    pub protocol_version: u32,
    /// Multi-version chunk wire format capability flags (`WIRE_FLAG_*`).
    pub wire_flags: u32,
    /// Priority class per `BlockStateId` for conflict-free `OriginDelta` merging.
    pub delta_priority: Vec<u8>,
    /// Fast leaf-distance relaxation lookup tables.
    pub leaf_table: LeafDistanceTable,
    /// Precomputed `[r, g, b, flags]` cartographic colors per `BlockStateId`.
    pub block_map_colors: Vec<[u8; 4]>,
    /// Precomputed grass, foliage, and water tints per generator `BiomeId`.
    pub biome_map_tints: Vec<crate::map::BiomeMapTint>,
    /// JSON metadata summarizing any loaded datapacks (packs, custom biome count, warnings).
    pub datapack_info_json: String,
}

impl WasmWorldgenBundle {
    pub fn from_bundle_bytes(bytes: &[u8]) -> Result<Arc<Self>, String> {
        Self::from_bundle_bytes_with_datapacks(
            bytes,
            &WorldgenOverrides::default(),
            None,
            &DatapackLoadStats::default(),
        )
    }

    pub fn from_bundle_bytes_with_datapacks(
        bytes: &[u8],
        overrides: &WorldgenOverrides,
        server_biome_order: Option<&[String]>,
        dp_stats: &DatapackLoadStats,
    ) -> Result<Arc<Self>, String> {
        let (data, gen_biome_to_net, net_biome_bits) =
            GeneratorData::from_wasm_bundle_with_overrides(bytes, overrides, server_biome_order)
                .map_err(|e| e.to_string())?;
        let mlgt = parse_mlgt_footer(bytes, data.registry().len())?;
        let custom_biomes = data
            .biome_names()
            .iter()
            .filter(|n| !n.starts_with("minecraft:"))
            .count();
        let dp_info = dp_stats.to_json(custom_biomes, data.biome_names().len(), data.warnings());
        Ok(Self::from_generator_data_with_ext(
            data,
            gen_biome_to_net,
            net_biome_bits,
            mlgt,
            dp_info,
        ))
    }

    pub fn from_generator_data(
        data: Arc<GeneratorData>,
        gen_biome_to_net: Vec<u16>,
        net_biome_bits: u8,
    ) -> Arc<Self> {
        Self::from_generator_data_with_ext(
            data,
            gen_biome_to_net,
            net_biome_bits,
            None,
            DatapackLoadStats::default().to_json(0, 0, &[]),
        )
    }

    fn from_generator_data_with_ext(
        data: Arc<GeneratorData>,
        gen_biome_to_net: Vec<u16>,
        net_biome_bits: u8,
        mlgt: Option<MlgtExt>,
        datapack_info_json: String,
    ) -> Arc<Self> {
        let mut seen_net = HashSet::with_capacity(gen_biome_to_net.len());
        let net_biome_is_injective = gen_biome_to_net.iter().all(|&id| seen_net.insert(id));
        let air_id = data
            .registry()
            .default_state("minecraft:air")
            .unwrap_or(BlockStateId(0));
        let reg_len = data.registry().len().max(2);
        // Exact `Mth.ceillog2(reg_len)` matching Mojang `PalettedContainer.Strategy.SECTION_STATES`,
        // clamped to `9..=32` so direct palettes are always > 8 bits and never divide-by-zero.
        let direct_block_bits =
            ((u32::BITS - (reg_len as u32 - 1).leading_zeros()) as u8).clamp(9, 32);
        let tree_palette = TreePalette::from_registry(data.registry());
        let biome_trees = data
            .biome_names()
            .iter()
            .map(|n| classify_biome_tree_style(n))
            .collect();
        let (light_table, be_type_ids, protocol_version, wire_flags) = match mlgt {
            Some(ext) => (
                ext.light_table,
                ext.be_types,
                ext.protocol_version,
                ext.wire_flags,
            ),
            None => (
                build_fallback_light_table(&data),
                HashMap::new(),
                777,
                WIRE_FLAGS_26_3,
            ),
        };
        let delta_priority = build_delta_priority(&data);
        let leaf_table = LeafDistanceTable::build(&data);
        let block_map_colors = crate::map::build_block_map_colors(&data);
        let biome_map_tints = crate::map::build_biome_map_tints(&data);
        let gen_biome_to_bedrock = crate::bedrock::biomes::build_gen_biome_to_bedrock(&data);
        Arc::new(Self {
            data,
            gen_biome_to_net,
            gen_biome_to_bedrock,
            net_biome_bits: net_biome_bits.clamp(4, 16),
            direct_block_bits,
            net_biome_is_injective,
            air_id,
            tree_palette,
            biome_trees,
            light_table,
            be_type_ids,
            protocol_version,
            wire_flags,
            delta_priority,
            leaf_table,
            block_map_colors,
            biome_map_tints,
            datapack_info_json,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mlgt_rejects_malformed_and_overflow_footers() {
        // No MLGT tag -> Ok(None)
        assert!(parse_mlgt_footer(&[0u8; 32], 10).unwrap().is_none());

        // Unsupported version
        let mut bad_ver = vec![0u8; 20];
        bad_ver[15..20].copy_from_slice(b"MLGT\x09");
        assert!(parse_mlgt_footer(&bad_ver, 10).is_err());

        // ext_len overflow (`u32::MAX` + 9)
        let mut overflow = vec![0u8; 32];
        let n = overflow.len();
        overflow[n - 9..n - 5].copy_from_slice(&u32::MAX.to_le_bytes());
        overflow[n - 5..n].copy_from_slice(b"MLGT\x03");
        assert!(parse_mlgt_footer(&overflow, 10).is_err());

        // Valid state_count = 0, huge be_count = u32::MAX (must return Err, not OOM!)
        let mut ext = Vec::new();
        ext.extend_from_slice(&0u32.to_le_bytes()); // state_count = 0
        ext.extend_from_slice(&u32::MAX.to_le_bytes()); // be_count = u32::MAX
        let mut buf = ext.clone();
        buf.extend_from_slice(&(ext.len() as u32).to_le_bytes());
        buf.extend_from_slice(b"MLGT\x03");
        assert!(parse_mlgt_footer(&buf, 0).is_err());

        // Valid minimal MLGT v3 footer
        let mut ok_ext = Vec::new();
        ok_ext.extend_from_slice(&2u32.to_le_bytes()); // 2 states
        ok_ext.extend_from_slice(&0x0100u16.to_le_bytes());
        ok_ext.extend_from_slice(&0x00FFu16.to_le_bytes());
        ok_ext.extend_from_slice(&1u32.to_le_bytes()); // 1 BE type
        ok_ext.extend_from_slice(&5u32.to_le_bytes()); // id = 5
        let name = b"minecraft:chest";
        ok_ext.extend_from_slice(&(name.len() as u16).to_le_bytes());
        ok_ext.extend_from_slice(name);
        ok_ext.extend_from_slice(&767u32.to_le_bytes()); // protocol 1.21.1
        ok_ext.extend_from_slice(&0u32.to_le_bytes()); // wire_flags
        let mut ok_buf = ok_ext.clone();
        ok_buf.extend_from_slice(&(ok_ext.len() as u32).to_le_bytes());
        ok_buf.extend_from_slice(b"MLGT\x03");
        let parsed = parse_mlgt_footer(&ok_buf, 2).unwrap().unwrap();
        assert_eq!(parsed.light_table, vec![0x0100, 0x00FF]);
        assert_eq!(parsed.be_types.get("minecraft:chest"), Some(&5));
        assert_eq!(parsed.protocol_version, 767);
    }
}
