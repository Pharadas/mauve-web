//! Protocol 777 (`0x2E LevelChunkWithLight`) wire encoding: VarInts, bit-packed arrays,
//! exact Mojang 26.3 client heightmaps (`WORLD_SURFACE`, `MOTION_BLOCKING`,
//! `MOTION_BLOCKING_NO_LEAVES`), sanitized visual `BlockEntityInfo`s, `MCPV` trailer, and
//! deterministic `TERRAIN` FNV-1a checksum.

use crate::bundle::{
    WIRE_FLAG_HEIGHTMAPS_BINARY, WIRE_FLAG_NBT_NAMED_ROOT, WasmWorldgenBundle,
};
use crate::{NUM_SECTIONS, TOTAL_BLOCKS};
use horizon_world::{
    nbt::{
        Compound as NbtCompound, JavaString, Limits as NbtLimits, Tag as NbtTag,
        write_network as nbt_write_network,
    },
    worldgen::generator::ProtoChunk,
};

#[inline]
pub fn write_varint(out: &mut Vec<u8>, mut val: u32) {
    loop {
        if (val & !0x7F) == 0 {
            out.push(val as u8);
            return;
        }
        out.push(((val & 0x7F) as u8) | 0x80);
        val >>= 7;
    }
}

#[inline]
pub fn read_varint(cur: &mut &[u8]) -> Option<u32> {
    let mut val = 0u32;
    let mut shift = 0u32;
    loop {
        let (&b, rest) = cur.split_first()?;
        *cur = rest;
        val |= u32::from(b & 0x7F) << shift;
        if (b & 0x80) == 0 {
            return Some(val);
        }
        shift += 7;
        if shift > 28 {
            return None;
        }
    }
}

#[inline]
pub fn pack_u16_indices_be(out: &mut Vec<u8>, values: &[u16], bits: usize) {
    let bits = bits.clamp(1, 64);
    let vals_per_long = 64 / bits;
    let mut i = 0usize;
    while i < values.len() {
        let end = (i + vals_per_long).min(values.len());
        let mut word = 0u64;
        let mut shift = 0usize;
        for &v in &values[i..end] {
            word |= u64::from(v) << shift;
            shift += bits;
        }
        out.extend_from_slice(&word.to_be_bytes());
        i += vals_per_long;
    }
}

#[inline]
pub fn pack_u32_values_be(out: &mut Vec<u8>, values: &[u32], bits: usize) {
    let bits = bits.clamp(1, 64);
    let vals_per_long = 64 / bits;
    let mut i = 0usize;
    while i < values.len() {
        let end = (i + vals_per_long).min(values.len());
        let mut word = 0u64;
        let mut shift = 0usize;
        for &v in &values[i..end] {
            word |= u64::from(v) << shift;
            shift += bits;
        }
        out.extend_from_slice(&word.to_be_bytes());
        i += vals_per_long;
    }
}

/// Computes and encodes the 3 Mojang 26.3 client-facing heightmaps directly into `0x2E`:
/// - `WORLD_SURFACE` (id = `1`): `!gs.air`
/// - `MOTION_BLOCKING` (id = `4`): `gs.motion || gs.fluid`
/// - `MOTION_BLOCKING_NO_LEAVES` (id = `5`): `gs.no_leaves || gs.fluid`
///
/// Uses top-down scanning with early termination once all 256 columns are resolved (~0.02 ms).
pub fn encode_client_heightmaps(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    num_sections: usize,
    top_non_air_sec: isize,
    sec_has_non_air: &[bool; 24],
    out: &mut Vec<u8>,
) {
    let height = num_sections * 16;
    let bits = (u32::BITS - (height as u32).leading_zeros()) as usize;
    let vals_per_long = 64 / bits;
    let num_longs = (256 + vals_per_long - 1) / vals_per_long;

    let mut ws = [0u16; 256];
    let mut mb = [0u16; 256];
    let mut mbnl = [0u16; 256];

    if top_non_air_sec >= 0 {
        let block_states = bundle.data.block_states();
        let mut rem_ws = 256usize;
        let mut rem_mb = 256usize;
        let mut rem_mbnl = 256usize;
        let mut sec_states = [0u32; 4096];

        for sec in (0..=(top_non_air_sec as usize)).rev() {
            if rem_ws == 0 && rem_mb == 0 && rem_mbnl == 0 {
                break;
            }
            if !sec_has_non_air[sec] {
                continue;
            }
            let Some(s) = proto.terrain.section(sec) else {
                continue;
            };
            let y_sec_base = sec * 16;
            let (pal, _, _, stor) = s.raw_palette_parts();
            if stor.is_none() {
                let st = pal.first().copied().unwrap_or(bundle.air_id);
                let gs = block_states.get(st);
                let is_ws = !gs.air;
                let is_mb = gs.motion || gs.fluid;
                let is_mbnl = gs.no_leaves || gs.fluid;
                if !is_ws && !is_mb && !is_mbnl {
                    continue;
                }
                let val = (y_sec_base + 16) as u16;
                for col in 0..256usize {
                    if is_ws && ws[col] == 0 {
                        ws[col] = val;
                        rem_ws -= 1;
                    }
                    if is_mb && mb[col] == 0 {
                        mb[col] = val;
                        rem_mb -= 1;
                    }
                    if is_mbnl && mbnl[col] == 0 {
                        mbnl[col] = val;
                        rem_mbnl -= 1;
                    }
                }
                continue;
            }

            s.fill_states(&mut sec_states);
            for ly in (0..16usize).rev() {
                if rem_ws == 0 && rem_mb == 0 && rem_mbnl == 0 {
                    break;
                }
                let val = (y_sec_base + ly + 1) as u16;
                let base = ly << 8;
                for col in 0..256usize {
                    if ws[col] != 0 && mb[col] != 0 && mbnl[col] != 0 {
                        continue;
                    }
                    let st = horizon_world::registry::BlockStateId(sec_states[base | col]);
                    let gs = block_states.get(st);
                    if gs.air {
                        continue;
                    }
                    if ws[col] == 0 {
                        ws[col] = val;
                        rem_ws -= 1;
                    }
                    if mb[col] == 0 && (gs.motion || gs.fluid) {
                        mb[col] = val;
                        rem_mb -= 1;
                    }
                    if mbnl[col] == 0 && (gs.no_leaves || gs.fluid) {
                        mbnl[col] = val;
                        rem_mbnl -= 1;
                    }
                }
            }
        }
    }

    if (bundle.wire_flags & WIRE_FLAG_HEIGHTMAPS_BINARY) != 0 {
        // Minecraft 1.21.5+ (Protocol 770+): binary VarInt-keyed heightmap map
        write_varint(out, 3);
        for (hm_id, vals) in [(1u32, &ws), (4u32, &mb), (5u32, &mbnl)] {
            write_varint(out, hm_id);
            write_varint(out, num_longs as u32);
            pack_u16_indices_be(out, vals, bits);
        }
    } else {
        // Minecraft 1.18.0 - 1.21.4 (Protocol 757..769): NBT CompoundTag heightmaps
        out.push(0x0A); // TAG_Compound
        if (bundle.wire_flags & WIRE_FLAG_NBT_NAMED_ROOT) != 0 {
            out.push(0x00);
            out.push(0x00); // Empty root name for <= 1.20.1 (Protocol <= 763)
        }
        for (name, vals) in [
            ("WORLD_SURFACE", &ws),
            ("MOTION_BLOCKING", &mb),
        ] {
            out.push(0x0C); // TAG_Long_Array
            let nb = name.as_bytes();
            out.extend_from_slice(&(nb.len() as u16).to_be_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(&(num_longs as i32).to_be_bytes());
            pack_u16_indices_be(out, vals, bits);
        }
        out.push(0x00); // TAG_End
    }
}

fn infer_be_type_from_block_name(name: &str) -> Option<&'static str> {
    match name {
        "minecraft:suspicious_sand" | "minecraft:suspicious_gravel" => Some("minecraft:brushable_block"),
        "minecraft:spawner" => Some("minecraft:mob_spawner"),
        "minecraft:trial_spawner" => Some("minecraft:trial_spawner"),
        "minecraft:vault" => Some("minecraft:vault"),
        "minecraft:chest" => Some("minecraft:chest"),
        "minecraft:trapped_chest" => Some("minecraft:trapped_chest"),
        "minecraft:ender_chest" => Some("minecraft:ender_chest"),
        "minecraft:barrel" => Some("minecraft:barrel"),
        "minecraft:decorated_pot" => Some("minecraft:decorated_pot"),
        "minecraft:bell" => Some("minecraft:bell"),
        "minecraft:campfire" | "minecraft:soul_campfire" => Some("minecraft:campfire"),
        "minecraft:lectern" => Some("minecraft:lectern"),
        "minecraft:chiseled_bookshelf" => Some("minecraft:chiseled_bookshelf"),
        "minecraft:beehive" | "minecraft:bee_nest" => Some("minecraft:beehive"),
        "minecraft:brewing_stand" => Some("minecraft:brewing_stand"),
        "minecraft:furnace" => Some("minecraft:furnace"),
        "minecraft:blast_furnace" => Some("minecraft:blast_furnace"),
        "minecraft:smoker" => Some("minecraft:smoker"),
        "minecraft:dispenser" => Some("minecraft:dispenser"),
        "minecraft:dropper" => Some("minecraft:dropper"),
        "minecraft:hopper" => Some("minecraft:hopper"),
        "minecraft:crafter" => Some("minecraft:crafter"),
        "minecraft:jukebox" => Some("minecraft:jukebox"),
        "minecraft:creaking_heart" => Some("minecraft:creaking_heart"),
        "minecraft:end_portal" => Some("minecraft:end_portal"),
        "minecraft:end_gateway" => Some("minecraft:end_gateway"),
        "minecraft:enchanting_table" => Some("minecraft:enchanting_table"),
        "minecraft:sculk_sensor" => Some("minecraft:sculk_sensor"),
        "minecraft:calibrated_sculk_sensor" => Some("minecraft:calibrated_sculk_sensor"),
        "minecraft:sculk_shrieker" => Some("minecraft:sculk_shrieker"),
        "minecraft:sculk_catalyst" => Some("minecraft:sculk_catalyst"),
        "minecraft:shulker_box" => Some("minecraft:shulker_box"),
        _ if name.ends_with("_shulker_box") => Some("minecraft:shulker_box"),
        _ if name.ends_with("_banner") => Some("minecraft:banner"),
        _ if name.ends_with("_hanging_sign") => Some("minecraft:hanging_sign"),
        _ if name.ends_with("_sign") => Some("minecraft:sign"),
        _ if name.ends_with("_bed") => Some("minecraft:bed"),
        _ if name.ends_with("_skull") || name.ends_with("_head") => Some("minecraft:skull"),
        _ => None,
    }
}

/// Encodes sanitized client-visible `BlockEntityInfo`s into `0x2E` so outer-ring passthrough
/// chunks display spinning mob spawners, signs, banners, decorated pots, bells, beds, and
/// archaeology blocks identically to vanilla — without ever leaking container contents, books,
/// vault/trial-spawner server configs, hive bees, or loot tables.
pub fn encode_visual_block_entities(
    proto: &ProtoChunk,
    bundle: &WasmWorldgenBundle,
    cx: i32,
    cz: i32,
    out: &mut Vec<u8>,
) {
    if bundle.be_type_ids.is_empty() || proto.block_entities.is_empty() {
        out.push(0x00);
        return;
    }

    let k_id = JavaString::from("id");
    let k_items = JavaString::from("Items");
    let k_loot = JavaString::from("LootTable");
    let k_loot_seed = JavaString::from("LootTableSeed");
    let k_item = JavaString::from("item");
    let k_record_item = JavaString::from("RecordItem");
    let k_book = JavaString::from("Book");
    let k_bees = JavaString::from("bees");
    let k_bees_legacy = JavaString::from("Bees");
    let k_config = JavaString::from("config");
    let k_server_data = JavaString::from("server_data");
    let k_shared_data = JavaString::from("shared_data");
    let reg = bundle.data.registry();

    let mut encoded: Vec<(u8, i16, u32, Option<Vec<u8>>)> = Vec::new();
    for &([bx, by, bz], ref bnbt) in proto.block_entities.iter().take(256) {
        if (bx >> 4) != cx || (bz >> 4) != cz {
            continue;
        }
        let raw_id = match bnbt.get(&k_id) {
            Some(NbtTag::String(s)) => {
                let st = s.to_string_lossy();
                if st.contains(':') {
                    Some(st)
                } else if !st.is_empty() {
                    Some(format!("minecraft:{st}"))
                } else {
                    None
                }
            }
            _ => None,
        };
        let be_key = match raw_id {
            Some(id) => id,
            None => {
                let st_id = proto.terrain.block(bx, by, bz);
                let Some(bname) = reg.state(st_id).map(|s| s.name.as_str()) else {
                    continue;
                };
                let Some(inferred) = infer_be_type_from_block_name(bname) else {
                    continue;
                };
                inferred.to_owned()
            }
        };
        let Some(&type_id) = bundle.be_type_ids.get(&be_key) else {
            continue;
        };

        let mut clean: NbtCompound = bnbt.clone();
        clean.remove(&k_items);
        clean.remove(&k_loot);
        clean.remove(&k_loot_seed);
        clean.remove(&k_item);
        clean.remove(&k_record_item);
        clean.remove(&k_book);
        clean.remove(&k_bees);
        clean.remove(&k_bees_legacy);
        clean.remove(&k_config);
        clean.remove(&k_server_data);
        clean.remove(&k_shared_data);
        if be_key == "minecraft:trial_spawner" || be_key == "minecraft:vault" {
            clean.clear();
        }

        let nbt_bytes = if clean.is_empty() {
            None
        } else {
            match nbt_write_network(&NbtTag::Compound(clean), NbtLimits::saved()) {
                Ok(b) => Some(b),
                Err(_) => None,
            }
        };
        let packed_xz = (((bx & 15) as u8) << 4) | ((bz & 15) as u8);
        encoded.push((packed_xz, by as i16, type_id, nbt_bytes));
    }

    let named_nbt = (bundle.wire_flags & WIRE_FLAG_NBT_NAMED_ROOT) != 0;
    write_varint(out, encoded.len() as u32);
    for (packed_xz, y, type_id, nbt_opt) in encoded {
        out.push(packed_xz);
        out.extend_from_slice(&y.to_be_bytes());
        write_varint(out, type_id);
        match nbt_opt {
            Some(bytes) if named_nbt && !bytes.is_empty() && bytes[0] == 0x0A => {
                out.push(0x0A);
                out.push(0x00);
                out.push(0x00);
                out.extend_from_slice(&bytes[1..]);
            }
            Some(bytes) => out.extend_from_slice(&bytes),
            None => out.push(0x00), // TAG_End = Optional.empty()
        }
    }
}

/// Lossless `ProtoChunk` reconstruction trailer appended after `ChunkData` inside
/// `MCP2` / `MCPZ` chunk blobs (`b"MCPV"` v1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpvTrailer {
    pub has_structure_start: bool,
    pub air_reverts: Vec<u32>,
    pub state_reverts: Vec<(u32, u32)>,
    pub world_surface_wg: [u64; 37],
    pub ocean_floor_wg: [u64; 37],
    pub postprocessing: Vec<Vec<u16>>,
    pub raw_biomes: Option<Vec<[u16; 64]>>,
}

impl McpvTrailer {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"MCPV");
        out.push(1); // version 1
        let mut flags = 0u8;
        if self.has_structure_start {
            flags |= 1;
        }
        if self.raw_biomes.is_some() {
            flags |= 2;
        }
        out.push(flags);

        write_varint(out, self.air_reverts.len() as u32);
        for &idx in &self.air_reverts {
            out.push((idx & 0xFF) as u8);
            out.push(((idx >> 8) & 0xFF) as u8);
            out.push(((idx >> 16) & 0xFF) as u8);
        }

        write_varint(out, self.state_reverts.len() as u32);
        for &(idx, old_state) in &self.state_reverts {
            out.push((idx & 0xFF) as u8);
            out.push(((idx >> 8) & 0xFF) as u8);
            out.push(((idx >> 16) & 0xFF) as u8);
            write_varint(out, old_state);
        }

        for &w in &self.world_surface_wg {
            out.extend_from_slice(&w.to_le_bytes());
        }
        for &w in &self.ocean_floor_wg {
            out.extend_from_slice(&w.to_le_bytes());
        }

        write_varint(out, self.postprocessing.len() as u32);
        for sec_marks in &self.postprocessing {
            write_varint(out, sec_marks.len() as u32);
            for &mark in sec_marks {
                out.extend_from_slice(&mark.to_le_bytes());
            }
        }

        if let Some(raw_biomes) = &self.raw_biomes {
            write_varint(out, raw_biomes.len() as u32);
            for sec in raw_biomes {
                for &b in sec {
                    out.extend_from_slice(&b.to_le_bytes());
                }
            }
        }
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut cur = bytes;
        if cur.len() < 6 || &cur[..4] != b"MCPV" {
            return None;
        }
        let version = cur[4];
        if version != 1 {
            return None;
        }
        let flags = cur[5];
        cur = &cur[6..];

        let air_len = read_varint(&mut cur)? as usize;
        if air_len > TOTAL_BLOCKS || air_len > cur.len() / 3 {
            return None;
        }
        let mut air_reverts = Vec::with_capacity(air_len);
        for _ in 0..air_len {
            let idx = u32::from(cur[0]) | (u32::from(cur[1]) << 8) | (u32::from(cur[2]) << 16);
            cur = &cur[3..];
            air_reverts.push(idx);
        }

        let state_len = read_varint(&mut cur)? as usize;
        if state_len > TOTAL_BLOCKS || state_len > cur.len() / 4 {
            return None;
        }
        let mut state_reverts = Vec::with_capacity(state_len);
        for _ in 0..state_len {
            if cur.len() < 3 {
                return None;
            }
            let idx = u32::from(cur[0]) | (u32::from(cur[1]) << 8) | (u32::from(cur[2]) << 16);
            cur = &cur[3..];
            let old = read_varint(&mut cur)?;
            state_reverts.push((idx, old));
        }

        if cur.len() < 37 * 8 * 2 {
            return None;
        }
        let mut world_surface_wg = [0u64; 37];
        for slot in &mut world_surface_wg {
            *slot = u64::from_le_bytes(cur[..8].try_into().ok()?);
            cur = &cur[8..];
        }
        let mut ocean_floor_wg = [0u64; 37];
        for slot in &mut ocean_floor_wg {
            *slot = u64::from_le_bytes(cur[..8].try_into().ok()?);
            cur = &cur[8..];
        }

        let pp_secs = read_varint(&mut cur)? as usize;
        if pp_secs > 64 || pp_secs > cur.len() {
            return None;
        }
        let mut postprocessing = Vec::with_capacity(pp_secs);
        for _ in 0..pp_secs {
            let mlen = read_varint(&mut cur)? as usize;
            if mlen > 4096 || mlen > cur.len() / 2 {
                return None;
            }
            let mut marks = Vec::with_capacity(mlen);
            for _ in 0..mlen {
                marks.push(u16::from_le_bytes([cur[0], cur[1]]));
                cur = &cur[2..];
            }
            postprocessing.push(marks);
        }

        let raw_biomes = if (flags & 2) != 0 {
            let bsecs = read_varint(&mut cur)? as usize;
            if bsecs == 0 || bsecs > 64 || bsecs > cur.len() / 128 {
                return None;
            }
            let mut vec = Vec::with_capacity(bsecs);
            for _ in 0..bsecs {
                let mut arr = [0u16; 64];
                for slot in &mut arr {
                    *slot = u16::from_le_bytes([cur[0], cur[1]]);
                    cur = &cur[2..];
                }
                vec.push(arr);
            }
            Some(vec)
        } else {
            None
        };

        Some(Self {
            has_structure_start: (flags & 1) != 0,
            air_reverts,
            state_reverts,
            world_surface_wg,
            ocean_floor_wg,
            postprocessing,
            raw_biomes,
        })
    }
}

/// Deterministic FNV-1a checksum over the undecorated `ProtoChunk` (`TERRAIN` status).
pub fn compute_undecorated_proto_fnv(
    proto: &ProtoChunk,
    world_surface_wg: &[u64; 37],
    ocean_floor_wg: &[u64; 37],
) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    let mut mix = |byte: u8| {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    };
    let mut states = [0u32; 4096];
    for sec in 0..NUM_SECTIONS {
        if let Some(s) = proto.terrain.section(sec) {
            if let Some(st) = s.uniform_state() {
                let b = st.0.to_le_bytes();
                let wide = b[2] != 0 || b[3] != 0;
                for _ in 0..4096 {
                    mix(b[0]);
                    mix(b[1]);
                    if wide {
                        mix(b[2]);
                        mix(b[3]);
                    }
                }
            } else {
                s.fill_states(&mut states);
                for &v in &states {
                    let b = v.to_le_bytes();
                    mix(b[0]);
                    mix(b[1]);
                    if b[2] != 0 || b[3] != 0 {
                        mix(b[2]);
                        mix(b[3]);
                    }
                }
            }
        }
    }
    for &w in world_surface_wg.iter().chain(ocean_floor_wg.iter()) {
        for b in w.to_le_bytes() {
            mix(b);
        }
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_be_type_fixes_trapped_chest_and_new_blocks() {
        assert_eq!(
            infer_be_type_from_block_name("minecraft:trapped_chest"),
            Some("minecraft:trapped_chest")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:chest"),
            Some("minecraft:chest")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:end_portal"),
            Some("minecraft:end_portal")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:creaking_heart"),
            Some("minecraft:creaking_heart")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:jukebox"),
            Some("minecraft:jukebox")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:crafter"),
            Some("minecraft:crafter")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:shulker_box"),
            Some("minecraft:shulker_box")
        );
        assert_eq!(
            infer_be_type_from_block_name("minecraft:purple_shulker_box"),
            Some("minecraft:shulker_box")
        );
    }

    #[test]
    fn mcpv_decode_rejects_oom_state_len() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"MCPV");
        buf.push(1); // version
        buf.push(0); // flags
        write_varint(&mut buf, 0); // air_len = 0
        write_varint(&mut buf, 90_000); // state_len = 90000 with 0 trailing bytes!
        assert!(McpvTrailer::decode(&buf).is_none());
    }
}
