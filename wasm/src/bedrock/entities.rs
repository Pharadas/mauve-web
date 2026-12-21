//! Bedrock LevelDB `BlockEntity` (`0x31`), structure `Entities` (`digp` / `actorprefix`),
//! and `HardcodedSpawnAreas` (`0x39`) encoders.
//!
//! All loot table paths and Bedrock actor identifiers are verified directly against
//! `bedrock-server-1.26.71.1/behavior_packs/vanilla*/`.

use crate::bedrock::blocks::{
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
        // Verified live in BDS 1.26.71.1 LevelDB WAL: `vindicator` and `snow_golem` are the
        // canonical actor identifiers (legacy `vindication_illager` / `snowman` are dropped on load).
        "vindicator" | "vindication_illager" => "minecraft:vindicator",
        "evoker" => "minecraft:evocation_illager",
        "villager" => "minecraft:villager_v2",
        "zombie_villager" => "minecraft:zombie_villager_v2",
        "zombified_piglin" => "minecraft:zombie_pigman",
        "snow_golem" | "snowman" => "minecraft:snow_golem",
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
        if is_glow {
            "GlowItemFrame"
        } else {
            "ItemFrame"
        },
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
    encode_block_entities_0x31_from_slice_with_extras(
        block_entities,
        block_name_at,
        &[],
        cx,
        cz,
        out,
    )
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
                    write_le_int(
                        &mut single,
                        "LootTableSeed",
                        (loot_seed & 0xFFFF_FFFF) as i32,
                    );
                } else if let Some(JavaNbtTag::List(items)) = bnbt.get(&JavaString::from("Items")) {
                    let mut parsed_items: Vec<(String, i8, i8)> = Vec::new();
                    for item in items.iter().take(54) {
                        if let JavaNbtTag::Compound(ic) = item
                            && let Some(iid) = get_nbt_str(ic, "id")
                        {
                            let cnt = get_nbt_i64(ic, "count")
                                .or_else(|| get_nbt_i64(ic, "Count"))
                                .unwrap_or(1)
                                .clamp(1, 64) as i8;
                            let slot = get_nbt_i64(ic, "Slot").unwrap_or(0).clamp(0, 53) as i8;
                            parsed_items.push((iid, cnt, slot));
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
                write_le_short(
                    &mut single,
                    "Delay",
                    get_nbt_i64(bnbt, "Delay").unwrap_or(20) as i16,
                );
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
                    write_le_int(
                        &mut single,
                        "LootTableSeed",
                        (loot_seed & 0xFFFF_FFFF) as i32,
                    );
                }
            }
            "DecoratedPot" => {
                if let Some(lt) = loot_table {
                    let b_lt = map_java_loot_table_to_bedrock(&lt);
                    write_le_string(&mut single, "LootTable", &b_lt);
                    write_le_int(
                        &mut single,
                        "LootTableSeed",
                        (loot_seed & 0xFFFF_FFFF) as i32,
                    );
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
    h ^= ((cx as u32 as u64) << 32) | (cz as u32 as u64);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= (u64::from(dim) << 48)
        ^ u64::from(idx)
            .wrapping_add(1)
            .wrapping_mul(0x94D0_49BB_1331_11EB);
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
    if let Some(JavaNbtTag::Compound(eq)) = ent.get(&JavaString::from("equipment"))
        && let Some(JavaNbtTag::Compound(item)) = eq.get(&JavaString::from(slot))
        && let Some(id) = get_nbt_str(item, "id")
    {
        return Some(id);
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
    if let Some(JavaNbtTag::List(list)) = ent.get(&JavaString::from(list_key))
        && let Some(JavaNbtTag::Compound(item)) = list.get(idx)
    {
        return get_nbt_str(item, "id");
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

/// Authentic BDS 1.26.71.1 actor attribute entry (`Attributes` list compound).
///
/// BDS skips `minecraft:entity_spawned` when loading actors from LevelDB (`actorprefix`).
/// Without explicit `Attributes`, BDS falls back to `SharedAttributes::MOVEMENT_SPEED = 0.70`
/// (2.8x-7.8x faster than vanilla -> waypoint overshoot + 30 deg/tick yaw clamp -> backwards
/// sliding) and `FLT_MAX` max health on range-defined mobs like horses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BedrockAttribute {
    pub name: &'static str,
    pub base: f32,
    pub min: f32,
    pub max: f32,
}

#[inline]
fn attr_health(hp: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:health",
        base: hp,
        min: 0.0,
        max: hp,
    }
}

#[inline]
fn attr_movement(spd: f32) -> BedrockAttribute {
    let max = if spd == 0.0 { 0.0 } else { f32::MAX };
    BedrockAttribute {
        name: "minecraft:movement",
        base: spd,
        min: 0.0,
        max,
    }
}

#[inline]
fn attr_follow_range(base: f32, max: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:follow_range",
        base,
        min: 0.0,
        max,
    }
}

#[inline]
fn attr_attack_damage(base: f32, min: f32, max: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:attack_damage",
        base,
        min,
        max,
    }
}

#[inline]
fn attr_jump_strength(base: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:horse.jump_strength",
        base,
        min: 0.0,
        max: f32::MAX,
    }
}

#[inline]
fn attr_knockback_resistance(base: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:knockback_resistance",
        base,
        min: -2.0,
        max: 1.0,
    }
}

#[inline]
fn attr_underwater_movement(base: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:underwater_movement",
        base,
        min: 0.0,
        max: f32::MAX,
    }
}

#[inline]
fn attr_lava_movement(base: f32) -> BedrockAttribute {
    BedrockAttribute {
        name: "minecraft:lava_movement",
        base,
        min: 0.0,
        max: f32::MAX,
    }
}

/// SplitMix64 helper for deterministic per-entity stat rolls (horse speed/jump/health).
#[inline]
fn stat_hash(uid: i64, salt: u64) -> u64 {
    let mut z = (uid as u64).wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn stat_unit_f32(uid: i64, salt: u64) -> f32 {
    ((stat_hash(uid, salt) >> 40) as f32) / 16_777_216.0
}

/// Vanilla equine/llama randomized max health in `[15, 30]` (mean `22.5`).
#[inline]
fn roll_equine_health(uid: i64) -> f32 {
    let h = stat_hash(uid, 1);
    (15 + (h % 8) + ((h >> 8) % 9)) as f32
}

/// Vanilla horse randomized movement speed in `[0.1125, 0.3375]` (mean `0.225`, triangular).
#[inline]
fn roll_horse_movement(uid: i64) -> f32 {
    let u = (stat_unit_f32(uid, 2) + stat_unit_f32(uid, 3) + stat_unit_f32(uid, 4)) / 3.0;
    0.1125 + 0.225 * u
}

/// Vanilla horse randomized jump strength in `[0.4, 1.0]` (mean `0.7`, triangular).
#[inline]
fn roll_horse_jump_strength(uid: i64) -> f32 {
    let u = (stat_unit_f32(uid, 5) + stat_unit_f32(uid, 6) + stat_unit_f32(uid, 7)) / 3.0;
    0.4 + 0.6 * u
}

/// Authentic BDS 1.26.71.1 `Attributes` verified live against stock BDS LevelDB WAL dumps.
pub fn default_bedrock_attributes(b_id: &str, is_baby: bool, uid: i64) -> Vec<BedrockAttribute> {
    match b_id {
        // Passive farm / biome animals
        "minecraft:pig" | "minecraft:cow" | "minecraft:mooshroom" => {
            vec![attr_health(10.0), attr_movement(0.25)]
        }
        "minecraft:sheep" => vec![attr_health(8.0), attr_movement(0.25)],
        "minecraft:chicken" => vec![attr_health(4.0), attr_movement(0.25)],
        "minecraft:rabbit" => vec![attr_health(3.0), attr_movement(0.3)],
        "minecraft:horse" => vec![
            attr_health(roll_equine_health(uid)),
            attr_movement(roll_horse_movement(uid)),
            attr_jump_strength(roll_horse_jump_strength(uid)),
        ],
        "minecraft:donkey" | "minecraft:mule" => vec![
            attr_health(roll_equine_health(uid)),
            attr_movement(0.175),
            attr_jump_strength(0.5),
        ],
        "minecraft:llama" | "minecraft:trader_llama" => vec![
            attr_health(roll_equine_health(uid)),
            attr_follow_range(40.0, 40.0),
            attr_movement(0.25),
        ],
        "minecraft:wolf" => vec![
            attr_health(8.0),
            attr_movement(0.3),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:fox" => vec![
            attr_health(10.0),
            attr_movement(0.3),
            attr_attack_damage(2.0, 2.0, 2.0),
        ],
        "minecraft:goat" => vec![
            attr_health(10.0),
            attr_movement(0.4),
            attr_attack_damage(
                if is_baby { 1.0 } else { 2.0 },
                if is_baby { 1.0 } else { 2.0 },
                if is_baby { 1.0 } else { 2.0 },
            ),
        ],
        "minecraft:polar_bear" => {
            let mut v = vec![
                attr_health(30.0),
                attr_follow_range(48.0, 2048.0),
                attr_movement(0.25),
            ];
            if !is_baby {
                v.push(attr_attack_damage(6.0, 6.0, 6.0));
            }
            v
        }
        "minecraft:panda" => {
            let mut v = vec![attr_health(20.0), attr_movement(0.15)];
            if !is_baby {
                v.push(attr_attack_damage(2.0, 2.0, 2.0));
            }
            v
        }
        "minecraft:ocelot" => vec![
            attr_health(10.0),
            attr_movement(0.3),
            attr_attack_damage(3.0, 0.0, f32::MAX),
        ],
        "minecraft:cat" => vec![
            attr_health(10.0),
            attr_movement(0.3),
            attr_attack_damage(4.0, 0.0, f32::MAX),
        ],
        "minecraft:parrot" => vec![attr_health(6.0), attr_movement(0.4)],
        "minecraft:camel" => vec![attr_health(32.0), attr_movement(0.09)],
        "minecraft:armadillo" => vec![attr_health(12.0), attr_movement(0.14)],
        "minecraft:frog" => vec![
            attr_health(10.0),
            attr_movement(0.1),
            attr_underwater_movement(0.15),
        ],
        "minecraft:turtle" => vec![
            attr_health(30.0),
            attr_follow_range(1024.0, 2048.0),
            attr_movement(0.1),
            attr_underwater_movement(if is_baby { 0.06 } else { 0.12 }),
        ],
        "minecraft:bee" => vec![
            attr_health(10.0),
            attr_follow_range(1024.0, 2048.0),
            attr_movement(0.3),
        ],
        "minecraft:strider" => vec![
            attr_health(20.0),
            attr_movement(0.16),
            attr_lava_movement(0.32),
        ],
        "minecraft:sniffer" => vec![
            attr_health(14.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.09),
        ],

        // Village & utility mobs
        "minecraft:villager_v2" => vec![
            attr_health(20.0),
            attr_follow_range(128.0, 2048.0),
            attr_movement(0.5),
        ],
        "minecraft:wandering_trader" => vec![attr_health(20.0), attr_movement(0.5)],
        "minecraft:iron_golem" => vec![
            attr_health(100.0),
            attr_follow_range(64.0, 2048.0),
            attr_knockback_resistance(1.0),
            attr_movement(0.25),
            attr_attack_damage(7.0, 7.0, 7.0),
        ],
        "minecraft:snow_golem" => vec![
            attr_health(4.0),
            attr_movement(0.2),
            attr_attack_damage(2.0, 2.0, 2.0),
        ],
        "minecraft:allay" => vec![
            attr_health(20.0),
            attr_follow_range(1024.0, 2048.0),
            attr_movement(0.1),
        ],

        // Structure & hostile mobs
        "minecraft:witch" => vec![
            attr_health(26.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.25),
        ],
        "minecraft:shulker" => vec![attr_health(30.0), attr_movement(0.0)],
        "minecraft:vindicator" => vec![
            attr_health(24.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.35),
            attr_attack_damage(8.0, 8.0, 8.0),
        ],
        "minecraft:evocation_illager" => vec![
            attr_health(24.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.5),
        ],
        "minecraft:pillager" => vec![
            attr_health(24.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.35),
        ],
        "minecraft:piglin" => vec![
            attr_health(16.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.35),
            attr_attack_damage(5.0, 5.0, 5.0),
        ],
        "minecraft:piglin_brute" => vec![
            attr_health(50.0),
            attr_follow_range(64.0, 2048.0),
            attr_movement(0.35),
            attr_attack_damage(7.0, 7.0, 7.0),
        ],
        "minecraft:hoglin" => vec![
            attr_health(40.0),
            attr_knockback_resistance(0.6),
            attr_movement(0.3),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:zombie" | "minecraft:husk" => vec![
            attr_health(20.0),
            attr_knockback_resistance(0.0),
            attr_movement(0.23),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:zombie_villager_v2" => vec![
            attr_health(20.0),
            attr_movement(0.23),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:drowned" => vec![
            attr_health(20.0),
            attr_knockback_resistance(0.0),
            attr_movement(0.23),
            attr_underwater_movement(0.06),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:zombie_pigman" => vec![
            attr_health(20.0),
            attr_knockback_resistance(0.0),
            attr_movement(0.23),
            attr_attack_damage(5.0, 5.0, 5.0),
        ],
        "minecraft:skeleton" | "minecraft:stray" => vec![attr_health(20.0), attr_movement(0.25)],
        "minecraft:bogged" => vec![attr_health(16.0), attr_movement(0.25)],
        "minecraft:wither_skeleton" => vec![
            attr_health(20.0),
            attr_movement(0.25),
            attr_attack_damage(4.0, 4.0, 4.0),
        ],
        "minecraft:creeper" => vec![
            attr_health(20.0),
            attr_movement(0.2),
            attr_attack_damage(3.0, 3.0, 3.0),
        ],
        "minecraft:spider" => vec![
            attr_health(16.0),
            attr_movement(0.3),
            attr_attack_damage(2.0, 2.0, 2.0),
        ],
        "minecraft:cave_spider" => vec![attr_health(12.0), attr_movement(0.3)],
        "minecraft:enderman" => vec![
            attr_health(40.0),
            attr_follow_range(64.0, 64.0),
            attr_movement(0.3),
            attr_attack_damage(7.0, 7.0, 7.0),
        ],
        "minecraft:blaze" => vec![
            attr_health(20.0),
            attr_follow_range(48.0, 48.0),
            attr_movement(0.23),
        ],
        "minecraft:ghast" => vec![
            attr_health(10.0),
            attr_follow_range(64.0, 64.0),
            attr_movement(0.03),
        ],
        "minecraft:guardian" => vec![
            attr_health(30.0),
            attr_follow_range(16.0, 16.0),
            attr_movement(0.12),
            attr_underwater_movement(0.12),
            attr_attack_damage(6.0, 6.0, 6.0),
        ],
        "minecraft:elder_guardian" => vec![
            attr_health(80.0),
            attr_follow_range(16.0, 16.0),
            attr_movement(0.3),
            attr_underwater_movement(0.3),
            attr_attack_damage(8.0, 8.0, 8.0),
        ],
        "minecraft:silverfish" => vec![
            attr_health(8.0),
            attr_movement(0.25),
            attr_attack_damage(1.0, 1.0, 1.0),
        ],
        "minecraft:breeze" => vec![
            attr_health(30.0),
            attr_follow_range(32.0, 2048.0),
            attr_movement(0.4),
        ],
        "minecraft:slime" | "minecraft:magma_cube" => vec![
            attr_health(4.0),
            attr_movement(0.4),
            attr_attack_damage(2.0, 2.0, 2.0),
        ],
        // Non-living entities (vehicles, projectiles, items) have no mob Attributes.
        "minecraft:minecart"
        | "minecraft:chest_minecart"
        | "minecraft:hopper_minecart"
        | "minecraft:tnt_minecart"
        | "minecraft:boat"
        | "minecraft:chest_boat"
        | "minecraft:armor_stand"
        | "minecraft:painting"
        | "minecraft:item"
        | "minecraft:xp_orb"
        | "minecraft:tnt"
        | "minecraft:falling_block"
        | "minecraft:area_effect_cloud" => Vec::new(),
        // Safe fallback so NO mob can ever fall back to BDS's broken 0.7000 default movement speed.
        _ => vec![attr_health(20.0), attr_movement(0.25)],
    }
}

fn write_bedrock_attributes(out: &mut Vec<u8>, attrs: &[BedrockAttribute]) {
    if attrs.is_empty() {
        return;
    }
    write_le_tag_header(out, TAG_LIST, "Attributes");
    out.push(TAG_COMPOUND);
    out.extend_from_slice(&(attrs.len() as i32).to_le_bytes());
    for a in attrs {
        write_le_float(out, "Base", a.base);
        write_le_float(out, "Current", a.base);
        write_le_float(out, "DefaultMax", a.max);
        write_le_float(out, "DefaultMin", a.min);
        write_le_float(out, "Max", a.max);
        write_le_float(out, "Min", a.min);
        write_le_string(out, "Name", a.name);
        out.push(TAG_END);
    }
}

fn horse_base_definition(variant: i32) -> &'static str {
    match variant.rem_euclid(7) {
        0 => "+minecraft:base_white",
        1 => "+minecraft:base_creamy",
        2 => "+minecraft:base_chestnut",
        3 => "+minecraft:base_brown",
        4 => "+minecraft:base_black",
        5 => "+minecraft:base_gray",
        _ => "+minecraft:base_darkbrown",
    }
}

fn horse_markings_definition(mark_variant: i32) -> &'static str {
    match mark_variant.rem_euclid(5) {
        0 => "+minecraft:markings_none",
        1 => "+minecraft:markings_white_details",
        2 => "+minecraft:markings_white_fields",
        3 => "+minecraft:markings_white_dots",
        _ => "+minecraft:markings_black_dots",
    }
}

fn rabbit_coat_definition(variant: i32) -> &'static str {
    match variant {
        0 => "+coat_brown",
        1 => "+coat_white",
        2 => "+coat_black",
        3 => "+coat_splotched",
        4 => "+coat_desert",
        5 => "+coat_salt",
        _ => "+coat_brown",
    }
}

fn llama_color_definition(variant: i32) -> &'static str {
    match variant.rem_euclid(4) {
        0 => "+minecraft:llama_creamy",
        1 => "+minecraft:llama_white",
        2 => "+minecraft:llama_brown",
        _ => "+minecraft:llama_gray",
    }
}

fn parrot_color_definition(variant: i32) -> &'static str {
    match variant.rem_euclid(5) {
        0 => "+minecraft:parrot_red",
        1 => "+minecraft:parrot_blue",
        2 => "+minecraft:parrot_green",
        3 => "+minecraft:parrot_cyan",
        _ => "+minecraft:parrot_silver",
    }
}

fn frog_variant_definition(variant: i32) -> &'static str {
    match variant {
        1 => "+cold_frog",
        2 => "+warm_frog",
        _ => "+temperate_frog",
    }
}

/// Authentic BDS 1.26.71.1 `definitions` component groups (verified live from BDS LevelDB WAL).
fn default_bedrock_definitions(
    b_id: &str,
    is_baby: bool,
    variant: Option<i32>,
    mark_variant: Option<i32>,
    color: Option<i8>,
) -> Vec<&'static str> {
    match b_id {
        "minecraft:sheep" => {
            let mut v = vec![
                "+minecraft:sheep",
                if is_baby {
                    "+minecraft:sheep_baby"
                } else {
                    "+minecraft:sheep_adult"
                },
                "+minecraft:sheep_dyeable",
            ];
            if !is_baby {
                v.push("+minecraft:rideable_wooly");
                v.push("+minecraft:loot_wooly");
            }
            v.push(sheep_color_definition(color.unwrap_or(0)));
            v
        }
        "minecraft:cow" => vec![
            "+minecraft:cow",
            if is_baby {
                "+minecraft:cow_baby"
            } else {
                "+minecraft:cow_adult"
            },
        ],
        "minecraft:pig" => {
            if is_baby {
                vec!["+minecraft:pig", "+minecraft:pig_baby"]
            } else {
                vec![
                    "+minecraft:pig",
                    "+minecraft:pig_adult",
                    "+minecraft:pig_unsaddled",
                ]
            }
        }
        "minecraft:chicken" => vec![
            "+minecraft:chicken",
            if is_baby {
                "+minecraft:chicken_baby"
            } else {
                "+minecraft:chicken_adult"
            },
        ],
        "minecraft:wolf" => vec![
            "+minecraft:wolf",
            if is_baby {
                "+minecraft:wolf_baby"
            } else {
                "+minecraft:wolf_adult"
            },
            "+minecraft:wolf_wild",
            "+minecraft:wolf_leashable",
        ],
        "minecraft:fox" => {
            let coat = if variant == Some(1) {
                "+minecraft:fox_arctic"
            } else {
                "+minecraft:fox_red"
            };
            if is_baby {
                vec![
                    "+minecraft:fox",
                    "+minecraft:fox_baby",
                    "+minecraft:docile_fox",
                    coat,
                    "+minecraft:fox_day",
                    "+minecraft:fox_ambient_normal",
                ]
            } else {
                vec![
                    "+minecraft:fox",
                    "+minecraft:fox_adult",
                    "+minecraft:fox_with_item",
                    "+minecraft:docile_fox",
                    coat,
                    "+minecraft:fox_day",
                    "+minecraft:fox_ambient_normal",
                ]
            }
        }
        "minecraft:rabbit" => vec![
            "+minecraft:rabbit",
            if is_baby { "+baby" } else { "+adult" },
            rabbit_coat_definition(variant.unwrap_or(0)),
        ],
        "minecraft:horse" => {
            let mut v = vec![
                "+minecraft:horse",
                if is_baby {
                    "+minecraft:horse_baby"
                } else {
                    "+minecraft:horse_adult"
                },
            ];
            if !is_baby {
                v.push("+minecraft:horse_wild");
            }
            if let Some(var) = variant {
                v.push(horse_base_definition(var));
            }
            if let Some(mvar) = mark_variant {
                v.push(horse_markings_definition(mvar));
            }
            v
        }
        "minecraft:donkey" => {
            if is_baby {
                vec!["+minecraft:donkey", "+minecraft:donkey_baby"]
            } else {
                vec![
                    "+minecraft:donkey",
                    "+minecraft:donkey_adult",
                    "+minecraft:donkey_wild",
                ]
            }
        }
        "minecraft:mule" => {
            if is_baby {
                vec!["+minecraft:mule", "+minecraft:mule_baby"]
            } else {
                vec![
                    "+minecraft:mule",
                    "+minecraft:mule_adult",
                    "+minecraft:mule_wild",
                ]
            }
        }
        "minecraft:goat" => vec![
            "+minecraft:goat",
            if is_baby { "+goat_baby" } else { "+goat_adult" },
            "+goat_default",
            "+ram_default",
            "+interact_default",
        ],
        "minecraft:llama" | "minecraft:trader_llama" => {
            let root = if b_id == "minecraft:trader_llama" {
                "+minecraft:trader_llama"
            } else {
                "+minecraft:llama"
            };
            if is_baby {
                vec![
                    root,
                    "+minecraft:llama_baby",
                    llama_color_definition(variant.unwrap_or(0)),
                ]
            } else {
                vec![
                    root,
                    "+minecraft:llama_adult",
                    "+minecraft:llama_wild",
                    "+minecraft:llama_unleashed",
                    "+minecraft:strength_3",
                    llama_color_definition(variant.unwrap_or(0)),
                ]
            }
        }
        "minecraft:polar_bear" => {
            if is_baby {
                vec![
                    "+minecraft:polar_bear",
                    "+minecraft:baby",
                    "+minecraft:baby_wild",
                ]
            } else {
                vec![
                    "+minecraft:polar_bear",
                    "+minecraft:adult",
                    "+minecraft:adult_wild",
                ]
            }
        }
        "minecraft:panda" => vec![
            "+minecraft:panda",
            if is_baby {
                "+minecraft:panda_baby"
            } else {
                "+minecraft:panda_adult"
            },
        ],
        "minecraft:ocelot" => vec![
            "+minecraft:ocelot",
            if is_baby {
                "+minecraft:ocelot_baby"
            } else {
                "+minecraft:ocelot_adult"
            },
            "+minecraft:ocelot_wild",
        ],
        "minecraft:parrot" => vec![
            "+minecraft:parrot",
            parrot_color_definition(variant.unwrap_or(0)),
            "+minecraft:parrot_adult",
            "+minecraft:parrot_wild",
            "+minecraft:parrot_not_riding_player",
        ],
        "minecraft:camel" => {
            if is_baby {
                vec![
                    "+minecraft:camel",
                    "+minecraft:camel_baby",
                    "+minecraft:camel_baby_standing",
                ]
            } else {
                vec![
                    "+minecraft:camel",
                    "+minecraft:camel_adult",
                    "+minecraft:camel_standing",
                ]
            }
        }
        "minecraft:armadillo" => {
            if is_baby {
                vec![
                    "+minecraft:armadillo",
                    "+minecraft:baby",
                    "+minecraft:baby_unrolled",
                    "+minecraft:unrolled",
                ]
            } else {
                vec![
                    "+minecraft:armadillo",
                    "+minecraft:adult",
                    "+minecraft:adult_unrolled",
                    "+minecraft:unrolled",
                ]
            }
        }
        "minecraft:frog" => vec![
            "+minecraft:frog",
            frog_variant_definition(variant.unwrap_or(0)),
        ],
        "minecraft:turtle" => vec![
            "+minecraft:turtle",
            if is_baby {
                "+minecraft:baby"
            } else {
                "+minecraft:adult"
            },
        ],
        "minecraft:mooshroom" => vec![
            "+minecraft:mooshroom",
            if is_baby {
                "+minecraft:cow_baby"
            } else {
                "+minecraft:cow_adult"
            },
            "+minecraft:mooshroom_red",
        ],
        "minecraft:strider" => {
            if is_baby {
                vec![
                    "+minecraft:strider",
                    "+minecraft:strider_baby",
                    "+minecraft:strider_pathing_behaviors",
                ]
            } else {
                vec![
                    "+minecraft:strider",
                    "+minecraft:strider_adult",
                    "+minecraft:strider_unsaddled",
                    "+minecraft:strider_pathing_behaviors",
                ]
            }
        }
        "minecraft:bee" => vec![
            "+minecraft:bee",
            if is_baby { "+bee_baby" } else { "+bee_adult" },
            "+track_attacker",
            "+shelter_detection",
            "+look_for_food",
        ],
        "minecraft:sniffer" => vec![
            "+minecraft:sniffer",
            if is_baby {
                "+sniffer_baby"
            } else {
                "+sniffer_adult"
            },
            "+pushable",
        ],
        "minecraft:villager_v2" => {
            if is_baby {
                vec![
                    "+minecraft:villager_v2",
                    "+baby",
                    "+unskilled",
                    "+child_schedule",
                    "+play_schedule_villager",
                ]
            } else {
                vec![
                    "+minecraft:villager_v2",
                    "+adult",
                    "+unskilled",
                    "+basic_schedule",
                    "+make_and_receive_love",
                    "+wander_schedule_villager",
                ]
            }
        }
        "minecraft:zombie_villager_v2" => vec![
            "+minecraft:zombie_villager_v2",
            if is_baby { "+baby" } else { "+adult" },
        ],
        "minecraft:wandering_trader" => vec!["+minecraft:wandering_trader"],
        "minecraft:witch" => vec!["+minecraft:witch"],
        "minecraft:cat" => vec![
            "+minecraft:cat",
            if is_baby {
                "+minecraft:cat_baby"
            } else {
                "+minecraft:cat_adult"
            },
            "+minecraft:cat_wild",
        ],
        "minecraft:iron_golem" => vec!["+minecraft:iron_golem"],
        "minecraft:snow_golem" => vec!["+minecraft:snow_golem"],
        "minecraft:shulker" => vec!["+minecraft:shulker", "+minecraft:shulker_undyed"],
        "minecraft:vindicator" => vec!["+minecraft:vindicator", "+minecraft:default_targeting"],
        "minecraft:evocation_illager" => vec!["+minecraft:evocation_illager"],
        "minecraft:pillager" => vec!["+minecraft:pillager", "+minecraft:ranged_attack"],
        "minecraft:piglin" => vec![
            "+minecraft:piglin",
            if is_baby {
                "+piglin_baby"
            } else {
                "+piglin_adult"
            },
            "+alert_for_attack_targets",
            "+melee_unit",
            "+attack_cooldown",
            "+hunter",
            "+interactable_piglin",
        ],
        "minecraft:piglin_brute" => vec![
            "+minecraft:piglin_brute",
            "+zombification_sensor",
            "+alert_for_attack_targets",
            "+melee_unit",
            "+go_back_to_spawn",
        ],
        "minecraft:hoglin" => vec![
            "+minecraft:hoglin",
            if is_baby {
                "+minecraft:hoglin_baby"
            } else {
                "+minecraft:hoglin_adult"
            },
        ],
        "minecraft:allay" => vec!["+minecraft:allay", "+pickup_item"],
        "minecraft:zombie" => vec![
            "+minecraft:zombie",
            "+minecraft:zombie_default",
            if is_baby {
                "+minecraft:zombie_baby"
            } else {
                "+minecraft:zombie_adult"
            },
            "+minecraft:not_on_zombie_horse",
            "+minecraft:can_have_equipment",
        ],
        "minecraft:husk" => vec![
            "+minecraft:husk",
            if is_baby {
                "+minecraft:zombie_husk_baby"
            } else {
                "+minecraft:zombie_husk_adult"
            },
            "+minecraft:not_on_camel_husk",
        ],
        "minecraft:drowned" => vec![
            "+minecraft:drowned",
            "+minecraft:melee_equipment",
            "+minecraft:melee_mode",
            if is_baby {
                "+minecraft:baby_drowned"
            } else {
                "+minecraft:adult_drowned"
            },
            "+minecraft:wander_mode",
        ],
        "minecraft:zombie_pigman" => vec![
            "+minecraft:zombie_pigman",
            if is_baby {
                "+minecraft:pig_zombie_baby"
            } else {
                "+minecraft:pig_zombie_adult"
            },
            "+minecraft:pig_zombie_calm",
        ],
        "minecraft:skeleton" => vec!["+minecraft:skeleton", "+minecraft:ranged_attack"],
        "minecraft:stray" => vec!["+minecraft:stray", "+minecraft:ranged_attack"],
        "minecraft:bogged" => vec!["+minecraft:bogged", "+minecraft:ranged_attack"],
        "minecraft:wither_skeleton" => vec!["+minecraft:wither_skeleton"],
        "minecraft:creeper" => vec!["+minecraft:creeper"],
        "minecraft:spider" => vec!["+minecraft:spider", "+minecraft:spider_neutral"],
        "minecraft:cave_spider" => vec!["+minecraft:cave_spider", "+minecraft:spider_neutral"],
        "minecraft:enderman" => vec![
            "+minecraft:enderman",
            "+minecraft:enderman_calm",
            "+minecraft:not_riding",
        ],
        "minecraft:blaze" => vec!["+minecraft:blaze", "+mode_switcher"],
        "minecraft:ghast" => vec!["+minecraft:ghast"],
        "minecraft:guardian" => vec!["+minecraft:guardian"],
        "minecraft:elder_guardian" => vec!["+minecraft:elder_guardian"],
        "minecraft:silverfish" => vec!["+minecraft:silverfish", "+minecraft:silverfish_calm"],
        "minecraft:breeze" => vec!["+minecraft:breeze"],
        "minecraft:slime" => vec![
            "+minecraft:slime",
            "+minecraft:slime_medium",
            "+minecraft:slime_aggressive",
        ],
        "minecraft:magma_cube" => vec![
            "+minecraft:magma_cube",
            "+minecraft:slime_medium",
            "+minecraft:slime_aggressive",
        ],
        _ => Vec::new(),
    }
}

fn sheep_color_definition(color: i8) -> &'static str {
    match color {
        0 => "+minecraft:sheep_white",
        1 => "+minecraft:sheep_orange",
        2 => "+minecraft:sheep_magenta",
        3 => "+minecraft:sheep_light_blue",
        4 => "+minecraft:sheep_yellow",
        5 => "+minecraft:sheep_lime",
        6 => "+minecraft:sheep_pink",
        7 => "+minecraft:sheep_gray",
        8 => "+minecraft:sheep_silver",
        9 => "+minecraft:sheep_cyan",
        10 => "+minecraft:sheep_purple",
        11 => "+minecraft:sheep_blue",
        12 => "+minecraft:sheep_brown",
        13 => "+minecraft:sheep_green",
        14 => "+minecraft:sheep_red",
        15 => "+minecraft:sheep_black",
        _ => "+minecraft:sheep_white",
    }
}

/// Emits Bedrock 1.26.71.1 entity `properties` compound when required by the species.
fn write_bedrock_properties(out: &mut Vec<u8>, b_id: &str, climate_variant: Option<&str>) {
    match b_id {
        "minecraft:pig" | "minecraft:cow" | "minecraft:chicken" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_string(
                out,
                "minecraft:climate_variant",
                climate_variant.unwrap_or("temperate"),
            );
            write_le_string(out, "minecraft:sound_variant", "default");
            out.push(TAG_END);
        }
        "minecraft:wolf" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_byte(out, "minecraft:has_increased_max_health", 0);
            write_le_byte(out, "minecraft:is_armorable", 0);
            write_le_string(out, "minecraft:sound_variant", "default");
            write_le_byte(out, "minecraft:was_upgraded_to_1_21_100", 1);
            out.push(TAG_END);
        }
        "minecraft:cat" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_string(out, "minecraft:sound_variant", "default");
            out.push(TAG_END);
        }
        "minecraft:armadillo" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_string(out, "minecraft:armadillo_state", "unrolled");
            out.push(TAG_END);
        }
        "minecraft:bee" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_byte(out, "minecraft:has_nectar", 0);
            out.push(TAG_END);
        }
        "minecraft:zombie" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_byte(out, "minecraft:is_riding_zombie_horse", 0);
            out.push(TAG_END);
        }
        "minecraft:husk" => {
            write_le_tag_header(out, TAG_COMPOUND, "properties");
            write_le_byte(out, "minecraft:is_riding_camel_husk", 0);
            out.push(TAG_END);
        }
        _ => {
            if let Some(climate) = climate_variant {
                write_le_tag_header(out, TAG_COMPOUND, "properties");
                write_le_string(out, "minecraft:climate_variant", climate);
                out.push(TAG_END);
            }
        }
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
        let pos_vec = get_nbt_f32_list(ent, "Pos")
            .unwrap_or_else(|| vec![(cx * 16 + 8) as f32, 64.0, (cz * 16 + 8) as f32]);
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
        let mut nbt = Vec::with_capacity(512);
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
                let is_baby = matches!(
                    ent.get(&JavaString::from("IsBaby")),
                    Some(JavaNbtTag::Byte(1))
                );
                let attrs = default_bedrock_attributes(&b_id, is_baby, uid);
                write_bedrock_attributes(&mut nbt, &attrs);
                if is_baby {
                    write_le_byte(&mut nbt, "IsBaby", 1);
                    write_le_int(&mut nbt, "Age", -24000);
                }

                let color = if let Some(JavaNbtTag::Byte(c)) = ent.get(&JavaString::from("Color")) {
                    write_le_byte(&mut nbt, "Color", *c);
                    if b_id == "minecraft:sheep" {
                        write_le_byte(&mut nbt, "Sheared", 0);
                    }
                    Some(*c)
                } else {
                    None
                };

                let mut variant_opt: Option<i32> = None;
                let mut mark_variant_opt: Option<i32> = None;
                if let Some(JavaNbtTag::Int(v)) = ent.get(&JavaString::from("Variant")) {
                    if b_id == "minecraft:horse" {
                        // Java packs horse coat color in bits 0..7 and markings in bits 8..15;
                        // Bedrock splits them into `Variant` (0..6) and `MarkVariant` (0..4).
                        let coat = (*v & 0xFF).rem_euclid(7);
                        let markings = ((*v >> 8) & 0xFF).rem_euclid(5);
                        variant_opt = Some(coat);
                        mark_variant_opt = Some(markings);
                        write_le_int(&mut nbt, "Variant", coat);
                        write_le_int(&mut nbt, "MarkVariant", markings);
                    } else {
                        variant_opt = Some(*v);
                        write_le_int(&mut nbt, "Variant", *v);
                    }
                } else if let Some(vstr) = get_nbt_str(ent, "variant")
                    && b_id == "minecraft:cat"
                {
                    let cv = cat_variant_str_to_bedrock_int(&vstr);
                    variant_opt = Some(cv);
                    write_le_int(&mut nbt, "Variant", cv);
                }
                if let Some(JavaNbtTag::Compound(vd)) = ent.get(&JavaString::from("VillagerData"))
                    && let Some(vtype) = get_nbt_str(vd, "type")
                {
                    let mv = villager_biome_to_mark_variant(&vtype);
                    mark_variant_opt = Some(mv);
                    write_le_int(&mut nbt, "MarkVariant", mv);
                }

                let defs = default_bedrock_definitions(
                    &b_id,
                    is_baby,
                    variant_opt,
                    mark_variant_opt,
                    color,
                );
                if !defs.is_empty() {
                    write_string_list(&mut nbt, "definitions", &defs);
                }
                write_bedrock_properties(&mut nbt, &b_id, None);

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
                let attrs = default_bedrock_attributes(mob.identifier, mob.is_baby, uid);
                write_bedrock_attributes(&mut nbt, &attrs);
                if mob.is_baby {
                    write_le_byte(&mut nbt, "IsBaby", 1);
                    write_le_int(&mut nbt, "Age", -24000);
                }
                if let Some(c) = mob.color {
                    write_le_byte(&mut nbt, "Color", c);
                    if mob.identifier == "minecraft:sheep" {
                        write_le_byte(&mut nbt, "Sheared", 0);
                    }
                }
                if let Some(v) = mob.variant {
                    write_le_int(&mut nbt, "Variant", v);
                }
                if let Some(mv) = mob.mark_variant {
                    write_le_int(&mut nbt, "MarkVariant", mv);
                }
                let defs = default_bedrock_definitions(
                    mob.identifier,
                    mob.is_baby,
                    mob.variant,
                    mob.mark_variant,
                    mob.color,
                );
                if !defs.is_empty() {
                    write_string_list(&mut nbt, "definitions", &defs);
                }
                write_bedrock_properties(&mut nbt, mob.identifier, mob.climate_variant);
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
                        if pb.min[k] < umin[k] {
                            umin[k] = pb.min[k];
                        }
                        if pb.max[k] > umax[k] {
                            umax[k] = pb.max[k];
                        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal LE-NBT walker to verify structural integrity and extract `Attributes` floats.
    fn extract_attributes_from_le_nbt(buf: &[u8]) -> Vec<(String, f32, f32, f32, f32)> {
        fn r_u8(b: &[u8], p: &mut usize) -> u8 {
            let v = b[*p];
            *p += 1;
            v
        }
        fn r_u16(b: &[u8], p: &mut usize) -> u16 {
            let v = u16::from_le_bytes([b[*p], b[*p + 1]]);
            *p += 2;
            v
        }
        fn r_i32(b: &[u8], p: &mut usize) -> i32 {
            let v = i32::from_le_bytes(b[*p..*p + 4].try_into().unwrap());
            *p += 4;
            v
        }
        fn r_f32(b: &[u8], p: &mut usize) -> f32 {
            let v = f32::from_le_bytes(b[*p..*p + 4].try_into().unwrap());
            *p += 4;
            v
        }
        fn r_str(b: &[u8], p: &mut usize) -> String {
            let n = r_u16(b, p) as usize;
            let s = String::from_utf8(b[*p..*p + n].to_vec()).unwrap();
            *p += n;
            s
        }
        fn skip(b: &[u8], p: &mut usize, tag: u8) {
            match tag {
                1 => *p += 1,
                2 => *p += 2,
                3 | 5 => *p += 4,
                4 | 6 => *p += 8,
                7 => {
                    let n = r_i32(b, p) as usize;
                    *p += n;
                }
                8 => {
                    let n = r_u16(b, p) as usize;
                    *p += n;
                }
                9 => {
                    let et = r_u8(b, p);
                    let n = r_i32(b, p) as usize;
                    for _ in 0..n {
                        skip(b, p, et);
                    }
                }
                10 => loop {
                    let ct = r_u8(b, p);
                    if ct == 0 {
                        break;
                    }
                    let _ = r_str(b, p);
                    skip(b, p, ct);
                },
                11 => {
                    let n = r_i32(b, p) as usize;
                    *p += n * 4;
                }
                12 => {
                    let n = r_i32(b, p) as usize;
                    *p += n * 8;
                }
                _ => panic!("unknown tag {tag}"),
            }
        }

        let mut p = 0usize;
        assert_eq!(r_u8(buf, &mut p), TAG_COMPOUND);
        let _root = r_str(buf, &mut p);
        let mut attrs = Vec::new();
        loop {
            let t = r_u8(buf, &mut p);
            if t == TAG_END {
                break;
            }
            let name = r_str(buf, &mut p);
            if name == "Attributes" {
                assert_eq!(t, TAG_LIST);
                assert_eq!(r_u8(buf, &mut p), TAG_COMPOUND);
                let count = r_i32(buf, &mut p) as usize;
                for _ in 0..count {
                    let mut aname = String::new();
                    let mut base = f32::NAN;
                    let mut cur = f32::NAN;
                    let mut dmin = f32::NAN;
                    let mut dmax = f32::NAN;
                    loop {
                        let ct = r_u8(buf, &mut p);
                        if ct == TAG_END {
                            break;
                        }
                        let cn = r_str(buf, &mut p);
                        match (ct, cn.as_str()) {
                            (8, "Name") => aname = r_str(buf, &mut p),
                            (5, "Base") => base = r_f32(buf, &mut p),
                            (5, "Current") => cur = r_f32(buf, &mut p),
                            (5, "DefaultMin") => dmin = r_f32(buf, &mut p),
                            (5, "DefaultMax") => dmax = r_f32(buf, &mut p),
                            _ => skip(buf, &mut p, ct),
                        }
                    }
                    attrs.push((aname, base, cur, dmin, dmax));
                }
            } else {
                skip(buf, &mut p, t);
            }
        }
        assert_eq!(p, buf.len(), "trailing bytes in actor LE-NBT");
        attrs
    }

    #[test]
    fn passive_mobs_emit_authentic_bds_movement_health_and_definitions() {
        let mobs = vec![
            BedrockSpawnMob {
                identifier: "minecraft:pig",
                pos: [2.5, 64.0, 2.5],
                yaw: 45.0,
                is_baby: false,
                color: None,
                variant: None,
                mark_variant: None,
                climate_variant: Some("temperate"),
            },
            BedrockSpawnMob {
                identifier: "minecraft:horse",
                pos: [6.5, 64.0, 2.5],
                yaw: 90.0,
                is_baby: false,
                color: None,
                variant: Some(2),
                mark_variant: Some(1),
                climate_variant: None,
            },
            BedrockSpawnMob {
                identifier: "minecraft:cow",
                pos: [10.5, 64.0, 2.5],
                yaw: -45.0,
                is_baby: false,
                color: None,
                variant: None,
                mark_variant: None,
                climate_variant: Some("cold"),
            },
            BedrockSpawnMob {
                identifier: "minecraft:sheep",
                pos: [14.5, 64.0, 2.5],
                yaw: 0.0,
                is_baby: true,
                color: Some(15),
                variant: None,
                mark_variant: None,
                climate_variant: None,
            },
            BedrockSpawnMob {
                identifier: "minecraft:chicken",
                pos: [2.5, 64.0, 10.5],
                yaw: 120.0,
                is_baby: false,
                color: None,
                variant: None,
                mark_variant: None,
                climate_variant: Some("warm"),
            },
            BedrockSpawnMob {
                identifier: "minecraft:rabbit",
                pos: [6.5, 64.0, 10.5],
                yaw: 0.0,
                is_baby: false,
                color: None,
                variant: Some(4),
                mark_variant: None,
                climate_variant: None,
            },
            BedrockSpawnMob {
                identifier: "minecraft:wolf",
                pos: [10.5, 64.0, 10.5],
                yaw: 0.0,
                is_baby: false,
                color: None,
                variant: None,
                mark_variant: None,
                climate_variant: None,
            },
        ];

        let encoded = encode_bedrock_entities_from_slice_with_extras(&[], &mobs, 12345, 0, 3, -5);
        assert_eq!(encoded.len(), mobs.len());

        // Encoded entities are canonically sorted by identifier:
        // chicken, cow, horse, pig, rabbit, sheep, wolf
        let by_id = |needle: &[u8]| -> &[u8] {
            &encoded
                .iter()
                .find(|(_, nbt)| nbt.windows(needle.len()).any(|w| w == needle))
                .expect("missing mob")
                .1
        };

        // Pig: mv=0.25, hp=10, +minecraft:pig_unsaddled, sound_variant
        let pig = by_id(b"minecraft:pig");
        assert!(pig.len() < 1200, "pig NBT size {}", pig.len());
        let pig_attrs = extract_attributes_from_le_nbt(pig);
        let (_, pmv, pcur, pmin, pmax) = pig_attrs
            .iter()
            .find(|a| a.0 == "minecraft:movement")
            .unwrap();
        assert!((*pmv - 0.25).abs() < 1e-6 && (*pcur - 0.25).abs() < 1e-6);
        assert_eq!(*pmin, 0.0);
        assert_eq!(*pmax, f32::MAX);
        assert!(
            pig.windows(b"+minecraft:pig_unsaddled".len())
                .any(|w| w == b"+minecraft:pig_unsaddled")
        );
        assert!(
            pig.windows(b"minecraft:sound_variant".len())
                .any(|w| w == b"minecraft:sound_variant")
        );

        // Horse: mv in [0.1125, 0.3375], hp in [15, 30] (NOT FLT_MAX!), jump in [0.4, 1.0], coat+markings defs
        let horse = by_id(b"minecraft:horse");
        let h_attrs = extract_attributes_from_le_nbt(horse);
        let (_, hmv, _, _, _) = h_attrs
            .iter()
            .find(|a| a.0 == "minecraft:movement")
            .unwrap();
        let (_, hhp, _, _, hhp_max) = h_attrs.iter().find(|a| a.0 == "minecraft:health").unwrap();
        let (_, hjmp, _, _, _) = h_attrs
            .iter()
            .find(|a| a.0 == "minecraft:horse.jump_strength")
            .unwrap();
        assert!((0.1125..=0.3375).contains(hmv), "horse mv={hmv}");
        assert!(
            (15.0..=30.0).contains(hhp) && (*hhp - *hhp_max).abs() < 1e-6,
            "horse hp={hhp}/{hhp_max}"
        );
        assert!((0.4..=1.0).contains(hjmp), "horse jump={hjmp}");
        assert!(
            horse
                .windows(b"+minecraft:base_chestnut".len())
                .any(|w| w == b"+minecraft:base_chestnut")
        );
        assert!(
            horse
                .windows(b"+minecraft:markings_white_details".len())
                .any(|w| w == b"+minecraft:markings_white_details")
        );

        // Baby sheep: mv=0.25, hp=8, must NOT have +minecraft:loot_wooly or +minecraft:rideable_wooly
        let sheep = by_id(b"minecraft:sheep");
        let s_attrs = extract_attributes_from_le_nbt(sheep);
        assert!(
            (s_attrs
                .iter()
                .find(|a| a.0 == "minecraft:movement")
                .unwrap()
                .1
                - 0.25)
                .abs()
                < 1e-6
        );
        assert!(
            sheep
                .windows(b"+minecraft:sheep_baby".len())
                .any(|w| w == b"+minecraft:sheep_baby")
        );
        assert!(
            !sheep
                .windows(b"+minecraft:loot_wooly".len())
                .any(|w| w == b"+minecraft:loot_wooly")
        );

        // Rabbit: authentic +adult + +coat_desert (NOT +minecraft:adult)
        let rabbit = by_id(b"minecraft:rabbit");
        let r_attrs = extract_attributes_from_le_nbt(rabbit);
        assert!(
            (r_attrs
                .iter()
                .find(|a| a.0 == "minecraft:movement")
                .unwrap()
                .1
                - 0.3)
                .abs()
                < 1e-6
        );
        assert!(rabbit.windows(b"+adult".len()).any(|w| w == b"+adult"));
        assert!(
            rabbit
                .windows(b"+coat_desert".len())
                .any(|w| w == b"+coat_desert")
        );
    }

    #[test]
    fn java_structure_horse_splits_packed_variant_and_emits_attributes() {
        let mut horse = JavaNbtCompound::new();
        horse.insert("id".into(), JavaNbtTag::String("minecraft:horse".into()));
        horse.insert(
            "Pos".into(),
            JavaNbtTag::List(vec![
                JavaNbtTag::Double(8.5f64.to_bits()),
                JavaNbtTag::Double(65.0f64.to_bits()),
                JavaNbtTag::Double(8.5f64.to_bits()),
            ]),
        );
        // Java packed Variant: coat=3 (brown), markings=4 (black_dots) -> 3 | (4 << 8) = 1027
        horse.insert("Variant".into(), JavaNbtTag::Int(3 | (4 << 8)));

        let encoded = encode_bedrock_entities_from_slice(&[horse], 999, 0, 0, 0);
        assert_eq!(encoded.len(), 1);
        let nbt = &encoded[0].1;
        let attrs = extract_attributes_from_le_nbt(nbt);
        let mv = attrs
            .iter()
            .find(|a| a.0 == "minecraft:movement")
            .unwrap()
            .1;
        assert!((0.1125..=0.3375).contains(&mv), "structure horse mv={mv}");
        assert!(
            nbt.windows(b"+minecraft:base_brown".len())
                .any(|w| w == b"+minecraft:base_brown")
        );
        assert!(
            nbt.windows(b"+minecraft:markings_black_dots".len())
                .any(|w| w == b"+minecraft:markings_black_dots")
        );
        assert!(
            nbt.windows(b"MarkVariant".len())
                .any(|w| w == b"MarkVariant")
        );
    }

    #[test]
    fn every_species_and_fallback_has_finite_movement_and_health_attributes() {
        let species = [
            "minecraft:pig",
            "minecraft:horse",
            "minecraft:cow",
            "minecraft:sheep",
            "minecraft:chicken",
            "minecraft:wolf",
            "minecraft:fox",
            "minecraft:rabbit",
            "minecraft:donkey",
            "minecraft:mule",
            "minecraft:goat",
            "minecraft:llama",
            "minecraft:trader_llama",
            "minecraft:polar_bear",
            "minecraft:panda",
            "minecraft:ocelot",
            "minecraft:parrot",
            "minecraft:camel",
            "minecraft:armadillo",
            "minecraft:frog",
            "minecraft:turtle",
            "minecraft:mooshroom",
            "minecraft:strider",
            "minecraft:bee",
            "minecraft:sniffer",
            "minecraft:villager_v2",
            "minecraft:wandering_trader",
            "minecraft:iron_golem",
            "minecraft:snow_golem",
            "minecraft:witch",
            "minecraft:cat",
            "minecraft:shulker",
            "minecraft:vindicator",
            "minecraft:evocation_illager",
            "minecraft:pillager",
            "minecraft:piglin",
            "minecraft:piglin_brute",
            "minecraft:hoglin",
            "minecraft:allay",
            "minecraft:zombie",
            "minecraft:skeleton",
            "minecraft:creeper",
            "minecraft:spider",
            "minecraft:unknown_future_mob",
        ];
        for id in species {
            for is_baby in [false, true] {
                let attrs = default_bedrock_attributes(id, is_baby, 424242);
                let hp = attrs
                    .iter()
                    .find(|a| a.name == "minecraft:health")
                    .expect("health");
                let mv = attrs
                    .iter()
                    .find(|a| a.name == "minecraft:movement")
                    .expect("movement");
                assert!(
                    hp.base > 0.0 && hp.base.is_finite() && hp.max == hp.base,
                    "{id}: bad hp {hp:?}"
                );
                assert!(
                    mv.base >= 0.0 && mv.base <= 0.6 && mv.base.is_finite(),
                    "{id}: bad mv {mv:?}"
                );
            }
        }
    }
}
