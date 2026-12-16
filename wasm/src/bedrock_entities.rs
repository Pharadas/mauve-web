//! Bedrock LevelDB `BlockEntity` (`0x31`), structure `Entities` (`digp` / `actorprefix`),
//! and `HardcodedSpawnAreas` (`0x39`) encoders.
//!
//! All loot table paths and Bedrock actor identifiers are verified directly against
//! `bedrock-server-1.26.71.1/behavior_packs/vanilla*/`.

use crate::bedrock_blocks::{
    TAG_COMPOUND, TAG_END, TAG_FLOAT, TAG_LIST, TAG_STRING, write_le_byte, write_le_float,
    write_le_int, write_le_long, write_le_short, write_le_str, write_le_string,
    write_le_tag_header,
};
use horizon_world::{
    nbt::{Compound as JavaNbtCompound, JavaString, Tag as JavaNbtTag},
    registry::BlockRegistry,
    worldgen::{generator::ProtoChunk, structure::start::StructureStart},
};
use std::sync::Arc;

// ============================================================================
// Java Loot Table -> Bedrock `loot_tables/...json` Path Mapping
// ============================================================================

/// Translates a Java loot table resource location (e.g. `"minecraft:chests/buried_treasure"`)
/// into the exact Bedrock Edition loot table path verified against BDS 1.26.71.1.
pub fn map_java_loot_table_to_bedrock(java_loot: &str) -> String {
    let stripped = java_loot.strip_prefix("minecraft:").unwrap_or(java_loot);
    if stripped.starts_with("loot_tables/") && stripped.ends_with(".json") {
        return stripped.to_owned();
    }
    let mapped = match stripped {
        // Explicit naming differences between Java & Bedrock
        "chests/buried_treasure" => "loot_tables/chests/buriedtreasure.json",
        "chests/shipwreck_map" => "loot_tables/chests/shipwreck.json",
        "chests/shipwreck_supply" => "loot_tables/chests/shipwrecksupply.json",
        "chests/shipwreck_treasure" => "loot_tables/chests/shipwrecktreasure.json",
        "chests/jungle_temple_dispenser" => "loot_tables/chests/dispenser_trap.json",
        "chests/village/village_fisher" => "loot_tables/chests/village_two_room_house.json",

        // Archaeology brushable blocks
        "archaeology/desert_pyramid" => "loot_tables/entities/desert_pyramid_brushable_block.json",
        "archaeology/desert_well" => "loot_tables/entities/desert_well_brushable_block.json",
        "archaeology/ocean_ruin_cold" => {
            "loot_tables/entities/cold_ocean_ruins_brushable_block.json"
        }
        "archaeology/ocean_ruin_warm" => {
            "loot_tables/entities/warm_ocean_ruins_brushable_block.json"
        }
        "archaeology/trail_ruins_common" => {
            "loot_tables/entities/trail_ruins_brushable_block_common.json"
        }
        "archaeology/trail_ruins_rare" => {
            "loot_tables/entities/trail_ruins_brushable_block_rare.json"
        }
        _ => {
            return format!("loot_tables/{stripped}.json");
        }
    };
    mapped.to_owned()
}

// ============================================================================
// Java Entity ID -> Bedrock Actor Identifier Mapping
// ============================================================================

pub fn map_java_entity_id_to_bedrock(java_id: &str) -> String {
    let short = java_id.strip_prefix("minecraft:").unwrap_or(java_id);
    let mapped = match short {
        "vindicator" => "minecraft:vindication_illager",
        "evoker" => "minecraft:evocation_illager",
        "villager" => "minecraft:villager_v2",
        "zombie_villager" => "minecraft:zombie_villager_v2",
        "zombified_piglin" => "minecraft:zombie_pigman",
        "snow_golem" => "minecraft:snowman",
        _ => return format!("minecraft:{short}"),
    };
    mapped.to_owned()
}

/// Returns true for Java entity IDs that Bedrock stores as Blocks + BlockEntities
/// (`minecraft:frame` / `minecraft:glow_frame` + `ItemFrame` / `GlowItemFrame`),
/// so they are omitted from Bedrock actor (`digp`/`actorprefix`) records.
#[inline]
pub fn is_java_item_frame_entity(java_id: &str) -> bool {
    matches!(
        java_id.strip_prefix("minecraft:").unwrap_or(java_id),
        "item_frame" | "glow_item_frame"
    )
}

/// Maps a Java item ID (inside an `ItemFrame` or container) to its Bedrock item ID.
pub fn map_java_item_id_to_bedrock(java_item: &str) -> String {
    let short = java_item.strip_prefix("minecraft:").unwrap_or(java_item);
    let mapped = match short {
        "filled_map" => "minecraft:filled_map",
        "map" => "minecraft:empty_map",
        "elytra" => "minecraft:elytra",
        "clock" => "minecraft:clock",
        "compass" => "minecraft:compass",
        "totem_of_undying" => "minecraft:totem_of_undying",
        "nether_star" => "minecraft:nether_star",
        "trident" => "minecraft:trident",
        "crossbow" => "minecraft:crossbow",
        "spyglass" => "minecraft:spyglass",
        _ => {
            if java_item.contains(':') {
                return java_item.to_owned();
            }
            return format!("minecraft:{short}");
        }
    };
    mapped.to_owned()
}

/// Encodes a single Bedrock `ItemFrame` or `GlowItemFrame` BlockEntity (`0x31`) root compound,
/// verified live against `bedrock_server 1.26.71.1`.
pub fn encode_item_frame_be_nbt(
    is_glow: bool,
    pos: [i32; 3],
    item_id: Option<&str>,
    item_rotation_steps: i8,
    drop_chance: f32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(160);
    write_le_tag_header(&mut out, TAG_COMPOUND, "");
    write_le_string(
        &mut out,
        "id",
        if is_glow { "GlowItemFrame" } else { "ItemFrame" },
    );
    write_le_int(&mut out, "x", pos[0]);
    write_le_int(&mut out, "y", pos[1]);
    write_le_int(&mut out, "z", pos[2]);
    write_le_byte(&mut out, "isMovable", 1);
    write_le_float(&mut out, "ItemDropChance", drop_chance.clamp(0.0, 1.0));
    let deg = ((item_rotation_steps.rem_euclid(8)) as f32) * 45.0;
    write_le_float(&mut out, "ItemRotation", deg);
    if let Some(raw_item) = item_id {
        let b_item = map_java_item_id_to_bedrock(raw_item);
        write_le_tag_header(&mut out, TAG_COMPOUND, "Item");
        write_bedrock_item_compound(&b_item, 1, None, &mut out);
    }
    out.push(TAG_END);
    out
}

/// Encodes a single Bedrock Swamp Hut potion `Cauldron` BlockEntity (`0x31`) root compound,
/// verified live against `bedrock_server 1.26.71.1` (`PotionId: Short`, `PotionType: Short`).
pub fn encode_cauldron_be_nbt(pos: [i32; 3], potion_id: i16, potion_type: i16) -> Vec<u8> {
    let mut out = Vec::with_capacity(112);
    write_le_tag_header(&mut out, TAG_COMPOUND, "");
    write_le_string(&mut out, "id", "Cauldron");
    write_le_int(&mut out, "x", pos[0]);
    write_le_int(&mut out, "y", pos[1]);
    write_le_int(&mut out, "z", pos[2]);
    write_le_byte(&mut out, "isMovable", 1);
    write_le_short(&mut out, "PotionId", potion_id);
    write_le_short(&mut out, "PotionType", potion_type);
    write_empty_list(&mut out, "Items", TAG_COMPOUND);
    out.push(TAG_END);
    out
}

// ============================================================================
// Block Entities (`0x31`)
// ============================================================================

fn java_be_id_to_bedrock(raw_id: Option<&str>, block_name: &str) -> Option<&'static str> {
    if let Some(id) = raw_id {
        let short = id.strip_prefix("minecraft:").unwrap_or(id);
        match short {
            "chest" | "trapped_chest" => return Some("Chest"),
            "ender_chest" => return Some("EnderChest"),
            "barrel" => return Some("Barrel"),
            "mob_spawner" | "spawner" => return Some("MobSpawner"),
            "trial_spawner" => return Some("TrialSpawner"),
            "vault" => return Some("Vault"),
            "shulker_box" => return Some("ShulkerBox"),
            "furnace" => return Some("Furnace"),
            "blast_furnace" => return Some("BlastFurnace"),
            "smoker" => return Some("Smoker"),
            "dispenser" => return Some("Dispenser"),
            "dropper" => return Some("Dropper"),
            "hopper" => return Some("Hopper"),
            "brewing_stand" => return Some("BrewingStand"),
            "campfire" | "soul_campfire" => return Some("Campfire"),
            "jukebox" => return Some("Jukebox"),
            "lectern" => return Some("Lectern"),
            "chiseled_bookshelf" => return Some("ChiseledBookshelf"),
            "decorated_pot" => return Some("DecoratedPot"),
            "brushable_block" => return Some("BrushableBlock"),
            "beehive" | "bee_nest" => return Some("Beehive"),
            "sign" => return Some("Sign"),
            "hanging_sign" => return Some("HangingSign"),
            "bed" => return Some("Bed"),
            "banner" => return Some("Banner"),
            "skull" => return Some("Skull"),
            "bell" => return Some("Bell"),
            "beacon" => return Some("Beacon"),
            "enchanting_table" => return Some("EnchantTable"),
            "end_portal" => return Some("EndPortal"),
            "end_gateway" => return Some("EndGateway"),
            "sculk_sensor" => return Some("SculkSensor"),
            "calibrated_sculk_sensor" => return Some("CalibratedSculkSensor"),
            "sculk_shrieker" => return Some("SculkShrieker"),
            "sculk_catalyst" => return Some("SculkCatalyst"),
            "crafter" => return Some("Crafter"),
            "creaking_heart" => return Some("CreakingHeart"),
            "flower_pot" => return Some("FlowerPot"),
            _ => {}
        }
    }

    let bshort = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    match bshort {
        "chest" | "trapped_chest" => Some("Chest"),
        "ender_chest" => Some("EnderChest"),
        "barrel" => Some("Barrel"),
        "spawner" => Some("MobSpawner"),
        "trial_spawner" => Some("TrialSpawner"),
        "vault" => Some("Vault"),
        "furnace" => Some("Furnace"),
        "blast_furnace" => Some("BlastFurnace"),
        "smoker" => Some("Smoker"),
        "dispenser" => Some("Dispenser"),
        "dropper" => Some("Dropper"),
        "hopper" => Some("Hopper"),
        "brewing_stand" => Some("BrewingStand"),
        "campfire" | "soul_campfire" => Some("Campfire"),
        "jukebox" => Some("Jukebox"),
        "lectern" => Some("Lectern"),
        "chiseled_bookshelf" => Some("ChiseledBookshelf"),
        "decorated_pot" => Some("DecoratedPot"),
        "suspicious_sand" | "suspicious_gravel" => Some("BrushableBlock"),
        "beehive" | "bee_nest" => Some("Beehive"),
        "bell" => Some("Bell"),
        "beacon" => Some("Beacon"),
        "enchanting_table" => Some("EnchantTable"),
        "end_portal" => Some("EndPortal"),
        "end_gateway" => Some("EndGateway"),
        "sculk_sensor" => Some("SculkSensor"),
        "calibrated_sculk_sensor" => Some("CalibratedSculkSensor"),
        "sculk_shrieker" => Some("SculkShrieker"),
        "sculk_catalyst" => Some("SculkCatalyst"),
        "crafter" => Some("Crafter"),
        "creaking_heart" => Some("CreakingHeart"),
        _ if bshort.ends_with("_shulker_box") || bshort == "shulker_box" => Some("ShulkerBox"),
        _ if bshort.ends_with("_hanging_sign") => Some("HangingSign"),
        _ if bshort.ends_with("_sign") => Some("Sign"),
        _ if bshort.ends_with("_bed") => Some("Bed"),
        _ if bshort.ends_with("_banner") => Some("Banner"),
        _ if bshort.ends_with("_skull") || bshort.ends_with("_head") => Some("Skull"),
        _ => None,
    }
}

fn color_byte_from_block_name(block_name: &str) -> i8 {
    let short = block_name.strip_prefix("minecraft:").unwrap_or(block_name);
    match short.split('_').next().unwrap_or("red") {
        "white" => 0,
        "orange" => 1,
        "magenta" => 2,
        "light" if short.starts_with("light_blue_") => 3,
        "yellow" => 4,
        "lime" => 5,
        "pink" => 6,
        "gray" => 7,
        "light" if short.starts_with("light_gray_") => 8,
        "cyan" => 9,
        "purple" => 10,
        "blue" => 11,
        "brown" => 12,
        "green" => 13,
        "red" => 14,
        "black" => 15,
        _ => 14,
    }
}

fn get_nbt_str(c: &JavaNbtCompound, key: &str) -> Option<String> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::String(s)) => Some(s.to_string_lossy()),
        _ => None,
    }
}

fn get_nbt_i64(c: &JavaNbtCompound, key: &str) -> Option<i64> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::Long(v)) => Some(*v),
        Some(JavaNbtTag::Int(v)) => Some(i64::from(*v)),
        Some(JavaNbtTag::Short(v)) => Some(i64::from(*v)),
        Some(JavaNbtTag::Byte(v)) => Some(i64::from(*v)),
        _ => None,
    }
}

fn get_nbt_f32_list(c: &JavaNbtCompound, key: &str) -> Option<Vec<f32>> {
    match c.get(&JavaString::from(key)) {
        Some(JavaNbtTag::List(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                match it {
                    JavaNbtTag::Double(bits) => out.push(f64::from_bits(*bits) as f32),
                    JavaNbtTag::Float(bits) => out.push(f32::from_bits(*bits)),
                    _ => return None,
                }
            }
            Some(out)
        }
        _ => None,
    }
}

fn write_empty_list(out: &mut Vec<u8>, name: &str, elem_tag: u8) {
    write_le_tag_header(out, TAG_LIST, name);
    out.push(elem_tag);
    out.extend_from_slice(&0i32.to_le_bytes());
}

fn write_bedrock_item_compound(item_id: &str, count: i8, slot: Option<i8>, out: &mut Vec<u8>) {
    let norm_id = if item_id.contains(':') {
        item_id.to_owned()
    } else {
        format!("minecraft:{item_id}")
    };
    write_le_string(out, "Name", &norm_id);
    write_le_byte(out, "Count", count.max(1));
    write_le_short(out, "Damage", 0);
    if let Some(s) = slot {
        write_le_byte(out, "Slot", s);
    }
    write_le_byte(out, "WasPickedUp", 0);
    out.push(TAG_END);
}

fn write_sign_text_compound(out: &mut Vec<u8>, name: &str, text: &str) {
    write_le_tag_header(out, TAG_COMPOUND, name);
    write_le_string(out, "Text", text);
    write_le_int(out, "SignTextColor", -16_777_216); // opaque black ARGB
    write_le_byte(out, "IgnoreLighting", 0);
    write_le_byte(out, "PersistFormatting", 1);
    write_le_byte(out, "HideGlowOutline", 0);
    out.push(TAG_END);
}

fn extract_sign_side_text(bnbt: &JavaNbtCompound, side_key: &str) -> String {
    let Some(JavaNbtTag::Compound(side)) = bnbt.get(&JavaString::from(side_key)) else {
        return String::new();
    };
    let Some(JavaNbtTag::List(msgs)) = side.get(&JavaString::from("messages")) else {
        return String::new();
    };
    let mut lines = Vec::with_capacity(4);
    for msg in msgs.iter().take(4) {
        match msg {
            JavaNbtTag::String(s) => {
                let raw = s.to_string_lossy();
                let trimmed = raw.trim().trim_matches('"');
                lines.push(trimmed.to_owned());
            }
            JavaNbtTag::Compound(c) => {
                lines.push(get_nbt_str(c, "text").unwrap_or_default());
            }
            _ => lines.push(String::new()),
        }
    }
    lines.join("\n")
}

/// Encodes all chunk block entities in `proto` into Bedrock LevelDB `0x31` format
/// (concatenated Little-Endian root NBT compounds, canonically sorted by `(x, y, z)`).
/// Returns `(encoded_count, loot_container_count)`.
pub fn encode_block_entities_0x31(
    proto: &ProtoChunk,
    reg: &BlockRegistry,
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) -> (u16, u16) {
    encode_block_entities_0x31_with_extras(proto, reg, &[], cx, cz, out)
}

/// Encodes all chunk block entities in `proto` PLUS Bedrock-native extra BlockEntities
/// (`ItemFrame`, `GlowItemFrame`, Swamp Hut `Cauldron`) into Bedrock LevelDB `0x31` format,
/// canonically sorted by `(x, y, z)` for 100% deterministic SHA-256 hashing.
/// Extra BEs take precedence if a coordinate collides with a Java BE.
pub fn encode_block_entities_0x31_with_extras(
    proto: &ProtoChunk,
    reg: &BlockRegistry,
    extra_bes: &[([i32; 3], Vec<u8>, bool)],
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) -> (u16, u16) {
    encode_block_entities_0x31_from_slice_with_extras(
        &proto.block_entities,
        |bx, by, bz| {
            let st_id = proto.terrain.block(bx, by, bz);
            reg.state(st_id).map_or("", |s| s.name.as_str())
        },
        extra_bes,
        cx,
        cz,
        out,
    )
}

pub fn encode_block_entities_0x31_from_slice<'a, F>(
    block_entities: &[([i32; 3], JavaNbtCompound)],
    block_name_at: F,
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) -> (u16, u16)
where
    F: FnMut(i32, i32, i32) -> &'a str,
{
    encode_block_entities_0x31_from_slice_with_extras(block_entities, block_name_at, &[], cx, cz, out)
}

pub fn encode_block_entities_0x31_from_slice_with_extras<'a, F>(
    block_entities: &[([i32; 3], JavaNbtCompound)],
    mut block_name_at: F,
    extra_bes: &[([i32; 3], Vec<u8>, bool)],
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) -> (u16, u16)
where
    F: FnMut(i32, i32, i32) -> &'a str,
{
    out.clear();
    if block_entities.is_empty() && extra_bes.is_empty() {
        return (0, 0);
    }

    // Collect encoded BEs keyed by `(x, y, z)` so extra Bedrock-native BEs cleanly supersede
    // collisions and the final `0x31` blob is strictly sorted by `(x, y, z)`.
    let mut encoded_by_pos: std::collections::BTreeMap<[i32; 3], (Vec<u8>, bool)> =
        std::collections::BTreeMap::new();

    for ([bx, by, bz], bnbt) in block_entities
        .iter()
        .filter(|([bx, _, bz], _)| (bx >> 4) == cx && (bz >> 4) == cz)
    {
        let block_name = block_name_at(*bx, *by, *bz);
        let raw_id = get_nbt_str(bnbt, "id");
        let Some(be_id) = java_be_id_to_bedrock(raw_id.as_deref(), block_name) else {
            continue;
        };

        let loot_table = get_nbt_str(bnbt, "LootTable").or_else(|| get_nbt_str(bnbt, "loot_table"));
        let loot_seed = get_nbt_i64(bnbt, "LootTableSeed")
            .or_else(|| get_nbt_i64(bnbt, "loot_table_seed"))
            .unwrap_or(0);
        let has_items = matches!(
            bnbt.get(&JavaString::from("Items")),
            Some(JavaNbtTag::List(v)) if !v.is_empty()
        );
        let is_loot = loot_table.is_some() || has_items;

        let mut single = Vec::with_capacity(128);
        write_le_tag_header(&mut single, TAG_COMPOUND, "");
        write_le_string(&mut single, "id", be_id);
        write_le_int(&mut single, "x", *bx);
        write_le_int(&mut single, "y", *by);
        write_le_int(&mut single, "z", *bz);
        write_le_byte(&mut single, "isMovable", 1);

        match be_id {
            "Chest" | "Barrel" | "Dispenser" | "Dropper" | "Hopper" | "ShulkerBox" => {
                write_le_byte(&mut single, "Findable", 0);
                if let Some(lt) = loot_table {
                    let b_lt = map_java_loot_table_to_bedrock(&lt);
                    write_le_string(&mut single, "LootTable", &b_lt);
                    write_le_int(&mut single, "LootTableSeed", (loot_seed & 0xFFFF_FFFF) as i32);
                } else if let Some(JavaNbtTag::List(items)) = bnbt.get(&JavaString::from("Items"))
                {
                    let mut parsed_items: Vec<(String, i8, i8)> = Vec::new();
                    for item in items.iter().take(54) {
                        if let JavaNbtTag::Compound(ic) = item {
                            if let Some(iid) = get_nbt_str(ic, "id") {
                                let cnt = get_nbt_i64(ic, "count")
                                    .or_else(|| get_nbt_i64(ic, "Count"))
                                    .unwrap_or(1)
                                    .clamp(1, 64) as i8;
                                let slot = get_nbt_i64(ic, "Slot").unwrap_or(0).clamp(0, 53) as i8;
                                parsed_items.push((iid, cnt, slot));
                            }
                        }
                    }
                    if parsed_items.is_empty() {
                        write_empty_list(&mut single, "Items", TAG_COMPOUND);
                    } else {
                        write_le_tag_header(&mut single, TAG_LIST, "Items");
                        single.push(TAG_COMPOUND);
                        single.extend_from_slice(&(parsed_items.len() as i32).to_le_bytes());
                        for (iid, cnt, slot) in &parsed_items {
                            write_bedrock_item_compound(iid, *cnt, Some(*slot), &mut single);
                        }
                    }
                } else {
                    write_empty_list(&mut single, "Items", TAG_COMPOUND);
                }
            }
            "MobSpawner" => {
                // Extract Java `SpawnData.entity.id` (1.18+) or legacy `SpawnData.id`
                let raw_mob = bnbt
                    .get(&JavaString::from("SpawnData"))
                    .and_then(|t| match t {
                        JavaNbtTag::Compound(sd) => sd
                            .get(&JavaString::from("entity"))
                            .and_then(|e| match e {
                                JavaNbtTag::Compound(ec) => get_nbt_str(ec, "id"),
                                _ => None,
                            })
                            .or_else(|| get_nbt_str(sd, "id")),
                        _ => None,
                    })
                    .unwrap_or_else(|| "minecraft:pig".to_owned());
                let b_mob = map_java_entity_id_to_bedrock(&raw_mob);
                write_le_string(&mut single, "EntityIdentifier", &b_mob);
                write_le_short(&mut single, "Delay", get_nbt_i64(bnbt, "Delay").unwrap_or(20) as i16);
                write_le_short(
                    &mut single,
                    "MinSpawnDelay",
                    get_nbt_i64(bnbt, "MinSpawnDelay").unwrap_or(200) as i16,
                );
                write_le_short(
                    &mut single,
                    "MaxSpawnDelay",
                    get_nbt_i64(bnbt, "MaxSpawnDelay").unwrap_or(800) as i16,
                );
                write_le_short(
                    &mut single,
                    "SpawnCount",
                    get_nbt_i64(bnbt, "SpawnCount").unwrap_or(4) as i16,
                );
                write_le_short(
                    &mut single,
                    "MaxNearbyEntities",
                    get_nbt_i64(bnbt, "MaxNearbyEntities").unwrap_or(6) as i16,
                );
                write_le_short(
                    &mut single,
                    "RequiredPlayerRange",
                    get_nbt_i64(bnbt, "RequiredPlayerRange").unwrap_or(16) as i16,
                );
                write_le_short(
                    &mut single,
                    "SpawnRange",
                    get_nbt_i64(bnbt, "SpawnRange").unwrap_or(4) as i16,
                );
                write_le_float(&mut single, "DisplayEntityScale", 1.0);
                write_le_float(&mut single, "DisplayEntityWidth", 0.8);
                write_le_float(&mut single, "DisplayEntityHeight", 1.8);
            }
            "Sign" | "HangingSign" => {
                let front = extract_sign_side_text(bnbt, "front_text");
                let back = extract_sign_side_text(bnbt, "back_text");
                write_sign_text_compound(&mut single, "FrontText", &front);
                write_sign_text_compound(&mut single, "BackText", &back);
                write_le_byte(&mut single, "IsWaxed", 0);
            }
            "Bed" => {
                write_le_byte(&mut single, "color", color_byte_from_block_name(block_name));
            }
            "Banner" => {
                // Bedrock banner Base color is inverted dye index (`15 - color`)
                let base_col = (15 - color_byte_from_block_name(block_name)).clamp(0, 15) as i32;
                write_le_int(&mut single, "Base", base_col);
                write_le_int(&mut single, "Type", 0);
            }
            "BrushableBlock" => {
                let btype = if block_name.contains("gravel") {
                    "minecraft:suspicious_gravel"
                } else {
                    "minecraft:suspicious_sand"
                };
                write_le_string(&mut single, "type", btype);
                write_le_byte(&mut single, "brush_count", 0);
                write_le_byte(&mut single, "brush_direction", 6);
                if let Some(lt) = loot_table {
                    let b_lt = map_java_loot_table_to_bedrock(&lt);
                    write_le_string(&mut single, "LootTable", &b_lt);
                    write_le_int(&mut single, "LootTableSeed", (loot_seed & 0xFFFF_FFFF) as i32);
                }
            }
            "DecoratedPot" => {
                if let Some(lt) = loot_table {
                    let b_lt = map_java_loot_table_to_bedrock(&lt);
                    write_le_string(&mut single, "LootTable", &b_lt);
                    write_le_int(&mut single, "LootTableSeed", (loot_seed & 0xFFFF_FFFF) as i32);
                }
            }
            "Furnace" | "BlastFurnace" | "Smoker" => {
                write_le_short(&mut single, "BurnTime", 0);
                write_le_short(&mut single, "CookTime", 0);
                write_le_short(&mut single, "BurnDuration", 0);
                write_empty_list(&mut single, "Items", TAG_COMPOUND);
            }
            "BrewingStand" => {
                write_le_short(&mut single, "CookTime", 0);
                write_le_short(&mut single, "FuelAmount", 0);
                write_le_short(&mut single, "FuelTotal", 0);
                write_empty_list(&mut single, "Items", TAG_COMPOUND);
            }
            "Lectern" => {
                write_le_byte(&mut single, "hasBook", 0);
                write_le_int(&mut single, "page", 0);
            }
            _ => {}
        }

        single.push(TAG_END);
        encoded_by_pos.insert([*bx, *by, *bz], (single, is_loot));
    }

    // Merge Bedrock-native extra BEs (ItemFrame, GlowItemFrame, Swamp Hut Cauldron)
    for (pos, nbt_bytes, is_loot) in extra_bes {
        if (pos[0] >> 4) == cx && (pos[2] >> 4) == cz && !nbt_bytes.is_empty() {
            encoded_by_pos.insert(*pos, (nbt_bytes.clone(), *is_loot));
        }
    }

    let mut count = 0u16;
    let mut loot_containers = 0u16;
    for (_, (bytes, is_loot)) in encoded_by_pos.into_iter().take(256) {
        out.extend_from_slice(&bytes);
        count = count.saturating_add(1);
        if is_loot {
            loot_containers = loot_containers.saturating_add(1);
        }
    }

    (count, loot_containers)
}

// ============================================================================
// Structure Entities (`digp` / `actorprefix`)
// ============================================================================

/// Deterministic positive 64-bit Bedrock `UniqueID` from `(seed, dim, cx, cz, idx)`.
fn deterministic_actor_uid(seed: i64, dim: u8, cx: i32, cz: i32, idx: u16) -> i64 {
    let mut h = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= (u64::from(dim) << 56) ^ ((cx as u32 as u64) << 28) ^ (cz as u32 as u64);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= u64::from(idx).wrapping_add(1).wrapping_mul(0x94D0_49BB_1331_11EB);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    // Keep strictly positive non-zero i64
    let signed = (h & 0x7FFF_FFFF_FFFF_FFFF) as i64;
    if signed == 0 { 1 } else { signed }
}

fn cat_variant_str_to_bedrock_int(v: &str) -> i32 {
    match v.strip_prefix("minecraft:").unwrap_or(v) {
        "white" => 0,
        "black" => 1,
        "red" => 2,
        "siamese" => 3,
        "british_shorthair" => 4,
        "calico" => 5,
        "persian" => 6,
        "ragdoll" => 7,
        "tabby" => 8,
        "all_black" => 9,
        "jellie" => 10,
        _ => 8,
    }
}

fn villager_biome_to_mark_variant(v: &str) -> i32 {
    match v.strip_prefix("minecraft:").unwrap_or(v) {
        "plains" => 0,
        "desert" => 1,
        "jungle" => 2,
        "savanna" => 3,
        "snow" => 4,
        "swamp" => 5,
        "taiga" => 6,
        _ => 0,
    }
}

fn extract_equipment_slot(ent: &JavaNbtCompound, slot: &str) -> Option<String> {
    // 1.21.5+ `equipment` compound
    if let Some(JavaNbtTag::Compound(eq)) = ent.get(&JavaString::from("equipment")) {
        if let Some(JavaNbtTag::Compound(item)) = eq.get(&JavaString::from(slot)) {
            if let Some(id) = get_nbt_str(item, "id") {
                return Some(id);
            }
        }
    }
    // Legacy `HandItems` / `ArmorItems`
    let (list_key, idx) = match slot {
        "mainhand" => ("HandItems", 0usize),
        "offhand" => ("HandItems", 1),
        "feet" => ("ArmorItems", 0),
        "legs" => ("ArmorItems", 1),
        "chest" => ("ArmorItems", 2),
        "head" => ("ArmorItems", 3),
        _ => return None,
    };
    if let Some(JavaNbtTag::List(list)) = ent.get(&JavaString::from(list_key)) {
        if let Some(JavaNbtTag::Compound(item)) = list.get(idx) {
            return get_nbt_str(item, "id");
        }
    }
    None
}

fn write_float_list(out: &mut Vec<u8>, name: &str, vals: &[f32]) {
    write_le_tag_header(out, TAG_LIST, name);
    out.push(TAG_FLOAT);
    out.extend_from_slice(&(vals.len() as i32).to_le_bytes());
    for &v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn write_string_list(out: &mut Vec<u8>, name: &str, vals: &[&str]) {
    write_le_tag_header(out, TAG_LIST, name);
    out.push(TAG_STRING);
    out.extend_from_slice(&(vals.len() as i32).to_le_bytes());
    for &s in vals {
        write_le_str(out, s);
    }
}

/// Deterministic Bedrock-native passive/ambient mob spawned during `MCPB` chunk generation
/// (because BDS skips `WorldGenerator` when loading Virtual LevelDB chunks).
#[derive(Clone, Debug)]
pub struct BedrockSpawnMob {
    pub identifier: &'static str,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub is_baby: bool,
    pub color: Option<i8>,
    pub variant: Option<i32>,
    pub mark_variant: Option<i32>,
    pub climate_variant: Option<&'static str>,
}

/// Authentic BDS 1.26.71.1 `definitions` component groups (verified live from BDS LevelDB WAL).
fn default_bedrock_definitions(b_id: &str, is_baby: bool) -> Vec<&'static str> {
    match b_id {
        "minecraft:sheep" => vec![
            "+minecraft:sheep",
            if is_baby { "+minecraft:sheep_baby" } else { "+minecraft:sheep_adult" },
            "+minecraft:sheep_dyeable",
            "+minecraft:rideable_wooly",
            "+minecraft:loot_wooly",
        ],
        "minecraft:cow" => vec![
            "+minecraft:cow",
            if is_baby { "+minecraft:cow_baby" } else { "+minecraft:cow_adult" },
        ],
        "minecraft:pig" => vec![
            "+minecraft:pig",
            if is_baby { "+minecraft:pig_baby" } else { "+minecraft:pig_adult" },
        ],
        "minecraft:chicken" => vec![
            "+minecraft:chicken",
            if is_baby { "+minecraft:chicken_baby" } else { "+minecraft:chicken_adult" },
        ],
        "minecraft:wolf" => vec![
            "+minecraft:wolf",
            if is_baby { "+minecraft:wolf_baby" } else { "+minecraft:wolf_adult" },
            "+minecraft:wolf_wild",
            "+minecraft:wolf_leashable",
        ],
        "minecraft:fox" => vec![
            "+minecraft:fox",
            if is_baby { "+minecraft:fox_baby" } else { "+minecraft:fox_adult" },
        ],
        "minecraft:rabbit" => vec![
            "+minecraft:rabbit",
            if is_baby { "+minecraft:baby" } else { "+minecraft:adult" },
        ],
        "minecraft:horse" => vec![
            "+minecraft:horse",
            if is_baby { "+minecraft:horse_baby" } else { "+minecraft:horse_adult" },
            "+minecraft:horse_wild",
        ],
        "minecraft:donkey" => vec![
            "+minecraft:donkey",
            if is_baby { "+minecraft:donkey_baby" } else { "+minecraft:donkey_adult" },
            "+minecraft:donkey_wild",
        ],
        "minecraft:goat" => vec![
            "+minecraft:goat",
            if is_baby { "+minecraft:goat_baby" } else { "+minecraft:goat_adult" },
        ],
        "minecraft:llama" => vec![
            "+minecraft:llama",
            if is_baby { "+minecraft:llama_baby" } else { "+minecraft:llama_adult" },
            "+minecraft:llama_wild",
        ],
        "minecraft:polar_bear" => vec![
            "+minecraft:polar_bear",
            if is_baby { "+minecraft:baby" } else { "+minecraft:adult" },
        ],
        "minecraft:panda" => vec![
            "+minecraft:panda",
            if is_baby { "+minecraft:panda_baby" } else { "+minecraft:panda_adult" },
        ],
        "minecraft:ocelot" => vec![
            "+minecraft:ocelot",
            if is_baby { "+minecraft:ocelot_baby" } else { "+minecraft:ocelot_adult" },
            "+minecraft:ocelot_wild",
        ],
        "minecraft:parrot" => vec!["+minecraft:parrot", "+minecraft:parrot_wild"],
        "minecraft:camel" => vec![
            "+minecraft:camel",
            if is_baby { "+minecraft:camel_baby" } else { "+minecraft:camel_adult" },
        ],
        "minecraft:armadillo" => vec![
            "+minecraft:armadillo",
            if is_baby { "+minecraft:armadillo_baby" } else { "+minecraft:armadillo_adult" },
        ],
        "minecraft:frog" => vec!["+minecraft:frog"],
        "minecraft:turtle" => vec![
            "+minecraft:turtle",
            if is_baby { "+minecraft:baby" } else { "+minecraft:adult" },
        ],
        "minecraft:mooshroom" => vec![
            "+minecraft:mooshroom",
            if is_baby { "+minecraft:cow_baby" } else { "+minecraft:cow_adult" },
        ],
        "minecraft:strider" => vec![
            "+minecraft:strider",
            if is_baby { "+minecraft:strider_baby" } else { "+minecraft:strider_adult" },
        ],
        "minecraft:villager_v2" => vec![
            "+minecraft:villager_v2",
            if is_baby { "+minecraft:baby" } else { "+minecraft:adult" },
        ],
        "minecraft:witch" => vec!["+minecraft:witch"],
        "minecraft:cat" => vec![
            "+minecraft:cat",
            if is_baby { "+minecraft:cat_baby" } else { "+minecraft:cat_adult" },
            "+minecraft:cat_wild",
        ],
        "minecraft:iron_golem" => vec!["+minecraft:iron_golem"],
        "minecraft:shulker" => vec!["+minecraft:shulker", "+minecraft:shulker_undyed"],
        "minecraft:vindication_illager" => vec!["+minecraft:vindication_illager"],
        "minecraft:evocation_illager" => vec!["+minecraft:evocation_illager"],
        "minecraft:piglin" => vec!["+minecraft:piglin"],
        "minecraft:piglin_brute" => vec!["+minecraft:piglin_brute"],
        "minecraft:allay" => vec!["+minecraft:allay"],
        _ => Vec::new(),
    }
}

fn sheep_color_definition(color: i8) -> &'static str {
    match color {
        0 => "+minecraft:sheep_white",
        6 => "+minecraft:sheep_pink",
        7 => "+minecraft:sheep_gray",
        8 => "+minecraft:sheep_silver",
        12 => "+minecraft:sheep_brown",
        15 => "+minecraft:sheep_black",
        _ => "+minecraft:sheep_white",
    }
}

/// Translates all finalized structure entities in `proto` into `(actor_uid, bedrock_le_nbt)` pairs,
/// canonically sorted by `(identifier, x, y, z)` for 100% deterministic hashing.
pub fn encode_bedrock_entities(
    proto: &ProtoChunk,
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
) -> Vec<(i64, Vec<u8>)> {
    encode_bedrock_entities_from_slice_with_extras(&proto.entities, &[], seed, dim, cx, cz)
}

/// Translates finalized Java structure entities PLUS deterministic Bedrock-native passive biome
/// mobs into `(actor_uid, bedrock_le_nbt)` pairs, canonically sorted by `(identifier, x, y, z)`.
pub fn encode_bedrock_entities_with_extras(
    proto: &ProtoChunk,
    extra_mobs: &[BedrockSpawnMob],
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
) -> Vec<(i64, Vec<u8>)> {
    encode_bedrock_entities_from_slice_with_extras(&proto.entities, extra_mobs, seed, dim, cx, cz)
}

pub fn encode_bedrock_entities_from_slice(
    entities: &[JavaNbtCompound],
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
) -> Vec<(i64, Vec<u8>)> {
    encode_bedrock_entities_from_slice_with_extras(entities, &[], seed, dim, cx, cz)
}

enum PreparedActor<'a> {
    JavaStructure(&'a JavaNbtCompound),
    BedrockPassive(&'a BedrockSpawnMob),
}

pub fn encode_bedrock_entities_from_slice_with_extras(
    entities: &[JavaNbtCompound],
    extra_mobs: &[BedrockSpawnMob],
    seed: i64,
    dim: u8,
    cx: i32,
    cz: i32,
) -> Vec<(i64, Vec<u8>)> {
    if entities.is_empty() && extra_mobs.is_empty() {
        return Vec::new();
    }

    let mut prepared: Vec<(String, [f32; 3], [f32; 2], PreparedActor<'_>)> =
        Vec::with_capacity(entities.len().min(128) + extra_mobs.len().min(32));

    for ent in entities.iter().take(128) {
        let Some(raw_id) = get_nbt_str(ent, "id") else {
            continue;
        };
        // Java item_frame / glow_item_frame entities are converted into real Bedrock
        // `minecraft:frame` / `minecraft:glow_frame` blocks + `ItemFrame` / `GlowItemFrame` BEs!
        if is_java_item_frame_entity(&raw_id) {
            continue;
        }
        let b_id = map_java_entity_id_to_bedrock(&raw_id);
        let pos_vec = get_nbt_f32_list(ent, "Pos").unwrap_or_else(|| {
            vec![(cx * 16 + 8) as f32, 64.0, (cz * 16 + 8) as f32]
        });
        if pos_vec.len() < 3 {
            continue;
        }
        let pos = [pos_vec[0], pos_vec[1], pos_vec[2]];
        let rot_vec = get_nbt_f32_list(ent, "Rotation").unwrap_or_else(|| vec![0.0, 0.0]);
        let rot = [
            rot_vec.first().copied().unwrap_or(0.0),
            rot_vec.get(1).copied().unwrap_or(0.0),
        ];
        prepared.push((b_id, pos, rot, PreparedActor::JavaStructure(ent)));
    }

    for mob in extra_mobs.iter().take(32) {
        prepared.push((
            mob.identifier.to_owned(),
            mob.pos,
            [mob.yaw, 0.0],
            PreparedActor::BedrockPassive(mob),
        ));
    }

    // Canonical deterministic ordering
    prepared.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1[0].to_bits().cmp(&b.1[0].to_bits()))
            .then_with(|| a.1[1].to_bits().cmp(&b.1[1].to_bits()))
            .then_with(|| a.1[2].to_bits().cmp(&b.1[2].to_bits()))
    });

    let mut result = Vec::with_capacity(prepared.len());
    for (idx, (b_id, pos, rot, src)) in prepared.into_iter().enumerate() {
        let uid = deterministic_actor_uid(seed, dim, cx, cz, idx as u16);
        let mut nbt = Vec::with_capacity(288);
        write_le_tag_header(&mut nbt, TAG_COMPOUND, "");
        write_le_string(&mut nbt, "identifier", &b_id);
        write_le_long(&mut nbt, "UniqueID", uid);
        write_float_list(&mut nbt, "Pos", &pos);
        write_float_list(&mut nbt, "Rotation", &rot);
        write_float_list(&mut nbt, "Motion", &[0.0, 0.0, 0.0]);
        write_le_byte(&mut nbt, "Persistent", 1);
        write_le_byte(&mut nbt, "OnGround", 1);
        write_le_byte(&mut nbt, "Invulnerable", 0);
        write_le_byte(&mut nbt, "Sitting", 0);
        write_le_short(&mut nbt, "Air", 300);
        write_le_short(&mut nbt, "Fire", 0);
        write_le_long(&mut nbt, "LeasherID", -1);
        write_le_long(&mut nbt, "OwnerNew", -1);
        write_le_long(&mut nbt, "TargetID", -1);

        match src {
            PreparedActor::JavaStructure(ent) => {
                let is_baby =
                    matches!(ent.get(&JavaString::from("IsBaby")), Some(JavaNbtTag::Byte(1)));
                if is_baby {
                    write_le_byte(&mut nbt, "IsBaby", 1);
                    write_le_int(&mut nbt, "Age", -24000);
                }
                let mut defs = default_bedrock_definitions(&b_id, is_baby);
                if let Some(JavaNbtTag::Byte(c)) = ent.get(&JavaString::from("Color")) {
                    write_le_byte(&mut nbt, "Color", *c);
                    if b_id == "minecraft:sheep" {
                        defs.push(sheep_color_definition(*c));
                    }
                }
                if !defs.is_empty() {
                    write_string_list(&mut nbt, "definitions", &defs);
                }
                if let Some(JavaNbtTag::Int(v)) = ent.get(&JavaString::from("Variant")) {
                    write_le_int(&mut nbt, "Variant", *v);
                } else if let Some(vstr) = get_nbt_str(ent, "variant") {
                    if b_id == "minecraft:cat" {
                        write_le_int(&mut nbt, "Variant", cat_variant_str_to_bedrock_int(&vstr));
                    }
                }
                if let Some(JavaNbtTag::Compound(vd)) = ent.get(&JavaString::from("VillagerData")) {
                    if let Some(vtype) = get_nbt_str(vd, "type") {
                        write_le_int(&mut nbt, "MarkVariant", villager_biome_to_mark_variant(&vtype));
                    }
                }

                // Mainhand / Offhand / Armor equipment
                if let Some(mh) = extract_equipment_slot(ent, "mainhand") {
                    write_le_tag_header(&mut nbt, TAG_LIST, "Mainhand");
                    nbt.push(TAG_COMPOUND);
                    nbt.extend_from_slice(&1i32.to_le_bytes());
                    write_bedrock_item_compound(&mh, 1, None, &mut nbt);
                }
                if let Some(oh) = extract_equipment_slot(ent, "offhand") {
                    write_le_tag_header(&mut nbt, TAG_LIST, "Offhand");
                    nbt.push(TAG_COMPOUND);
                    nbt.extend_from_slice(&1i32.to_le_bytes());
                    write_bedrock_item_compound(&oh, 1, None, &mut nbt);
                }
                let armor_slots = [
                    extract_equipment_slot(ent, "head"),
                    extract_equipment_slot(ent, "chest"),
                    extract_equipment_slot(ent, "legs"),
                    extract_equipment_slot(ent, "feet"),
                ];
                if armor_slots.iter().any(|s| s.is_some()) {
                    write_le_tag_header(&mut nbt, TAG_LIST, "Armor");
                    nbt.push(TAG_COMPOUND);
                    nbt.extend_from_slice(&4i32.to_le_bytes());
                    for slot_opt in &armor_slots {
                        if let Some(aid) = slot_opt {
                            write_bedrock_item_compound(aid, 1, None, &mut nbt);
                        } else {
                            write_le_string(&mut nbt, "Name", "");
                            write_le_byte(&mut nbt, "Count", 0);
                            write_le_short(&mut nbt, "Damage", 0);
                            nbt.push(TAG_END);
                        }
                    }
                }
            }
            PreparedActor::BedrockPassive(mob) => {
                if mob.is_baby {
                    write_le_byte(&mut nbt, "IsBaby", 1);
                    write_le_int(&mut nbt, "Age", -24000);
                }
                let mut defs = default_bedrock_definitions(mob.identifier, mob.is_baby);
                if let Some(c) = mob.color {
                    write_le_byte(&mut nbt, "Color", c);
                    if mob.identifier == "minecraft:sheep" {
                        write_le_byte(&mut nbt, "Sheared", 0);
                        defs.push(sheep_color_definition(c));
                    }
                }
                if let Some(v) = mob.variant {
                    write_le_int(&mut nbt, "Variant", v);
                }
                if let Some(mv) = mob.mark_variant {
                    write_le_int(&mut nbt, "MarkVariant", mv);
                }
                if !defs.is_empty() {
                    write_string_list(&mut nbt, "definitions", &defs);
                }
                if let Some(climate) = mob.climate_variant {
                    write_le_tag_header(&mut nbt, TAG_COMPOUND, "properties");
                    write_le_string(&mut nbt, "minecraft:climate_variant", climate);
                    nbt.push(TAG_END);
                }
            }
        }

        nbt.push(TAG_END);
        result.push((uid, nbt));
    }

    result
}

// ============================================================================
// HardcodedSpawnAreas (`0x39`)
// ============================================================================

/// Bedrock HardcodedSpawnArea (`0x39`) structure type constants.
pub const HSA_NETHER_FORTRESS: u8 = 1;
pub const HSA_SWAMP_HUT: u8 = 2;
pub const HSA_OCEAN_MONUMENT: u8 = 3;
pub const HSA_PILLAGER_OUTPOST: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HardcodedSpawnArea {
    pub min: [i32; 3],
    pub max: [i32; 3],
    pub area_type: u8,
}

pub fn structure_name_to_hsa_type(name: &str) -> Option<u8> {
    match name.strip_prefix("minecraft:").unwrap_or(name) {
        "fortress" => Some(HSA_NETHER_FORTRESS),
        "swamp_hut" => Some(HSA_SWAMP_HUT),
        "monument" => Some(HSA_OCEAN_MONUMENT),
        "pillager_outpost" => Some(HSA_PILLAGER_OUTPOST),
        _ => None,
    }
}

/// Extracts Bedrock `HardcodedSpawnAreas` (`0x39`) bounding boxes overlapping chunk `(cx, cz)`
/// from `horizon-world`'s `StructureStart`s and serializes them into exact LevelDB `0x39` bytes:
/// `[count: i32 LE]` followed by `count` × 25-byte entries (`6 * i32 LE` + `area_type: u8`).
pub fn encode_hardcoded_spawn_areas_0x39(
    starts: &[Arc<StructureStart>],
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) -> usize {
    out.clear();
    let c_min_x = cx * 16;
    let c_max_x = c_min_x + 15;
    let c_min_z = cz * 16;
    let c_max_z = c_min_z + 15;

    let mut areas: Vec<HardcodedSpawnArea> = Vec::new();
    for s in starts {
        let Some(area_type) = structure_name_to_hsa_type(&s.name) else {
            continue;
        };
        if s.pieces.is_empty() {
            let bb = &s.bounding_box;
            if bb.min[0] <= bb.max[0]
                && bb.max[0] >= c_min_x
                && bb.min[0] <= c_max_x
                && bb.max[2] >= c_min_z
                && bb.min[2] <= c_max_z
            {
                areas.push(HardcodedSpawnArea {
                    min: bb.min,
                    max: bb.max,
                    area_type,
                });
            }
        } else {
            // For Fortress / Monument / Swamp Hut / Pillager Outpost, include overlapping piece
            // boxes (or whole structure box for Swamp Hut / Monument / Outpost).
            if area_type == HSA_NETHER_FORTRESS {
                for p in &s.pieces {
                    let pb = p.bounding_box();
                    if pb.max[0] >= c_min_x
                        && pb.min[0] <= c_max_x
                        && pb.max[2] >= c_min_z
                        && pb.min[2] <= c_max_z
                    {
                        areas.push(HardcodedSpawnArea {
                            min: pb.min,
                            max: pb.max,
                            area_type,
                        });
                    }
                }
            } else {
                let mut umin = [i32::MAX; 3];
                let mut umax = [i32::MIN; 3];
                for p in &s.pieces {
                    let pb = p.bounding_box();
                    for k in 0..3 {
                        if pb.min[k] < umin[k] { umin[k] = pb.min[k]; }
                        if pb.max[k] > umax[k] { umax[k] = pb.max[k]; }
                    }
                }
                if umin[0] <= umax[0]
                    && umax[0] >= c_min_x
                    && umin[0] <= c_max_x
                    && umax[2] >= c_min_z
                    && umin[2] <= c_max_z
                {
                    areas.push(HardcodedSpawnArea {
                        min: umin,
                        max: umax,
                        area_type,
                    });
                }
            }
        }
    }

    if areas.is_empty() {
        return 0;
    }

    areas.sort_unstable();
    areas.dedup();
    encode_hsa_slice(&areas, out);
    areas.len()
}

/// Serializes a slice of `HardcodedSpawnArea`s into LevelDB `0x39` bytes.
pub fn encode_hsa_slice(areas: &[HardcodedSpawnArea], out: &mut Vec<u8>) {
    out.clear();
    if areas.is_empty() {
        return;
    }
    out.reserve(4 + areas.len() * 25);
    out.extend_from_slice(&(areas.len() as i32).to_le_bytes());
    for a in areas {
        for v in [a.min[0], a.min[1], a.min[2], a.max[0], a.max[1], a.max[2]] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(a.area_type);
    }
}
