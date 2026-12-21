//! Exact Mojang 1.18.2–26.3+ chunk lighting engine (`MCPL` multi-version wire encoder).
//!
//! Uses a full 16-block horizontal neighbor pad (`LIGHT_PAD = 16`, `48xHx48` window) so light
//! sources up to 15 blocks inside adjacent chunks illuminate seamlessly across chunk borders,
//! combined with exact Mojang `MLGT` v2/v3 light emission, dampening, skylight propagation, and
//! directional face occlusion (stairs, slabs, pistons, snow layers), plus vertical empty-sky
//! section skipping and below/above-world (`b = 0`, `b = num_sections + 1`) block-light bleed.

use crate::bundle::{
    face_occludes, light_dampening, light_emission, propagates_skylight_down,
    use_shape_for_occlusion,
};
use crate::decorate::{CachedProto, OriginDelta, snapshot_undecorated};
use crate::wire::write_varint;
use horizon_core::position::ChunkPos;
use horizon_world::worldgen::generator::{GeneratorWorker, ProtoChunk};
use std::collections::HashMap;

/// Full 16-block horizontal pad on each side of the 16x16 chunk (`16 + 16 + 16 = 48`).
pub const LIGHT_PAD: usize = 16;
pub const LIGHT_W: usize = 16 + LIGHT_PAD * 2; // 48
pub const LIGHT_SLICE: usize = LIGHT_W * LIGHT_W; // 2304
pub const LIGHT_MAX_H: usize = 384;
pub const LIGHT_MAX_CELLS: usize = LIGHT_SLICE * LIGHT_MAX_H; // 884,736

/// Direction ordinals matching Mojang `Direction.values()`:
/// `0=DOWN(-y), 1=UP(+y), 2=NORTH(-z), 3=SOUTH(+z), 4=WEST(-x), 5=EAST(+x)`.
const DIR_DOWN: usize = 0;
const DIR_UP: usize = 1;
const DIR_NORTH: usize = 2;
const DIR_SOUTH: usize = 3;
const DIR_WEST: usize = 4;
const DIR_EAST: usize = 5;

/// Reusable scratch buffers for zero-allocation lighting across chunks.
pub struct LightScratch {
    pub props: Vec<u16>,
    pub sky: Vec<u8>,
    pub blk: Vec<u8>,
    /// Optional 16-layer below-world (`b = 0`) and above-world (`b = num_sections + 1`) block-light buffers.
    pub below_blk: Vec<u8>,
    pub above_blk: Vec<u8>,
    /// Per-cell priority tracker for applying uncached neighbor `OriginDelta`s without inversion.
    pub delta_prio: Vec<u8>,
    pub delta_touched: Vec<u32>,
    pub queue: Vec<u32>,
    pub wire: Vec<u8>,
}

impl Default for LightScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl LightScratch {
    pub fn new() -> Self {
        Self {
            props: vec![0u16; LIGHT_MAX_CELLS],
            sky: vec![0u8; LIGHT_MAX_CELLS],
            blk: vec![0u8; LIGHT_MAX_CELLS],
            below_blk: vec![0u8; 16 * LIGHT_SLICE],
            above_blk: vec![0u8; 16 * LIGHT_SLICE],
            delta_prio: vec![0xFFu8; 24 * 4096],
            delta_touched: Vec::with_capacity(4096),
            queue: Vec::with_capacity(65536),
            wire: Vec::with_capacity(4096),
        }
    }
}

#[inline]
fn pack_xyz(x: usize, y: usize, z: usize) -> u32 {
    ((y as u32) << 12) | ((z as u32) << 6) | (x as u32)
}

#[inline]
fn can_pass(src_p: u16, dst_p: u16, exit_dir: usize, enter_opp_dir: usize) -> bool {
    if use_shape_for_occlusion(src_p) && face_occludes(src_p, exit_dir) {
        return false;
    }
    if use_shape_for_occlusion(dst_p) && face_occludes(dst_p, enter_opp_dir) {
        return false;
    }
    true
}

/// Propagates block light from a world boundary slice (`y = 0` downwards into `b = 0`, or
/// `y = full_h - 1` upwards into `b = top_light_b`) through an all-air 16-layer boundary section.
/// Returns `true` iff any cell in the inner `16×16×16` chunk region receives non-zero light.
fn compute_boundary_air_block_light(
    boundary_blk: &[u8],
    boundary_props: &[u16],
    exit_dir: usize,
    seed_ly: usize,
    out_grid: &mut [u8],
    queue: &mut Vec<u32>,
) -> bool {
    let mut any_seed = false;
    for col in 0..LIGHT_SLICE {
        if boundary_blk[col] > 1 {
            let p = boundary_props[col];
            if !(use_shape_for_occlusion(p) && face_occludes(p, exit_dir)) {
                any_seed = true;
                break;
            }
        }
    }
    if !any_seed {
        return false;
    }

    out_grid.fill(0);
    queue.clear();
    let y_off = seed_ly * LIGHT_SLICE;
    for z in 0..LIGHT_W {
        let row = z * LIGHT_W;
        for x in 0..LIGHT_W {
            let col = row + x;
            let lvl = boundary_blk[col];
            if lvl > 1 {
                let p = boundary_props[col];
                if !(use_shape_for_occlusion(p) && face_occludes(p, exit_dir)) {
                    let nl = lvl - 1;
                    out_grid[y_off + col] = nl;
                    if nl > 1 {
                        queue.push(pack_xyz(x, seed_ly, z));
                    }
                }
            }
        }
    }

    let mut head = 0usize;
    while head < queue.len() {
        let p = queue[head];
        head += 1;
        let y = (p >> 12) as usize;
        let z = ((p >> 6) & 63) as usize;
        let x = (p & 63) as usize;
        let idx = y * LIGHT_SLICE + z * LIGHT_W + x;
        let lvl = out_grid[idx];
        if lvl <= 1 {
            continue;
        }
        let nl = lvl - 1;
        let mut push = |nx: usize, ny: usize, nz: usize, n_idx: usize| {
            if nl > out_grid[n_idx] {
                out_grid[n_idx] = nl;
                if nl > 1 {
                    queue.push(pack_xyz(nx, ny, nz));
                }
            }
        };
        if x > 0 {
            push(x - 1, y, z, idx - 1);
        }
        if x + 1 < LIGHT_W {
            push(x + 1, y, z, idx + 1);
        }
        if z > 0 {
            push(x, y, z - 1, idx - LIGHT_W);
        }
        if z + 1 < LIGHT_W {
            push(x, y, z + 1, idx + LIGHT_W);
        }
        if y > 0 {
            push(x, y - 1, z, idx - LIGHT_SLICE);
        }
        if y + 1 < 16 {
            push(x, y + 1, z, idx + LIGHT_SLICE);
        }
    }

    for ly in 0..16usize {
        let row_y = ly * LIGHT_SLICE;
        for lz in 0..16usize {
            let row = row_y + (lz + LIGHT_PAD) * LIGHT_W + LIGHT_PAD;
            for lx in 0..16usize {
                if out_grid[row + lx] > 0 {
                    return true;
                }
            }
        }
    }
    false
}

#[inline]
fn encode_nibble_section_from_grid(out: &mut Vec<u8>, grid: &[u8], y0: usize) {
    write_varint(out, 2048);
    for ly in 0..16usize {
        let row_y = (y0 + ly) * LIGHT_SLICE;
        for lz in 0..16usize {
            let row = row_y + (lz + LIGHT_PAD) * LIGHT_W + LIGHT_PAD;
            for lx_pair in 0..8usize {
                let n0 = grid[row + lx_pair * 2] & 0x0F;
                let n1 = grid[row + lx_pair * 2 + 1] & 0x0F;
                out.push(n0 | (n1 << 4));
            }
        }
    }
}

/// Computes exact Mojang sky + block lighting over a 3×3 decorated neighborhood (`48×active_h×48`)
/// and encodes the inner `16×H×16` chunk into `ClientboundLightUpdatePacketData` wire bytes for
/// `protocol_version` (`>= 777` uses `ByteBufCodecs.BIT_SET`; `< 777` uses `FriendlyByteBuf.writeBitSet`).
#[allow(clippy::too_many_arguments)]
pub fn compute_and_encode_chunk_light(
    scratch: &mut LightScratch,
    light_table: &[u16],
    delta_priority: &[u8],
    worker: &mut GeneratorWorker,
    proto: &ProtoChunk,
    decorated_cache: &HashMap<(i32, i32), (ProtoChunk, u64)>,
    proto_cache: &mut HashMap<(i32, i32), CachedProto>,
    origin_deltas: &HashMap<(i32, i32), OriginDelta>,
    clock: u64,
    cx: i32,
    cz: i32,
    num_sections: usize,
    has_skylight: bool,
    protocol_version: i32,
) {
    let num_sections = num_sections.clamp(1, 24);
    let full_h = num_sections * 16;

    // 0. Guarantee every immediate neighbor exists in `decorated_cache` or `proto_cache`
    //    so missing neighbors are NEVER treated as 100% open air.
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
                cp.last_used = clock;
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
                        last_used: clock,
                    },
                );
            }
        }
    }

    // 1. Determine the highest non-air section across the 3x3 chunk window so we skip
    //    all empty sky air sections above terrain/trees in O(1)!
    let mut max_non_air_sec: isize = -1;
    let scan_top_sec = |p: &ProtoChunk, cur_max: &mut isize| {
        for sec in ((*cur_max + 1).max(0) as usize..num_sections).rev() {
            if let Some(s) = p.terrain.section(sec) {
                let (pal, cnts, _, _) = s.raw_palette_parts();
                let mut any_solid = false;
                for (&st, &cnt) in pal.iter().zip(cnts) {
                    if cnt == 0 {
                        continue;
                    }
                    let pr = light_table.get(st.0 as usize).copied().unwrap_or(0x00F0);
                    if light_dampening(pr) > 0
                        || light_emission(pr) > 0
                        || !propagates_skylight_down(pr)
                        || use_shape_for_occlusion(pr)
                    {
                        any_solid = true;
                        break;
                    }
                }
                if any_solid {
                    *cur_max = sec as isize;
                    break;
                }
            }
        }
    };
    scan_top_sec(proto, &mut max_non_air_sec);
    for nz in -1..=1i32 {
        for nx in -1..=1i32 {
            if nx == 0 && nz == 0 {
                continue;
            }
            let nkey = (cx + nx, cz + nz);
            if let Some((dp, _)) = decorated_cache.get(&nkey) {
                scan_top_sec(dp, &mut max_non_air_sec);
            } else if let Some(cp) = proto_cache.get(&nkey) {
                scan_top_sec(&cp.proto, &mut max_non_air_sec);
                for oz in -1..=1i32 {
                    for ox in -1..=1i32 {
                        if let Some(delta) = origin_deltas.get(&(nkey.0 + ox, nkey.1 + oz)) {
                            let slot = ((1 - oz) * 3 + (1 - ox)) as usize;
                            let raw_ms = delta.max_sec[slot];
                            if raw_ms != u8::MAX {
                                let ms = raw_ms as isize;
                                if ms > max_non_air_sec {
                                    max_non_air_sec = ms;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Active vertical window: 1 full section of open sky above the tallest solid/emitting block
    let active_secs = ((max_non_air_sec + 2).max(0) as usize).min(num_sections);
    let active_h = active_secs * 16;
    let active_cells = active_h * LIGHT_SLICE;

    // Default props for air = 0x0100 (emit=0, damp=0, propagatesSkylightDown=1, useShape=0)
    const AIR_LIGHT_PROPS: u16 = 1 << 8;

    let props_grid = &mut scratch.props[..active_cells];
    let sky = &mut scratch.sky[..active_cells];
    let blk = &mut scratch.blk[..active_cells];
    props_grid.fill(AIR_LIGHT_PROPS);
    if has_skylight {
        sky.fill(0);
    }
    blk.fill(0);
    scratch.queue.clear();

    let mut sec_states = [0u32; 4096];

    // Helper to stamp a chunk's sections [0..active_secs] into the 48xactive_hx48 grid.
    let stamp_chunk = |p: &ProtoChunk,
                       gx0: usize,
                       gz0: usize,
                       props_grid: &mut [u16],
                       blk: &mut [u8],
                       queue: &mut Vec<u32>,
                       sec_states: &mut [u32; 4096]| {
        for sec in 0..active_secs {
            let Some(section) = p.terrain.section(sec) else {
                continue;
            };
            let (pal, _, _, stor) = section.raw_palette_parts();
            if stor.is_none() {
                let st_raw = pal.first().map_or(0, |s| s.0) as usize;
                let pr = light_table.get(st_raw).copied().unwrap_or(0x00F0);
                if pr == AIR_LIGHT_PROPS {
                    continue; // Uniform open air section — already filled!
                }
                let emit = light_emission(pr);
                let y_base = sec * 16;
                for ly in 0..16usize {
                    let row_y = (y_base + ly) * LIGHT_SLICE;
                    for lz in 0..16usize {
                        let row = row_y + (gz0 + lz) * LIGHT_W + gx0;
                        props_grid[row..row + 16].fill(pr);
                        if emit > 0 {
                            let y = y_base + ly;
                            let gz = gz0 + lz;
                            for lx in 0..16usize {
                                let gidx = row + lx;
                                blk[gidx] = emit;
                                queue.push(pack_xyz(gx0 + lx, y, gz));
                            }
                        }
                    }
                }
                continue;
            }
            section.fill_states(sec_states);
            let y_base = sec * 16;
            for ly in 0..16usize {
                let y = y_base + ly;
                let row_y = y * LIGHT_SLICE;
                let ly_off = ly << 8;
                for lz in 0..16usize {
                    let gz = gz0 + lz;
                    let row = row_y + gz * LIGHT_W + gx0;
                    let lz_off = ly_off | (lz << 4);
                    for lx in 0..16usize {
                        let st_raw = sec_states[lz_off | lx] as usize;
                        let pr = light_table.get(st_raw).copied().unwrap_or(0x00F0);
                        let gidx = row + lx;
                        props_grid[gidx] = pr;
                        let emit = light_emission(pr);
                        if emit > 0 {
                            blk[gidx] = emit;
                            queue.push(pack_xyz(gx0 + lx, y, gz));
                        }
                    }
                }
            }
        }
    };

    if active_secs > 0 {
        // Center chunk at (16..32, 16..32)
        stamp_chunk(
            proto,
            LIGHT_PAD,
            LIGHT_PAD,
            props_grid,
            blk,
            &mut scratch.queue,
            &mut sec_states,
        );

        // All 8 neighbors occupy exact 16x16 tiles around the center chunk!
        for nz in -1..=1i32 {
            for nx in -1..=1i32 {
                if nx == 0 && nz == 0 {
                    continue;
                }
                let nkey = (cx + nx, cz + nz);
                let gx0 = ((nx + 1) as usize) * 16;
                let gz0 = ((nz + 1) as usize) * 16;

                let (n_proto, apply_deltas) = if let Some((dp, _)) = decorated_cache.get(&nkey) {
                    (dp, false)
                } else if let Some(cp) = proto_cache.get(&nkey) {
                    (&cp.proto, true)
                } else {
                    continue;
                };

                stamp_chunk(
                    n_proto,
                    gx0,
                    gz0,
                    props_grid,
                    blk,
                    &mut scratch.queue,
                    &mut sec_states,
                );

                if apply_deltas {
                    scratch.delta_touched.clear();
                    for oz in -1..=1i32 {
                        for ox in -1..=1i32 {
                            let origin = (nkey.0 + ox, nkey.1 + oz);
                            let Some(delta) = origin_deltas.get(&origin) else {
                                continue;
                            };
                            let slot = ((1 - oz) * 3 + (1 - ox)) as usize;
                            for &(packed, new_st) in &delta.diffs[slot] {
                                let sec = (packed >> 12) as usize;
                                if sec >= active_secs {
                                    continue;
                                }
                                let gcell = packed as usize;
                                if gcell >= scratch.delta_prio.len() {
                                    continue;
                                }
                                let new_p =
                                    delta_priority.get(new_st as usize).copied().unwrap_or(2);
                                let prev_p = scratch.delta_prio[gcell];
                                if prev_p == 0xFF {
                                    scratch.delta_prio[gcell] = new_p;
                                    scratch.delta_touched.push(packed);
                                } else if new_p < prev_p {
                                    // Preserve higher-priority torches/lava/structures from earlier origins!
                                    continue;
                                } else {
                                    scratch.delta_prio[gcell] = new_p;
                                }
                                let cell = (packed & 4095) as usize;
                                let lx = cell & 15;
                                let lz = (cell >> 4) & 15;
                                let ly = (cell >> 8) & 15;
                                let y = sec * 16 + ly;
                                let gx = gx0 + lx;
                                let gz = gz0 + lz;
                                let gidx = y * LIGHT_SLICE + gz * LIGHT_W + gx;
                                let pr =
                                    light_table.get(new_st as usize).copied().unwrap_or(0x00F0);
                                props_grid[gidx] = pr;
                                let emit = light_emission(pr);
                                blk[gidx] = emit;
                                if emit > 0 {
                                    scratch.queue.push(pack_xyz(gx, y, gz));
                                }
                            }
                        }
                    }
                    for &packed in &scratch.delta_touched {
                        scratch.delta_prio[packed as usize] = 0xFF;
                    }
                    scratch.delta_touched.clear();
                }
            }
        }

        // 2. Block-light directional 6-neighbor BFS (zero divisions via packed `(y,z,x)`)
        let mut head = 0usize;
        while head < scratch.queue.len() {
            let p = scratch.queue[head];
            head += 1;
            let y = (p >> 12) as usize;
            let z = ((p >> 6) & 63) as usize;
            let x = (p & 63) as usize;
            let idx = y * LIGHT_SLICE + z * LIGHT_W + x;
            let lvl = blk[idx];
            if lvl <= 1 {
                continue;
            }
            let src_p = props_grid[idx];

            let mut try_push = |nx: usize,
                                ny: usize,
                                nz: usize,
                                n_idx: usize,
                                exit_dir: usize,
                                enter_opp: usize| {
                let dst_p = props_grid[n_idx];
                let damp = light_dampening(dst_p);
                if damp >= 15 {
                    return;
                }
                if !can_pass(src_p, dst_p, exit_dir, enter_opp) {
                    return;
                }
                let nl = lvl.saturating_sub(damp.max(1));
                if nl > blk[n_idx] {
                    blk[n_idx] = nl;
                    if nl > 1 {
                        scratch.queue.push(pack_xyz(nx, ny, nz));
                    }
                }
            };
            if x > 0 {
                try_push(x - 1, y, z, idx - 1, DIR_WEST, DIR_EAST);
            }
            if x + 1 < LIGHT_W {
                try_push(x + 1, y, z, idx + 1, DIR_EAST, DIR_WEST);
            }
            if z > 0 {
                try_push(x, y, z - 1, idx - LIGHT_W, DIR_NORTH, DIR_SOUTH);
            }
            if z + 1 < LIGHT_W {
                try_push(x, y, z + 1, idx + LIGHT_W, DIR_SOUTH, DIR_NORTH);
            }
            if y > 0 {
                try_push(x, y - 1, z, idx - LIGHT_SLICE, DIR_DOWN, DIR_UP);
            }
            if y + 1 < active_h {
                try_push(x, y + 1, z, idx + LIGHT_SLICE, DIR_UP, DIR_DOWN);
            }
        }

        // 3. Sky-light vertical sunbeam + directional 6-neighbor BFS (skips unlit underground sections)
        if has_skylight {
            scratch.queue.clear();
            let mut min_sky_y = active_h;
            for col in 0..LIGHT_SLICE {
                let mut cur = 15u8;
                let mut prev_p = AIR_LIGHT_PROPS;
                let mut y = active_h;
                while y > 0 {
                    y -= 1;
                    let idx = y * LIGHT_SLICE + col;
                    let p = props_grid[idx];
                    if cur == 15
                        && propagates_skylight_down(p)
                        && light_dampening(p) == 0
                        && can_pass(prev_p, p, DIR_DOWN, DIR_UP)
                    {
                        sky[idx] = 15;
                        prev_p = p;
                        if y < min_sky_y {
                            min_sky_y = y;
                        }
                        continue;
                    }
                    if !can_pass(prev_p, p, DIR_DOWN, DIR_UP) {
                        break;
                    }
                    let damp = light_dampening(p);
                    if damp >= 15 {
                        break;
                    }
                    cur = cur.saturating_sub(damp.max(1));
                    sky[idx] = cur;
                    prev_p = p;
                    if cur > 1 && y < min_sky_y {
                        min_sky_y = y;
                    }
                    if cur == 0 {
                        break;
                    }
                }
            }

            // Seed BFS only from lit cells in `min_sky_y..active_h` with at least one darker penetrable neighbor
            for y in min_sky_y..active_h {
                let y_base = y * LIGHT_SLICE;
                for z in 0..LIGHT_W {
                    let row = y_base + z * LIGHT_W;
                    for x in 0..LIGHT_W {
                        let idx = row + x;
                        let lvl = sky[idx];
                        if lvl <= 1 {
                            continue;
                        }
                        let src_p = props_grid[idx];
                        let needs = (x > 0
                            && sky[idx - 1] + 1 < lvl
                            && light_dampening(props_grid[idx - 1]) < 15
                            && can_pass(src_p, props_grid[idx - 1], DIR_WEST, DIR_EAST))
                            || (x + 1 < LIGHT_W
                                && sky[idx + 1] + 1 < lvl
                                && light_dampening(props_grid[idx + 1]) < 15
                                && can_pass(src_p, props_grid[idx + 1], DIR_EAST, DIR_WEST))
                            || (z > 0
                                && sky[idx - LIGHT_W] + 1 < lvl
                                && light_dampening(props_grid[idx - LIGHT_W]) < 15
                                && can_pass(
                                    src_p,
                                    props_grid[idx - LIGHT_W],
                                    DIR_NORTH,
                                    DIR_SOUTH,
                                ))
                            || (z + 1 < LIGHT_W
                                && sky[idx + LIGHT_W] + 1 < lvl
                                && light_dampening(props_grid[idx + LIGHT_W]) < 15
                                && can_pass(
                                    src_p,
                                    props_grid[idx + LIGHT_W],
                                    DIR_SOUTH,
                                    DIR_NORTH,
                                ))
                            || (y > 0
                                && sky[idx - LIGHT_SLICE] + 1 < lvl
                                && light_dampening(props_grid[idx - LIGHT_SLICE]) < 15
                                && can_pass(
                                    src_p,
                                    props_grid[idx - LIGHT_SLICE],
                                    DIR_DOWN,
                                    DIR_UP,
                                ))
                            || (y + 1 < active_h
                                && sky[idx + LIGHT_SLICE] + 1 < lvl
                                && light_dampening(props_grid[idx + LIGHT_SLICE]) < 15
                                && can_pass(
                                    src_p,
                                    props_grid[idx + LIGHT_SLICE],
                                    DIR_UP,
                                    DIR_DOWN,
                                ));
                        if needs {
                            scratch.queue.push(pack_xyz(x, y, z));
                        }
                    }
                }
            }

            let mut head = 0usize;
            while head < scratch.queue.len() {
                let p = scratch.queue[head];
                head += 1;
                let y = (p >> 12) as usize;
                let z = ((p >> 6) & 63) as usize;
                let x = (p & 63) as usize;
                let idx = y * LIGHT_SLICE + z * LIGHT_W + x;
                let lvl = sky[idx];
                if lvl <= 1 {
                    continue;
                }
                let src_p = props_grid[idx];

                let mut try_push = |nx: usize,
                                    ny: usize,
                                    nz: usize,
                                    n_idx: usize,
                                    exit_dir: usize,
                                    enter_opp: usize,
                                    is_down: bool| {
                    let dst_p = props_grid[n_idx];
                    let damp = light_dampening(dst_p);
                    if damp >= 15 {
                        return;
                    }
                    if !can_pass(src_p, dst_p, exit_dir, enter_opp) {
                        return;
                    }
                    let nl = if is_down && lvl == 15 && damp == 0 && propagates_skylight_down(dst_p)
                    {
                        15
                    } else {
                        lvl.saturating_sub(damp.max(1))
                    };
                    if nl > sky[n_idx] {
                        sky[n_idx] = nl;
                        if nl > 1 {
                            scratch.queue.push(pack_xyz(nx, ny, nz));
                        }
                    }
                };
                if x > 0 {
                    try_push(x - 1, y, z, idx - 1, DIR_WEST, DIR_EAST, false);
                }
                if x + 1 < LIGHT_W {
                    try_push(x + 1, y, z, idx + 1, DIR_EAST, DIR_WEST, false);
                }
                if z > 0 {
                    try_push(x, y, z - 1, idx - LIGHT_W, DIR_NORTH, DIR_SOUTH, false);
                }
                if z + 1 < LIGHT_W {
                    try_push(x, y, z + 1, idx + LIGHT_W, DIR_SOUTH, DIR_NORTH, false);
                }
                if y > 0 {
                    try_push(x, y - 1, z, idx - LIGHT_SLICE, DIR_DOWN, DIR_UP, true);
                }
                if y + 1 < active_h {
                    try_push(x, y + 1, z, idx + LIGHT_SLICE, DIR_UP, DIR_DOWN, false);
                }
            }
        }
    }

    // 3.5 Below-world (`b = 0`) and above-world (`b = top_light_b`) block-light bleed when
    //     emitters / block light reach `y = min_y` or `y = max_y - 1`.
    let below_blk_lit = if active_secs > 0 {
        compute_boundary_air_block_light(
            &blk[..LIGHT_SLICE],
            &props_grid[..LIGHT_SLICE],
            DIR_DOWN,
            15,
            &mut scratch.below_blk,
            &mut scratch.queue,
        )
    } else {
        false
    };
    let above_blk_lit = if active_secs == num_sections && active_h > 0 {
        let top_row = (active_h - 1) * LIGHT_SLICE;
        compute_boundary_air_block_light(
            &blk[top_row..top_row + LIGHT_SLICE],
            &props_grid[top_row..top_row + LIGHT_SLICE],
            DIR_UP,
            0,
            &mut scratch.above_blk,
            &mut scratch.queue,
        )
    } else {
        false
    };

    // 4. Encode inner 16xHx16 into protocol-exact `ClientboundLightUpdatePacketData` wire payload
    let out = &mut scratch.wire;
    out.clear();
    let top_light_b = num_sections + 1;
    let mut sky_mask: u64 = 0;
    let mut block_mask: u64 = 0;
    let mut empty_sky_mask: u64 = 0;
    let mut empty_block_mask: u64 = 0;
    // 0 = empty, 1 = active slice from buffer, 2 = uniform full-sky 0xFF
    let mut sky_kind = [0u8; 26];
    let mut blk_lit = [false; 26];
    let mut sky_count = 0u32;
    let mut blk_count = 0u32;

    empty_sky_mask |= 1u64 << 0;
    if below_blk_lit {
        block_mask |= 1u64 << 0;
        blk_lit[0] = true;
        blk_count += 1;
    } else {
        empty_block_mask |= 1u64 << 0;
    }

    for sec in 0..num_sections {
        let b = sec + 1;
        if sec >= active_secs {
            if has_skylight {
                sky_mask |= 1u64 << b;
                sky_kind[b] = 2;
                sky_count += 1;
            } else {
                empty_sky_mask |= 1u64 << b;
            }
            empty_block_mask |= 1u64 << b;
            continue;
        }
        let y0 = sec * 16;
        let mut any_sky = false;
        let mut any_blk = false;
        'scan: for ly in 0..16usize {
            let row_y = (y0 + ly) * LIGHT_SLICE;
            for lz in 0..16usize {
                let row = row_y + (lz + LIGHT_PAD) * LIGHT_W + LIGHT_PAD;
                for lx in 0..16usize {
                    if has_skylight && sky[row + lx] > 0 {
                        any_sky = true;
                    }
                    if blk[row + lx] > 0 {
                        any_blk = true;
                    }
                    if (any_sky || !has_skylight) && any_blk {
                        break 'scan;
                    }
                }
            }
        }
        if has_skylight && any_sky {
            sky_mask |= 1u64 << b;
            sky_kind[b] = 1;
            sky_count += 1;
        } else {
            empty_sky_mask |= 1u64 << b;
        }
        if any_blk {
            block_mask |= 1u64 << b;
            blk_lit[b] = true;
            blk_count += 1;
        } else {
            empty_block_mask |= 1u64 << b;
        }
    }

    if has_skylight {
        sky_mask |= 1u64 << top_light_b;
        sky_kind[top_light_b] = 2;
        sky_count += 1;
    } else {
        empty_sky_mask |= 1u64 << top_light_b;
    }
    if above_blk_lit {
        block_mask |= 1u64 << top_light_b;
        blk_lit[top_light_b] = true;
        blk_count += 1;
    } else {
        empty_block_mask |= 1u64 << top_light_b;
    }

    let write_bitset = |mask: u64, buf: &mut Vec<u8>| {
        if protocol_version >= 777 {
            // MC 26.3+ (Protocol >= 777): `ByteBufCodecs.BIT_SET` (`VarInt(byte_len)` + LE bytes)
            let le = mask.to_le_bytes();
            let len = le.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
            write_varint(buf, len as u32);
            buf.extend_from_slice(&le[..len]);
        } else {
            // MC 1.18.2–26.2 (Protocol < 777): `FriendlyByteBuf.writeBitSet` (`VarInt(long_count)` + BE longs)
            if mask == 0 {
                write_varint(buf, 0);
            } else {
                write_varint(buf, 1);
                buf.extend_from_slice(&mask.to_be_bytes());
            }
        }
    };

    write_bitset(sky_mask, out);
    write_bitset(block_mask, out);
    write_bitset(empty_sky_mask, out);
    write_bitset(empty_block_mask, out);

    write_varint(out, sky_count);
    for (b, &kind) in sky_kind.iter().enumerate() {
        if kind == 0 {
            continue;
        }
        if kind == 2 {
            write_varint(out, 2048);
            out.resize(out.len() + 2048, 0xFF);
        } else {
            encode_nibble_section_from_grid(out, sky, (b - 1) * 16);
        }
    }

    write_varint(out, blk_count);
    for (b, &lit) in blk_lit.iter().enumerate() {
        if !lit {
            continue;
        }
        if b == 0 {
            encode_nibble_section_from_grid(out, &scratch.below_blk, 0);
        } else if b == top_light_b {
            encode_nibble_section_from_grid(out, &scratch.above_blk, 0);
        } else {
            encode_nibble_section_from_grid(out, blk, (b - 1) * 16);
        }
    }
    let _ = full_h;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_air_block_light_bleeds_from_emitter_at_world_edge() {
        let mut boundary_blk = vec![0u8; LIGHT_SLICE];
        let mut boundary_props = vec![1u16 << 8; LIGHT_SLICE];
        let center_col = (LIGHT_PAD + 8) * LIGHT_W + (LIGHT_PAD + 8);
        boundary_blk[center_col] = 15;
        let mut out_grid = vec![0u8; 16 * LIGHT_SLICE];
        let mut queue = Vec::new();
        let lit = compute_boundary_air_block_light(
            &boundary_blk,
            &boundary_props,
            DIR_DOWN,
            15,
            &mut out_grid,
            &mut queue,
        );
        assert!(lit);
        // Directly below emitter (ly=15) should be 14, and 14 layers down (ly=2) should be 1.
        assert_eq!(out_grid[15 * LIGHT_SLICE + center_col], 14);
        assert_eq!(out_grid[2 * LIGHT_SLICE + center_col], 1);
        assert_eq!(out_grid[LIGHT_SLICE + center_col], 0);

        // If the boundary block occludes DIR_DOWN (e.g. campfire/bottom slab), no light bleeds down.
        boundary_props[center_col] = (1 << 9) | (1 << (10 + DIR_DOWN));
        let occluded = compute_boundary_air_block_light(
            &boundary_blk,
            &boundary_props,
            DIR_DOWN,
            15,
            &mut out_grid,
            &mut queue,
        );
        assert!(!occluded);
    }
}
