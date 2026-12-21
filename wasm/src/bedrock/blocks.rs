//! Little-Endian NBT writer and thorough Java `BlockState` -> Bedrock persistent NBT
//! (`{name, states, version}`) block mapping with Layer-1 waterlogging split & audit classification.
//!
//! Uses Bedrock block schema version `18168865` (`0x01153C21`, verified directly from
//! `bedrock-server-1.26.71.1`), where flattened modern block names match Java 1:1 and BDS's
//! native `BlockStateUpgrader` smoothly upgrades states across BDS versions without fragile
//! runtime IDs.

use horizon_world::{
    chunk::BlockState,
    registry::{BlockRegistry, BlockStateId},
};
use std::collections::HashMap;

/// Bedrock block state schema version (`0x01153C21` = 18168865, Bedrock 1.21.60 / 1.26.71).
pub const BEDROCK_BLOCK_VERSION: i32 = 18_168_865;

// ============================================================================
// Little-Endian NBT Encoder (Bedrock LevelDB Format)
// ============================================================================

pub const TAG_END: u8 = 0;
pub const TAG_BYTE: u8 = 1;
pub const TAG_SHORT: u8 = 2;
pub const TAG_INT: u8 = 3;
pub const TAG_LONG: u8 = 4;
pub const TAG_FLOAT: u8 = 5;
pub const TAG_DOUBLE: u8 = 6;
pub const TAG_BYTE_ARRAY: u8 = 7;
pub const TAG_STRING: u8 = 8;
pub const TAG_LIST: u8 = 9;
pub const TAG_COMPOUND: u8 = 10;
pub const TAG_INT_ARRAY: u8 = 11;
pub const TAG_LONG_ARRAY: u8 = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BedrockStateVal {
    Byte(i8),
    Int(i32),
    Str(String),
}

#[inline]
pub fn write_le_str(out: &mut Vec<u8>, s: &str) {
    let max_len = u16::MAX as usize;
    let len = if s.len() <= max_len {
        s.len()
    } else {
        s.floor_char_boundary(max_len)
    };
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&s.as_bytes()[..len]);
}

#[inline]
pub fn write_le_tag_header(out: &mut Vec<u8>, tag_id: u8, name: &str) {
    out.push(tag_id);
    write_le_str(out, name);
}

#[inline]
pub fn write_le_byte(out: &mut Vec<u8>, name: &str, v: i8) {
    write_le_tag_header(out, TAG_BYTE, name);
    out.push(v as u8);
}

#[inline]
pub fn write_le_short(out: &mut Vec<u8>, name: &str, v: i16) {
    write_le_tag_header(out, TAG_SHORT, name);
    out.extend_from_slice(&v.to_le_bytes());
}

#[inline]
pub fn write_le_int(out: &mut Vec<u8>, name: &str, v: i32) {
    write_le_tag_header(out, TAG_INT, name);
    out.extend_from_slice(&v.to_le_bytes());
}

#[inline]
pub fn write_le_long(out: &mut Vec<u8>, name: &str, v: i64) {
    write_le_tag_header(out, TAG_LONG, name);
    out.extend_from_slice(&v.to_le_bytes());
}

#[inline]
pub fn write_le_float(out: &mut Vec<u8>, name: &str, v: f32) {
    write_le_tag_header(out, TAG_FLOAT, name);
    out.extend_from_slice(&v.to_le_bytes());
}

#[inline]
pub fn write_le_string(out: &mut Vec<u8>, name: &str, v: &str) {
    write_le_tag_header(out, TAG_STRING, name);
    write_le_str(out, v);
}

/// Writes a Bedrock persistent block-state Little-Endian root NBT compound:
/// `{ "name": TAG_String, "states": TAG_Compound { ...sorted... }, "version": TAG_Int(18168865) }`.
pub fn encode_bedrock_block_nbt(
    name: &str,
    states: &mut Vec<(&'static str, BedrockStateVal)>,
    out: &mut Vec<u8>,
) {
    // Sort state keys lexicographically for 100% deterministic canonical hashing.
    states.sort_unstable_by_key(|(k, _)| *k);

    write_le_tag_header(out, TAG_COMPOUND, "");
    write_le_string(out, "name", name);
    write_le_tag_header(out, TAG_COMPOUND, "states");
    for (k, v) in states.iter() {
        match v {
            BedrockStateVal::Byte(b) => write_le_byte(out, k, *b),
            BedrockStateVal::Int(i) => write_le_int(out, k, *i),
            BedrockStateVal::Str(s) => write_le_string(out, k, s),
        }
    }
    out.push(TAG_END); // end "states"
    write_le_int(out, "version", BEDROCK_BLOCK_VERSION);
    out.push(TAG_END); // end root compound
}

/// Pre-serialized Bedrock `minecraft:air` NBT compound.
pub fn air_block_nbt() -> Vec<u8> {
    let mut out = Vec::with_capacity(48);
    let mut states = Vec::new();
    encode_bedrock_block_nbt("minecraft:air", &mut states, &mut out);
    out
}

/// Pre-serialized Bedrock source `minecraft:water` (`liquid_depth: 0`) NBT compound for Layer 1.
pub fn water_source_block_nbt() -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    let mut states = vec![("liquid_depth", BedrockStateVal::Int(0))];
    encode_bedrock_block_nbt("minecraft:water", &mut states, &mut out);
    out
}

/// Pre-serialized Bedrock block with empty states `{}`.
pub fn simple_block_nbt(name: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(56);
    let mut states = Vec::new();
    encode_bedrock_block_nbt(name, &mut states, &mut out);
    out
}

/// Serializes Bedrock `minecraft:snow_layer` with `height` (`0..=7`) and `covered_bit` (`0|1`).
/// Verified live against BDS 1.26.71.1: snow-logged flora uses Layer 0 = `snow_layer{covered_bit: 1b}`
/// + Layer 1 = plant (`short_grass`, `fern`, `poppy`, etc.).
pub fn snow_layer_block_nbt(height: i32, covered: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    let mut states = vec![
        (
            "covered_bit",
            BedrockStateVal::Byte(if covered { 1 } else { 0 }),
        ),
        ("height", BedrockStateVal::Int(height.clamp(0, 7))),
    ];
    encode_bedrock_block_nbt("minecraft:snow_layer", &mut states, &mut out);
    out
}

/// Serializes Bedrock `minecraft:frame` or `minecraft:glow_frame` (verified live on BDS 1.26.71.1).
pub fn frame_block_nbt(is_glow: bool, facing_direction: i32, is_map: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(112);
    let mut states = vec![
        (
            "facing_direction",
            BedrockStateVal::Int(facing_direction.clamp(0, 5)),
        ),
        (
            "item_frame_map_bit",
            BedrockStateVal::Byte(if is_map { 1 } else { 0 }),
        ),
        ("item_frame_photo_bit", BedrockStateVal::Byte(0)),
    ];
    let name = if is_glow {
        "minecraft:glow_frame"
    } else {
        "minecraft:frame"
    };
    encode_bedrock_block_nbt(name, &mut states, &mut out);
    out
}

/// Serializes Bedrock potion/water `minecraft:cauldron` (verified live on BDS 1.26.71.1).
pub fn cauldron_block_nbt(liquid: &str, fill_level: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    let mut states = vec![
        ("cauldron_liquid", BedrockStateVal::Str(liquid.to_owned())),
        ("fill_level", BedrockStateVal::Int(fill_level.clamp(0, 6))),
    ];
    encode_bedrock_block_nbt("minecraft:cauldron", &mut states, &mut out);
    out
}

/// Serializes a Bedrock log block (`minecraft:oak_log`, etc.) with `pillar_axis` (`"x"|"y"|"z"`).
pub fn log_block_nbt(bedrock_log_name: &str, axis: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    let mut states = vec![("pillar_axis", BedrockStateVal::Str(axis.to_owned()))];
    encode_bedrock_block_nbt(bedrock_log_name, &mut states, &mut out);
    out
}

/// Serializes Bedrock `minecraft:vine` with `vine_direction_bits` (`south=1, west=2, north=4, east=8`).
pub fn vine_block_nbt(dir_bits: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(80);
    let mut states = vec![("vine_direction_bits", BedrockStateVal::Int(dir_bits & 0x0F))];
    encode_bedrock_block_nbt("minecraft:vine", &mut states, &mut out);
    out
}

/// Serializes Bedrock huge mushroom cap/stem (`minecraft:mushroom_stem`, `minecraft:red_mushroom_block`,
/// `minecraft:brown_mushroom_block`) with `huge_mushroom_bits` (`0..=15`).
pub fn huge_mushroom_block_nbt(name: &str, huge_bits: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    let mut states = vec![(
        "huge_mushroom_bits",
        BedrockStateVal::Int(huge_bits.clamp(0, 15)),
    )];
    encode_bedrock_block_nbt(name, &mut states, &mut out);
    out
}

// ============================================================================
// Audit Classification (Matches MauveChunkCodec anti-poisoning categories)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AuditBlockClass {
    Normal = 0,
    Air = 1,
    DiamondOre = 2,
    EmeraldOre = 3,
    AncientDebris = 4,
    Spawner = 5,
    Valuable = 6,
}

pub fn classify_audit_block(java_name: &str) -> AuditBlockClass {
    match java_name {
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => AuditBlockClass::Air,
        "minecraft:diamond_ore" | "minecraft:deepslate_diamond_ore" => AuditBlockClass::DiamondOre,
        "minecraft:emerald_ore" | "minecraft:deepslate_emerald_ore" => AuditBlockClass::EmeraldOre,
        "minecraft:ancient_debris" => AuditBlockClass::AncientDebris,
        "minecraft:spawner" => AuditBlockClass::Spawner,
        "minecraft:diamond_block"
        | "minecraft:gold_block"
        | "minecraft:emerald_block"
        | "minecraft:netherite_block"
        | "minecraft:trial_spawner"
        | "minecraft:vault"
        | "minecraft:heavy_core"
        | "minecraft:end_portal_frame"
        | "minecraft:gilded_blackstone"
        | "minecraft:ender_chest"
        | "minecraft:tnt"
        | "minecraft:beacon"
        | "minecraft:dragon_egg" => AuditBlockClass::Valuable,
        _ => AuditBlockClass::Normal,
    }
}

// ============================================================================
// Java BlockState -> Bedrock BlockState Mapping
// ============================================================================

#[derive(Clone, Debug)]
pub struct MappedBedrockBlock {
    pub nbt: Vec<u8>,
    pub waterlogged: bool,
    pub is_air: bool,
    pub audit_class: AuditBlockClass,
}

#[inline]
fn get_prop<'a>(props: &'a [(String, String)], key: &str) -> Option<&'a str> {
    props
        .iter()
        .find(|(k, _)| k.as_str() == key)
        .map(|(_, v)| v.as_str())
}

#[inline]
fn prop_bool(props: &[(String, String)], key: &str) -> i8 {
    if get_prop(props, key) == Some("true") {
        1
    } else {
        0
    }
}

#[inline]
fn prop_int(props: &[(String, String)], key: &str, default: i32) -> i32 {
    get_prop(props, key)
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(default)
}

#[inline]
fn cardinal_str(v: Option<&str>) -> String {
    match v {
        Some("north") => "north",
        Some("south") => "south",
        Some("east") => "east",
        Some("west") => "west",
        _ => "south",
    }
    .to_owned()
}

/// 6-way `facing_direction` integer used by Bedrock ladders, barrels, dispensers, pistons,
/// hoppers, observers, amethyst buds/clusters, end rods, shulker boxes, buttons, etc.:
/// `down=0, up=1, north=2, south=3, west=4, east=5`.
#[inline]
fn facing_6_to_int(v: Option<&str>) -> i32 {
    match v {
        Some("down") => 0,
        Some("up") => 1,
        Some("north") => 2,
        Some("south") => 3,
        Some("west") => 4,
        Some("east") => 5,
        _ => 2,
    }
}

/// Bedrock `weirdo_direction` for stairs: `east=0, west=1, south=2, north=3`.
#[inline]
fn stairs_weirdo_dir(v: Option<&str>) -> i32 {
    match v {
        Some("east") => 0,
        Some("west") => 1,
        Some("south") => 2,
        Some("north") => 3,
        _ => 0,
    }
}

/// Bedrock 1.21.60+ `minecraft:cardinal_direction` for doors (`*_door`).
/// Verified live via 3D hitbox raycast on BDS 1.26.71.1: Bedrock flattened legacy door `direction`
/// (`0=east, 1=south, 2=west, 3=north`) through SWNE (`0=south, 1=west, 2=north, 3=east`), so
/// closed door wall edges are rotated 90° CW relative to Java `facing`:
/// - Java `facing=east`  (slab on WEST  edge) -> Bedrock `"south"` (legacy `direction=0`)
/// - Java `facing=south` (slab on NORTH edge) -> Bedrock `"west"`  (legacy `direction=1`)
/// - Java `facing=west`  (slab on EAST  edge) -> Bedrock `"north"` (legacy `direction=2`)
/// - Java `facing=north` (slab on SOUTH edge) -> Bedrock `"east"`  (legacy `direction=3`)
#[inline]
fn door_cardinal_str(v: Option<&str>) -> String {
    match v {
        Some("east") => "south",
        Some("south") => "west",
        Some("west") => "north",
        Some("north") => "east",
        _ => "south",
    }
    .to_owned()
}

/// Bedrock `coral_direction` for wall fans: `west=0, east=1, north=2, south=3`.
#[inline]
fn coral_wall_dir(v: Option<&str>) -> i32 {
    match v {
        Some("west") => 0,
        Some("east") => 1,
        Some("north") => 2,
        Some("south") => 3,
        _ => 0,
    }
}

/// 6-way Bedrock `minecraft:facing_direction` string (`down|up|north|south|west|east`).
#[inline]
fn facing_6_str(v: Option<&str>) -> String {
    match v {
        Some("down") => "down",
        Some("up") => "up",
        Some("north") => "north",
        Some("south") => "south",
        Some("west") => "west",
        Some("east") => "east",
        _ => "down",
    }
    .to_owned()
}

/// Bedrock `direction` for beds / repeaters / comparators / lecterns: `south=0, west=1, north=2, east=3`.
#[inline]
fn horizontal_dir_swne(v: Option<&str>) -> i32 {
    match v {
        Some("south") => 0,
        Some("west") => 1,
        Some("north") => 2,
        Some("east") => 3,
        _ => 0,
    }
}

/// Bedrock `torch_facing_direction` indicates the wall side attached to (opposite of Java `facing`).
#[inline]
fn wall_torch_dir(v: Option<&str>) -> String {
    match v {
        Some("north") => "south",
        Some("south") => "north",
        Some("east") => "west",
        Some("west") => "east",
        _ => "top",
    }
    .to_owned()
}

#[inline]
fn wall_conn_type(v: Option<&str>) -> String {
    match v {
        Some("low") => "short",
        Some("tall") => "tall",
        _ => "none",
    }
    .to_owned()
}

#[inline]
fn rail_shape_to_int(v: Option<&str>) -> i32 {
    match v {
        Some("north_south") => 0,
        Some("east_west") => 1,
        Some("ascending_east") => 2,
        Some("ascending_west") => 3,
        Some("ascending_north") => 4,
        Some("ascending_south") => 5,
        Some("south_east") => 6,
        Some("south_west") => 7,
        Some("north_west") => 8,
        Some("north_east") => 9,
        _ => 0,
    }
}

/// Translates any Java `(name, properties)` pair into its Bedrock persistent NBT compound
/// (`{name, states, version: 18168865}`) plus Layer-1 `waterlogged` flag.
pub fn map_java_state_to_bedrock(
    java_name: &str,
    props: &[(String, String)],
) -> MappedBedrockBlock {
    let audit_class = classify_audit_block(java_name);
    let short = java_name.strip_prefix("minecraft:").unwrap_or(java_name);
    let mut waterlogged = get_prop(props, "waterlogged") == Some("true");
    let mut states: Vec<(&'static str, BedrockStateVal)> = Vec::with_capacity(6);

    // Fast path for all air variants
    if matches!(short, "air" | "cave_air" | "void_air") {
        let mut nbt = Vec::with_capacity(48);
        encode_bedrock_block_nbt("minecraft:air", &mut states, &mut nbt);
        return MappedBedrockBlock {
            nbt,
            waterlogged: false,
            is_air: true,
            audit_class: AuditBlockClass::Air,
        };
    }

    let bedrock_name: String = match short {
        // ── Fluids & Always-Submerged Aquatic Plants ─────────────────────────
        "water" => {
            let level = prop_int(props, "level", 0).clamp(0, 15);
            states.push(("liquid_depth", BedrockStateVal::Int(level)));
            "minecraft:water".to_owned()
        }
        "lava" => {
            let level = prop_int(props, "level", 0).clamp(0, 15);
            states.push(("liquid_depth", BedrockStateVal::Int(level)));
            "minecraft:lava".to_owned()
        }
        "bubble_column" => {
            waterlogged = true;
            states.push(("drag_down", BedrockStateVal::Byte(prop_bool(props, "drag"))));
            "minecraft:bubble_column".to_owned()
        }
        "seagrass" => {
            waterlogged = true;
            states.push(("sea_grass_type", BedrockStateVal::Str("default".to_owned())));
            "minecraft:seagrass".to_owned()
        }
        "tall_seagrass" => {
            waterlogged = true;
            let ty = if get_prop(props, "half") == Some("upper") {
                "double_top"
            } else {
                "double_bot"
            };
            states.push(("sea_grass_type", BedrockStateVal::Str(ty.to_owned())));
            "minecraft:seagrass".to_owned()
        }
        "kelp" => {
            waterlogged = true;
            let age = prop_int(props, "age", 0).clamp(0, 25);
            states.push(("kelp_age", BedrockStateVal::Int(age)));
            "minecraft:kelp".to_owned()
        }
        "kelp_plant" => {
            waterlogged = true;
            states.push(("kelp_age", BedrockStateVal::Int(25)));
            "minecraft:kelp".to_owned()
        }

        // ── Terrain, Snow, Ground Cover ──────────────────────────────────────
        "snow" => {
            let layers = prop_int(props, "layers", 1).clamp(1, 8);
            states.push(("height", BedrockStateVal::Int(layers - 1)));
            states.push(("covered_bit", BedrockStateVal::Byte(0)));
            "minecraft:snow_layer".to_owned()
        }
        "snow_block" => "minecraft:snow".to_owned(),
        "dirt_path" => "minecraft:grass_path".to_owned(),
        "rooted_dirt" => "minecraft:dirt_with_roots".to_owned(),
        "frogspawn" => "minecraft:frog_spawn".to_owned(),
        "farmland" => {
            let m = prop_int(props, "moisture", 0).clamp(0, 7);
            states.push(("moisturized_amount", BedrockStateVal::Int(m)));
            "minecraft:farmland".to_owned()
        }
        "grass_block" | "mycelium" | "podzol" => format!("minecraft:{short}"),
        "lily_pad" => "minecraft:waterlily".to_owned(),
        "dead_bush" => "minecraft:deadbush".to_owned(),
        "sugar_cane" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 15)),
            ));
            "minecraft:reeds".to_owned()
        }
        "cactus" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 15)),
            ));
            "minecraft:cactus".to_owned()
        }
        "melon" => "minecraft:melon_block".to_owned(),
        "terracotta" => "minecraft:hardened_clay".to_owned(),
        "bricks" => "minecraft:brick_block".to_owned(),
        "nether_bricks" => "minecraft:nether_brick".to_owned(),
        "red_nether_bricks" => "minecraft:red_nether_brick".to_owned(),
        "nether_quartz_ore" => "minecraft:quartz_ore".to_owned(),
        "magma_block" => "minecraft:magma".to_owned(),
        "cobweb" => "minecraft:web".to_owned(),
        "spawner" => "minecraft:mob_spawner".to_owned(),
        "end_stone_bricks" => "minecraft:end_bricks".to_owned(),
        "slime_block" => "minecraft:slime".to_owned(),
        "note_block" => "minecraft:noteblock".to_owned(),
        "waxed_copper_block" => "minecraft:waxed_copper".to_owned(),

        // ── Double-Tall Plants & Flowers ─────────────────────────────────────
        "tall_grass" | "large_fern" | "sunflower" | "lilac" | "rose_bush" | "peony"
        | "pitcher_plant" => {
            let upper = if get_prop(props, "half") == Some("upper") {
                1
            } else {
                0
            };
            states.push(("upper_block_bit", BedrockStateVal::Byte(upper)));
            format!("minecraft:{short}")
        }
        "pink_petals" | "wildflowers" => {
            let cnt = prop_int(props, "flower_amount", 1).clamp(1, 4);
            states.push(("growth", BedrockStateVal::Int(cnt - 1)));
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            format!("minecraft:{short}")
        }
        "leaf_litter" => {
            let cnt = prop_int(props, "segment_amount", 1).clamp(1, 4);
            states.push(("growth", BedrockStateVal::Int(cnt - 1)));
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            "minecraft:leaf_litter".to_owned()
        }
        "shelf_mushroom" => {
            let age = prop_int(props, "age", 0).clamp(0, 7);
            states.push(("growth", BedrockStateVal::Int(age)));
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            "minecraft:shelf_mushroom".to_owned()
        }
        "pale_hanging_moss" => {
            states.push(("tip", BedrockStateVal::Byte(prop_bool(props, "tip"))));
            "minecraft:pale_hanging_moss".to_owned()
        }
        "pale_moss_carpet" => {
            states.push((
                "pale_moss_carpet_side_east",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "east"))),
            ));
            states.push((
                "pale_moss_carpet_side_north",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "north"))),
            ));
            states.push((
                "pale_moss_carpet_side_south",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "south"))),
            ));
            states.push((
                "pale_moss_carpet_side_west",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "west"))),
            ));
            let upper = if get_prop(props, "bottom") == Some("false") {
                1
            } else {
                0
            };
            states.push(("upper_block_bit", BedrockStateVal::Byte(upper)));
            "minecraft:pale_moss_carpet".to_owned()
        }
        "creaking_heart" => {
            let axis = match get_prop(props, "axis") {
                Some("x") => "x",
                Some("z") => "z",
                _ => "y",
            };
            let hstate = match get_prop(props, "creaking_heart_state") {
                Some("dormant") => "dormant",
                Some("awake") => "awake",
                _ => "uprooted",
            };
            states.push((
                "creaking_heart_state",
                BedrockStateVal::Str(hstate.to_owned()),
            ));
            states.push((
                "natural",
                BedrockStateVal::Byte(prop_bool(props, "natural")),
            ));
            states.push(("pillar_axis", BedrockStateVal::Str(axis.to_owned())));
            "minecraft:creaking_heart".to_owned()
        }
        "potent_sulfur" => {
            let pstate = match get_prop(props, "potent_sulfur_state") {
                Some("wet") => "wet",
                Some("dormant") => "dormant",
                Some("erupting") => "erupting",
                Some("continuous") => "continuous",
                _ => "dry",
            };
            states.push((
                "potent_sulfur_state",
                BedrockStateVal::Str(pstate.to_owned()),
            ));
            "minecraft:potent_sulfur".to_owned()
        }

        // ── Crops & Vegetation ───────────────────────────────────────────────
        "wheat" | "carrots" | "potatoes" | "sweet_berry_bush" => {
            let age = prop_int(props, "age", 0).clamp(0, 7);
            states.push(("growth", BedrockStateVal::Int(age)));
            format!("minecraft:{short}")
        }
        "beetroots" => {
            let growth = match prop_int(props, "age", 0) {
                0 => 0,
                1 => 2,
                2 => 4,
                _ => 7,
            };
            states.push(("growth", BedrockStateVal::Int(growth)));
            "minecraft:beetroot".to_owned()
        }
        "melon_stem" | "pumpkin_stem" => {
            states.push(("facing_direction", BedrockStateVal::Int(0)));
            states.push((
                "growth",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 7)),
            ));
            format!("minecraft:{short}")
        }
        "attached_melon_stem" | "attached_pumpkin_stem" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            states.push(("growth", BedrockStateVal::Int(7)));
            if short == "attached_melon_stem" {
                "minecraft:melon_stem".to_owned()
            } else {
                "minecraft:pumpkin_stem".to_owned()
            }
        }
        "pitcher_crop" => {
            states.push((
                "growth",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 4)),
            ));
            let upper = if get_prop(props, "half") == Some("upper") {
                1
            } else {
                0
            };
            states.push(("upper_block_bit", BedrockStateVal::Byte(upper)));
            "minecraft:pitcher_crop".to_owned()
        }
        "torchflower_crop" => {
            states.push((
                "growth",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 1)),
            ));
            "minecraft:torchflower_crop".to_owned()
        }
        "mangrove_propagule" => {
            states.push((
                "hanging",
                BedrockStateVal::Byte(prop_bool(props, "hanging")),
            ));
            states.push((
                "propagule_stage",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 4)),
            ));
            "minecraft:mangrove_propagule".to_owned()
        }
        "chorus_flower" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 5)),
            ));
            "minecraft:chorus_flower".to_owned()
        }
        "chorus_plant" => {
            states.push((
                "minecraft:connection_down",
                BedrockStateVal::Byte(prop_bool(props, "down")),
            ));
            states.push((
                "minecraft:connection_east",
                BedrockStateVal::Byte(prop_bool(props, "east")),
            ));
            states.push((
                "minecraft:connection_north",
                BedrockStateVal::Byte(prop_bool(props, "north")),
            ));
            states.push((
                "minecraft:connection_south",
                BedrockStateVal::Byte(prop_bool(props, "south")),
            ));
            states.push((
                "minecraft:connection_up",
                BedrockStateVal::Byte(prop_bool(props, "up")),
            ));
            states.push((
                "minecraft:connection_west",
                BedrockStateVal::Byte(prop_bool(props, "west")),
            ));
            "minecraft:chorus_plant".to_owned()
        }
        "twisting_vines" => {
            states.push((
                "twisting_vines_age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 25)),
            ));
            "minecraft:twisting_vines".to_owned()
        }
        "twisting_vines_plant" => {
            states.push(("twisting_vines_age", BedrockStateVal::Int(25)));
            "minecraft:twisting_vines".to_owned()
        }
        "weeping_vines" => {
            states.push((
                "weeping_vines_age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 25)),
            ));
            "minecraft:weeping_vines".to_owned()
        }
        "weeping_vines_plant" => {
            states.push(("weeping_vines_age", BedrockStateVal::Int(25)));
            "minecraft:weeping_vines".to_owned()
        }
        "nether_wart" => {
            let age = prop_int(props, "age", 0).clamp(0, 3);
            states.push(("age", BedrockStateVal::Int(age)));
            "minecraft:nether_wart".to_owned()
        }
        "cocoa" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 2)),
            ));
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            "minecraft:cocoa".to_owned()
        }
        "vine" => {
            let mut bits = 0i32;
            if get_prop(props, "south") == Some("true") {
                bits |= 1;
            }
            if get_prop(props, "west") == Some("true") {
                bits |= 2;
            }
            if get_prop(props, "north") == Some("true") {
                bits |= 4;
            }
            if get_prop(props, "east") == Some("true") {
                bits |= 8;
            }
            states.push(("vine_direction_bits", BedrockStateVal::Int(bits)));
            "minecraft:vine".to_owned()
        }
        "glow_lichen" | "sculk_vein" | "resin_clump" => {
            let mut bits = 0i32;
            if get_prop(props, "down") == Some("true") {
                bits |= 1;
            }
            if get_prop(props, "up") == Some("true") {
                bits |= 2;
            }
            if get_prop(props, "north") == Some("true") {
                bits |= 4;
            }
            if get_prop(props, "south") == Some("true") {
                bits |= 8;
            }
            if get_prop(props, "west") == Some("true") {
                bits |= 16;
            }
            if get_prop(props, "east") == Some("true") {
                bits |= 32;
            }
            states.push(("multi_face_direction_bits", BedrockStateVal::Int(bits)));
            format!("minecraft:{short}")
        }
        "cave_vines" | "cave_vines_plant" => {
            let has_berries = get_prop(props, "berries") == Some("true");
            if short == "cave_vines" {
                let age = prop_int(props, "age", 0).clamp(0, 25);
                states.push(("growing_plant_age", BedrockStateVal::Int(age)));
                if has_berries {
                    "minecraft:cave_vines_head_with_berries".to_owned()
                } else {
                    "minecraft:cave_vines".to_owned()
                }
            } else {
                states.push(("growing_plant_age", BedrockStateVal::Int(25)));
                if has_berries {
                    "minecraft:cave_vines_body_with_berries".to_owned()
                } else {
                    "minecraft:cave_vines".to_owned()
                }
            }
        }
        "pointed_dripstone" | "sulfur_spike" => {
            let thick = match get_prop(props, "thickness") {
                Some("tip_merge") => "merge",
                Some("frustum") => "frustum",
                Some("middle") => "middle",
                Some("base") => "base",
                _ => "tip",
            };
            let hanging = if get_prop(props, "vertical_direction") == Some("down") {
                1
            } else {
                0
            };
            states.push((
                "dripstone_thickness",
                BedrockStateVal::Str(thick.to_owned()),
            ));
            states.push(("hanging", BedrockStateVal::Byte(hanging)));
            format!("minecraft:{short}")
        }
        "bamboo" => {
            let leaves = match get_prop(props, "leaves") {
                Some("small") => "small_leaves",
                Some("large") => "large_leaves",
                _ => "no_leaves",
            };
            let stalk = if get_prop(props, "age") == Some("1") {
                "thick"
            } else {
                "thin"
            };
            states.push((
                "age_bit",
                BedrockStateVal::Byte(prop_int(props, "stage", 0).clamp(0, 1) as i8),
            ));
            states.push(("bamboo_leaf_size", BedrockStateVal::Str(leaves.to_owned())));
            states.push((
                "bamboo_stalk_thickness",
                BedrockStateVal::Str(stalk.to_owned()),
            ));
            "minecraft:bamboo".to_owned()
        }
        "big_dripleaf" | "big_dripleaf_stem" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            let is_head = if short == "big_dripleaf" { 1 } else { 0 };
            states.push(("big_dripleaf_head", BedrockStateVal::Byte(is_head)));
            states.push(("big_dripleaf_tilt", BedrockStateVal::Str("none".to_owned())));
            "minecraft:big_dripleaf".to_owned()
        }
        "small_dripleaf" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            let upper = if get_prop(props, "half") == Some("upper") {
                1
            } else {
                0
            };
            states.push(("upper_block_bit", BedrockStateVal::Byte(upper)));
            "minecraft:small_dripleaf_block".to_owned()
        }
        "sea_pickle" => {
            let count = prop_int(props, "pickles", 1).clamp(1, 4);
            states.push(("cluster_count", BedrockStateVal::Int(count - 1)));
            states.push((
                "dead_bit",
                BedrockStateVal::Byte(if waterlogged { 0 } else { 1 }),
            ));
            "minecraft:sea_pickle".to_owned()
        }

        // ── Torches, Lanterns, Campfires ─────────────────────────────────────
        "torch" => {
            states.push((
                "torch_facing_direction",
                BedrockStateVal::Str("top".to_owned()),
            ));
            "minecraft:torch".to_owned()
        }
        "wall_torch" => {
            states.push((
                "torch_facing_direction",
                BedrockStateVal::Str(wall_torch_dir(get_prop(props, "facing"))),
            ));
            "minecraft:torch".to_owned()
        }
        "soul_torch" => {
            states.push((
                "torch_facing_direction",
                BedrockStateVal::Str("top".to_owned()),
            ));
            "minecraft:soul_torch".to_owned()
        }
        "soul_wall_torch" => {
            states.push((
                "torch_facing_direction",
                BedrockStateVal::Str(wall_torch_dir(get_prop(props, "facing"))),
            ));
            "minecraft:soul_torch".to_owned()
        }
        "redstone_torch" | "redstone_wall_torch" => {
            let dir = if short == "redstone_wall_torch" {
                wall_torch_dir(get_prop(props, "facing"))
            } else {
                "top".to_owned()
            };
            states.push(("torch_facing_direction", BedrockStateVal::Str(dir)));
            if get_prop(props, "lit") == Some("false") {
                "minecraft:unlit_redstone_torch".to_owned()
            } else {
                "minecraft:redstone_torch".to_owned()
            }
        }
        "copper_torch" | "copper_wall_torch" => {
            let dir = if short == "copper_wall_torch" {
                wall_torch_dir(get_prop(props, "facing"))
            } else {
                "top".to_owned()
            };
            states.push(("torch_facing_direction", BedrockStateVal::Str(dir)));
            "minecraft:copper_torch".to_owned()
        }
        _ if short == "lantern"
            || short == "soul_lantern"
            || short == "copper_lantern"
            || short.ends_with("_copper_lantern") =>
        {
            states.push((
                "hanging",
                BedrockStateVal::Byte(prop_bool(props, "hanging")),
            ));
            format!("minecraft:{short}")
        }
        "campfire" | "soul_campfire" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            let ext = if get_prop(props, "lit") == Some("false") {
                1
            } else {
                0
            };
            states.push(("extinguished", BedrockStateVal::Byte(ext)));
            format!("minecraft:{short}")
        }

        // ── Rails ────────────────────────────────────────────────────────────
        "rail" => {
            states.push((
                "rail_direction",
                BedrockStateVal::Int(rail_shape_to_int(get_prop(props, "shape"))),
            ));
            "minecraft:rail".to_owned()
        }
        "powered_rail" | "detector_rail" | "activator_rail" => {
            states.push((
                "rail_direction",
                BedrockStateVal::Int(rail_shape_to_int(get_prop(props, "shape")).clamp(0, 5)),
            ));
            states.push((
                "rail_data_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            if short == "powered_rail" {
                "minecraft:golden_rail".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Containers, Workstations & Cardinal-Facing Functional Blocks ─────
        "chest" | "trapped_chest" | "ender_chest" | "stonecutter" | "carved_pumpkin" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            if short == "stonecutter" {
                "minecraft:stonecutter_block".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }
        "jack_o_lantern" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            "minecraft:lit_pumpkin".to_owned()
        }
        "loom" | "decorated_pot" => {
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            format!("minecraft:{short}")
        }
        "chiseled_bookshelf" => {
            let mut mask = 0i32;
            if get_prop(props, "slot_0_occupied") == Some("true") {
                mask |= 1;
            }
            if get_prop(props, "slot_1_occupied") == Some("true") {
                mask |= 2;
            }
            if get_prop(props, "slot_2_occupied") == Some("true") {
                mask |= 4;
            }
            if get_prop(props, "slot_3_occupied") == Some("true") {
                mask |= 8;
            }
            if get_prop(props, "slot_4_occupied") == Some("true") {
                mask |= 16;
            }
            if get_prop(props, "slot_5_occupied") == Some("true") {
                mask |= 32;
            }
            states.push(("books_stored", BedrockStateVal::Int(mask)));
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            "minecraft:chiseled_bookshelf".to_owned()
        }
        "dried_ghast" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "rehydration_level",
                BedrockStateVal::Int(prop_int(props, "hydration", 0).clamp(0, 3)),
            ));
            "minecraft:dried_ghast".to_owned()
        }
        "brewing_stand" => {
            states.push((
                "brewing_stand_slot_a_bit",
                BedrockStateVal::Byte(prop_bool(props, "has_bottle_0")),
            ));
            states.push((
                "brewing_stand_slot_b_bit",
                BedrockStateVal::Byte(prop_bool(props, "has_bottle_1")),
            ));
            states.push((
                "brewing_stand_slot_c_bit",
                BedrockStateVal::Byte(prop_bool(props, "has_bottle_2")),
            ));
            "minecraft:brewing_stand".to_owned()
        }
        "cake" => {
            states.push((
                "bite_counter",
                BedrockStateVal::Int(prop_int(props, "bites", 0).clamp(0, 6)),
            ));
            "minecraft:cake".to_owned()
        }
        "crafter" => {
            let orient = get_prop(props, "orientation").unwrap_or("north_up");
            states.push((
                "crafting",
                BedrockStateVal::Byte(prop_bool(props, "crafting")),
            ));
            states.push(("orientation", BedrockStateVal::Str(orient.to_owned())));
            states.push((
                "triggered_bit",
                BedrockStateVal::Byte(prop_bool(props, "triggered")),
            ));
            "minecraft:crafter".to_owned()
        }
        "sculk_catalyst" => {
            states.push(("bloom", BedrockStateVal::Byte(prop_bool(props, "bloom"))));
            "minecraft:sculk_catalyst".to_owned()
        }
        "sculk_sensor" => {
            let phase = match get_prop(props, "sculk_sensor_phase") {
                Some("active") => 1,
                Some("cooldown") => 2,
                _ => 0,
            };
            states.push(("sculk_sensor_phase", BedrockStateVal::Int(phase)));
            "minecraft:sculk_sensor".to_owned()
        }
        "calibrated_sculk_sensor" => {
            let phase = match get_prop(props, "sculk_sensor_phase") {
                Some("active") => 1,
                Some("cooldown") => 2,
                _ => 0,
            };
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push(("sculk_sensor_phase", BedrockStateVal::Int(phase)));
            "minecraft:calibrated_sculk_sensor".to_owned()
        }
        "sculk_shrieker" => {
            states.push((
                "active",
                BedrockStateVal::Byte(prop_bool(props, "shrieking")),
            ));
            states.push((
                "can_summon",
                BedrockStateVal::Byte(prop_bool(props, "can_summon")),
            ));
            "minecraft:sculk_shrieker".to_owned()
        }
        "sniffer_egg" => {
            let cs = match prop_int(props, "hatch", 0) {
                1 => "cracked",
                2 => "max_cracked",
                _ => "no_cracks",
            };
            states.push(("cracked_state", BedrockStateVal::Str(cs.to_owned())));
            "minecraft:sniffer_egg".to_owned()
        }
        "turtle_egg" => {
            let cs = match prop_int(props, "hatch", 0) {
                1 => "cracked",
                2 => "max_cracked",
                _ => "no_cracks",
            };
            let cnt = match prop_int(props, "eggs", 1) {
                2 => "two_egg",
                3 => "three_egg",
                4 => "four_egg",
                _ => "one_egg",
            };
            states.push(("cracked_state", BedrockStateVal::Str(cs.to_owned())));
            states.push(("turtle_egg_count", BedrockStateVal::Str(cnt.to_owned())));
            "minecraft:turtle_egg".to_owned()
        }
        "respawn_anchor" => {
            states.push((
                "respawn_anchor_charge",
                BedrockStateVal::Int(prop_int(props, "charges", 0).clamp(0, 4)),
            ));
            "minecraft:respawn_anchor".to_owned()
        }
        "scaffolding" => {
            states.push(("bottom", BedrockStateVal::Byte(prop_bool(props, "bottom"))));
            states.push((
                "stability",
                BedrockStateVal::Int(prop_int(props, "distance", 0).clamp(0, 7)),
            ));
            states.push(("stability_check", BedrockStateVal::Byte(0)));
            "minecraft:scaffolding".to_owned()
        }
        "fire" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 15)),
            ));
            states.push((
                "minecraft:connection_east",
                BedrockStateVal::Byte(prop_bool(props, "east")),
            ));
            states.push((
                "minecraft:connection_north",
                BedrockStateVal::Byte(prop_bool(props, "north")),
            ));
            states.push((
                "minecraft:connection_south",
                BedrockStateVal::Byte(prop_bool(props, "south")),
            ));
            states.push((
                "minecraft:connection_up",
                BedrockStateVal::Byte(prop_bool(props, "up")),
            ));
            states.push((
                "minecraft:connection_west",
                BedrockStateVal::Byte(prop_bool(props, "west")),
            ));
            "minecraft:fire".to_owned()
        }
        "soul_fire" => {
            states.push(("age", BedrockStateVal::Int(0)));
            "minecraft:soul_fire".to_owned()
        }
        "frosted_ice" => {
            states.push((
                "age",
                BedrockStateVal::Int(prop_int(props, "age", 0).clamp(0, 3)),
            ));
            "minecraft:frosted_ice".to_owned()
        }
        "daylight_detector" => {
            states.push((
                "redstone_signal",
                BedrockStateVal::Int(prop_int(props, "power", 0).clamp(0, 15)),
            ));
            if get_prop(props, "inverted") == Some("true") {
                "minecraft:daylight_detector_inverted".to_owned()
            } else {
                "minecraft:daylight_detector".to_owned()
            }
        }
        "light" => {
            let lvl = prop_int(props, "level", 15).clamp(0, 15);
            format!("minecraft:light_block_{lvl}")
        }
        "piston_head" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            "minecraft:piston_arm_collision".to_owned()
        }
        "moving_piston" => "minecraft:moving_block".to_owned(),
        "test_block" | "test_instance_block" => {
            states.push((
                "structure_block_type",
                BedrockStateVal::Str("data".to_owned()),
            ));
            "minecraft:structure_block".to_owned()
        }
        "furnace" | "blast_furnace" | "smoker" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            if get_prop(props, "lit") == Some("true") {
                format!("minecraft:lit_{short}")
            } else {
                format!("minecraft:{short}")
            }
        }
        "beehive" | "bee_nest" => {
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            states.push((
                "honey_level",
                BedrockStateVal::Int(prop_int(props, "honey_level", 0).clamp(0, 5)),
            ));
            format!("minecraft:{short}")
        }
        "lectern" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            "minecraft:lectern".to_owned()
        }
        "end_portal_frame" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "end_portal_eye_bit",
                BedrockStateVal::Byte(prop_bool(props, "eye")),
            ));
            "minecraft:end_portal_frame".to_owned()
        }
        "anvil" | "chipped_anvil" | "damaged_anvil" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            format!("minecraft:{short}")
        }
        "bell" => {
            let attach = match get_prop(props, "attachment") {
                Some("ceiling") => "hanging",
                Some("single_wall") => "side",
                Some("double_wall") => "multiple",
                _ => "standing",
            };
            states.push(("attachment", BedrockStateVal::Str(attach.to_owned())));
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            states.push((
                "toggle_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            "minecraft:bell".to_owned()
        }
        "composter" => {
            states.push((
                "composter_fill_level",
                BedrockStateVal::Int(prop_int(props, "level", 0).clamp(0, 8)),
            ));
            "minecraft:composter".to_owned()
        }
        "cauldron" => {
            states.push(("cauldron_liquid", BedrockStateVal::Str("water".to_owned())));
            states.push(("fill_level", BedrockStateVal::Int(0)));
            "minecraft:cauldron".to_owned()
        }
        "mushroom_stem" => {
            let bits = if get_prop(props, "up") == Some("true")
                && get_prop(props, "down") == Some("true")
            {
                15 // all-stem texture
            } else {
                10 // 4-side stem bark, pores top/bottom
            };
            states.push(("huge_mushroom_bits", BedrockStateVal::Int(bits)));
            "minecraft:mushroom_stem".to_owned()
        }
        "red_mushroom_block" | "brown_mushroom_block" => {
            let up = get_prop(props, "up") == Some("true");
            let down = get_prop(props, "down") == Some("true");
            let n = get_prop(props, "north") == Some("true");
            let s = get_prop(props, "south") == Some("true");
            let w = get_prop(props, "west") == Some("true");
            let e = get_prop(props, "east") == Some("true");
            let bits = if up && down && n && s && w && e {
                14 // all cap
            } else if !up && !down && !n && !s && !w && !e {
                0 // all pores
            } else if up {
                match (n, s, w, e) {
                    (true, false, true, false) => 1,
                    (true, false, false, false) => 2,
                    (true, false, false, true) => 3,
                    (false, false, true, false) => 4,
                    (false, false, false, false) => 5,
                    (false, false, false, true) => 6,
                    (false, true, true, false) => 7,
                    (false, true, false, false) => 8,
                    (false, true, false, true) => 9,
                    _ => 14,
                }
            } else {
                match (n, s, w, e) {
                    (true, false, true, false) => 1,
                    (true, false, false, false) => 2,
                    (true, false, false, true) => 3,
                    (false, false, true, false) => 4,
                    (false, false, false, true) => 6,
                    (false, true, true, false) => 7,
                    (false, true, false, false) => 8,
                    (false, true, false, true) => 9,
                    _ => 14,
                }
            };
            states.push(("huge_mushroom_bits", BedrockStateVal::Int(bits)));
            format!("minecraft:{short}")
        }
        "water_cauldron" | "lava_cauldron" | "powder_snow_cauldron" => {
            let liquid = match short {
                "lava_cauldron" => "lava",
                "powder_snow_cauldron" => "powder_snow",
                _ => "water",
            };
            let level = if short == "lava_cauldron" {
                6
            } else {
                (prop_int(props, "level", 1).clamp(1, 3)) * 2
            };
            states.push(("cauldron_liquid", BedrockStateVal::Str(liquid.to_owned())));
            states.push(("fill_level", BedrockStateVal::Int(level)));
            "minecraft:cauldron".to_owned()
        }
        "grindstone" => {
            let attach = match get_prop(props, "face") {
                Some("ceiling") => "hanging",
                Some("wall") => "side",
                _ => "standing",
            };
            states.push(("attachment", BedrockStateVal::Str(attach.to_owned())));
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            "minecraft:grindstone".to_owned()
        }
        "trial_spawner" => {
            let st = match get_prop(props, "trial_spawner_state") {
                Some("waiting_for_players") => 1,
                Some("active") => 2,
                Some("waiting_for_reward_ejection") => 3,
                Some("ejecting_reward") => 4,
                Some("cooldown") => 5,
                _ => 0,
            };
            states.push(("trial_spawner_state", BedrockStateVal::Int(st)));
            states.push((
                "ominous",
                BedrockStateVal::Byte(prop_bool(props, "ominous")),
            ));
            "minecraft:trial_spawner".to_owned()
        }
        "vault" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "ominous",
                BedrockStateVal::Byte(prop_bool(props, "ominous")),
            ));
            let vst = get_prop(props, "vault_state").unwrap_or("inactive");
            states.push(("vault_state", BedrockStateVal::Str(vst.to_owned())));
            "minecraft:vault".to_owned()
        }
        "suspicious_sand" | "suspicious_gravel" => {
            states.push((
                "brushed_progress",
                BedrockStateVal::Int(prop_int(props, "dusted", 0).clamp(0, 3)),
            ));
            states.push(("hanging", BedrockStateVal::Byte(0)));
            format!("minecraft:{short}")
        }

        // ── 6-Way Directional Functional Blocks ──────────────────────────────
        "barrel" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            states.push(("open_bit", BedrockStateVal::Byte(prop_bool(props, "open"))));
            "minecraft:barrel".to_owned()
        }
        "ladder" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            "minecraft:ladder".to_owned()
        }
        "dispenser" | "dropper" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            states.push((
                "triggered_bit",
                BedrockStateVal::Byte(prop_bool(props, "triggered")),
            ));
            format!("minecraft:{short}")
        }
        "hopper" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            let disabled = if get_prop(props, "enabled") == Some("false") {
                1
            } else {
                0
            };
            states.push(("toggle_bit", BedrockStateVal::Byte(disabled)));
            "minecraft:hopper".to_owned()
        }
        "piston" | "sticky_piston" | "end_rod" => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            format!("minecraft:{short}")
        }
        "observer" => {
            states.push((
                "minecraft:facing_direction",
                BedrockStateVal::Str(facing_6_str(get_prop(props, "facing"))),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            "minecraft:observer".to_owned()
        }
        "amethyst_cluster"
        | "large_amethyst_bud"
        | "medium_amethyst_bud"
        | "small_amethyst_bud" => {
            let face = get_prop(props, "facing").unwrap_or("up");
            states.push((
                "minecraft:block_face",
                BedrockStateVal::Str(face.to_owned()),
            ));
            format!("minecraft:{short}")
        }
        "lever" => {
            let dir = match (get_prop(props, "face"), get_prop(props, "facing")) {
                (Some("ceiling"), Some("north" | "south")) => "down_north_south",
                (Some("ceiling"), _) => "down_east_west",
                (Some("floor"), Some("north" | "south")) => "up_north_south",
                (Some("floor"), _) => "up_east_west",
                (_, Some(f)) => f,
                _ => "up_north_south",
            };
            states.push(("lever_direction", BedrockStateVal::Str(dir.to_owned())));
            states.push((
                "open_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            "minecraft:lever".to_owned()
        }
        "repeater" => {
            states.push(("locked", BedrockStateVal::Byte(prop_bool(props, "locked"))));
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "repeater_delay",
                BedrockStateVal::Int((prop_int(props, "delay", 1) - 1).clamp(0, 3)),
            ));
            if get_prop(props, "powered") == Some("true") {
                "minecraft:powered_repeater".to_owned()
            } else {
                "minecraft:unpowered_repeater".to_owned()
            }
        }
        "comparator" => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            let sub = if get_prop(props, "mode") == Some("subtract") {
                1
            } else {
                0
            };
            states.push(("output_subtract_bit", BedrockStateVal::Byte(sub)));
            states.push((
                "output_lit_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            if get_prop(props, "powered") == Some("true") {
                "minecraft:powered_comparator".to_owned()
            } else {
                "minecraft:unpowered_comparator".to_owned()
            }
        }
        "redstone_wire" => {
            states.push((
                "redstone_signal",
                BedrockStateVal::Int(prop_int(props, "power", 0).clamp(0, 15)),
            ));
            "minecraft:redstone_wire".to_owned()
        }
        "tripwire_hook" => {
            states.push((
                "attached_bit",
                BedrockStateVal::Byte(prop_bool(props, "attached")),
            ));
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            "minecraft:tripwire_hook".to_owned()
        }
        "tripwire" => {
            states.push((
                "attached_bit",
                BedrockStateVal::Byte(prop_bool(props, "attached")),
            ));
            states.push((
                "disarmed_bit",
                BedrockStateVal::Byte(prop_bool(props, "disarmed")),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            states.push(("suspended_bit", BedrockStateVal::Byte(0)));
            "minecraft:trip_wire".to_owned()
        }
        "nether_portal" => {
            let axis = match get_prop(props, "axis") {
                Some("z") => "z",
                _ => "x",
            };
            states.push(("portal_axis", BedrockStateVal::Str(axis.to_owned())));
            "minecraft:portal".to_owned()
        }

        // ── Pillar Axis Blocks (Logs, Wood, Stems, Hyphae, Basalt, Bone, Hay, Chain, Deepslate) ─
        "basalt"
        | "polished_basalt"
        | "bone_block"
        | "hay_block"
        | "purpur_pillar"
        | "quartz_pillar"
        | "deepslate"
        | "infested_deepslate"
        | "chain"
        | "iron_chain"
        | "muddy_mangrove_roots"
        | "ochre_froglight"
        | "verdant_froglight"
        | "pearlescent_froglight" => {
            let axis = match get_prop(props, "axis") {
                Some("x") => "x",
                Some("z") => "z",
                _ => "y",
            };
            states.push(("pillar_axis", BedrockStateVal::Str(axis.to_owned())));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("_log")
            || short.ends_with("_wood")
            || short.ends_with("_stem")
            || short.ends_with("_hyphae")
            || short.ends_with("_chain")
            || short == "bamboo_block"
            || short == "stripped_bamboo_block" =>
        {
            let axis = match get_prop(props, "axis") {
                Some("x") => "x",
                Some("z") => "z",
                _ => "y",
            };
            states.push(("pillar_axis", BedrockStateVal::Str(axis.to_owned())));
            format!("minecraft:{short}")
        }

        // ── Leaves ───────────────────────────────────────────────────────────
        _ if short.ends_with("_leaves") => {
            states.push((
                "persistent_bit",
                BedrockStateVal::Byte(prop_bool(props, "persistent")),
            ));
            states.push(("update_bit", BedrockStateVal::Byte(0)));
            if short == "flowering_azalea_leaves" {
                "minecraft:azalea_leaves_flowered".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Slabs & Double Slabs ─────────────────────────────────────────────
        _ if short.ends_with("_slab") => {
            let slab_type = get_prop(props, "type").unwrap_or("bottom");
            let base = &short[..short.len() - 5]; // strip "_slab"
            if slab_type == "double" {
                states.push((
                    "minecraft:vertical_half",
                    BedrockStateVal::Str("bottom".to_owned()),
                ));
                if short == "stone_slab" {
                    "minecraft:normal_stone_double_slab".to_owned()
                } else if let Some(prefix) = short.strip_suffix("cut_copper_slab") {
                    format!("minecraft:{prefix}double_cut_copper_slab")
                } else {
                    format!("minecraft:{base}_double_slab")
                }
            } else {
                let half = if slab_type == "top" { "top" } else { "bottom" };
                states.push((
                    "minecraft:vertical_half",
                    BedrockStateVal::Str(half.to_owned()),
                ));
                if short == "stone_slab" {
                    "minecraft:normal_stone_slab".to_owned()
                } else {
                    format!("minecraft:{short}")
                }
            }
        }

        // ── Stairs ───────────────────────────────────────────────────────────
        _ if short.ends_with("_stairs") => {
            let corner = match get_prop(props, "shape") {
                Some("inner_left") => "inner_left",
                Some("inner_right") => "inner_right",
                Some("outer_left") => "outer_left",
                Some("outer_right") => "outer_right",
                _ => "none",
            };
            states.push(("minecraft:corner", BedrockStateVal::Str(corner.to_owned())));
            states.push((
                "weirdo_direction",
                BedrockStateVal::Int(stairs_weirdo_dir(get_prop(props, "facing"))),
            ));
            let up = if get_prop(props, "half") == Some("top") {
                1
            } else {
                0
            };
            states.push(("upside_down_bit", BedrockStateVal::Byte(up)));
            match short {
                // Classic Bedrock naming quirks verified live against BDS 1.26.71.1
                "cobblestone_stairs" => "minecraft:stone_stairs".to_owned(),
                "stone_stairs" => "minecraft:normal_stone_stairs".to_owned(),
                "end_stone_brick_stairs" => "minecraft:end_brick_stairs".to_owned(),
                "prismarine_brick_stairs" => "minecraft:prismarine_bricks_stairs".to_owned(),
                _ => format!("minecraft:{short}"),
            }
        }

        // ── Doors ────────────────────────────────────────────────────────────
        _ if short.ends_with("_door") => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(door_cardinal_str(get_prop(props, "facing"))),
            ));
            let hinge = if get_prop(props, "hinge") == Some("right") {
                1
            } else {
                0
            };
            states.push(("door_hinge_bit", BedrockStateVal::Byte(hinge)));
            states.push(("open_bit", BedrockStateVal::Byte(prop_bool(props, "open"))));
            let upper = if get_prop(props, "half") == Some("upper") {
                1
            } else {
                0
            };
            states.push(("upper_block_bit", BedrockStateVal::Byte(upper)));
            if short == "oak_door" {
                "minecraft:wooden_door".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Trapdoors ────────────────────────────────────────────────────────
        _ if short.ends_with("_trapdoor") => {
            states.push((
                "direction",
                BedrockStateVal::Int(stairs_weirdo_dir(get_prop(props, "facing"))),
            ));
            states.push(("open_bit", BedrockStateVal::Byte(prop_bool(props, "open"))));
            let up = if get_prop(props, "half") == Some("top") {
                1
            } else {
                0
            };
            states.push(("upside_down_bit", BedrockStateVal::Byte(up)));
            if short == "oak_trapdoor" {
                "minecraft:trapdoor".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Fence Gates ──────────────────────────────────────────────────────
        _ if short.ends_with("_fence_gate") => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "in_wall_bit",
                BedrockStateVal::Byte(prop_bool(props, "in_wall")),
            ));
            states.push(("open_bit", BedrockStateVal::Byte(prop_bool(props, "open"))));
            if short == "oak_fence_gate" {
                "minecraft:fence_gate".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Walls ────────────────────────────────────────────────────────────
        _ if short.ends_with("_wall") => {
            states.push((
                "wall_post_bit",
                BedrockStateVal::Byte(prop_bool(props, "up")),
            ));
            states.push((
                "wall_connection_type_north",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "north"))),
            ));
            states.push((
                "wall_connection_type_south",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "south"))),
            ));
            states.push((
                "wall_connection_type_east",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "east"))),
            ));
            states.push((
                "wall_connection_type_west",
                BedrockStateVal::Str(wall_conn_type(get_prop(props, "west"))),
            ));
            format!("minecraft:{short}")
        }

        // ── Fences, Iron/Copper Bars, Glass Panes (explicit 1.26 connection bits!) ─
        _ if short.ends_with("_fence")
            || short.ends_with("_glass_pane")
            || short == "glass_pane"
            || short == "iron_bars"
            || short == "copper_bars"
            || short.ends_with("_copper_bars") =>
        {
            states.push((
                "minecraft:connection_east",
                BedrockStateVal::Byte(prop_bool(props, "east")),
            ));
            states.push((
                "minecraft:connection_north",
                BedrockStateVal::Byte(prop_bool(props, "north")),
            ));
            states.push((
                "minecraft:connection_south",
                BedrockStateVal::Byte(prop_bool(props, "south")),
            ));
            states.push((
                "minecraft:connection_west",
                BedrockStateVal::Byte(prop_bool(props, "west")),
            ));
            format!("minecraft:{short}")
        }
        // ── Shelves, Copper Bulbs, Lightning Rods, Coral Fans, Saplings, Candle Cakes ─
        _ if short.ends_with("_shelf") => {
            states.push((
                "minecraft:cardinal_direction",
                BedrockStateVal::Str(cardinal_str(get_prop(props, "facing"))),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            let stype = match get_prop(props, "side_chain") {
                Some("right") => 1,
                Some("center") => 2,
                Some("left") => 3,
                _ => 0,
            };
            states.push(("powered_shelf_type", BedrockStateVal::Int(stype)));
            format!("minecraft:{short}")
        }
        _ if short == "copper_bulb" || short.ends_with("_copper_bulb") => {
            states.push(("lit", BedrockStateVal::Byte(prop_bool(props, "lit"))));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("lightning_rod") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing"))),
            ));
            states.push((
                "powered_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("_coral_wall_fan") => {
            states.push((
                "coral_direction",
                BedrockStateVal::Int(coral_wall_dir(get_prop(props, "facing"))),
            ));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("_coral_fan") => {
            states.push(("coral_fan_direction", BedrockStateVal::Int(0)));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("_sapling") && !short.starts_with("potted_") => {
            states.push((
                "age_bit",
                BedrockStateVal::Byte(prop_int(props, "stage", 0).clamp(0, 1) as i8),
            ));
            format!("minecraft:{short}")
        }
        _ if short == "candle_cake" || short.ends_with("_candle_cake") => {
            states.push(("lit", BedrockStateVal::Byte(prop_bool(props, "lit"))));
            format!("minecraft:{short}")
        }
        // ── Skulls & Mob Heads (floor + wall) ────────────────────────────────
        _ if short.ends_with("_wall_skull") || short.ends_with("_wall_head") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            if let Some(prefix) = short.strip_suffix("_wall_skull") {
                format!("minecraft:{prefix}_skull")
            } else if let Some(prefix) = short.strip_suffix("_wall_head") {
                format!("minecraft:{prefix}_head")
            } else {
                format!("minecraft:{short}")
            }
        }
        _ if short.ends_with("_skull") || short.ends_with("_head") => {
            states.push(("facing_direction", BedrockStateVal::Int(1)));
            format!("minecraft:{short}")
        }

        // ── Pressure Plates & Buttons ────────────────────────────────────────
        _ if short.ends_with("_pressure_plate") => {
            let sig = if get_prop(props, "powered") == Some("true") {
                15
            } else {
                prop_int(props, "power", 0).clamp(0, 15)
            };
            states.push(("redstone_signal", BedrockStateVal::Int(sig)));
            if short == "oak_pressure_plate" {
                "minecraft:wooden_pressure_plate".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }
        _ if short.ends_with("_button") => {
            let fdir = match (get_prop(props, "face"), get_prop(props, "facing")) {
                (Some("ceiling"), _) => 0,
                (Some("floor"), _) => 1,
                (_, f) => facing_6_to_int(f),
            };
            states.push(("facing_direction", BedrockStateVal::Int(fdir)));
            states.push((
                "button_pressed_bit",
                BedrockStateVal::Byte(prop_bool(props, "powered")),
            ));
            if short == "oak_button" {
                "minecraft:wooden_button".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }

        // ── Signs, Beds, Banners, Potted Plants, Shulkers ────────────────────
        _ if short.ends_with("_wall_hanging_sign") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            states.push(("hanging", BedrockStateVal::Byte(0)));
            states.push(("attached_bit", BedrockStateVal::Byte(0)));
            states.push(("ground_sign_direction", BedrockStateVal::Int(0)));
            let wood = &short[..short.len() - "_wall_hanging_sign".len()];
            format!("minecraft:{wood}_hanging_sign")
        }
        _ if short.ends_with("_hanging_sign") => {
            states.push(("facing_direction", BedrockStateVal::Int(2)));
            states.push(("hanging", BedrockStateVal::Byte(1)));
            states.push((
                "attached_bit",
                BedrockStateVal::Byte(prop_bool(props, "attached")),
            ));
            states.push((
                "ground_sign_direction",
                BedrockStateVal::Int(prop_int(props, "rotation", 0).clamp(0, 15)),
            ));
            format!("minecraft:{short}")
        }
        _ if short.ends_with("_wall_sign") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            match short {
                "oak_wall_sign" => "minecraft:wall_sign".to_owned(),
                "dark_oak_wall_sign" => "minecraft:darkoak_wall_sign".to_owned(),
                _ => format!("minecraft:{short}"),
            }
        }
        _ if short.ends_with("_sign") => {
            states.push((
                "ground_sign_direction",
                BedrockStateVal::Int(prop_int(props, "rotation", 0).clamp(0, 15)),
            ));
            match short {
                "oak_sign" => "minecraft:standing_sign".to_owned(),
                "dark_oak_sign" => "minecraft:darkoak_standing_sign".to_owned(),
                _ => {
                    let wood = &short[..short.len() - "_sign".len()];
                    format!("minecraft:{wood}_standing_sign")
                }
            }
        }
        _ if short.ends_with("_bed") => {
            states.push((
                "direction",
                BedrockStateVal::Int(horizontal_dir_swne(get_prop(props, "facing"))),
            ));
            let head = if get_prop(props, "part") == Some("head") {
                1
            } else {
                0
            };
            states.push(("head_piece_bit", BedrockStateVal::Byte(head)));
            states.push((
                "occupied_bit",
                BedrockStateVal::Byte(prop_bool(props, "occupied")),
            ));
            "minecraft:bed".to_owned()
        }
        _ if short.ends_with("_wall_banner") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            "minecraft:wall_banner".to_owned()
        }
        _ if short.ends_with("_banner") => {
            states.push((
                "ground_sign_direction",
                BedrockStateVal::Int(prop_int(props, "rotation", 0).clamp(0, 15)),
            ));
            "minecraft:standing_banner".to_owned()
        }
        _ if short.starts_with("potted_") || short == "flower_pot" => {
            states.push(("update_bit", BedrockStateVal::Byte(0)));
            "minecraft:flower_pot".to_owned()
        }
        _ if short.ends_with("_shulker_box") || short == "shulker_box" => {
            if short == "shulker_box" {
                "minecraft:undyed_shulker_box".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }
        _ if short.ends_with("_glazed_terracotta") => {
            states.push((
                "facing_direction",
                BedrockStateVal::Int(facing_6_to_int(get_prop(props, "facing")).clamp(2, 5)),
            ));
            if short == "light_gray_glazed_terracotta" {
                "minecraft:silver_glazed_terracotta".to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }
        _ if short.ends_with("_candle") || short == "candle" => {
            let cnt = prop_int(props, "candles", 1).clamp(1, 4);
            states.push(("candles", BedrockStateVal::Int(cnt - 1)));
            states.push(("lit", BedrockStateVal::Byte(prop_bool(props, "lit"))));
            format!("minecraft:{short}")
        }

        // ── General Fallback: preserve `minecraft:<short>` with empty states ─
        // Safe for all solid terrain/stone/ores/planks/wool/terracotta/concrete/glass/nether/end
        // blocks and never crashes BDS even on future Java-only blocks.
        _ => {
            if java_name.contains(':') {
                java_name.to_owned()
            } else {
                format!("minecraft:{short}")
            }
        }
    };

    let mut nbt = Vec::with_capacity(64);
    encode_bedrock_block_nbt(&bedrock_name, &mut states, &mut nbt);
    MappedBedrockBlock {
        nbt,
        waterlogged,
        is_air: false,
        audit_class,
    }
}

/// Convenience helper translating a `horizon_world::chunk::BlockState`.
pub fn map_block_state(st: &BlockState) -> MappedBedrockBlock {
    let props: Vec<(String, String)> = st
        .properties
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    map_java_state_to_bedrock(&st.name, &props)
}

/// Compact `Copy` lookup result from [`BedrockBlockCache::get_or_map_id`] — zero cloning,
/// zero `HashMap` hashing on hot lookups, and `nbt_id` deduplicates identical Bedrock NBT blobs.
#[derive(Clone, Copy, Debug)]
pub struct CachedBedrockBlock {
    pub nbt_id: u32,
    pub waterlogged: bool,
    pub is_air: bool,
    pub audit_class: AuditBlockClass,
}

/// Lazy per-`BlockStateId` cache so Java worlds pay zero allocation overhead while Bedrock
/// chunks translate each distinct palette entry only once across the entire session.
pub struct BedrockBlockCache {
    entries: HashMap<u32, MappedBedrockBlock>,
    fast_entries: Vec<Option<CachedBedrockBlock>>,
    nbt_pool: Vec<Vec<u8>>,
    nbt_intern: HashMap<Vec<u8>, u32>,
    pub air_nbt: Vec<u8>,
    pub water_source_nbt: Vec<u8>,
    pub air_nbt_id: u32,
    pub water_source_nbt_id: u32,
}

impl Default for BedrockBlockCache {
    fn default() -> Self {
        Self::new()
    }
}

impl BedrockBlockCache {
    pub fn new() -> Self {
        let air = air_block_nbt();
        let water = water_source_block_nbt();
        let mut nbt_pool = Vec::with_capacity(512);
        let mut nbt_intern = HashMap::with_capacity(512);
        nbt_pool.push(air.clone());
        nbt_intern.insert(air.clone(), 0);
        nbt_pool.push(water.clone());
        nbt_intern.insert(water.clone(), 1);
        Self {
            entries: HashMap::with_capacity(512),
            fast_entries: Vec::new(),
            nbt_pool,
            nbt_intern,
            air_nbt: air,
            water_source_nbt: water,
            air_nbt_id: 0,
            water_source_nbt_id: 1,
        }
    }

    #[inline]
    pub fn intern_nbt(&mut self, nbt: &[u8]) -> u32 {
        if let Some(&id) = self.nbt_intern.get(nbt) {
            id
        } else {
            let id = self.nbt_pool.len() as u32;
            let owned = nbt.to_vec();
            self.nbt_pool.push(owned.clone());
            self.nbt_intern.insert(owned, id);
            id
        }
    }

    #[inline]
    pub fn nbt_bytes(&self, id: u32) -> &[u8] {
        &self.nbt_pool[id as usize]
    }

    #[inline]
    pub fn get_or_map_id(&mut self, reg: &BlockRegistry, state_raw: u32) -> CachedBedrockBlock {
        let idx = state_raw as usize;
        if idx < self.fast_entries.len()
            && let Some(c) = self.fast_entries[idx]
        {
            return c;
        }
        let mapped = if let Some(st) = reg.state(BlockStateId(state_raw)) {
            map_block_state(st)
        } else {
            MappedBedrockBlock {
                nbt: self.air_nbt.clone(),
                waterlogged: false,
                is_air: true,
                audit_class: AuditBlockClass::Air,
            }
        };
        let nbt_id = self.intern_nbt(&mapped.nbt);
        let cached = CachedBedrockBlock {
            nbt_id,
            waterlogged: mapped.waterlogged,
            is_air: mapped.is_air,
            audit_class: mapped.audit_class,
        };
        if idx < 65_536 {
            if idx >= self.fast_entries.len() {
                self.fast_entries.resize(idx + 1, None);
            }
            self.fast_entries[idx] = Some(cached);
        }
        self.entries.entry(state_raw).or_insert(mapped);
        cached
    }

    pub fn get_or_map(&mut self, reg: &BlockRegistry, state_raw: u32) -> &MappedBedrockBlock {
        let _ = self.get_or_map_id(reg, state_raw);
        self.entries.entry(state_raw).or_insert_with(|| {
            if let Some(st) = reg.state(BlockStateId(state_raw)) {
                map_block_state(st)
            } else {
                MappedBedrockBlock {
                    nbt: air_block_nbt(),
                    waterlogged: false,
                    is_air: true,
                    audit_class: AuditBlockClass::Air,
                }
            }
        })
    }
}
