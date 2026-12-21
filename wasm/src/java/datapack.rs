//! Minecraft worldgen datapack loader for WASM (`ZIP`, gzipped archives, and `MDPK` v1 overlays).
//!
//! Parses standard Minecraft datapack `.zip` files (Store + Deflate via `flate2`) and Mauve's
//! compact multi-pack `MDPK` v1 overlay format directly in memory without filesystem access,
//! extracting all worldgen JSONs, tags, dimensions, dimension types, and `.nbt` structure
//! templates into `horizon_world::worldgen::overrides::WorldgenOverrides`.

use flate2::{Decompress, FlushDecompress, Status, read::GzDecoder};
use horizon_world::worldgen::overrides::{self, PackFile, WorldgenOverrides};
use serde_json::Value;
use std::io::Read;

/// Default Minecraft `26.3` datapack `pack_format` (used when protocol version is unknown).
pub const DEFAULT_PACK_FORMAT_26_3: u32 = 121;

/// Maps a Minecraft Java protocol version to its corresponding datapack `pack_format`.
pub fn pack_format_for_protocol(protocol_version: u32) -> u32 {
    match protocol_version {
        0 => DEFAULT_PACK_FORMAT_26_3,
        778.. => 129,      // 26.4+
        777 => 121,        // 26.3
        776 => 107,        // 26.2
        775 => 101,        // 26.1
        774 => 94,         // 1.21.11
        773 => 88,         // 1.21.9-1.21.10
        772 => 81,         // 1.21.7-1.21.8
        771 => 80,         // 1.21.6
        770 => 71,         // 1.21.5
        769 => 61,         // 1.21.4
        768 => 57,         // 1.21.2-1.21.3
        767 => 48,         // 1.21-1.21.1
        766 => 41,         // 1.20.5-1.20.6
        765 => 26,         // 1.20.3-1.20.4
        764 => 18,         // 1.20.2
        763 => 15,         // 1.20-1.20.1
        762 => 12,         // 1.19.4
        761 => 10,         // 1.19.3
        759..=760 => 10,   // 1.19-1.19.2
        _ => 9,            // 1.18.2
    }
}

/// Maximum uncompressed size of a single datapack entry (32 MiB).
const MAX_ENTRY_BYTES: usize = 32 * 1024 * 1024;
/// Maximum cumulative uncompressed bytes across all loaded datapacks (192 MiB).
const MAX_TOTAL_BYTES: usize = 192 * 1024 * 1024;
/// Maximum total files processed across a single archive.
const MAX_ARCHIVE_FILES: usize = 32_768;

/// Summary of loaded datapacks for diagnostics and UI telemetry.
#[derive(Clone, Debug, Default)]
pub struct DatapackLoadStats {
    pub pack_names: Vec<String>,
    pub files_read: usize,
    pub templates_read: usize,
    pub ignored_worldgen: usize,
    pub total_bytes: usize,
}

impl DatapackLoadStats {
    pub fn to_json(&self, custom_biomes: usize, total_biomes: usize, warnings: &[String]) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"packs\":[");
        for (i, name) in self.pack_names.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_json_str(&mut out, name);
        }
        out.push_str(&format!(
            "],\"files_read\":{},\"templates_read\":{},\"custom_biomes\":{},\"total_biomes\":{},\"warnings\":[",
            self.files_read, self.templates_read, custom_biomes, total_biomes
        ));
        for (i, w) in warnings.iter().take(32).enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_json_str(&mut out, w);
        }
        out.push_str("]}");
        out
    }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Checks whether a normalized datapack path (relative to pack root, e.g. `data/...`)
/// is relevant to worldgen for `target_pack_format`.
///
/// On MC 26.3+ (`pack_format >= 121`), legacy pre-26.3 folders (`configured_carver`,
/// `configured_feature`, `structures/`, `tags/blocks/`, `tags/fluids/`,
/// `tags/worldgen/configured_feature/`) are skipped so multi-version packs that carry both
/// legacy 1.21 files in `data/` and 26.3 files in `overlays` never pollute 26.3 registries.
pub fn is_worldgen_pack_path(path: &str) -> bool {
    is_worldgen_pack_path_for_format(path, DEFAULT_PACK_FORMAT_26_3)
}

pub fn is_worldgen_pack_path_for_format(path: &str, target_pack_format: u32) -> bool {
    let Some(rest) = path.strip_prefix("data/") else {
        return false;
    };
    let Some((_ns, sub)) = rest.split_once('/') else {
        return false;
    };
    let is_26_3_plus = target_pack_format >= 121;
    if sub.ends_with(".nbt") {
        if sub.starts_with("structure/") {
            return true;
        }
        return !is_26_3_plus && sub.starts_with("structures/");
    }
    if !sub.ends_with(".json") {
        return false;
    }
    if is_26_3_plus {
        if sub.starts_with("worldgen/configured_carver/")
            || sub.starts_with("worldgen/configured_feature/")
            || sub.starts_with("tags/blocks/")
            || sub.starts_with("tags/fluids/")
            || sub.starts_with("tags/worldgen/configured_feature/")
        {
            return false;
        }
    }
    sub.starts_with("worldgen/")
        || sub.starts_with("dimension/")
        || sub.starts_with("dimension_type/")
        || sub.starts_with("tags/block/")
        || sub.starts_with("tags/blocks/")
        || sub.starts_with("tags/fluid/")
        || sub.starts_with("tags/fluids/")
        || sub.starts_with("tags/worldgen/")
}

/// Parses a `min_format` / `max_format` JSON value (int `121`, float `101.1`, or `[major, minor]`)
/// into `(major, minor)`.
fn parse_pack_version(v: &Value) -> Option<(u32, u32)> {
    if let Some(n) = v.as_u64() {
        return Some((n as u32, 0));
    }
    if let Some(f) = v.as_f64() {
        if f >= 0.0 {
            let maj = f.floor() as u32;
            let min = ((f - (maj as f64)) * 100.0).round() as u32;
            return Some((maj, min));
        }
    }
    if let Some(arr) = v.as_array() {
        let maj = arr.first()?.as_u64()? as u32;
        let min = arr.get(1).and_then(Value::as_u64).unwrap_or(0) as u32;
        return Some((maj, min));
    }
    None
}

/// Checks if a `pack.mcmeta` overlay entry applies to `target_pack_format`.
fn overlay_matches_format(entry: &Value, target_pack_format: u32) -> bool {
    let target = (target_pack_format, 0u32);
    // Modern 1.21.9+ / 26.x fields: `min_format` + `max_format`
    let has_min = entry.get("min_format").and_then(parse_pack_version);
    let has_max = entry.get("max_format").and_then(parse_pack_version);
    if has_min.is_some() || has_max.is_some() {
        let min_v = has_min.unwrap_or((0, 0));
        let max_v = has_max.unwrap_or((u32::MAX, u32::MAX));
        return target >= min_v && target <= max_v;
    }
    // Legacy 1.20.2–1.21.8 field: `formats` (int | [min, max] | {min_inclusive, max_inclusive})
    let Some(fmts) = entry.get("formats") else {
        return false;
    };
    if let Some(n) = fmts.as_u64() {
        return target_pack_format == n as u32;
    }
    if let Some(arr) = fmts.as_array() {
        if arr.len() >= 2 {
            let min_v = parse_pack_version(&arr[0]).unwrap_or((0, 0));
            let max_v = parse_pack_version(&arr[1]).unwrap_or((u32::MAX, u32::MAX));
            return target >= min_v && target <= max_v;
        }
    }
    if let Some(obj) = fmts.as_object() {
        let min_v = obj
            .get("min_inclusive")
            .and_then(parse_pack_version)
            .unwrap_or((0, 0));
        let max_v = obj
            .get("max_inclusive")
            .and_then(parse_pack_version)
            .unwrap_or((u32::MAX, u32::MAX));
        return target >= min_v && target <= max_v;
    }
    false
}

/// Extracts active vanilla `overlays.entries` directory prefixes from `pack.mcmeta` in pack order.
fn parse_matching_overlay_dirs(mcmeta_json: &str, target_pack_format: u32) -> Vec<String> {
    let stripped = mcmeta_json.strip_prefix('\u{FEFF}').unwrap_or(mcmeta_json);
    let Ok(root) = serde_json::from_str::<Value>(stripped) else {
        return Vec::new();
    };
    let Some(entries) = root
        .get("overlays")
        .and_then(|o| o.get("entries"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut dirs = Vec::new();
    for entry in entries {
        if !overlay_matches_format(entry, target_pack_format) {
            continue;
        }
        if let Some(dir) = entry.get("directory").and_then(Value::as_str) {
            let clean = dir.trim().trim_matches('/').replace('\\', "/");
            if !clean.is_empty() && !clean.contains("..") {
                dirs.push(clean);
            }
        }
    }
    dirs
}

/// Strips leading `./`, normalizes backslashes, rejects `..` traversal, and removes an optional
/// single top-level wrapper folder if `prefix` is provided.
fn normalize_entry_path<'a>(raw: &'a str, strip_root: Option<&str>) -> Option<String> {
    let cleaned = raw.replace('\\', "/");
    let trimmed = cleaned.trim_start_matches('/').trim_start_matches("./");
    let rel = match strip_root {
        Some(prefix) => trimmed.strip_prefix(prefix)?,
        None => trimmed,
    };
    if rel.is_empty() || rel.ends_with('/') {
        return None;
    }
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
    }
    Some(rel.to_owned())
}

fn ingest_pack_file(
    pack_name: &str,
    rel_path: &str,
    data: Vec<u8>,
    target_pack_format: u32,
    overrides: &mut WorldgenOverrides,
    stats: &mut DatapackLoadStats,
) -> Result<(), String> {
    if !is_worldgen_pack_path_for_format(rel_path, target_pack_format) {
        return Ok(());
    }
    stats.total_bytes = stats.total_bytes.saturating_add(data.len());
    if stats.total_bytes > MAX_TOTAL_BYTES {
        return Err("datapack total uncompressed size exceeds 192 MiB limit".to_owned());
    }
    if let Some(tid) = overrides::template_id(rel_path) {
        overrides.set_template(&tid, data);
        stats.templates_read += 1;
        return Ok(());
    }
    let text = match String::from_utf8(data) {
        Ok(s) => s,
        Err(_) => return Ok(()),
    };
    // Strip optional UTF-8 BOM
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_owned();
    match overrides.add_file(pack_name, rel_path, || Some(text)) {
        PackFile::Read => stats.files_read += 1,
        PackFile::NotRead(_) => stats.ignored_worldgen += 1,
        PackFile::Unreadable | PackFile::Other => {}
    }
    Ok(())
}

/// Loads a datapack payload (auto-detecting gzip, `MDPK` v1 overlay, or standard `.zip` archive)
/// into `overrides` in pack priority order using MC 26.3 (`pack_format = 121`).
pub fn load_datapack_bytes(
    pack_name: &str,
    bytes: &[u8],
    overrides: &mut WorldgenOverrides,
    stats: &mut DatapackLoadStats,
) -> Result<(), String> {
    load_datapack_bytes_for_format(pack_name, bytes, DEFAULT_PACK_FORMAT_26_3, overrides, stats)
}

/// Loads a datapack payload for a specific Minecraft `target_pack_format` (e.g. `121` for 26.3).
pub fn load_datapack_bytes_for_format(
    pack_name: &str,
    bytes: &[u8],
    target_pack_format: u32,
    overrides: &mut WorldgenOverrides,
    stats: &mut DatapackLoadStats,
) -> Result<(), String> {
    if bytes.len() < 4 {
        return Err("datapack payload too short".to_owned());
    }
    // Transparently gunzip if gzip-framed (`1F 8B`)
    if bytes[0] == 0x1F && bytes[1] == 0x8B {
        let mut dec = GzDecoder::new(bytes);
        let mut raw = Vec::new();
        let mut chunk = [0u8; 16384];
        loop {
            let n = dec
                .read(&mut chunk)
                .map_err(|e| format!("datapack gzip decode failed: {e}"))?;
            if n == 0 {
                break;
            }
            if raw.len().saturating_add(n) > MAX_TOTAL_BYTES {
                return Err("gzipped datapack exceeds 192 MiB limit".to_owned());
            }
            raw.extend_from_slice(&chunk[..n]);
        }
        return load_datapack_bytes_for_format(
            pack_name,
            &raw,
            target_pack_format,
            overrides,
            stats,
        );
    }

    if &bytes[..4] == b"MDPK" {
        return load_mdpk_v1(bytes, target_pack_format, overrides, stats);
    }

    if &bytes[..4] == b"PK\x03\x04" || find_zip_eocd(bytes).is_some() {
        return load_zip_datapack(pack_name, bytes, target_pack_format, overrides, stats);
    }

    Err("unrecognized datapack format (expected .zip, .gz, or MDPK v1)".to_owned())
}

/// Decodes Mauve's compact multi-pack binary overlay (`MDPK` v1).
fn load_mdpk_v1(
    bytes: &[u8],
    target_pack_format: u32,
    overrides: &mut WorldgenOverrides,
    stats: &mut DatapackLoadStats,
) -> Result<(), String> {
    fn take<'a>(cur: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
        if cur.len() < n {
            return Err("truncated MDPK datapack overlay".to_owned());
        }
        let (h, t) = cur.split_at(n);
        *cur = t;
        Ok(h)
    }
    fn get_u32(cur: &mut &[u8]) -> Result<u32, String> {
        Ok(u32::from_le_bytes(take(cur, 4)?.try_into().unwrap()))
    }
    fn get_str(cur: &mut &[u8]) -> Result<String, String> {
        let len = get_u32(cur)? as usize;
        let b = take(cur, len)?;
        std::str::from_utf8(b)
            .map(str::to_owned)
            .map_err(|e| format!("invalid UTF-8 in MDPK overlay: {e}"))
    }

    let mut cur = bytes;
    if take(&mut cur, 4)? != b"MDPK" {
        return Err("invalid MDPK magic".to_owned());
    }
    let ver = get_u32(&mut cur)?;
    if ver != 1 {
        return Err(format!("unsupported MDPK version {ver}"));
    }
    let pack_count = get_u32(&mut cur)? as usize;
    if pack_count > 256 {
        return Err(format!("too many datapacks in MDPK overlay ({pack_count})"));
    }

    for _ in 0..pack_count {
        let name = get_str(&mut cur)?;
        let file_count = get_u32(&mut cur)? as usize;
        if file_count > MAX_ARCHIVE_FILES {
            return Err(format!(
                "datapack '{name}' exceeds file count limit ({file_count})"
            ));
        }
        stats.pack_names.push(name.clone());
        for _ in 0..file_count {
            let raw_path = get_str(&mut cur)?;
            let data_len = get_u32(&mut cur)? as usize;
            if data_len > MAX_ENTRY_BYTES {
                return Err(format!(
                    "datapack '{name}' entry '{raw_path}' exceeds 32 MiB limit"
                ));
            }
            let data = take(&mut cur, data_len)?.to_vec();
            if let Some(rel) = normalize_entry_path(&raw_path, None) {
                ingest_pack_file(&name, &rel, data, target_pack_format, overrides, stats)?;
            }
        }
    }
    Ok(())
}

/// Locates the ZIP End-Of-Central-Directory record (`PK\x05\x06`) scanning backward from EOF.
fn find_zip_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 {
        return None;
    }
    let min_pos = bytes.len().saturating_sub(22 + 65535);
    let mut pos = bytes.len() - 22;
    loop {
        if &bytes[pos..pos + 4] == b"PK\x05\x06" {
            let comment_len = u16::from_le_bytes([bytes[pos + 20], bytes[pos + 21]]) as usize;
            if pos + 22 + comment_len == bytes.len() {
                return Some(pos);
            }
        }
        if pos == min_pos {
            break;
        }
        pos -= 1;
    }
    None
}

fn inflate_raw_deflate(comp: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
    if expected_len > MAX_ENTRY_BYTES {
        return Err("ZIP entry exceeds 32 MiB uncompressed limit".to_owned());
    }
    let mut dec = Decompress::new(false);
    let mut out = Vec::with_capacity(expected_len.min(1024 * 1024));
    let mut in_off = 0usize;
    let mut stalled = 0u32;
    loop {
        let before_in = dec.total_in() as usize;
        let before_out = out.len();
        if out.capacity() - out.len() < 4096 {
            let next_cap = (out.len() + 16384).min(MAX_ENTRY_BYTES);
            if next_cap <= out.len() {
                return Err("ZIP entry decompressed past 32 MiB limit".to_owned());
            }
            out.reserve(next_cap - out.len());
        }
        match dec.decompress_vec(&comp[in_off..], &mut out, FlushDecompress::None) {
            Ok(Status::StreamEnd) => break,
            Ok(Status::Ok) => {
                let consumed = (dec.total_in() as usize).saturating_sub(before_in);
                in_off += consumed;
                if out.len() > MAX_ENTRY_BYTES {
                    return Err("ZIP entry decompressed past 32 MiB limit".to_owned());
                }
                if consumed == 0 && out.len() == before_out {
                    if in_off >= comp.len() {
                        break;
                    }
                    stalled += 1;
                    if stalled > 4 {
                        return Err("ZIP deflate decompression stalled".to_owned());
                    }
                } else {
                    stalled = 0;
                }
            }
            Ok(Status::BufError) => {
                let consumed = (dec.total_in() as usize).saturating_sub(before_in);
                in_off += consumed;
                if consumed == 0 && out.len() == before_out {
                    stalled += 1;
                    if stalled > 4 {
                        return Err("ZIP deflate buffer stalled".to_owned());
                    }
                } else {
                    stalled = 0;
                }
                if out.len() >= MAX_ENTRY_BYTES {
                    return Err("ZIP entry decompressed past 32 MiB limit".to_owned());
                }
                out.reserve(32768.min(MAX_ENTRY_BYTES - out.len()));
            }
            Err(e) => return Err(format!("ZIP deflate error: {e}")),
        }
    }
    Ok(out)
}

struct ZipEntryMeta {
    name: String,
    method: u16,
    comp_size: usize,
    uncomp_size: usize,
    local_offset: usize,
}

fn extract_zip_entry(bytes: &[u8], entry: &ZipEntryMeta, label: &str) -> Result<Vec<u8>, String> {
    if entry.uncomp_size > MAX_ENTRY_BYTES {
        return Err(format!("datapack entry '{label}' exceeds 32 MiB limit"));
    }
    let lh = entry.local_offset;
    if lh + 30 > bytes.len() || &bytes[lh..lh + 4] != b"PK\x03\x04" {
        return Err(format!("corrupt ZIP local header for '{label}'"));
    }
    let lh_name_len = u16::from_le_bytes([bytes[lh + 26], bytes[lh + 27]]) as usize;
    let lh_extra_len = u16::from_le_bytes([bytes[lh + 28], bytes[lh + 29]]) as usize;
    let data_start = lh + 30 + lh_name_len + lh_extra_len;
    let data_end = data_start
        .checked_add(entry.comp_size)
        .ok_or_else(|| "ZIP entry range overflow".to_owned())?;
    if data_end > bytes.len() {
        return Err(format!("truncated ZIP entry data for '{label}'"));
    }
    let comp = &bytes[data_start..data_end];
    match entry.method {
        0 => Ok(comp.to_vec()),
        8 => inflate_raw_deflate(comp, entry.uncomp_size),
        other => Err(format!(
            "unsupported ZIP compression method {other} for '{label}'"
        )),
    }
}

/// Decodes a standard Minecraft datapack `.zip` archive (including `pack.mcmeta` `overlays.entries`
/// matching `target_pack_format`) into `overrides`.
fn load_zip_datapack(
    pack_name: &str,
    bytes: &[u8],
    target_pack_format: u32,
    overrides: &mut WorldgenOverrides,
    stats: &mut DatapackLoadStats,
) -> Result<(), String> {
    let eocd = find_zip_eocd(bytes).ok_or_else(|| "invalid ZIP: missing EOCD record".to_owned())?;
    let total_entries = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_size = u32::from_le_bytes(bytes[eocd + 12..eocd + 16].try_into().unwrap()) as usize;
    let cd_off = u32::from_le_bytes(bytes[eocd + 16..eocd + 20].try_into().unwrap()) as usize;

    if total_entries > MAX_ARCHIVE_FILES {
        return Err(format!("ZIP contains too many entries ({total_entries})"));
    }
    let cd_end = cd_off
        .checked_add(cd_size)
        .ok_or_else(|| "ZIP central directory overflow".to_owned())?;
    if cd_end > bytes.len() {
        return Err("ZIP central directory out of bounds".to_owned());
    }

    let mut entries = Vec::with_capacity(total_entries);
    let mut pos = cd_off;
    while pos + 46 <= cd_end && entries.len() < total_entries {
        if &bytes[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let comp_size = u32::from_le_bytes(bytes[pos + 20..pos + 24].try_into().unwrap()) as usize;
        let uncomp_size =
            u32::from_le_bytes(bytes[pos + 24..pos + 28].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let local_offset =
            u32::from_le_bytes(bytes[pos + 42..pos + 46].try_into().unwrap()) as usize;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        let next_pos = name_end + extra_len + comment_len;
        if next_pos > cd_end {
            return Err("ZIP central directory entry truncated".to_owned());
        }
        if let Ok(name) = std::str::from_utf8(&bytes[name_start..name_end]) {
            entries.push(ZipEntryMeta {
                name: name.to_owned(),
                method,
                comp_size,
                uncomp_size,
                local_offset,
            });
        }
        pos = next_pos;
    }

    // Detect optional single top-level wrapper folder (e.g. `Terralith/data/...` instead of `data/...`)
    let has_root_data = entries.iter().any(|e| {
        let clean = e.name.replace('\\', "/");
        let t = clean.trim_start_matches('/').trim_start_matches("./");
        t.starts_with("data/") || t == "pack.mcmeta"
    });
    let strip_root: Option<String> = if has_root_data {
        None
    } else {
        entries.iter().find_map(|e| {
            let clean = e.name.replace('\\', "/");
            let t = clean.trim_start_matches('/').trim_start_matches("./");
            let (first, rest) = t.split_once('/')?;
            if !first.is_empty() && (rest.starts_with("data/") || rest == "pack.mcmeta") {
                Some(format!("{first}/"))
            } else {
                None
            }
        })
    };

    stats.pack_names.push(pack_name.to_owned());

    // Read `pack.mcmeta` first to discover active `overlays.entries` for `target_pack_format`
    let mut overlay_dirs: Vec<String> = Vec::new();
    for entry in &entries {
        if let Some(rel) = normalize_entry_path(&entry.name, strip_root.as_deref())
            && rel == "pack.mcmeta"
            && let Ok(raw) = extract_zip_entry(bytes, entry, "pack.mcmeta")
            && let Ok(text) = String::from_utf8(raw)
        {
            overlay_dirs = parse_matching_overlay_dirs(&text, target_pack_format);
            break;
        }
    }

    // Pass 1: root `data/...`
    for entry in &entries {
        let Some(rel) = normalize_entry_path(&entry.name, strip_root.as_deref()) else {
            continue;
        };
        if !is_worldgen_pack_path_for_format(&rel, target_pack_format) {
            continue;
        }
        let raw = extract_zip_entry(bytes, entry, &rel)?;
        ingest_pack_file(
            pack_name,
            &rel,
            raw,
            target_pack_format,
            overrides,
            stats,
        )?;
    }

    // Pass 2..N: matching `pack.mcmeta` overlays in declared order (later overlays override earlier ones)
    for ov_dir in &overlay_dirs {
        let ov_prefix = format!("{ov_dir}/");
        let ov_label = format!("{pack_name}/{ov_dir}");
        for entry in &entries {
            let Some(full_rel) = normalize_entry_path(&entry.name, strip_root.as_deref()) else {
                continue;
            };
            let Some(rel) = full_rel.strip_prefix(&ov_prefix) else {
                continue;
            };
            if !is_worldgen_pack_path_for_format(rel, target_pack_format) {
                continue;
            }
            let raw = extract_zip_entry(bytes, entry, &full_rel)?;
            ingest_pack_file(
                &ov_label,
                rel,
                raw,
                target_pack_format,
                overrides,
                stats,
            )?;
        }
    }
    Ok(())
}

/// Parses a JSON array of biome resource identifiers (e.g. `["minecraft:badlands", ...]`).
pub fn parse_biome_registry_json(json: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let trimmed = json.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return Ok(out);
    }
    let bytes = trimmed.as_bytes();
    if bytes[0] != b'[' {
        return Err("biome registry JSON must be an array".to_owned());
    }
    let mut i = 1usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b']' {
            break;
        }
        if bytes[i] != b'"' {
            return Err("expected string in biome registry JSON array".to_owned());
        }
        i += 1;
        let mut s = String::new();
        while i < bytes.len() && bytes[i] != b'"' {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 1;
                s.push(bytes[i] as char);
            } else {
                s.push(bytes[i] as char);
            }
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'"' {
            return Err("unterminated string in biome registry JSON array".to_owned());
        }
        i += 1;
        if !s.is_empty() {
            out.push(s);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_mdpk_single(pack_name: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MDPK");
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&(pack_name.len() as u32).to_le_bytes());
        out.extend_from_slice(pack_name.as_bytes());
        out.extend_from_slice(&(files.len() as u32).to_le_bytes());
        for (p, d) in files {
            out.extend_from_slice(&(p.len() as u32).to_le_bytes());
            out.extend_from_slice(p.as_bytes());
            out.extend_from_slice(&(d.len() as u32).to_le_bytes());
            out.extend_from_slice(d);
        }
        out
    }

    #[test]
    fn mdpk_loader_ingests_worldgen_and_ignores_other_files() {
        let payload = build_mdpk_single(
            "test_pack",
            &[
                ("data/custom/worldgen/noise/test.json", b"{\"firstOctave\":-4,\"amplitudes\":[1.0]}"),
                ("data/custom/structure/hut.nbt", b"\x0a\x00\x00"),
                ("data/custom/function/hello.mcfunction", b"say hi"),
                ("../evil.json", b"{}"),
            ],
        );
        let mut ov = WorldgenOverrides::default();
        let mut stats = DatapackLoadStats::default();
        load_datapack_bytes("overlay", &payload, &mut ov, &mut stats).unwrap();
        assert_eq!(stats.pack_names, vec!["test_pack"]);
        assert_eq!(stats.files_read, 1);
        assert_eq!(stats.templates_read, 1);
        assert_eq!(ov.entries("noises").count(), 1);
        assert_eq!(ov.templates().len(), 1);
    }

    #[test]
    fn parse_biome_registry_array() {
        let arr = parse_biome_registry_json(r#"["minecraft:plains", "terralith:alpine_grove"]"#).unwrap();
        assert_eq!(arr, vec!["minecraft:plains", "terralith:alpine_grove"]);
    }
}
