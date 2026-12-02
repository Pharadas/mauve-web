//! Structure templates, processors and placement shared by template features
//! and structure pieces.
pub mod end_city;
pub mod enhanced_terrain;
pub mod features;
pub mod formations;
pub mod fortress;
pub mod jigsaw;
pub mod legacy;
pub mod mansion;
pub mod mineshaft;
pub mod monument;
pub mod nether_fossil;
pub mod ocean_ruin;
pub mod piece_limited;
pub mod processor;
pub mod ruined_portal;
pub(crate) mod saved_legacy;
pub(crate) mod saved_templates;
pub mod simple;
pub mod start;
pub mod start_checks;
pub mod stronghold;
pub mod template;
pub mod temple;

use crate::{
    nbt::Limits,
    registry::{BlockRegistry, BlockStateId},
};
use horizon_core::geometry::Direction;
use processor::ProcessorList;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
};
pub use template::{BlockInfo, EntityInfo, JigsawInfo, StructureTemplate, save_nbt};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rotation {
    None,
    Clockwise90,
    Clockwise180,
    Counterclockwise90,
}
impl Rotation {
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Clockwise180,
        Self::Counterclockwise90,
    ];
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "none" => Self::None,
            "clockwise_90" => Self::Clockwise90,
            "180" => Self::Clockwise180,
            "counterclockwise_90" => Self::Counterclockwise90,
            _ => return None,
        })
    }
    /// Rotation.getRandom: one bounded draw over the four values.
    pub fn random(random: &mut impl horizon_core::random::RandomSource) -> Self {
        Self::ALL[random.next_int_bound(4).unwrap_or(0) as usize]
    }
    pub fn rotate_direction(self, direction: Direction) -> Direction {
        if matches!(direction, Direction::Up | Direction::Down) {
            return direction;
        }
        let order = [
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ];
        let index = order.iter().position(|d| *d == direction).unwrap();
        order[(index + self as usize) % 4]
    }
    /// `Rotation.getSerializedName`: the value of `Rotation.CODEC`.
    pub fn serialized_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Clockwise90 => "clockwise_90",
            Self::Clockwise180 => "180",
            Self::Counterclockwise90 => "counterclockwise_90",
        }
    }
    pub fn get_rotated(self, other: Self) -> Self {
        Self::ALL[(self as usize + other as usize) % 4]
    }
    /// `Rotation.name()`, as structure pieces save it.
    pub fn saved_name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Clockwise90 => "CLOCKWISE_90",
            Self::Clockwise180 => "CLOCKWISE_180",
            Self::Counterclockwise90 => "COUNTERCLOCKWISE_90",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mirror {
    None,
    LeftRight,
    FrontBack,
}
impl Mirror {
    /// `Mirror.name()`, as structure pieces save it.
    pub fn saved_name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::LeftRight => "LEFT_RIGHT",
            Self::FrontBack => "FRONT_BACK",
        }
    }
}

/// Inclusive integer box (vanilla BoundingBox).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoundingBox {
    pub min: [i32; 3],
    pub max: [i32; 3],
}
impl BoundingBox {
    pub fn new(min: [i32; 3], max: [i32; 3]) -> Self {
        Self { min, max }
    }
    pub fn from_corners(a: [i32; 3], b: [i32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| a[i].min(b[i])),
            max: std::array::from_fn(|i| a[i].max(b[i])),
        }
    }
    pub fn moved(self, d: [i32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i] + d[i]),
            max: std::array::from_fn(|i| self.max[i] + d[i]),
        }
    }
    pub fn is_inside(&self, p: [i32; 3]) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] && p[i] <= self.max[i])
    }
    pub fn intersects(&self, other: &Self) -> bool {
        (0..3).all(|i| self.max[i] >= other.min[i] && self.min[i] <= other.max[i])
    }
    pub fn encapsulate(&mut self, other: &Self) {
        for i in 0..3 {
            self.min[i] = self.min[i].min(other.min[i]);
            self.max[i] = self.max[i].max(other.max[i]);
        }
    }
    pub fn inflated(self, xz: i32, y: i32) -> Self {
        Self {
            min: [self.min[0] - xz, self.min[1] - y, self.min[2] - xz],
            max: [self.max[0] + xz, self.max[1] + y, self.max[2] + xz],
        }
    }
    pub fn span(&self) -> [i32; 3] {
        std::array::from_fn(|i| self.max[i] - self.min[i] + 1)
    }
    pub fn center(&self) -> [i32; 3] {
        std::array::from_fn(|i| self.min[i] + (self.max[i] - self.min[i] + 1) / 2)
    }
    pub fn corners(&self) -> [[i32; 3]; 8] {
        let (a, b) = (self.min, self.max);
        [
            [a[0], a[1], a[2]],
            [a[0], a[1], b[2]],
            [a[0], b[1], a[2]],
            [a[0], b[1], b[2]],
            [b[0], a[1], a[2]],
            [b[0], a[1], b[2]],
            [b[0], b[1], a[2]],
            [b[0], b[1], b[2]],
        ]
    }
}

/// Per-state BlockState.rotate/mirror results and template ordering flags,
/// exported from vanilla (`blocks/structure-blocks.json`).
#[derive(Debug, Default)]
pub struct StateTransforms {
    rotate: Vec<[u32; 3]>,
    mirror: Vec<[u32; 2]>,
    full: Vec<bool>,
    loot: BTreeSet<BlockStateId>,
    /// Block entity type of every state that has one (`BlockState.hasBlockEntity`).
    entity_types: HashMap<BlockStateId, Arc<str>>,
}
impl StateTransforms {
    pub fn from_json(json: &str, states: usize) -> Result<Self, super::DecodeError> {
        let value: serde_json::Value = serde_json::from_str(json)?;
        let arr = |key: &'static str| {
            value[key]
                .as_array()
                .cloned()
                .ok_or(super::DecodeError::Field(key))
        };
        let ids = |v: &serde_json::Value| -> Vec<u32> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_u64())
                        .map(|x| x as u32)
                        .collect()
                })
                .unwrap_or_default()
        };
        let rotate = arr("rotate")?
            .iter()
            .map(|v| {
                let v = ids(v);
                [v[0], v[1], v[2]]
            })
            .collect::<Vec<_>>();
        let mirror = arr("mirror")?
            .iter()
            .map(|v| {
                let v = ids(v);
                [v[0], v[1]]
            })
            .collect::<Vec<_>>();
        let full = arr("full_block")?
            .iter()
            .map(|v| v.as_bool().unwrap_or(false))
            .collect::<Vec<_>>();
        if rotate.len() != states || mirror.len() != states || full.len() != states {
            return Err(super::DecodeError::Field("structure block table size"));
        }
        let loot = ids(&value["loot_containers"])
            .into_iter()
            .map(BlockStateId)
            .collect();
        let mut entity_types = HashMap::new();
        if let Some(types) = value["block_entities"].as_object() {
            for (name, states) in types {
                let name: Arc<str> = Arc::from(name.as_str());
                for id in ids(states) {
                    entity_types.insert(BlockStateId(id), name.clone());
                }
            }
        }
        Ok(Self {
            rotate,
            mirror,
            full,
            loot,
            entity_types,
        })
    }
    /// The block entity type a state carries, when it has one.
    pub fn entity_type(&self, state: BlockStateId) -> Option<&Arc<str>> {
        self.entity_types.get(&state)
    }
    pub fn rotate(&self, state: BlockStateId, rotation: Rotation) -> BlockStateId {
        match rotation {
            Rotation::None => state,
            r => self
                .rotate
                .get(state.0 as usize)
                .map_or(state, |t| BlockStateId(t[r as usize - 1])),
        }
    }
    pub fn mirror(&self, state: BlockStateId, mirror: Mirror) -> BlockStateId {
        match mirror {
            Mirror::None => state,
            m => self
                .mirror
                .get(state.0 as usize)
                .map_or(state, |t| BlockStateId(t[m as usize - 1])),
        }
    }
    pub fn full_block(&self, state: BlockStateId) -> bool {
        self.full.get(state.0 as usize).copied().unwrap_or(false)
    }
    pub fn loot_container(&self, state: BlockStateId) -> bool {
        self.loot.contains(&state)
    }

    pub(crate) fn encode_binary(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(self.rotate.len() as u32).to_le_bytes());
        for &[a, b, c] in &self.rotate {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&b.to_le_bytes());
            out.extend_from_slice(&c.to_le_bytes());
        }
        for &[a, b] in &self.mirror {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&b.to_le_bytes());
        }
        let mut bits = vec![0u8; self.full.len().div_ceil(8)];
        for (i, &f) in self.full.iter().enumerate() {
            if f {
                bits[i >> 3] |= 1 << (i & 7);
            }
        }
        out.extend_from_slice(&bits);
        out.extend_from_slice(&(self.loot.len() as u32).to_le_bytes());
        for &BlockStateId(id) in &self.loot {
            out.extend_from_slice(&id.to_le_bytes());
        }
        let mut sorted_entities: Vec<_> = self.entity_types.iter().collect();
        sorted_entities.sort_by_key(|(id, _)| id.0);
        out.extend_from_slice(&(sorted_entities.len() as u32).to_le_bytes());
        for (&BlockStateId(id), name) in sorted_entities {
            out.extend_from_slice(&id.to_le_bytes());
            let nb = name.as_bytes();
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(nb);
        }
    }

    pub(crate) fn decode_binary(cur: &mut &[u8], states: usize) -> Result<Self, super::DecodeError> {
        let take = |cur: &mut &[u8], n: usize| -> Result<Vec<u8>, super::DecodeError> {
            if cur.len() < n {
                return Err(super::DecodeError::Field("truncated StateTransforms"));
            }
            let (h, t) = cur.split_at(n);
            *cur = t;
            Ok(h.to_vec())
        };
        let u32_le = |cur: &mut &[u8]| -> Result<u32, super::DecodeError> {
            let b = take(cur, 4)?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let count = u32_le(cur)? as usize;
        if count != states || count.checked_mul(20).is_none_or(|n| cur.len() < n) {
            return Err(super::DecodeError::Field("structure block table size"));
        }
        let mut rotate = Vec::with_capacity(count);
        for _ in 0..count {
            rotate.push([u32_le(cur)?, u32_le(cur)?, u32_le(cur)?]);
        }
        let mut mirror = Vec::with_capacity(count);
        for _ in 0..count {
            mirror.push([u32_le(cur)?, u32_le(cur)?]);
        }
        let bit_bytes = take(cur, count.div_ceil(8))?;
        let full = (0..count)
            .map(|i| (bit_bytes[i >> 3] & (1 << (i & 7))) != 0)
            .collect();
        let loot_len = u32_le(cur)? as usize;
        if loot_len > cur.len() / 4 {
            return Err(super::DecodeError::Field("truncated structure loot list"));
        }
        let mut loot = BTreeSet::new();
        for _ in 0..loot_len {
            loot.insert(BlockStateId(u32_le(cur)?));
        }
        let ent_len = u32_le(cur)? as usize;
        if ent_len > cur.len() / 6 {
            return Err(super::DecodeError::Field("truncated structure entity types"));
        }
        let mut entity_types = HashMap::with_capacity(ent_len);
        let mut interned: HashMap<String, Arc<str>> = HashMap::new();
        for _ in 0..ent_len {
            let id = BlockStateId(u32_le(cur)?);
            let lb = take(cur, 2)?;
            let nlen = u16::from_le_bytes([lb[0], lb[1]]) as usize;
            let nb = take(cur, nlen)?;
            let s = String::from_utf8(nb).map_err(|_| super::DecodeError::Field("entity utf8"))?;
            let arc = interned
                .entry(s)
                .or_insert_with_key(|k| Arc::from(k.as_str()))
                .clone();
            entity_types.insert(id, arc);
        }
        Ok(Self {
            rotate,
            mirror,
            full,
            loot,
            entity_types,
        })
    }
}

fn qualified(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The template files and the ones loaded so far, shared by the resources and
/// their lazy templates.
struct TemplateStore {
    registry: &'static BlockRegistry,
    transforms: Arc<StateTransforms>,
    dir: PathBuf,
    loaded: RwLock<HashMap<String, Arc<StructureTemplate>>>,
    /// Data packs' template files, which win over the prepared ones.
    pack_templates: BTreeMap<String, Arc<[u8]>>,
}
impl TemplateStore {
    fn get(&self, id: &str) -> Arc<StructureTemplate> {
        if let Some(found) = self.loaded.read().unwrap().get(id) {
            return found.clone();
        }
        let (namespace, path) = id.split_once(':').unwrap();
        let file = self.dir.join(namespace).join(format!("{path}.nbt"));
        let bytes = match self.pack_templates.get(id) {
            Some(bytes) => Some(bytes.to_vec()),
            None => horizon_core::prepared_files::read(&file).ok(),
        };
        let loaded = bytes.and_then(|bytes| {
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(bytes.as_slice())
                .read_to_end(&mut raw)
                .ok()?;
            StructureTemplate::from_bytes(
                &raw,
                Limits::templates(),
                self.registry,
                &self.transforms,
            )
            .ok()
        });
        // StructureTemplateManager.getOrCreate: missing templates are empty.
        let mut loaded = loaded.unwrap_or_else(StructureTemplate::empty);
        loaded.location = id.into();
        let loaded = Arc::new(loaded);
        // Two threads may load the same file: every caller gets the first
        // one kept, so templates stay comparable by pointer.
        self.loaded
            .write()
            .unwrap()
            .entry(id.to_owned())
            .or_insert(loaded)
            .clone()
    }
}

/// A pool element's template, read from its file on first use.
#[derive(Clone)]
pub struct LazyTemplate {
    id: String,
    store: Option<Arc<TemplateStore>>,
    cell: OnceLock<Arc<StructureTemplate>>,
}
impl LazyTemplate {
    /// An already loaded template.
    pub fn loaded(template: Arc<StructureTemplate>) -> Self {
        Self {
            id: String::new(),
            store: None,
            cell: OnceLock::from(template),
        }
    }
    /// The template (the resources' shared one: comparable by pointer).
    pub fn arc(&self) -> &Arc<StructureTemplate> {
        self.cell.get_or_init(|| {
            self.store
                .as_ref()
                .expect("a lazy template has its store")
                .get(&self.id)
        })
    }
}
impl std::ops::Deref for LazyTemplate {
    type Target = StructureTemplate;
    fn deref(&self) -> &StructureTemplate {
        self.arc()
    }
}
impl std::fmt::Debug for LazyTemplate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&**self.arc(), f)
    }
}

/// Lazily loaded templates (`structure/<namespace>/<path>.nbt`, gzip NBT) and
/// processor lists, shared by all generators of one resource bundle.
pub struct StructureResources {
    pub registry: &'static BlockRegistry,
    pub transforms: Arc<StateTransforms>,
    templates: Arc<TemplateStore>,
    pub processor_lists: BTreeMap<String, String>,
    jigsaw_states: BTreeMap<BlockStateId, bool>,
    pub(crate) waterlogged: HashMap<BlockStateId, BlockStateId>,
    sources: BTreeSet<BlockStateId>,
    /// Block names in each block tag, for processors matching tags by block.
    pub block_tags: BTreeMap<String, BTreeSet<String>>,
}
impl std::fmt::Debug for StructureResources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StructureResources")
    }
}
impl StructureResources {
    pub fn new(
        registry: &'static BlockRegistry,
        transforms: StateTransforms,
        dir: &Path,
        processor_lists: BTreeMap<String, String>,
        block_tags: &BTreeMap<String, Vec<String>>,
    ) -> Self {
        let mut sources = BTreeSet::new();
        let fluids = crate::fluid::FluidStateTable::new(registry).ok();
        let mut jigsaw_states = BTreeMap::new();
        let mut waterlogged = HashMap::new();
        for id in 0..registry.len() {
            let id = BlockStateId(id as u32);
            let state = registry.state(id).unwrap();
            if state.name == "minecraft:jigsaw" {
                let orientation = state
                    .properties
                    .get("orientation")
                    .cloned()
                    .unwrap_or_default();
                let front = orientation.split('_').next().unwrap_or("");
                jigsaw_states.insert(id, !matches!(front, "up" | "down"));
            }
            if fluids
                .as_ref()
                .and_then(|table| table.get(id))
                .is_some_and(|fluid| fluid.is_source())
            {
                sources.insert(id);
            }
            // SlabBlock.placeLiquid refuses double slabs.
            let double_slab = state.name.ends_with("_slab")
                && state.properties.get("type").map(String::as_str) == Some("double");
            if !double_slab
                && state.properties.get("waterlogged").map(String::as_str) == Some("false")
            {
                let mut wet = state.clone();
                wet.properties.insert("waterlogged".into(), "true".into());
                if let Some(wet) = registry.id(&wet) {
                    waterlogged.insert(id, wet);
                }
            }
        }
        let transforms = Arc::new(transforms);
        Self {
            registry,
            transforms: transforms.clone(),
            templates: Arc::new(TemplateStore {
                registry,
                transforms,
                dir: dir.to_owned(),
                loaded: RwLock::new(HashMap::new()),
                pack_templates: BTreeMap::new(),
            }),
            processor_lists,
            jigsaw_states,
            waterlogged,
            sources,
            block_tags: block_tags
                .iter()
                .map(|(k, v)| (k.clone(), v.iter().cloned().collect()))
                .collect(),
        }
    }
    /// These resources with data packs' template files over the prepared ones.
    pub fn with_pack_templates(mut self, templates: BTreeMap<String, Arc<[u8]>>) -> Self {
        // A fresh store: templates loaded before would come from the old files.
        self.templates = Arc::new(TemplateStore {
            registry: self.registry,
            transforms: self.transforms.clone(),
            dir: self.templates.dir.clone(),
            loaded: RwLock::new(HashMap::new()),
            pack_templates: templates,
        });
        self
    }
    /// StructureTemplateManager.getOrCreate; missing templates are empty.
    pub fn template(&self, id: &str) -> Option<Arc<StructureTemplate>> {
        Some(self.templates.get(&qualified(id)))
    }
    /// A template loaded on its first use, as a pool element's
    /// (StructureTemplateManager.getOrCreate runs when vanilla first touches
    /// the element, not when its pool is read).
    pub fn lazy_template(&self, id: &str) -> LazyTemplate {
        LazyTemplate {
            id: qualified(id),
            store: Some(self.templates.clone()),
            cell: OnceLock::new(),
        }
    }
    /// Whether the state's fluid is a source (water/lava level 0, waterlogged).
    pub fn source_fluid(&self, state: BlockStateId) -> bool {
        self.sources.contains(&state)
    }
    pub fn jigsaw_horizontal(&self, state: BlockStateId) -> Option<bool> {
        self.jigsaw_states.get(&state).copied()
    }
    pub fn processor_list(
        &self,
        json: &str,
        bindings: &super::block_feature::FeatureBlockBindings<'_>,
    ) -> Result<ProcessorList, super::DecodeError> {
        ProcessorList::decode(json, self, bindings)
    }
    pub fn is_jigsaw(&self, state: BlockStateId) -> bool {
        self.jigsaw_states.contains_key(&state)
    }
}
