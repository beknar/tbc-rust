//! Loading and validation for portable source-game data.

use serde::Deserialize;
use std::collections::HashSet;
use std::error::Error;
use std::fmt;

mod consumable_tiers;
mod consumables;
mod monsters;
mod parity;
mod weapons;
pub use consumable_tiers::{parse_consumable_tiers, ConsumableTiers, ConsumableTiersError};
pub use consumables::{
    parse_consumables, Consumable, ConsumableKind, ConsumableTable, ConsumableTableError,
};
pub use monsters::{
    parse_monster_tiers, Monster, MonsterAbility, MonsterTable, MonsterTableError, TierMultipliers,
};
pub use parity::{
    parse_ue5_parity_baseline, ContainerBaseline, EnemyAttackTrace, GeneratorBaseline,
    MonsterDefBaseline, ParityBaselineError, PlayerAttackTrace, PlayerBaseline, PortalBaseline,
    RoomBaseline, RouteBaseline, SectionBaseline, SpawnedMonsterBaseline, Ue5ParityBaseline,
    WallTraceBaseline, WeaponDefBaseline,
};
pub use weapons::{parse_weapons, Weapon, WeaponKind, WeaponTable, WeaponTableError};

/// Ordered dungeon progression from `SourceArt/dungeons/chain.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DungeonChain {
    #[serde(rename = "_doc")]
    pub documentation: Option<String>,
    pub chain: Vec<Dungeon>,
}

/// One source-game dungeon and its key and map items.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dungeon {
    pub key: String,
    pub level: String,
    pub town: String,
    pub title: String,
    pub key_item: String,
    pub map_item: String,
    pub key_looks: Option<String>,
    pub map_looks: Option<String>,
}

/// A malformed JSON document or an invalid dungeon chain.
#[derive(Debug)]
pub enum ChainError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ChainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid dungeon chain JSON: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid dungeon chain: {message}"),
        }
    }
}

impl Error for ChainError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse source-format JSON and check the invariants needed for progression.
pub fn parse_dungeon_chain(json: &str) -> Result<DungeonChain, ChainError> {
    let data: DungeonChain = serde_json::from_str(json).map_err(ChainError::Json)?;
    if data.chain.is_empty() {
        return Err(ChainError::Invalid("chain must not be empty".into()));
    }

    let mut keys = HashSet::new();
    let mut levels = HashSet::new();
    for (index, dungeon) in data.chain.iter().enumerate() {
        for (name, value) in [
            ("level", &dungeon.level),
            ("town", &dungeon.town),
            ("title", &dungeon.title),
        ] {
            if value.trim().is_empty() {
                return Err(ChainError::Invalid(format!(
                    "entry {index}: {name} must not be empty"
                )));
            }
        }
        if index == 0 {
            if !dungeon.key.is_empty()
                || !dungeon.key_item.is_empty()
                || !dungeon.map_item.is_empty()
            {
                return Err(ChainError::Invalid(
                    "entry 0: starting dungeon must have empty key and items".into(),
                ));
            }
        } else if dungeon.key.trim().is_empty()
            || dungeon.key_item.trim().is_empty()
            || dungeon.map_item.trim().is_empty()
        {
            return Err(ChainError::Invalid(format!(
                "entry {index}: key, key_item and map_item must not be empty"
            )));
        }
        if !keys.insert(&dungeon.key) {
            return Err(ChainError::Invalid(format!(
                "entry {index}: duplicate dungeon key {:?}",
                dungeon.key
            )));
        }
        if !levels.insert(&dungeon.level) {
            return Err(ChainError::Invalid(format!(
                "entry {index}: duplicate level {:?}",
                dungeon.level
            )));
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../fixtures/dungeon-chain.json");

    #[test]
    fn reads_source_format_in_order() {
        let data = parse_dungeon_chain(FIXTURE).unwrap();
        assert_eq!(data.chain.len(), 2);
        assert_eq!(data.chain[0].level, "mistward_castle");
        assert_eq!(data.chain[1].key_item, "Catacomb Key");
    }

    #[test]
    fn rejects_missing_required_fields_and_malformed_json() {
        assert!(parse_dungeon_chain(r#"{"chain":[{"key":""}]}"#).is_err());
        assert!(parse_dungeon_chain("{").is_err());
    }

    #[test]
    fn rejects_invalid_progression() {
        let duplicate = FIXTURE.replace("\"vel_morrath\"", "\"mistward_castle\"");
        let error = parse_dungeon_chain(&duplicate).unwrap_err().to_string();
        assert!(error.contains("duplicate level"), "{error}");

        assert!(parse_dungeon_chain(r#"{"chain":[]}"#).is_err());
        let missing_key = FIXTURE.replace("\"Catacomb Key\"", "\"\"");
        assert!(parse_dungeon_chain(&missing_key).is_err());
    }
}
