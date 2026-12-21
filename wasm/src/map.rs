//! True block-accurate cartographic & Y-slice (cave explorer) minimap renderer.
//!
//! Produces a 2048-byte `MAP_TILE_V2` tile for a 16×16 chunk:
//! - `[0..1024]`:    256 × RGBA (`R, G, B, kind_alpha`) where:
//!   - `255` = normal opaque terrain / open cave floor (hillshaded on canvas)
//!   - `254` = water with real bathymetry depth (gentle shoreline shading)
//!   - `253` = cut solid rock cross-section in Y-slice mode (cave walls, ores visible)
//!   - `252` = lava / emissive glow (unshaded so lava rivers & glowstone pop)
//!   - `0`   = void (End void / empty column)
//! - `[1024..1536]`: 256 × `i16` LE exact block Y (`-32768` = void)
//! - `[1536..1792]`: 256 × `u8` network biome ID (`0..=255`)
//! - `[1792..2048]`: 256 × `u8` metadata (water depth `1..=63`, cave drop `0..=63`,
//!   `0x80` = solid wall cut, `0x40` = lava, `0xFF` = void)

use crate::bundle::WasmWorldgenBundle;
use horizon_world::{
    heightmap::HeightmapState,
    registry::BlockStateId,
    worldgen::generator::{GeneratorData, ProtoChunk},
};

pub const MAP_FLAG_AIR: u8 = 1 << 0;
pub const MAP_FLAG_WATER: u8 = 1 << 1;
pub const MAP_FLAG_LAVA: u8 = 1 << 2;
pub const MAP_FLAG_GRASS_TINT: u8 = 1 << 3;
pub const MAP_FLAG_FOLIAGE_TINT: u8 = 1 << 4;
pub const MAP_FLAG_SKIP_COVER: u8 = 1 << 5;
pub const MAP_FLAG_EMISSIVE: u8 = 1 << 6;
pub const MAP_FLAG_ORE: u8 = 1 << 7;

pub const MAP_KIND_VOID: u8 = 0;
pub const MAP_KIND_EMISSIVE: u8 = 252;
pub const MAP_KIND_CUT_WALL: u8 = 253;
pub const MAP_KIND_WATER: u8 = 254;
pub const MAP_KIND_SOLID: u8 = 255;

/// Tile render flags returned by `render_map_tile_v2_from_proto`.
pub const MAP_TILE_FLAG_HAS_STRUCT: u32 = 1 << 0;
pub const MAP_TILE_FLAG_DECORATED: u32 = 1 << 1;

#[derive(Clone, Copy, Debug)]
pub struct BiomeMapTint {
    pub grass: [u8; 3],
    pub foliage: [u8; 3],
    pub water: [u8; 3],
}

impl Default for BiomeMapTint {
    fn default() -> Self {
        Self {
            grass: [145, 189, 89],
            foliage: [119, 171, 47],
            water: [63, 118, 228],
        }
    }
}

/// Precompute `[r, g, b, flags]` for every `BlockStateId` in the loaded bundle registry.
pub fn build_block_map_colors(data: &GeneratorData) -> Vec<[u8; 4]> {
    let reg = data.registry();
    let states = data.block_states();
    let n = reg.len();
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let id = BlockStateId(i as u32);
        let gs = states.get(id);
        if gs.is_air() {
            out.push([0, 0, 0, MAP_FLAG_AIR]);
            continue;
        }
        let Some(st) = reg.state(id) else {
            out.push([128, 128, 128, 0]);
            continue;
        };
        let name = st.name.as_str();
        let short = name.strip_prefix("minecraft:").unwrap_or(name);

        let prop = |key: &str| -> Option<&str> {
            st.properties
                .iter()
                .find(|(k, _)| k.as_str() == key)
                .map(|(_, v)| v.as_str())
        };
        let is_snowy = prop("snowy") == Some("true");
        let is_waterlogged = prop("waterlogged") == Some("true");

        let entry = classify_block_color(short, is_snowy, is_waterlogged);
        out.push(entry);
    }
    out
}

fn dye_rgb(prefix: &str) -> Option<[u8; 3]> {
    match prefix {
        "white" => Some([232, 234, 236]),
        "orange" => Some([224, 124, 42]),
        "magenta" => Some([188, 76, 176]),
        "light_blue" => Some([98, 168, 218]),
        "yellow" => Some([232, 204, 62]),
        "lime" => Some([124, 194, 46]),
        "pink" => Some([234, 148, 174]),
        "gray" => Some([78, 84, 88]),
        "light_gray" => Some([154, 154, 148]),
        "cyan" => Some([38, 142, 152]),
        "purple" => Some([132, 58, 174]),
        "blue" => Some([58, 76, 168]),
        "brown" => Some([124, 82, 52]),
        "green" => Some([94, 124, 44]),
        "red" => Some([174, 48, 44]),
        "black" => Some([34, 34, 40]),
        _ => None,
    }
}

fn terracotta_dye_rgb(prefix: &str) -> Option<[u8; 3]> {
    match prefix {
        "white" => Some([210, 178, 161]),
        "orange" => Some([164, 86, 40]),
        "magenta" => Some([152, 88, 110]),
        "light_blue" => Some([114, 110, 138]),
        "yellow" => Some([188, 134, 42]),
        "lime" => Some([104, 118, 54]),
        "pink" => Some([162, 78, 80]),
        "gray" => Some([60, 44, 38]),
        "light_gray" => Some([138, 108, 98]),
        "cyan" => Some([88, 92, 92]),
        "purple" => Some([118, 70, 88]),
        "blue" => Some([76, 62, 92]),
        "brown" => Some([82, 54, 38]),
        "green" => Some([78, 84, 44]),
        "red" => Some([146, 62, 48]),
        "black" => Some([39, 24, 18]),
        _ => None,
    }
}

fn wood_rgb(short: &str) -> Option<[u8; 3]> {
    if short.starts_with("birch_") || short.starts_with("stripped_birch_") {
        return Some([202, 188, 138]);
    }
    if short.starts_with("spruce_") || short.starts_with("stripped_spruce_") {
        return Some([112, 84, 52]);
    }
    if short.starts_with("dark_oak_") || short.starts_with("stripped_dark_oak_") {
        return Some([78, 54, 34]);
    }
    if short.starts_with("jungle_") || short.starts_with("stripped_jungle_") {
        return Some([158, 116, 82]);
    }
    if short.starts_with("acacia_") || short.starts_with("stripped_acacia_") {
        return Some([168, 94, 54]);
    }
    if short.starts_with("mangrove_") || short.starts_with("stripped_mangrove_") {
        return Some([118, 58, 52]);
    }
    if short.starts_with("cherry_") || short.starts_with("stripped_cherry_") {
        return Some([214, 168, 164]);
    }
    if short.starts_with("pale_oak_") || short.starts_with("stripped_pale_oak_") {
        return Some([184, 178, 172]);
    }
    if short.starts_with("crimson_") || short.starts_with("stripped_crimson_") {
        return Some([118, 52, 76]);
    }
    if short.starts_with("warped_") || short.starts_with("stripped_warped_") {
        return Some([46, 116, 112]);
    }
    if short.starts_with("bamboo_") {
        return Some([192, 172, 86]);
    }
    if short.starts_with("oak_") || short.starts_with("stripped_oak_") {
        return Some([156, 126, 78]);
    }
    None
}

fn classify_block_color(short: &str, is_snowy: bool, is_waterlogged: bool) -> [u8; 4] {
    // 1. Fluids & submerged plants (treated as water so ocean bathymetry is crystal clear)
    match short {
        "water" | "bubble_column" | "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant"
        | "sea_pickle" => {
            return [63, 118, 228, MAP_FLAG_WATER];
        }
        "lava" => {
            return [242, 108, 28, MAP_FLAG_LAVA | MAP_FLAG_EMISSIVE];
        }
        _ => {}
    }

    // 2. Ephemeral non-solid scatter (skip so true ground surface shows cleanly)
    if matches!(
        short,
        "short_grass"
            | "tall_grass"
            | "fern"
            | "large_fern"
            | "dead_bush"
            | "bush"
            | "firefly_bush"
            | "short_dry_grass"
            | "tall_dry_grass"
            | "dandelion"
            | "poppy"
            | "blue_orchid"
            | "allium"
            | "azure_bluet"
            | "red_tulip"
            | "orange_tulip"
            | "white_tulip"
            | "pink_tulip"
            | "oxeye_daisy"
            | "cornflower"
            | "lily_of_the_valley"
            | "wither_rose"
            | "torchflower"
            | "pitcher_plant"
            | "sunflower"
            | "lilac"
            | "rose_bush"
            | "peony"
            | "open_eyeblossom"
            | "closed_eyeblossom"
            | "pink_petals"
            | "wildflowers"
            | "leaf_litter"
            | "sugar_cane"
            | "brown_mushroom"
            | "red_mushroom"
            | "crimson_roots"
            | "warped_roots"
            | "nether_sprouts"
            | "crimson_fungus"
            | "warped_fungus"
            | "twisting_vines"
            | "twisting_vines_plant"
            | "weeping_vines"
            | "weeping_vines_plant"
            | "cave_vines"
            | "cave_vines_plant"
            | "glow_lichen"
            | "hanging_roots"
            | "pale_hanging_moss"
            | "sculk_vein"
            | "cobweb"
            | "torch"
            | "wall_torch"
            | "soul_torch"
            | "soul_wall_torch"
            | "redstone_torch"
            | "redstone_wall_torch"
            | "copper_torch"
            | "copper_wall_torch"
            | "fire"
            | "soul_fire"
            | "bamboo_sapling"
            | "sweet_berry_bush"
            | "small_dripleaf"
            | "spore_blossom"
            | "rail"
            | "powered_rail"
            | "detector_rail"
            | "activator_rail"
            | "ladder"
            | "tripwire"
            | "string"
            | "redstone_wire"
            | "barrier"
            | "light"
            | "structure_void"
    ) || short.ends_with("_sapling")
        || short.ends_with("_coral")
        || short.ends_with("_coral_fan")
        || short.ends_with("_coral_wall_fan")
    {
        if is_waterlogged
            || short.ends_with("_coral")
            || short.ends_with("_coral_fan")
            || short.ends_with("_coral_wall_fan")
        {
            return [63, 118, 228, MAP_FLAG_WATER];
        }
        return [0, 0, 0, MAP_FLAG_SKIP_COVER];
    }

    // 3. Exact iconic natural terrain & surface blocks
    match short {
        "grass_block" => {
            if is_snowy {
                return [240, 246, 252, 0];
            }
            return [255, 255, 255, MAP_FLAG_GRASS_TINT];
        }
        "snow" | "snow_block" | "powder_snow" => return [242, 247, 252, 0],
        "ice" | "frosted_ice" => return [154, 198, 246, 0],
        "packed_ice" => return [138, 178, 238, 0],
        "blue_ice" => return [114, 166, 250, 0],
        "dirt" | "rooted_dirt" => return [142, 102, 70, 0],
        "coarse_dirt" => return [124, 88, 60, 0],
        "dirt_path" => return [158, 134, 82, 0],
        "farmland" => return [116, 78, 46, 0],
        "podzol" => {
            if is_snowy {
                return [240, 246, 252, 0];
            }
            return [112, 84, 52, 0];
        }
        "mycelium" => {
            if is_snowy {
                return [240, 246, 252, 0];
            }
            return [130, 114, 126, 0];
        }
        "mud" | "muddy_mangrove_roots" => return [68, 62, 68, 0],
        "packed_mud" => return [142, 108, 82, 0],
        "mud_bricks" | "mud_brick_stairs" | "mud_brick_slab" | "mud_brick_wall" => {
            return [136, 104, 80, 0];
        }
        "clay" => return [158, 166, 180, 0],
        "gravel" | "suspicious_gravel" => return [134, 130, 126, 0],
        "sand" | "suspicious_sand" => return [224, 212, 162, 0],
        "sandstone"
        | "chiseled_sandstone"
        | "cut_sandstone"
        | "smooth_sandstone"
        | "sandstone_stairs"
        | "sandstone_slab"
        | "sandstone_wall"
        | "smooth_sandstone_stairs"
        | "smooth_sandstone_slab"
        | "cut_sandstone_slab" => return [214, 200, 148, 0],
        "red_sand" => return [198, 108, 46, 0],
        "red_sandstone"
        | "chiseled_red_sandstone"
        | "cut_red_sandstone"
        | "smooth_red_sandstone"
        | "red_sandstone_stairs"
        | "red_sandstone_slab"
        | "red_sandstone_wall"
        | "smooth_red_sandstone_stairs"
        | "smooth_red_sandstone_slab"
        | "cut_red_sandstone_slab" => return [184, 98, 38, 0],
        "terracotta" => return [156, 94, 70, 0],

        // Rocks & underground stone
        "stone" | "smooth_stone" | "smooth_stone_slab" | "stone_slab" | "stone_stairs"
        | "infested_stone" => return [132, 132, 134, 0],
        "cobblestone"
        | "cobblestone_stairs"
        | "cobblestone_slab"
        | "cobblestone_wall"
        | "infested_cobblestone" => return [124, 124, 126, 0],
        "mossy_cobblestone"
        | "mossy_cobblestone_stairs"
        | "mossy_cobblestone_slab"
        | "mossy_cobblestone_wall"
        | "mossy_stone_bricks"
        | "mossy_stone_brick_stairs"
        | "mossy_stone_brick_slab"
        | "mossy_stone_brick_wall" => return [108, 124, 94, 0],
        "andesite" | "polished_andesite" => return [138, 140, 140, 0],
        "diorite" | "polished_diorite" => return [192, 192, 196, 0],
        "granite" | "polished_granite" => return [154, 108, 90, 0],
        "calcite" => return [224, 224, 218, 0],
        "dripstone_block" | "pointed_dripstone" => return [134, 108, 94, 0],
        "bedrock" => return [44, 44, 48, 0],
        "moss_block" | "moss_carpet" => return [96, 128, 54, 0],
        "pale_moss_block" | "pale_moss_carpet" => return [112, 118, 110, 0],
        "lily_pad" | "big_dripleaf" | "big_dripleaf_stem" => return [46, 122, 50, 0],
        "cactus" => return [84, 134, 54, 0],
        "bamboo" => return [114, 156, 48, 0],
        "hay_block" => return [188, 152, 48, 0],
        "melon" => return [132, 168, 48, 0],
        "pumpkin" | "carved_pumpkin" => return [206, 124, 34, 0],
        "jack_o_lantern" => return [228, 156, 52, MAP_FLAG_EMISSIVE],
        "brown_mushroom_block" => return [148, 112, 84, 0],
        "red_mushroom_block" => return [196, 52, 48, 0],
        "mushroom_stem" => return [204, 198, 186, 0],
        "resin_block" | "resin_bricks" | "resin_clump" => return [214, 112, 44, 0],

        // Deep Dark, Geodes, Caves
        "sculk" | "sculk_shrieker" | "sculk_sensor" | "calibrated_sculk_sensor" => {
            return [18, 46, 56, 0];
        }
        "sculk_catalyst" => return [176, 184, 162, 0],
        "reinforced_deepslate" => return [88, 96, 92, 0],
        "amethyst_block" | "budding_amethyst" => return [142, 98, 194, 0],
        "amethyst_cluster"
        | "large_amethyst_bud"
        | "medium_amethyst_bud"
        | "small_amethyst_bud" => return [176, 126, 228, MAP_FLAG_EMISSIVE],

        // Ores (highlighted cleanly in Y-slice cave view)
        "coal_ore" | "deepslate_coal_ore" => return [64, 66, 70, MAP_FLAG_ORE],
        "iron_ore" | "deepslate_iron_ore" | "raw_iron_block" => {
            return [206, 170, 142, MAP_FLAG_ORE];
        }
        "copper_ore" | "deepslate_copper_ore" | "raw_copper_block" => {
            return [204, 118, 82, MAP_FLAG_ORE];
        }
        "gold_ore" | "deepslate_gold_ore" | "nether_gold_ore" | "raw_gold_block" | "gold_block" => {
            return [242, 202, 62, MAP_FLAG_ORE];
        }
        "redstone_ore" | "deepslate_redstone_ore" | "redstone_block" => {
            return [214, 48, 48, MAP_FLAG_ORE];
        }
        "lapis_ore" | "deepslate_lapis_ore" | "lapis_block" => {
            return [48, 92, 206, MAP_FLAG_ORE];
        }
        "diamond_ore" | "deepslate_diamond_ore" | "diamond_block" => {
            return [76, 228, 222, MAP_FLAG_ORE];
        }
        "emerald_ore" | "deepslate_emerald_ore" | "emerald_block" => {
            return [48, 212, 108, MAP_FLAG_ORE];
        }
        "nether_quartz_ore" => return [222, 210, 192, MAP_FLAG_ORE],
        "ancient_debris" => return [144, 96, 76, MAP_FLAG_ORE],

        // Nether
        "netherrack" => return [110, 46, 46, 0],
        "crimson_nylium" => return [152, 42, 48, 0],
        "warped_nylium" => return [38, 134, 122, 0],
        "nether_wart_block" => return [132, 18, 22, 0],
        "warped_wart_block" => return [24, 128, 118, 0],
        "soul_sand" => return [88, 68, 56, 0],
        "soul_soil" => return [76, 58, 46, 0],
        "basalt" | "polished_basalt" | "smooth_basalt" => return [82, 80, 90, 0],
        "gilded_blackstone" => return [124, 98, 52, MAP_FLAG_ORE],
        "glowstone" => return [240, 202, 106, MAP_FLAG_EMISSIVE],
        "shroomlight" => return [246, 162, 78, MAP_FLAG_EMISSIVE],
        "magma_block" => return [188, 82, 30, MAP_FLAG_EMISSIVE],
        "obsidian" => return [28, 20, 42, 0],
        "crying_obsidian" => return [74, 38, 128, MAP_FLAG_EMISSIVE],
        "bone_block" => return [218, 212, 188, 0],
        "nether_portal" => return [146, 62, 224, MAP_FLAG_EMISSIVE],

        // End
        "end_stone"
        | "end_stone_bricks"
        | "end_stone_brick_stairs"
        | "end_stone_brick_slab"
        | "end_stone_brick_wall" => return [220, 224, 162, 0],
        "chorus_plant" | "chorus_flower" => return [104, 70, 116, 0],
        "end_rod" => return [236, 226, 212, MAP_FLAG_EMISSIVE],
        "end_portal" | "end_gateway" => return [18, 24, 34, MAP_FLAG_EMISSIVE],
        "end_portal_frame" => return [92, 128, 108, 0],

        // Structures & special
        "sea_lantern" => return [184, 224, 218, MAP_FLAG_EMISSIVE],
        "ochre_froglight" => return [246, 228, 174, MAP_FLAG_EMISSIVE],
        "verdant_froglight" => return [186, 232, 188, MAP_FLAG_EMISSIVE],
        "pearlescent_froglight" => return [234, 202, 236, MAP_FLAG_EMISSIVE],
        "lantern" | "campfire" => return [234, 164, 76, MAP_FLAG_EMISSIVE],
        "soul_lantern" | "soul_campfire" => return [94, 218, 226, MAP_FLAG_EMISSIVE],
        "sponge" | "wet_sponge" => return [196, 192, 78, 0],
        "prismarine" | "prismarine_stairs" | "prismarine_slab" | "prismarine_wall" => {
            return [94, 154, 146, 0];
        }
        "prismarine_bricks" | "prismarine_brick_stairs" | "prismarine_brick_slab" => {
            return [102, 174, 160, 0];
        }
        "dark_prismarine" | "dark_prismarine_stairs" | "dark_prismarine_slab" => {
            return [54, 92, 78, 0];
        }
        "bricks" | "brick_stairs" | "brick_slab" | "brick_wall" => return [156, 94, 78, 0],
        "chest" | "trapped_chest" | "barrel" | "crafting_table" | "bookshelf" => {
            return [162, 118, 66, 0];
        }
        "spawner" | "trial_spawner" | "vault" => return [78, 102, 118, MAP_FLAG_EMISSIVE],
        "iron_block" | "iron_bars" => return [208, 208, 212, 0],

        // Leaves (exact fixed colors vs biome foliage tinted)
        "spruce_leaves" => return [97, 148, 97, 0],
        "birch_leaves" => return [124, 162, 84, 0],
        "cherry_leaves" => return [240, 164, 198, 0],
        "pale_oak_leaves" => return [118, 126, 116, 0],
        "azalea_leaves" => return [102, 136, 56, 0],
        "flowering_azalea_leaves" => return [134, 128, 96, 0],
        "oak_leaves" | "jungle_leaves" | "acacia_leaves" | "dark_oak_leaves"
        | "mangrove_leaves" | "vine" => return [255, 255, 255, MAP_FLAG_FOLIAGE_TINT],
        _ => {}
    }

    // 4. Suffix & family matches
    if short.ends_with("_leaves") {
        return [255, 255, 255, MAP_FLAG_FOLIAGE_TINT];
    }
    if short.contains("deepslate") {
        return [78, 80, 88, 0];
    }
    if short.contains("tuff") {
        return [108, 110, 100, 0];
    }
    if short.contains("blackstone") {
        return [50, 46, 54, 0];
    }
    if short.contains("nether_brick") {
        return [54, 28, 32, 0];
    }
    if short.contains("purpur") {
        return [172, 126, 172, 0];
    }
    if short.contains("quartz") {
        return [230, 224, 214, 0];
    }
    if short.contains("stone_brick") {
        return [126, 126, 128, 0];
    }
    if short.contains("andesite") {
        return [138, 140, 140, 0];
    }
    if short.contains("diorite") {
        return [192, 192, 196, 0];
    }
    if short.contains("granite") {
        return [154, 108, 90, 0];
    }
    if short.contains("oxidized_copper") {
        return [84, 162, 134, 0];
    }
    if short.contains("weathered_copper") {
        return [110, 152, 110, 0];
    }
    if short.contains("exposed_copper") {
        return [162, 126, 104, 0];
    }
    if short.contains("copper") {
        return [194, 108, 78, 0];
    }
    if let Some(prefix) = short.strip_suffix("_terracotta") {
        let p = prefix.strip_suffix("_glazed").unwrap_or(prefix);
        if let Some([r, g, b]) = terracotta_dye_rgb(p) {
            return [r, g, b, 0];
        }
    }
    for suf in [
        "_wool",
        "_carpet",
        "_concrete",
        "_concrete_powder",
        "_stained_glass",
        "_stained_glass_pane",
        "_bed",
        "_banner",
        "_shulker_box",
    ] {
        if let Some(prefix) = short.strip_suffix(suf)
            && let Some([r, g, b]) = dye_rgb(prefix)
        {
            return [r, g, b, 0];
        }
    }
    if short.ends_with("_coral_block") {
        if short.starts_with("dead_") {
            return [130, 124, 120, 0];
        }
        if short.starts_with("tube_") {
            return [54, 94, 206, 0];
        }
        if short.starts_with("brain_") {
            return [206, 94, 156, 0];
        }
        if short.starts_with("bubble_") {
            return [166, 36, 162, 0];
        }
        if short.starts_with("fire_") {
            return [176, 40, 48, 0];
        }
        if short.starts_with("horn_") {
            return [216, 198, 62, 0];
        }
    }
    if let Some([r, g, b]) = wood_rgb(short) {
        return [r, g, b, 0];
    }
    if short.contains("glass") {
        return [192, 212, 224, 0];
    }

    // Default neutral stone-gray fallback
    [136, 134, 130, 0]
}

fn parse_rgb_u32(val: u32) -> [u8; 3] {
    [
        ((val >> 16) & 0xFF) as u8,
        ((val >> 8) & 0xFF) as u8,
        (val & 0xFF) as u8,
    ]
}

fn parse_json_color_field(json: &str, key: &str) -> Option<[u8; 3]> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let val = rest[colon + 1..].trim_start();
    if let Some(stripped) = val.strip_prefix("\"#") {
        let hex = stripped.get(..6)?;
        let n = u32::from_str_radix(hex, 16).ok()?;
        return Some(parse_rgb_u32(n));
    }
    let digits: String = val
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    if let Ok(n) = digits.parse::<i64>() {
        return Some(parse_rgb_u32((n as u32) & 0xFFFFFF));
    }
    None
}

fn classify_biome_tint(name: &str, json: &str) -> BiomeMapTint {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    let mut tint = match short {
        "plains" | "sunflower_plains" | "river" => BiomeMapTint {
            grass: [145, 189, 89],
            foliage: [119, 171, 47],
            water: [63, 118, 228],
        },
        "forest" | "flower_forest" | "dappled_forest" => BiomeMapTint {
            grass: [121, 192, 90],
            foliage: [89, 174, 48],
            water: [63, 118, 228],
        },
        "birch_forest" | "old_growth_birch_forest" => BiomeMapTint {
            grass: [136, 187, 103],
            foliage: [107, 169, 65],
            water: [63, 118, 228],
        },
        "dark_forest" => BiomeMapTint {
            grass: [80, 122, 50],
            foliage: [89, 174, 48],
            water: [63, 118, 228],
        },
        "pale_garden" => BiomeMapTint {
            grass: [119, 130, 114],
            foliage: [135, 141, 118],
            water: [118, 136, 157],
        },
        "cherry_grove" => BiomeMapTint {
            grass: [182, 219, 97],
            foliage: [182, 219, 97],
            water: [93, 183, 239],
        },
        "meadow" => BiomeMapTint {
            grass: [131, 187, 109],
            foliage: [99, 169, 72],
            water: [14, 78, 207],
        },
        "taiga" | "old_growth_pine_taiga" | "old_growth_spruce_taiga" => BiomeMapTint {
            grass: [134, 183, 131],
            foliage: [104, 164, 100],
            water: [63, 118, 228],
        },
        "snowy_taiga" | "snowy_plains" | "ice_spikes" | "snowy_slopes" | "grove"
        | "jagged_peaks" | "frozen_peaks" | "snowy_beach" | "frozen_river" => BiomeMapTint {
            grass: [128, 180, 151],
            foliage: [96, 161, 123],
            water: [57, 56, 201],
        },
        "stony_peaks"
        | "stony_shore"
        | "windswept_hills"
        | "windswept_forest"
        | "windswept_gravelly_hills" => BiomeMapTint {
            grass: [138, 182, 137],
            foliage: [107, 163, 106],
            water: [63, 118, 228],
        },
        "jungle" | "bamboo_jungle" => BiomeMapTint {
            grass: [89, 201, 60],
            foliage: [48, 187, 11],
            water: [63, 118, 228],
        },
        "sparse_jungle" => BiomeMapTint {
            grass: [100, 199, 63],
            foliage: [62, 184, 15],
            water: [63, 118, 228],
        },
        "savanna" | "savanna_plateau" | "windswept_savanna" | "desert" => BiomeMapTint {
            grass: [191, 183, 85],
            foliage: [174, 164, 42],
            water: [63, 118, 228],
        },
        "badlands" | "wooded_badlands" | "eroded_badlands" => BiomeMapTint {
            grass: [144, 129, 77],
            foliage: [158, 129, 77],
            water: [63, 118, 228],
        },
        "swamp" => BiomeMapTint {
            grass: [106, 112, 57],
            foliage: [106, 112, 57],
            water: [97, 123, 100],
        },
        "mangrove_swamp" => BiomeMapTint {
            grass: [106, 112, 57],
            foliage: [141, 177, 39],
            water: [58, 122, 106],
        },
        "mushroom_fields" => BiomeMapTint {
            grass: [85, 201, 63],
            foliage: [43, 187, 15],
            water: [63, 118, 228],
        },
        "warm_ocean" => BiomeMapTint {
            grass: [145, 189, 89],
            foliage: [119, 171, 47],
            water: [67, 213, 238],
        },
        "lukewarm_ocean" | "deep_lukewarm_ocean" => BiomeMapTint {
            grass: [145, 189, 89],
            foliage: [119, 171, 47],
            water: [69, 173, 242],
        },
        "cold_ocean" | "deep_cold_ocean" => BiomeMapTint {
            grass: [134, 183, 131],
            foliage: [104, 164, 100],
            water: [61, 87, 214],
        },
        "frozen_ocean" | "deep_frozen_ocean" => BiomeMapTint {
            grass: [128, 180, 151],
            foliage: [96, 161, 123],
            water: [57, 56, 201],
        },
        "lush_caves" => BiomeMapTint {
            grass: [145, 189, 89],
            foliage: [119, 171, 47],
            water: [63, 118, 228],
        },
        _ => BiomeMapTint::default(),
    };

    // Respect explicit overrides in the bundle's Mojang or datapack biome JSON
    if let Some(wc) = parse_json_color_field(json, "water_color")
        .or_else(|| parse_json_color_field(json, "minecraft:visual/water_color"))
    {
        tint.water = wc;
    }
    if let Some(gc) = parse_json_color_field(json, "grass_color") {
        tint.grass = gc;
    }
    if let Some(fc) = parse_json_color_field(json, "foliage_color") {
        tint.foliage = fc;
    }
    tint
}

/// Precompute grass, foliage, and water tints for every generator biome ID in the bundle.
pub fn build_biome_map_tints(data: &GeneratorData) -> Vec<BiomeMapTint> {
    let names = data.biome_names();
    let mut tints = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let json = data.biome_json(horizon_world::worldgen::biome::BiomeId(i as u32));
        tints.push(classify_biome_tint(name, json));
    }
    tints
}

/// Format `"minecraft:cherry_grove"` -> `"Cherry Grove"`, `"terralith:alpine_grove"` -> `"Alpine Grove"`.
pub fn format_biome_display_name(raw: &str) -> String {
    let short = raw.split_once(':').map_or(raw, |(_, path)| path);
    let mut out = String::with_capacity(short.len());
    let mut cap = true;
    for ch in short.chars() {
        if ch == '_' || ch == '-' || ch == '/' {
            out.push(' ');
            cap = true;
        } else if cap {
            for up in ch.to_uppercase() {
                out.push(up);
            }
            cap = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Serialize `{ "<net_biome_id>": "<Display Name>", ... }` JSON directly from the active bundle.
pub fn build_biome_names_json(bundle: &WasmWorldgenBundle) -> String {
    let names = bundle.data.biome_names();
    let mut by_net: Vec<(u16, String)> = Vec::with_capacity(names.len());
    for (gen_idx, raw) in names.iter().enumerate() {
        let net = bundle
            .gen_biome_to_net
            .get(gen_idx)
            .copied()
            .unwrap_or(gen_idx as u16);
        by_net.push((net, format_biome_display_name(raw)));
    }
    by_net.sort_by_key(|(id, _)| *id);
    by_net.dedup_by_key(|(id, _)| *id);

    let mut json = String::with_capacity(by_net.len() * 24 + 4);
    json.push('{');
    for (idx, (net, label)) in by_net.iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        json.push('"');
        json.push_str(&net.to_string());
        json.push_str("\":\"");
        for ch in label.chars() {
            match ch {
                '"' => json.push_str("\\\""),
                '\\' => json.push_str("\\\\"),
                '\n' => json.push_str("\\n"),
                '\r' => json.push_str("\\r"),
                '\t' => json.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    json.push_str(&format!("\\u{:04x}", c as u32));
                }
                c => json.push(c),
            }
        }
        json.push('"');
    }
    json.push('}');
    json
}

#[inline]
fn resolve_block_rgb(entry: [u8; 4], tint: BiomeMapTint) -> [u8; 3] {
    let flags = entry[3];
    if (flags & MAP_FLAG_GRASS_TINT) != 0 {
        return tint.grass;
    }
    if (flags & MAP_FLAG_FOLIAGE_TINT) != 0 {
        return tint.foliage;
    }
    [entry[0], entry[1], entry[2]]
}

#[inline]
fn shade_water_rgb(water_tint: [u8; 3], floor_rgb: [u8; 3], depth: i32) -> [u8; 3] {
    // Rich cartographic water bathymetry:
    // - 1..4 blocks: translucent shoreline showing sandy/gravel/clay floor clearly
    // - 5..18 blocks: vivid biome water deepening smoothly
    // - 19..48 blocks: deep ocean navy with subtle seabed contrast
    let d = depth.clamp(1, 48) as f32;
    let wr = water_tint[0] as f32;
    let wg = water_tint[1] as f32;
    let wb = water_tint[2] as f32;

    if depth <= 4 {
        let t = 0.34 + (d - 1.0) * 0.12; // 0.34 -> 0.70 water opacity
        let r = floor_rgb[0] as f32 * (1.0 - t) + (wr * 0.96 + 18.0).min(255.0) * t;
        let g = floor_rgb[1] as f32 * (1.0 - t) + (wg * 1.04 + 20.0).min(255.0) * t;
        let b = floor_rgb[2] as f32 * (1.0 - t) + (wb * 0.98 + 10.0).min(255.0) * t;
        [
            r.clamp(0.0, 255.0) as u8,
            g.clamp(0.0, 255.0) as u8,
            b.clamp(0.0, 255.0) as u8,
        ]
    } else {
        // Depth attenuation from 5..48
        let norm = ((d - 4.0) / 40.0).clamp(0.0, 1.0);
        let dark = 1.0 - norm * 0.56;
        let floor_mix = (1.0 - norm) * 0.14;
        let r = wr * 0.86 * dark + floor_rgb[0] as f32 * floor_mix;
        let g = wg * 0.92 * dark + floor_rgb[1] as f32 * floor_mix;
        let b = (wb * 0.94 * (0.52 + 0.48 * dark)) + floor_rgb[2] as f32 * floor_mix;
        [
            r.clamp(0.0, 255.0) as u8,
            g.clamp(0.0, 255.0) as u8,
            b.clamp(0.0, 255.0) as u8,
        ]
    }
}

#[inline]
fn get_block_entry(
    bundle: &WasmWorldgenBundle,
    proto: &ProtoChunk,
    min_y: i32,
    num_sections: usize,
    col_off: usize,
    y: i32,
) -> [u8; 4] {
    let rel = y - min_y;
    if rel < 0 {
        return [0, 0, 0, MAP_FLAG_AIR];
    }
    let sec = (rel >> 4) as usize;
    if sec >= num_sections {
        return [0, 0, 0, MAP_FLAG_AIR];
    }
    let ly = (rel & 15) as usize;
    let st = proto
        .terrain
        .section(sec)
        .and_then(|s| s.get((ly << 8) | col_off).ok())
        .unwrap_or(bundle.air_id);
    bundle
        .block_map_colors
        .get(st.0 as usize)
        .copied()
        .unwrap_or([132, 132, 134, 0])
}

#[inline]
fn write_pixel(
    out: &mut [u8; 2048],
    col_idx: usize,
    rgba: [u8; 4],
    y: i16,
    net_biome: u8,
    meta: u8,
) {
    let p = col_idx * 4;
    out[p] = rgba[0];
    out[p + 1] = rgba[1];
    out[p + 2] = rgba[2];
    out[p + 3] = rgba[3];

    let h = 1024 + col_idx * 2;
    let yb = y.to_le_bytes();
    out[h] = yb[0];
    out[h + 1] = yb[1];

    out[1536 + col_idx] = net_biome;
    out[1792 + col_idx] = meta;
}

/// Render a 2048-byte `MAP_TILE_V2` from a `ProtoChunk` (either decorated or undecorated).
///
/// Pass `slice_y == i32::MIN` for **Surface mode** (Overworld sky view, Nether cavern view,
/// End island view), or a world Y coordinate (e.g. `-64..=319`) for **Y-Slice / Cave Explorer**.
#[allow(clippy::too_many_arguments)]
pub fn render_map_tile_v2_from_proto(
    bundle: &WasmWorldgenBundle,
    proto: &ProtoChunk,
    dim: u8,
    cx: i32,
    cz: i32,
    slice_y: i32,
    has_struct: bool,
    from_decorated: bool,
    out: &mut [u8; 2048],
) -> u32 {
    let min_y = proto.terrain.min_y();
    let num_sections = (proto.terrain.height() / 16).clamp(1, 128) as usize;
    let max_y = min_y + (num_sections as i32) * 16 - 1;

    // Precompute section occupancy so empty sky sections are skipped in O(1).
    let block_states = bundle.data.block_states();
    let mut sec_has_non_air = [false; 128];
    let mut top_non_air_sec: isize = -1;
    for (sec, has_solid_slot) in sec_has_non_air.iter_mut().enumerate().take(num_sections) {
        if let Some(s) = proto.terrain.section(sec) {
            let (pal, cnts, _, _) = s.raw_palette_parts();
            let mut any_solid = false;
            for (&st, &cnt) in pal.iter().zip(cnts) {
                if cnt > 0 && !block_states.get(st).is_air() {
                    any_solid = true;
                    break;
                }
            }
            *has_solid_slot = any_solid;
            if any_solid {
                top_non_air_sec = sec as isize;
            }
        }
    }

    let is_slice = slice_y != i32::MIN;
    let base_wx = cx * 16;
    let base_wz = cz * 16;

    for lz in 0..16usize {
        let wz = base_wz + lz as i32;
        for lx in 0..16usize {
            let wx = base_wx + lx as i32;
            let col_idx = (lz << 4) | lx;

            if top_non_air_sec < 0 {
                let bio = proto.biome_id_at(wx, min_y, wz);
                let net_bio = bundle
                    .gen_biome_to_net
                    .get(bio.0 as usize)
                    .copied()
                    .unwrap_or(0)
                    .min(255) as u8;
                write_pixel(
                    out,
                    col_idx,
                    [0, 0, 0, MAP_KIND_VOID],
                    i16::MIN,
                    net_bio,
                    0xFF,
                );
                continue;
            }

            if !is_slice {
                // ================================================================
                // SURFACE MODE
                // ================================================================
                if dim == 1 {
                    // Nether: scan downward from below the bedrock ceiling (Y=118)
                    let start_y = max_y.min(118);
                    let mut seen_air = false;
                    let mut found = false;
                    for y in (min_y..=start_y).rev() {
                        let e = get_block_entry(bundle, proto, min_y, num_sections, col_idx, y);
                        let flags = e[3];
                        let open = (flags & (MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER)) != 0;
                        if !seen_air {
                            if open {
                                seen_air = true;
                            }
                            continue;
                        }
                        if open {
                            continue;
                        }
                        let bio = proto.biome_id_at(wx, y, wz);
                        let net_bio = bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0)
                            .min(255) as u8;
                        let tint = bundle
                            .biome_map_tints
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or_default();
                        if (flags & MAP_FLAG_LAVA) != 0 {
                            write_pixel(
                                out,
                                col_idx,
                                [e[0], e[1], e[2], MAP_KIND_EMISSIVE],
                                y as i16,
                                net_bio,
                                0x40,
                            );
                        } else {
                            let rgb = resolve_block_rgb(e, tint);
                            let kind = if (flags & MAP_FLAG_EMISSIVE) != 0 {
                                MAP_KIND_EMISSIVE
                            } else {
                                MAP_KIND_SOLID
                            };
                            write_pixel(
                                out,
                                col_idx,
                                [rgb[0], rgb[1], rgb[2], kind],
                                y as i16,
                                net_bio,
                                0,
                            );
                        }
                        found = true;
                        break;
                    }
                    if !found {
                        // Solid ceiling-to-floor Nether wall pillar -> darkened cut color
                        let sample_y = 64.clamp(min_y, max_y);
                        let e =
                            get_block_entry(bundle, proto, min_y, num_sections, col_idx, sample_y);
                        let bio = proto.biome_id_at(wx, sample_y, wz);
                        let net_bio = bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0)
                            .min(255) as u8;
                        let tint = bundle
                            .biome_map_tints
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or_default();
                        let rgb = resolve_block_rgb(e, tint);
                        write_pixel(
                            out,
                            col_idx,
                            [
                                ((rgb[0] as u16 * 42) / 100) as u8,
                                ((rgb[1] as u16 * 42) / 100) as u8,
                                ((rgb[2] as u16 * 42) / 100) as u8,
                                MAP_KIND_CUT_WALL,
                            ],
                            sample_y as i16,
                            net_bio,
                            0x80,
                        );
                    }
                } else {
                    // Overworld & End: fast top-down scan skipping empty sky sections
                    let mut hit_y: Option<i32> = None;
                    let mut hit_entry = [0u8; 4];
                    'scan_surf: for sec in (0..=(top_non_air_sec as usize)).rev() {
                        if !sec_has_non_air[sec] {
                            continue;
                        }
                        let sec_base_y = min_y + (sec as i32) * 16;
                        if let Some(s) = proto.terrain.section(sec) {
                            for ly in (0..16usize).rev() {
                                let st = s.get((ly << 8) | col_idx).unwrap_or(bundle.air_id);
                                let e = bundle
                                    .block_map_colors
                                    .get(st.0 as usize)
                                    .copied()
                                    .unwrap_or([132, 132, 134, 0]);
                                if (e[3] & (MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER)) != 0 {
                                    continue;
                                }
                                hit_y = Some(sec_base_y + ly as i32);
                                hit_entry = e;
                                break 'scan_surf;
                            }
                        }
                    }

                    let Some(top_y) = hit_y else {
                        let bio = proto.biome_id_at(wx, min_y, wz);
                        let net_bio = bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0)
                            .min(255) as u8;
                        write_pixel(
                            out,
                            col_idx,
                            [0, 0, 0, MAP_KIND_VOID],
                            i16::MIN,
                            net_bio,
                            0xFF,
                        );
                        continue;
                    };

                    let bio = proto.biome_id_at(wx, top_y, wz);
                    let net_bio = bundle
                        .gen_biome_to_net
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or(0)
                        .min(255) as u8;
                    let tint = bundle
                        .biome_map_tints
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or_default();

                    if (hit_entry[3] & MAP_FLAG_WATER) != 0 {
                        // Scan downward through water to compute real depth & seabed color!
                        let mut floor_y = (top_y - 48).max(min_y);
                        let mut floor_rgb = [96, 102, 106];
                        let stop_y = (top_y - 48).max(min_y);
                        for y in (stop_y..top_y).rev() {
                            let e = get_block_entry(bundle, proto, min_y, num_sections, col_idx, y);
                            if (e[3] & (MAP_FLAG_WATER | MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER)) != 0 {
                                continue;
                            }
                            floor_y = y;
                            floor_rgb = resolve_block_rgb(e, tint);
                            break;
                        }
                        let depth = (top_y - floor_y).clamp(1, 63);
                        let rgb = shade_water_rgb(tint.water, floor_rgb, depth);
                        write_pixel(
                            out,
                            col_idx,
                            [rgb[0], rgb[1], rgb[2], MAP_KIND_WATER],
                            top_y as i16,
                            net_bio,
                            depth as u8,
                        );
                    } else if (hit_entry[3] & MAP_FLAG_LAVA) != 0 {
                        write_pixel(
                            out,
                            col_idx,
                            [hit_entry[0], hit_entry[1], hit_entry[2], MAP_KIND_EMISSIVE],
                            top_y as i16,
                            net_bio,
                            0x40,
                        );
                    } else {
                        let rgb = resolve_block_rgb(hit_entry, tint);
                        let kind = if (hit_entry[3] & MAP_FLAG_EMISSIVE) != 0 {
                            MAP_KIND_EMISSIVE
                        } else {
                            MAP_KIND_SOLID
                        };
                        write_pixel(
                            out,
                            col_idx,
                            [rgb[0], rgb[1], rgb[2], kind],
                            top_y as i16,
                            net_bio,
                            0,
                        );
                    }
                }
            } else {
                // ================================================================
                // HEIGHT-SLICE / CAVE EXPLORER MODE (at `slice_y`)
                // ================================================================
                let sy = slice_y.clamp(min_y, max_y);
                let cur = get_block_entry(bundle, proto, min_y, num_sections, col_idx, sy);
                let above = if sy < max_y {
                    get_block_entry(bundle, proto, min_y, num_sections, col_idx, sy + 1)
                } else {
                    [0, 0, 0, MAP_FLAG_AIR]
                };

                let is_solid = |e: [u8; 4]| {
                    (e[3] & (MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER | MAP_FLAG_WATER | MAP_FLAG_LAVA))
                        == 0
                };

                if is_solid(cur) && is_solid(above) {
                    // Slicing right through solid rock / mountain / cave ceiling:
                    // Render darkened rock cross-section, with ores/emissives highlighted!
                    let bio = proto.biome_id_at(wx, sy, wz);
                    let net_bio = bundle
                        .gen_biome_to_net
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or(0)
                        .min(255) as u8;
                    let tint = bundle
                        .biome_map_tints
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or_default();
                    let rgb = resolve_block_rgb(cur, tint);
                    let is_ore_or_glow = (cur[3] & (MAP_FLAG_ORE | MAP_FLAG_EMISSIVE)) != 0;
                    let mul: u16 = if is_ore_or_glow { 82 } else { 42 };
                    let kind = if is_ore_or_glow {
                        MAP_KIND_EMISSIVE
                    } else {
                        MAP_KIND_CUT_WALL
                    };
                    write_pixel(
                        out,
                        col_idx,
                        [
                            ((rgb[0] as u16 * mul) / 100) as u8,
                            ((rgb[1] as u16 * mul) / 100) as u8,
                            ((rgb[2] as u16 * mul) / 100) as u8,
                            kind,
                        ],
                        sy as i16,
                        net_bio,
                        0x80,
                    );
                } else {
                    // Open cavern, exposed ledge, aquifer, lava lake, or valley below `sy`:
                    // Scan downward from `sy` to find the visible floor / liquid!
                    let mut hit_y: Option<i32> = None;
                    let mut hit_entry = [0u8; 4];
                    for y in (min_y..=sy).rev() {
                        let e = get_block_entry(bundle, proto, min_y, num_sections, col_idx, y);
                        if (e[3] & (MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER)) != 0 {
                            continue;
                        }
                        hit_y = Some(y);
                        hit_entry = e;
                        break;
                    }

                    let Some(floor_y) = hit_y else {
                        let bio = proto.biome_id_at(wx, sy, wz);
                        let net_bio = bundle
                            .gen_biome_to_net
                            .get(bio.0 as usize)
                            .copied()
                            .unwrap_or(0)
                            .min(255) as u8;
                        write_pixel(
                            out,
                            col_idx,
                            [0, 0, 0, MAP_KIND_VOID],
                            i16::MIN,
                            net_bio,
                            0xFF,
                        );
                        continue;
                    };

                    let bio = proto.biome_id_at(wx, floor_y, wz);
                    let net_bio = bundle
                        .gen_biome_to_net
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or(0)
                        .min(255) as u8;
                    let tint = bundle
                        .biome_map_tints
                        .get(bio.0 as usize)
                        .copied()
                        .unwrap_or_default();
                    let drop = (sy - floor_y).clamp(0, 63);
                    // Depth fog: open floor right at slice_y = 100% brightness; deep drops soften smoothly to 56%
                    let depth_mul = 100u16 - ((drop.min(56) as u16 * 44) / 56);

                    if (hit_entry[3] & MAP_FLAG_WATER) != 0 {
                        let mut bed_y = (floor_y - 32).max(min_y);
                        let mut bed_rgb = [88, 94, 98];
                        for y in (bed_y..floor_y).rev() {
                            let e = get_block_entry(bundle, proto, min_y, num_sections, col_idx, y);
                            if (e[3] & (MAP_FLAG_WATER | MAP_FLAG_AIR | MAP_FLAG_SKIP_COVER)) != 0 {
                                continue;
                            }
                            bed_y = y;
                            bed_rgb = resolve_block_rgb(e, tint);
                            break;
                        }
                        let wdepth = (floor_y - bed_y).clamp(1, 63);
                        let wrgb = shade_water_rgb(tint.water, bed_rgb, wdepth);
                        write_pixel(
                            out,
                            col_idx,
                            [
                                ((wrgb[0] as u16 * depth_mul) / 100) as u8,
                                ((wrgb[1] as u16 * depth_mul) / 100) as u8,
                                ((wrgb[2] as u16 * depth_mul) / 100) as u8,
                                MAP_KIND_WATER,
                            ],
                            floor_y as i16,
                            net_bio,
                            wdepth as u8,
                        );
                    } else if (hit_entry[3] & MAP_FLAG_LAVA) != 0 {
                        write_pixel(
                            out,
                            col_idx,
                            [hit_entry[0], hit_entry[1], hit_entry[2], MAP_KIND_EMISSIVE],
                            floor_y as i16,
                            net_bio,
                            0x40,
                        );
                    } else {
                        let rgb = resolve_block_rgb(hit_entry, tint);
                        let is_glow = (hit_entry[3] & MAP_FLAG_EMISSIVE) != 0;
                        let mul = if is_glow { 100 } else { depth_mul };
                        let kind = if is_glow {
                            MAP_KIND_EMISSIVE
                        } else {
                            MAP_KIND_SOLID
                        };
                        write_pixel(
                            out,
                            col_idx,
                            [
                                ((rgb[0] as u16 * mul) / 100) as u8,
                                ((rgb[1] as u16 * mul) / 100) as u8,
                                ((rgb[2] as u16 * mul) / 100) as u8,
                                kind,
                            ],
                            floor_y as i16,
                            net_bio,
                            drop as u8,
                        );
                    }
                }
            }
        }
    }

    let mut flags = 0u32;
    if has_struct {
        flags |= MAP_TILE_FLAG_HAS_STRUCT;
    }
    if from_decorated {
        flags |= MAP_TILE_FLAG_DECORATED;
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_display_name_formats_cleanly() {
        assert_eq!(
            format_biome_display_name("minecraft:cherry_grove"),
            "Cherry Grove"
        );
        assert_eq!(
            format_biome_display_name("minecraft:old_growth_birch_forest"),
            "Old Growth Birch Forest"
        );
        assert_eq!(
            format_biome_display_name("dappled_forest"),
            "Dappled Forest"
        );
    }

    #[test]
    fn block_classifier_identifies_water_snow_grass_and_ores() {
        assert_eq!(
            classify_block_color("water", false, false)[3] & MAP_FLAG_WATER,
            MAP_FLAG_WATER
        );
        assert_eq!(
            classify_block_color("kelp", false, false)[3] & MAP_FLAG_WATER,
            MAP_FLAG_WATER
        );
        assert_eq!(
            classify_block_color("grass_block", false, false)[3] & MAP_FLAG_GRASS_TINT,
            MAP_FLAG_GRASS_TINT
        );
        // Snowy grass_block renders snow-white, not green!
        let snowy = classify_block_color("grass_block", true, false);
        assert_eq!(snowy[3], 0);
        assert!(snowy[0] > 230 && snowy[1] > 235 && snowy[2] > 240);
        assert_eq!(
            classify_block_color("diamond_ore", false, false)[3] & MAP_FLAG_ORE,
            MAP_FLAG_ORE
        );
        assert_eq!(
            classify_block_color("lava", false, false)[3] & MAP_FLAG_LAVA,
            MAP_FLAG_LAVA
        );
    }

    #[test]
    fn water_bathymetry_shows_shallow_sand_and_deep_navy() {
        let wt = [63, 118, 228];
        let sand = [224, 212, 162];
        let shallow = shade_water_rgb(wt, sand, 1);
        let deep = shade_water_rgb(wt, sand, 35);
        // Shallow water over sand is significantly brighter and warmer than deep ocean
        assert!(shallow[0] > deep[0] + 60);
        assert!(shallow[1] > deep[1] + 60);
        assert!(deep[2] > deep[0]);
    }
}
