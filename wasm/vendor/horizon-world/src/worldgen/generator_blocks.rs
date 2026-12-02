//! Optional block-behavior registries used by feature placement: physical
//! properties, face support, collision and survival rules. Loaded from the
//! bundle's `blocks/` directory (Java-exported, see crates/horizon-prepare).
use super::generator::GeneratorError;
use crate::{
    block_collision::BlockCollisionRegistry,
    block_properties::BlockPropertiesRegistry,
    block_support::BlockSupportRegistry,
    block_survival::{BlockSurvivalRegistry, SurvivalDefinitions, SurvivalRule},
    collision::CachedCollisionRegistry,
    registry::{BlockRegistry, BlockTableFile},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::Arc,
};

pub(super) struct BlockBehavior {
    pub(super) properties: BlockPropertiesRegistry<'static>,
    pub(super) support: Arc<BlockSupportRegistry<'static>>,
    pub(super) collision: Arc<BlockCollisionRegistry<'static>>,
    pub(super) survival: BlockSurvivalRegistry<'static>,
    pub(super) double_plants: BTreeSet<String>,
    pub(super) mossy_carpets: BTreeSet<String>,
}
fn resource(message: impl Into<String>) -> GeneratorError {
    GeneratorError::Resource(message.into())
}
fn rule(name: &str) -> Option<SurvivalRule> {
    use SurvivalRule::*;
    if let Some(tag) = name.strip_prefix("TagBelow:") {
        return Some(TagBelow(tag.to_owned()));
    }
    Some(match name {
        "CactusFlower" => CactusFlower,
        "Seagrass" => Seagrass,
        "BubbleColumn" => BubbleColumn,
        "RedstoneWire" => RedstoneWire,
        "DoublePlant" => DoublePlant,
        "Door" => Door,
        "BigDripleaf" => BigDripleaf,
        "BigDripleafStem" => BigDripleafStem,
        "Farmland" => Farmland,
        "Cocoa" => Cocoa,
        "Crop" => Crop,
        "GrowingPlant" => GrowingPlant,
        "MangrovePropagule" => MangrovePropagule,
        "Speleothem" => Speleothem,
        "Scaffolding" => Scaffolding,
        "PistonHead" => PistonHead,
        "ChorusPlant" => ChorusPlant,
        "ChorusFlower" => ChorusFlower,
        "PitcherCrop" => PitcherCrop,
        "Multiface" => Multiface,
        "Vine" => Vine,
        "HangingMoss" => HangingMoss,
        "SnowLayer" => SnowLayer,
        "SeaPickle" => SeaPickle,
        "Fire" => Fire,
        "Cactus" => Cactus,
        "Path" => Path,
        "Mushroom" => Mushroom,
        "Bell" => Bell,
        "SugarCane" => SugarCane,
        "LilyPad" => LilyPad,
        "Frogspawn" => Frogspawn,
        "SporeBlossom" => SporeBlossom,
        "SmallDripleaf" => SmallDripleaf,
        "TallSeagrass" => TallSeagrass,
        "Always" => Always,
        "SolidBelow" => SolidBelow,
        "SolidBehind" => SolidBehind,
        "NonAirBelow" => NonAirBelow,
        "MossCarpet" => MossCarpet,
        "CenterBelow" => CenterBelow,
        "Lantern" => Lantern,
        "FullAbove" => FullAbove,
        "FullBehind" => FullBehind,
        "RigidOrCenterBelow" => RigidOrCenterBelow,
        "RigidBelow" => RigidBelow,
        "FullBelow" => FullBelow,
        "CenterAbove" => CenterAbove,
        "FaceAttached" => FaceAttached,
        "SupportsBamboo" => SupportsBamboo,
        _ => return None,
    })
}
impl BlockBehavior {
    /// Files: `block-properties.nbt`, `cached-collision.nbt`,
    /// `cached-support.nbt`, `survival-rules.json`,
    /// `survival-extra-definitions.json` and `placement-definitions.json`.
    pub(super) fn load(
        dir: &Path,
        registry: &'static BlockRegistry,
        tags: &BTreeMap<String, Vec<String>>,
        fluid_tags: &BTreeMap<String, Vec<String>>,
    ) -> Result<Option<Self>, GeneratorError> {
        if !dir.join("block-properties.nbt").exists() {
            return Ok(None);
        }
        let read = |name: &str| -> Result<Vec<u8>, GeneratorError> {
            fs::read(dir.join(name)).map_err(Into::into)
        };
        Self::from_bytes(
            &read("block-properties.nbt")?,
            &read("cached-collision.nbt")?,
            &read("cached-support.nbt")?,
            &read("survival-rules.json")?,
            &read("survival-extra-definitions.json")?,
            &read("placement-definitions.json")?,
            registry,
            tags,
            fluid_tags,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_bytes(
        block_properties_nbt: &[u8],
        cached_collision_nbt: &[u8],
        cached_support_nbt: &[u8],
        survival_rules_json: &[u8],
        survival_extra_json: &[u8],
        placement_defs_json: &[u8],
        registry: &'static BlockRegistry,
        tags: &BTreeMap<String, Vec<String>>,
        fluid_tags: &BTreeMap<String, Vec<String>>,
    ) -> Result<Option<Self>, GeneratorError> {
        let support = BlockSupportRegistry::from_table(
            BlockTableFile::read(cached_support_nbt, registry)
                .map_err(|e| resource(format!("cached-support.nbt: {e}")))?
                .table("support")?,
        )?;
        let collisions = CachedCollisionRegistry::from_table(
            BlockTableFile::read(cached_collision_nbt, registry)
                .map_err(|e| resource(format!("cached-collision.nbt: {e}")))?
                .table("collision")?,
        )?;
        let properties = BlockPropertiesRegistry::from_table(
            BlockTableFile::read(block_properties_nbt, registry)
                .map_err(|e| resource(format!("block-properties.nbt: {e}")))?
                .table("block property")?,
            &collisions,
        )?;
        let support = Arc::new(support);
        let collision = Arc::new(BlockCollisionRegistry::new(Arc::new(collisions))?);
        let rules_val: Value = serde_json::from_slice(survival_rules_json)?;
        let rules = rules_val
            .as_object()
            .ok_or_else(|| resource("survival rules"))?
            .iter()
            .map(|(name, value)| {
                let text = value.as_str().unwrap_or_default();
                rule(text)
                    .map(|rule| (name.clone(), rule))
                    .ok_or_else(|| resource(format!("unknown survival rule {text}")))
            })
            .collect::<Result<_, _>>()?;
        let extra: Value = serde_json::from_slice(survival_extra_json)?;
        let definitions = SurvivalDefinitions {
            rules,
            ignition_odds: serde_json::from_value(extra["ignition_odds"].clone())?,
            fence_gates: serde_json::from_value(extra["fence_gates"].clone())?,
        };
        let survival = BlockSurvivalRegistry::new(
            registry,
            &properties,
            support.clone(),
            collision.clone(),
            &definitions,
            tags,
            fluid_tags,
        )?;
        let placement: Value = serde_json::from_slice(placement_defs_json)?;
        Ok(Some(Self {
            double_plants: serde_json::from_value(placement["double_plants"].clone())?,
            mossy_carpets: serde_json::from_value(placement["mossy_carpets"].clone())?,
            properties,
            support,
            collision,
            survival,
        }))
    }
}
