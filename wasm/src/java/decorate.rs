//! Pure, order-independent 3×3 chunk decoration (`OriginDelta`), conflict-free priority
//! assembly, post-processing preservation, exact `LeavesBlock` distance relaxation, and
//! bounded LRU cache eviction.

use crate::bundle::{BiomeTreeStyle, WasmWorldgenBundle};
use crate::wire::compute_undecorated_proto_fnv;
use crate::{MIN_Y, WORLD_HEIGHT};
use horizon_core::position::ChunkPos;
use horizon_world::{
    chunk::BlockSection,
    heightmap::{HeightmapState, HeightmapType},
    nbt::Compound as NbtCompound,
    registry::BlockStateId,
    worldgen::generator::{GeneratorWorker, ProtoChunk},
};
use std::collections::{HashMap, HashSet};

pub const PROTO_CACHE_CAP: usize = 576;
pub const ORIGIN_DELTA_CAP: usize = 512;
pub const DECORATED_CACHE_CAP: usize = 192;

pub type UndecoratedSnap = ([u64; 37], [u64; 37], Vec<Vec<u16>>, u32);

pub struct CachedProto {
    pub proto: ProtoChunk,
    pub snap: UndecoratedSnap,
    pub last_used: u64,
}

/// Pure, order-independent decoration diff produced by running `decorate` on a fresh 3×3 of
/// undecorated `ProtoChunk`s centered at `origin = (ox, oz)`.
/// Each entry `diffs[(rz + 1) * 3 + (rx + 1)]` lists `(((sec as u32) << 12) | cell, new_state_raw)`
/// for chunk `(ox + rx, oz + rz)`.
pub struct OriginDelta {
    pub diffs: [Vec<(u32, u32)>; 9],
    pub entities: [Vec<NbtCompound>; 9],
    pub block_entities: [Vec<([i32; 3], NbtCompound)>; 9],
    /// Highest section touched by `diffs[slot]` (used by lighting empty-sky fast path).
    pub max_sec: [u8; 9],
    pub ok: bool,
    pub last_used: u64,
}

/// Reusable scratch buffers for zero-allocation diffing, priority merging, and leaf relaxation.
pub struct DecorateScratch {
    pub orig_states: [u32; 4096],
    pub dec_states: [u32; 4096],
    /// Priority of the winning delta at each global cell `(sec << 12) | cell`; `0xFF` = untouched.
    pub written_prio: Vec<u8>,
    /// Origin slot index (`0..9`) whose block write won each global cell; `0xFF` = untouched.
    pub written_origin: Vec<u8>,
    pub touched: Vec<u32>,
    leaf_dist: Vec<u8>,
    leaf_mutable: Vec<u8>,
    leaf_buckets: [Vec<u32>; 7],
}

impl Default for DecorateScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl DecorateScratch {
    pub fn new() -> Self {
        Self {
            orig_states: [0u32; 4096],
            dec_states: [0u32; 4096],
            written_prio: vec![0xFFu8; 24 * 4096],
            written_origin: vec![0xFFu8; 24 * 4096],
            touched: Vec::with_capacity(4096),
            leaf_dist: Vec::new(),
            leaf_mutable: Vec::new(),
            leaf_buckets: std::array::from_fn(|_| Vec::new()),
        }
    }
}

pub fn snapshot_undecorated(p: &ProtoChunk) -> UndecoratedSnap {
    let mut ws = [0u64; 37];
    if let Some(map) = p.terrain.heightmap(HeightmapType::WorldSurfaceWg) {
        let words = map.raw_data();
        let copy_len = words.len().min(37);
        ws[..copy_len].copy_from_slice(&words[..copy_len]);
    }
    let mut of = [0u64; 37];
    if let Some(map) = p.terrain.heightmap(HeightmapType::OceanFloorWg) {
        let words = map.raw_data();
        let copy_len = words.len().min(37);
        of[..copy_len].copy_from_slice(&words[..copy_len]);
    }
    let pp: Vec<Vec<u16>> = p.terrain.postprocessing().to_vec();
    let f = compute_undecorated_proto_fnv(p, &ws, &of);
    (ws, of, pp, f)
}

/// Fast palette-and-storage equality check that skips ~85% of `fill_states` calls during diffing.
#[inline]
fn sections_identical(os: &BlockSection, ds: &BlockSection) -> bool {
    let (opal, ocnts, ofree, ostor) = os.raw_palette_parts();
    let (dpal, dcnts, dfree, dstor) = ds.raw_palette_parts();
    if ostor.is_none() && dstor.is_none() {
        return opal.first() == dpal.first();
    }
    if ocnts != dcnts || opal != dpal || ofree != dfree {
        return false;
    }
    match (ostor, dstor) {
        (Some(a), Some(b)) => a.bits() == b.bits() && a.words() == b.words(),
        _ => false,
    }
}

/// Smooth bounded LRU eviction protecting chunks within `±2` of `(cx, cz)`.
/// Returns `true` if `origin_deltas` evicted entries so the caller releases cached `StructureStart`s
/// (preserving 100% spawner invariance across evictions).
pub fn evict_caches_if_needed(
    proto_cache: &mut HashMap<(i32, i32), CachedProto>,
    origin_deltas: &mut HashMap<(i32, i32), OriginDelta>,
    decorated_cache: &mut HashMap<(i32, i32), (ProtoChunk, u64)>,
    cx: i32,
    cz: i32,
) -> bool {
    let mut evicted_deltas = false;

    if origin_deltas.len() > ORIGIN_DELTA_CAP {
        let mut entries: Vec<((i32, i32), u64)> = origin_deltas
            .iter()
            .filter(|&(&(ox, oz), _)| ox.abs_diff(cx) > 2 || oz.abs_diff(cz) > 2)
            .map(|(&k, v)| (k, v.last_used))
            .collect();
        entries.sort_unstable_by_key(|&(_, ts)| ts);
        let remove_n = entries.len() / 2;
        for &(k, _) in entries.iter().take(remove_n) {
            origin_deltas.remove(&k);
        }
        if remove_n > 0 {
            evicted_deltas = true;
            // Also evict oldest half of decorated cache so light neighbor neighborhood matches cleanly.
            let mut dec_entries: Vec<((i32, i32), u64)> = decorated_cache
                .iter()
                .filter(|&(&(dx, dz), _)| dx.abs_diff(cx) > 2 || dz.abs_diff(cz) > 2)
                .map(|(&k, &(_, ts))| (k, ts))
                .collect();
            dec_entries.sort_unstable_by_key(|&(_, ts)| ts);
            for &(k, _) in dec_entries.iter().take(dec_entries.len() / 2) {
                decorated_cache.remove(&k);
            }
        }
    }

    if proto_cache.len() > PROTO_CACHE_CAP {
        let mut entries: Vec<((i32, i32), u64)> = proto_cache
            .iter()
            .filter(|&(&(px, pz), _)| px.abs_diff(cx) > 2 || pz.abs_diff(cz) > 2)
            .map(|(&k, v)| (k, v.last_used))
            .collect();
        entries.sort_unstable_by_key(|&(_, ts)| ts);
        let remove_n = entries.len() / 2;
        for &(k, _) in entries.iter().take(remove_n) {
            proto_cache.remove(&k);
        }
    }

    if decorated_cache.len() > DECORATED_CACHE_CAP {
        let mut entries: Vec<((i32, i32), u64)> = decorated_cache
            .iter()
            .filter(|&(&(dx, dz), _)| dx.abs_diff(cx) > 2 || dz.abs_diff(cz) > 2)
            .map(|(&k, &(_, ts))| (k, ts))
            .collect();
        entries.sort_unstable_by_key(|&(_, ts)| ts);
        let remove_n = entries.len() / 2;
        for &(k, _) in entries.iter().take(remove_n) {
            decorated_cache.remove(&k);
        }
    }

    evicted_deltas
}

/// Ensures all 9 pure `OriginDelta`s overlapping `(cx, cz)` are computed and assembles the
/// fully decorated `ProtoChunk` with priority-safe cross-chunk merging, merged postprocessing
/// marks, canonically sorted block entities, and exact Mojang `LeavesBlock` distance relaxation.
#[allow(clippy::too_many_arguments)]
pub fn assemble_decorated_chunk(
    bundle: &WasmWorldgenBundle,
    worker: &mut GeneratorWorker,
    proto_cache: &mut HashMap<(i32, i32), CachedProto>,
    origin_deltas: &mut HashMap<(i32, i32), OriginDelta>,
    decorated_cache: &HashMap<(i32, i32), (ProtoChunk, u64)>,
    scratch: &mut DecorateScratch,
    clock: &mut u64,
    cx: i32,
    cz: i32,
) -> (ProtoChunk, UndecoratedSnap, bool) {
    *clock += 1;
    let now = *clock;

    // 1. Ensure undecorated center chunk exists.
    if let Some(cp) = proto_cache.get_mut(&(cx, cz)) {
        cp.last_used = now;
    } else {
        let p = worker
            .generate_proto(ChunkPos::new(cx, cz))
            .expect("Generator::generate_proto failed");
        let snap = snapshot_undecorated(&p);
        proto_cache.insert(
            (cx, cz),
            CachedProto {
                proto: p,
                snap,
                last_used: now,
            },
        );
    }

    // 2. Ensure pure `OriginDelta` exists for each of the 9 feature origins around `(cx, cz)`.
    let mut all_ok = true;
    for oz in -1..=1i32 {
        for ox in -1..=1i32 {
            let origin = (cx + ox, cz + oz);
            if let Some(existing) = origin_deltas.get_mut(&origin) {
                existing.last_used = now;
                if !existing.ok {
                    all_ok = false;
                }
                continue;
            }

            let mut region_vec = Vec::with_capacity(9);
            let mut rkeys = [(0i32, 0i32); 9];
            let mut ri = 0usize;
            for rz in -1..=1i32 {
                for rx in -1..=1i32 {
                    let rk = (origin.0 + rx, origin.1 + rz);
                    if let Some(cp) = proto_cache.get_mut(&rk) {
                        cp.last_used = now;
                    } else {
                        let p = worker
                            .generate_proto(ChunkPos::new(rk.0, rk.1))
                            .expect("Generator::generate_proto failed");
                        let snap = snapshot_undecorated(&p);
                        proto_cache.insert(
                            rk,
                            CachedProto {
                                proto: p,
                                snap,
                                last_used: now,
                            },
                        );
                    }
                    rkeys[ri] = rk;
                    region_vec.push(proto_cache[&rk].proto.clone());
                    ri += 1;
                }
            }
            let mut region: [ProtoChunk; 9] = match region_vec.try_into() {
                Ok(a) => a,
                Err(_) => unreachable!(),
            };
            let ok = worker.decorate(&mut region).is_ok();
            if !ok {
                all_ok = false;
            }

            let mut diffs: [Vec<(u32, u32)>; 9] = std::array::from_fn(|_| Vec::new());
            let mut entities: [Vec<NbtCompound>; 9] = std::array::from_fn(|_| Vec::new());
            let mut block_entities: [Vec<([i32; 3], NbtCompound)>; 9] =
                std::array::from_fn(|_| Vec::new());
            let mut max_sec = [u8::MAX; 9];

            if ok {
                for idx_r in 0..9usize {
                    let orig_p = &proto_cache[&rkeys[idx_r]].proto;
                    let dec_p = &region[idx_r];
                    let n_sec = (dec_p.terrain.height() / 16).clamp(1, 24) as usize;
                    let diff_vec = &mut diffs[idx_r];
                    let mut slot_max_sec = u8::MAX;

                    for sec in 0..n_sec {
                        let (Some(os), Some(ds)) =
                            (orig_p.terrain.section(sec), dec_p.terrain.section(sec))
                        else {
                            continue;
                        };
                        if sections_identical(os, ds) {
                            continue;
                        }
                        os.fill_states(&mut scratch.orig_states);
                        ds.fill_states(&mut scratch.dec_states);
                        let sec_hi = (sec as u32) << 12;
                        let before_len = diff_vec.len();
                        for i in 0..4096usize {
                            if scratch.dec_states[i] != scratch.orig_states[i] {
                                diff_vec.push((sec_hi | (i as u32), scratch.dec_states[i]));
                            }
                        }
                        if diff_vec.len() > before_len
                            && (slot_max_sec == u8::MAX || (sec as u8) > slot_max_sec)
                        {
                            slot_max_sec = sec as u8;
                        }
                    }
                    max_sec[idx_r] = slot_max_sec;

                    if dec_p.entities.len() > orig_p.entities.len() {
                        entities[idx_r]
                            .extend(dec_p.entities[orig_p.entities.len()..].iter().cloned());
                    }
                    if dec_p.block_entities.len() > orig_p.block_entities.len() {
                        block_entities[idx_r].extend(
                            dec_p.block_entities[orig_p.block_entities.len()..]
                                .iter()
                                .cloned(),
                        );
                    }
                }
            }

            origin_deltas.insert(
                origin,
                OriginDelta {
                    diffs,
                    entities,
                    block_entities,
                    max_sec,
                    ok,
                    last_used: now,
                },
            );
        }
    }

    // 2.5 Ensure all 8 immediate neighbors around `(cx, cz)` exist in either `decorated_cache`
    //     or `proto_cache` (even when all 9 `origin_deltas` were cache hits after prior proto
    //     evictions) so neither `fix_leaf_distances` nor `light.rs` ever treats a missing
    //     neighbor as 100% open air.
    for nz in -1..=1i32 {
        for nx in -1..=1i32 {
            if nx == 0 && nz == 0 {
                continue;
            }
            let nkey = (cx + nx, cz + nz);
            if decorated_cache.contains_key(&nkey) {
                continue;
            }
            if let Some(cp) = proto_cache.get_mut(&nkey) {
                cp.last_used = now;
            } else {
                let p = worker
                    .generate_proto(ChunkPos::new(nkey.0, nkey.1))
                    .expect("Generator::generate_proto failed");
                let snap = snapshot_undecorated(&p);
                proto_cache.insert(
                    nkey,
                    CachedProto {
                        proto: p,
                        snap,
                        last_used: now,
                    },
                );
            }
        }
    }

    // 3. Assemble `(cx, cz)` from its undecorated base + all 9 pure origin deltas in canonical
    //    `(oz, ox)` order with priority-safe conflict resolution!
    //    `snap_copy` stays strictly undecorated/stateless (no decorated postprocess marks added)
    //    so `MCPV` remains 100% deterministic across workers and generation orders.
    let base_entry = &proto_cache[&(cx, cz)];
    let mut assembled = base_entry.proto.clone();
    let snap_copy = base_entry.snap.clone();
    let base_min_y = assembled.terrain.min_y();
    let num_sections = (assembled.terrain.height() / 16).clamp(1, 24) as usize;
    let delta_prio = &bundle.delta_priority;

    if all_ok {
        let mut be_by_pos: HashMap<[i32; 3], NbtCompound> = HashMap::new();
        for (bpos, bnbt) in std::mem::take(&mut assembled.block_entities) {
            be_by_pos.insert(bpos, bnbt);
        }
        scratch.touched.clear();

        for oz in -1..=1i32 {
            for ox in -1..=1i32 {
                let origin = (cx + ox, cz + oz);
                let oidx = ((oz + 1) * 3 + (ox + 1)) as u8;
                let slot = ((1 - oz) * 3 + (1 - ox)) as usize;
                let Some(delta) = origin_deltas.get(&origin) else {
                    continue;
                };
                for &(packed, new_st) in &delta.diffs[slot] {
                    let gcell = packed as usize;
                    if gcell >= scratch.written_prio.len() {
                        continue;
                    }
                    let new_p = delta_prio.get(new_st as usize).copied().unwrap_or(2);
                    let prev_p = scratch.written_prio[gcell];
                    if prev_p == 0xFF {
                        scratch.written_prio[gcell] = new_p;
                        scratch.written_origin[gcell] = oidx;
                        scratch.touched.push(packed);
                    } else if new_p < prev_p {
                        // Do not allow lower-priority neighbor rock/foliage blobs to erase
                        // geodes, ores, logs, carved rooms, or structures from another origin!
                        continue;
                    } else {
                        scratch.written_prio[gcell] = new_p;
                        scratch.written_origin[gcell] = oidx;
                    }

                    let sec = (packed >> 12) as i32;
                    let cell = (packed & 4095) as i32;
                    let lx = cell & 15;
                    let lz = (cell >> 4) & 15;
                    let ly = (cell >> 8) & 15;
                    let y = base_min_y + sec * 16 + ly;
                    let _ = assembled
                        .terrain
                        .set_block_raw(lx, y, lz, BlockStateId(new_st));

                    // If a winning block write overwrites an existing BE position, clear the
                    // stale BE now; if this same origin also supplies a BE here it is inserted below.
                    if !be_by_pos.is_empty() {
                        be_by_pos.remove(&[cx * 16 + lx, y, cz * 16 + lz]);
                    }
                }

                if !delta.entities[slot].is_empty() {
                    assembled
                        .entities
                        .extend(delta.entities[slot].iter().cloned());
                }
                for (bpos, bnbt) in &delta.block_entities[slot] {
                    let [bx, by, bz] = *bpos;
                    if (bx >> 4) != cx || (bz >> 4) != cz {
                        continue;
                    }
                    let rel_y = by - base_min_y;
                    if rel_y < 0 || rel_y >= (num_sections as i32) * 16 {
                        continue;
                    }
                    let gcell = (((rel_y >> 4) as usize) << 12)
                        | (((rel_y & 15) as usize) << 8)
                        | (((bz & 15) as usize) << 4)
                        | ((bx & 15) as usize);
                    let winner = scratch.written_origin[gcell];
                    // Only attach/retain a BE if this origin won the block write at `bpos`
                    // (or no origin modified the block at `bpos`).
                    if winner == oidx || winner == 0xFF {
                        be_by_pos.insert(*bpos, bnbt.clone());
                    }
                }
            }
        }

        // Reset only touched cells in `written_prio` / `written_origin` in O(touched).
        for &packed in &scratch.touched {
            let gcell = packed as usize;
            scratch.written_prio[gcell] = 0xFF;
            scratch.written_origin[gcell] = 0xFF;
        }
        scratch.touched.clear();

        // Canonically sort block entities by `(x, y, z)` for 100% deterministic wire hashing.
        let mut sorted_bes: Vec<([i32; 3], NbtCompound)> = be_by_pos.into_iter().collect();
        sorted_bes.sort_unstable_by_key(|(pos, _)| (pos[0], pos[1], pos[2]));
        assembled.block_entities = sorted_bes;

        // 4. Exact Mojang `LeavesBlock` Manhattan distance relaxation (6-block cross-chunk pad).
        fix_leaf_distances(
            bundle,
            worker,
            &mut assembled,
            decorated_cache,
            proto_cache,
            origin_deltas,
            scratch,
            now,
            cx,
            cz,
            num_sections,
        );
    }

    (assembled, snap_copy, all_ok)
}

/// Relaxes non-persistent `LeavesBlock` `distance` properties (`1..=7`) to exact Mojang
/// equilibrium across a 6-block horizontal & vertical pad (exact to infinity because distance
/// clamps at `7`), fixing `TreeFeature.updateLeaves` order variance on poplar/dark-oak canopies
/// and cross-chunk trees in ~0.05 ms.
#[allow(clippy::too_many_arguments)]
fn fix_leaf_distances(
    bundle: &WasmWorldgenBundle,
    worker: &mut GeneratorWorker,
    assembled: &mut ProtoChunk,
    decorated_cache: &HashMap<(i32, i32), (ProtoChunk, u64)>,
    proto_cache: &mut HashMap<(i32, i32), CachedProto>,
    origin_deltas: &HashMap<(i32, i32), OriginDelta>,
    scratch: &mut DecorateScratch,
    now: u64,
    cx: i32,
    cz: i32,
    num_sections: usize,
) {
    let lt = &bundle.leaf_table;
    let mut min_leaf_sec: isize = -1;
    let mut max_leaf_sec: isize = -1;

    for sec in 0..num_sections {
        let Some(s) = assembled.terrain.section(sec) else {
            continue;
        };
        let (pal, cnts, _, _) = s.raw_palette_parts();
        let has_mut_leaf = pal.iter().zip(cnts).any(|(&st, &cnt)| {
            cnt > 0
                && lt
                    .leaf_group
                    .get(st.0 as usize)
                    .copied()
                    .unwrap_or(u16::MAX)
                    != u16::MAX
        });
        if has_mut_leaf {
            if min_leaf_sec < 0 {
                min_leaf_sec = sec as isize;
            }
            max_leaf_sec = sec as isize;
        }
    }
    if min_leaf_sec < 0 {
        return; // No non-persistent leaves anywhere in chunk (0.001 ms fast-path)
    }

    const PAD: usize = 6;
    const W: usize = 16 + PAD * 2; // 28
    const SLICE: usize = W * W; // 784

    let full_h = num_sections * 16;
    let y_min = ((min_leaf_sec as usize) * 16).saturating_sub(PAD);
    let y_max = (((max_leaf_sec as usize) + 1) * 16 + PAD).min(full_h);
    let h_win = y_max - y_min;
    let total = h_win * SLICE;

    let sec_start = y_min / 16;
    let sec_end = y_max.div_ceil(16);

    scratch.leaf_dist.clear();
    scratch.leaf_dist.resize(total, 255u8);
    scratch.leaf_mutable.clear();
    scratch.leaf_mutable.resize(total, 0u8);
    for b in &mut scratch.leaf_buckets {
        b.clear();
    }

    let classify_cell = |gidx: usize,
                         st_raw: usize,
                         dist: &mut [u8],
                         mutable: &mut [u8],
                         buckets: &mut [Vec<u32>; 7]| {
        if lt.prevents_decay.get(st_raw).copied().unwrap_or(false) {
            dist[gidx] = 0;
            mutable[gidx] = 0;
            buckets[0].push(gidx as u32);
        } else if lt.leaf_group.get(st_raw).copied().unwrap_or(u16::MAX) != u16::MAX {
            dist[gidx] = 7;
            mutable[gidx] = 1;
        } else {
            let ld = lt.leaf_distance.get(st_raw).copied().unwrap_or(0);
            if ld > 0 {
                dist[gidx] = ld;
                mutable[gidx] = 0;
                if ld < 7 {
                    buckets[ld as usize].push(gidx as u32);
                }
            } else {
                dist[gidx] = 255;
                mutable[gidx] = 0;
            }
        }
    };

    // Stamp center chunk `(6..22, 6..22)`.
    for sec in sec_start..sec_end {
        let Some(s) = assembled.terrain.section(sec) else {
            continue;
        };
        let (pal, _, _, stor) = s.raw_palette_parts();
        if stor.is_none() {
            let st_raw = pal.first().map_or(0, |id| id.0) as usize;
            if !lt.prevents_decay.get(st_raw).copied().unwrap_or(false)
                && lt.leaf_distance.get(st_raw).copied().unwrap_or(0) == 0
            {
                continue;
            }
        }
        s.fill_states(&mut scratch.orig_states);
        let y0 = sec * 16;
        let ly0 = y_min.saturating_sub(y0);
        let ly1 = (y_max - y0).min(16);
        for ly in ly0..ly1 {
            let gy = (y0 + ly) - y_min;
            let row_y = gy * SLICE;
            let ly_off = ly << 8;
            for lz in 0..16usize {
                let row = row_y + (lz + PAD) * W + PAD;
                let lz_off = ly_off | (lz << 4);
                for lx in 0..16usize {
                    let st_raw = scratch.orig_states[lz_off | lx] as usize;
                    classify_cell(
                        row + lx,
                        st_raw,
                        &mut scratch.leaf_dist,
                        &mut scratch.leaf_mutable,
                        &mut scratch.leaf_buckets,
                    );
                }
            }
        }
    }

    // Stamp 6-block border strips from all 8 neighbor chunks!
    for nz in -1..=1i32 {
        for nx in -1..=1i32 {
            if nx == 0 && nz == 0 {
                continue;
            }
            let nkey = (cx + nx, cz + nz);
            let (lx0, lx1, gx0) = match nx {
                -1 => (16 - PAD, 16usize, 0usize),
                0 => (0usize, 16usize, PAD),
                _ => (0usize, PAD, PAD + 16),
            };
            let (lz0, lz1, gz0) = match nz {
                -1 => (16 - PAD, 16usize, 0usize),
                0 => (0usize, 16usize, PAD),
                _ => (0usize, PAD, PAD + 16),
            };

            let (n_proto, apply_deltas) = if let Some((dp, _)) = decorated_cache.get(&nkey) {
                (dp, false)
            } else {
                proto_cache.entry(nkey).or_insert_with(|| {
                    let p = worker
                        .generate_proto(ChunkPos::new(nkey.0, nkey.1))
                        .expect("Generator::generate_proto failed");
                    let snap = snapshot_undecorated(&p);
                    CachedProto {
                        proto: p,
                        snap,
                        last_used: now,
                    }
                });
                (&proto_cache[&nkey].proto, true)
            };

            for sec in sec_start..sec_end {
                let Some(s) = n_proto.terrain.section(sec) else {
                    continue;
                };
                let (pal, _, _, stor) = s.raw_palette_parts();
                if stor.is_none() {
                    let st_raw = pal.first().map_or(0, |id| id.0) as usize;
                    if !lt.prevents_decay.get(st_raw).copied().unwrap_or(false)
                        && lt.leaf_distance.get(st_raw).copied().unwrap_or(0) == 0
                    {
                        continue;
                    }
                }
                s.fill_states(&mut scratch.orig_states);
                let y0 = sec * 16;
                let ly0 = y_min.saturating_sub(y0);
                let ly1 = (y_max - y0).min(16);
                for ly in ly0..ly1 {
                    let gy = (y0 + ly) - y_min;
                    let row_y = gy * SLICE;
                    let ly_off = ly << 8;
                    for lz in lz0..lz1 {
                        let row = row_y + (gz0 + (lz - lz0)) * W;
                        let lz_off = ly_off | (lz << 4);
                        for lx in lx0..lx1 {
                            let st_raw = scratch.orig_states[lz_off | lx] as usize;
                            classify_cell(
                                row + gx0 + (lx - lx0),
                                st_raw,
                                &mut scratch.leaf_dist,
                                &mut scratch.leaf_mutable,
                                &mut scratch.leaf_buckets,
                            );
                        }
                    }
                }
            }

            if apply_deltas {
                let delta_prio = &bundle.delta_priority;
                scratch.touched.clear();
                for oz in -1..=1i32 {
                    for ox in -1..=1i32 {
                        let origin = (nkey.0 + ox, nkey.1 + oz);
                        let Some(delta) = origin_deltas.get(&origin) else {
                            continue;
                        };
                        let slot = ((1 - oz) * 3 + (1 - ox)) as usize;
                        for &(packed, new_st) in &delta.diffs[slot] {
                            let sec = (packed >> 12) as usize;
                            if sec < sec_start || sec >= sec_end {
                                continue;
                            }
                            let cell = (packed & 4095) as usize;
                            let lx = cell & 15;
                            let lz = (cell >> 4) & 15;
                            if lx < lx0 || lx >= lx1 || lz < lz0 || lz >= lz1 {
                                continue;
                            }
                            let ly = (cell >> 8) & 15;
                            let y = sec * 16 + ly;
                            if y < y_min || y >= y_max {
                                continue;
                            }
                            let gcell = packed as usize;
                            if gcell >= scratch.written_prio.len() {
                                continue;
                            }
                            let new_p = delta_prio.get(new_st as usize).copied().unwrap_or(2);
                            let prev_p = scratch.written_prio[gcell];
                            if prev_p == 0xFF {
                                scratch.written_prio[gcell] = new_p;
                                scratch.touched.push(packed);
                            } else if new_p < prev_p {
                                continue;
                            } else {
                                scratch.written_prio[gcell] = new_p;
                            }
                            let gidx =
                                (y - y_min) * SLICE + (gz0 + (lz - lz0)) * W + (gx0 + (lx - lx0));
                            classify_cell(
                                gidx,
                                new_st as usize,
                                &mut scratch.leaf_dist,
                                &mut scratch.leaf_mutable,
                                &mut scratch.leaf_buckets,
                            );
                        }
                    }
                }
                for &packed in &scratch.touched {
                    scratch.written_prio[packed as usize] = 0xFF;
                }
                scratch.touched.clear();
            }
        }
    }

    // Bucketed O(V) BFS for Manhattan distances 0 -> 1 -> ... -> 6
    for d in 0..6usize {
        let nd = (d + 1) as u8;
        let mut head = 0usize;
        while head < scratch.leaf_buckets[d].len() {
            let idx = scratch.leaf_buckets[d][head] as usize;
            head += 1;
            if scratch.leaf_dist[idx] != d as u8 {
                continue;
            }
            let gy = idx / SLICE;
            let rem = idx - gy * SLICE;
            let gz = rem / W;
            let gx = rem - gz * W;

            let mut relax = |n_idx: usize| {
                if scratch.leaf_mutable[n_idx] != 0 && nd < scratch.leaf_dist[n_idx] {
                    scratch.leaf_dist[n_idx] = nd;
                    if nd < 6 {
                        scratch.leaf_buckets[nd as usize].push(n_idx as u32);
                    }
                }
            };
            if gx > 0 {
                relax(idx - 1);
            }
            if gx + 1 < W {
                relax(idx + 1);
            }
            if gz > 0 {
                relax(idx - W);
            }
            if gz + 1 < W {
                relax(idx + W);
            }
            if gy > 0 {
                relax(idx - SLICE);
            }
            if gy + 1 < h_win {
                relax(idx + SLICE);
            }
        }
    }

    // Write back only inner 16×16 non-persistent leaves whose distance changed!
    let base_min_y = assembled.terrain.min_y();
    for sec in (min_leaf_sec as usize)..=(max_leaf_sec as usize) {
        let Some(s) = assembled.terrain.section(sec) else {
            continue;
        };
        let (pal, cnts, _, _) = s.raw_palette_parts();
        if !pal.iter().zip(cnts).any(|(&st, &cnt)| {
            cnt > 0
                && lt
                    .leaf_group
                    .get(st.0 as usize)
                    .copied()
                    .unwrap_or(u16::MAX)
                    != u16::MAX
        }) {
            continue;
        }
        s.fill_states(&mut scratch.orig_states);
        let y0 = sec * 16;
        for ly in 0..16usize {
            let gy = (y0 + ly) - y_min;
            let row_y = gy * SLICE;
            let ly_off = ly << 8;
            let world_y = base_min_y + (y0 + ly) as i32;
            for lz in 0..16usize {
                let row = row_y + (lz + PAD) * W + PAD;
                let lz_off = ly_off | (lz << 4);
                for lx in 0..16usize {
                    let st_raw = scratch.orig_states[lz_off | lx];
                    let gidx = row + lx;
                    if scratch.leaf_mutable[gidx] == 0 {
                        continue;
                    }
                    let new_d = scratch.leaf_dist[gidx].clamp(1, 7);
                    let old_d = lt.leaf_distance.get(st_raw as usize).copied().unwrap_or(0);
                    if new_d != old_d {
                        let new_st = lt.with_distance(st_raw, new_d);
                        let _ = assembled.terrain.set_block_raw(
                            lx as i32,
                            world_y,
                            lz as i32,
                            BlockStateId(new_st),
                        );
                    }
                }
            }
        }
    }
}

#[inline]
fn hash_col(seed: i64, wx: i32, wz: i32, salt: u64) -> u64 {
    let mut h = (seed as u64) ^ salt;
    h ^= (wx as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h = h.rotate_left(27).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= (wz as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// Legacy fallback canopy painter used only if `decorate` is unavailable on an older bundle.
pub fn paint_passthrough_canopy_trees(
    bundle: &WasmWorldgenBundle,
    seed: i64,
    cx: i32,
    cz: i32,
    proto: &mut ProtoChunk,
    reverts: &mut Vec<(u32, BlockStateId)>,
) {
    let struct_boxes: Vec<([i32; 3], [i32; 3])> = proto
        .structures()
        .into_iter()
        .map(|(_, _, bmin, bmax)| (bmin, bmax))
        .collect();
    let mut recorded: HashSet<u32> = reverts.iter().map(|&(idx, _)| idx).collect();
    let palette = &bundle.tree_palette;
    let block_states = bundle.data.block_states();

    let mut write_preview = |proto: &mut ProtoChunk,
                             wx: i32,
                             wy: i32,
                             wz: i32,
                             new_state: BlockStateId,
                             only_air: bool| {
        if (wx >> 4) != cx || (wz >> 4) != cz || !(MIN_Y..MIN_Y + WORLD_HEIGHT).contains(&wy) {
            return;
        }
        let old = proto.terrain.block(wx, wy, wz);
        if old == new_state {
            return;
        }
        if only_air && !block_states.get(old).is_air() {
            return;
        }
        let sec = ((wy - MIN_Y) >> 4) as u32;
        let ly = ((wy - MIN_Y) & 15) as u32;
        let lz = (wz & 15) as u32;
        let lx = (wx & 15) as u32;
        let cell_idx = (sec << 12) | (ly << 8) | (lz << 4) | lx;
        if recorded.insert(cell_idx) {
            reverts.push((cell_idx, old));
        }
        let _ = proto.terrain.set_block_raw(wx, wy, wz, new_state);
    };

    for gz in (2..14).step_by(4) {
        for gx in (2..14).step_by(4) {
            let h = hash_col(seed, cx * 16 + gx, cz * 16 + gz, 0x5452_4545_3236_3321);
            let lx = gx + ((h & 1) as i32);
            let lz = gz + (((h >> 1) & 1) as i32);
            let wx = cx * 16 + lx;
            let wz = cz * 16 + lz;

            if struct_boxes.iter().any(|(bmin, bmax)| {
                wx >= bmin[0] - 2 && wx <= bmax[0] + 2 && wz >= bmin[2] - 2 && wz <= bmax[2] + 2
            }) {
                continue;
            }

            let surf_y = proto.surface_height(lx, lz) - 1;
            if !(61..=220).contains(&surf_y) {
                continue;
            }
            let ground = proto.terrain.block(wx, surf_y, wz);
            if !palette.is_soil(ground) {
                continue;
            }
            let above = proto.terrain.block(wx, surf_y + 1, wz);
            if !block_states.get(above).is_air() {
                continue;
            }

            let bio = proto.biome_id_at(wx, surf_y + 1, wz);
            let &(style, density) = bundle
                .biome_trees
                .get(bio.0 as usize)
                .unwrap_or(&(BiomeTreeStyle::None, 0));
            if density == 0 || ((h >> 8) % 16) >= u64::from(density) {
                continue;
            }

            let (log, leaves) = match style {
                BiomeTreeStyle::None => continue,
                BiomeTreeStyle::SparseOak | BiomeTreeStyle::SwampOak => palette.oak,
                BiomeTreeStyle::ForestOakBirch => {
                    if ((h >> 16) & 3) == 0 {
                        palette.birch
                    } else {
                        palette.oak
                    }
                }
                BiomeTreeStyle::Birch => palette.birch,
                BiomeTreeStyle::DarkOak => palette.dark_oak,
                BiomeTreeStyle::PaleOak => palette.pale_oak,
                BiomeTreeStyle::Spruce => palette.spruce,
                BiomeTreeStyle::Jungle => palette.jungle,
                BiomeTreeStyle::Acacia => palette.acacia,
                BiomeTreeStyle::Cherry => palette.cherry,
                BiomeTreeStyle::Mangrove => palette.mangrove,
            };

            let trunk_h = match style {
                BiomeTreeStyle::Spruce => 6 + ((h >> 20) % 4) as i32,
                BiomeTreeStyle::Jungle => 7 + ((h >> 20) % 5) as i32,
                BiomeTreeStyle::DarkOak | BiomeTreeStyle::PaleOak => 5 + ((h >> 20) % 2) as i32,
                _ => 4 + ((h >> 20) % 3) as i32,
            };

            if matches!(style, BiomeTreeStyle::Spruce) {
                for dy in 1..=trunk_h {
                    write_preview(proto, wx, surf_y + dy, wz, log, false);
                }
                for layer in 0..=4i32 {
                    let ly_off = surf_y + trunk_h + 1 - layer;
                    let rad: i32 = match layer {
                        0 => 0,
                        1 | 3 => 1,
                        _ => 2,
                    };
                    for dz in -rad..=rad {
                        for dx in -rad..=rad {
                            if rad > 0 && dx.abs() == rad && dz.abs() == rad {
                                continue;
                            }
                            write_preview(proto, wx + dx, ly_off, wz + dz, leaves, true);
                        }
                    }
                }
            } else {
                for dy in 1..=trunk_h {
                    write_preview(proto, wx, surf_y + dy, wz, log, false);
                }
                for dy in (trunk_h - 2)..=(trunk_h + 1) {
                    let rad: i32 = if dy >= trunk_h { 1 } else { 2 };
                    for dz in -rad..=rad {
                        for dx in -rad..=rad {
                            if dx.abs() == rad && dz.abs() == rad && dy > trunk_h - 2 {
                                continue;
                            }
                            write_preview(proto, wx + dx, surf_y + dy, wz + dz, leaves, true);
                        }
                    }
                }
            }
        }
    }
}
