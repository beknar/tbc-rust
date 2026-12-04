use serde::Deserialize;
use std::collections::HashSet;
use std::error::Error;
use std::fmt;

/// Source monster definitions and per-tier multipliers, before Unreal asset measurement.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonsterTable {
    #[serde(rename = "_note")]
    pub note: Option<String>,
    pub tiers: TierMultipliers,
    pub monsters: Vec<Monster>,
}

/// Multipliers indexed by tier minus one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierMultipliers {
    pub health: Vec<f64>,
    pub damage: Vec<f64>,
    pub speed: Vec<f64>,
    pub attack_interval: Vec<f64>,
    pub ability: Vec<f64>,
}

/// A gallery entry. Rank identifies the entry; names are not unique.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monster {
    pub rank: u32,
    pub name: String,
    pub tier: usize,
    pub pack: String,
    pub height: f64,
    pub mesh: String,
    pub parts: Vec<String>,
    pub idle: String,
    pub walk: String,
    pub attacks: Vec<String>,
    pub hit: String,
    pub death: String,
    pub sound: String,
    pub ability: MonsterAbility,
    pub weapon: bool,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum MonsterAbility {
    None,
    Poison,
    Weaken,
    Slow,
}

/// A malformed JSON document or an invalid source monster table.
#[derive(Debug)]
pub enum MonsterTableError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for MonsterTableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid monster table JSON: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid monster table: {message}"),
        }
    }
}

impl Error for MonsterTableError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse and validate the source `monster_tiers.json` format.
pub fn parse_monster_tiers(json: &str) -> Result<MonsterTable, MonsterTableError> {
    let data: MonsterTable = serde_json::from_str(json).map_err(MonsterTableError::Json)?;
    let tiers = &data.tiers;
    let count = tiers.health.len();
    if count == 0 {
        return Err(MonsterTableError::Invalid("tiers must not be empty".into()));
    }
    for (name, values) in [
        ("health", &tiers.health),
        ("damage", &tiers.damage),
        ("speed", &tiers.speed),
        ("attack_interval", &tiers.attack_interval),
        ("ability", &tiers.ability),
    ] {
        if values.len() != count
            || values.iter().any(|value| {
                !value.is_finite()
                    || if name == "ability" {
                        *value < 0.0
                    } else {
                        *value <= 0.0
                    }
            })
        {
            return Err(MonsterTableError::Invalid(format!(
                "{name} multipliers must match the tier count and have valid values"
            )));
        }
    }
    if data.monsters.is_empty() {
        return Err(MonsterTableError::Invalid(
            "monsters must not be empty".into(),
        ));
    }
    let mut ranks = HashSet::new();
    for monster in &data.monsters {
        if monster.rank == 0 || !ranks.insert(monster.rank) {
            return Err(MonsterTableError::Invalid(format!(
                "invalid or duplicate monster rank {}",
                monster.rank
            )));
        }
        if monster.tier == 0
            || monster.tier > count
            || !monster.height.is_finite()
            || monster.height <= 0.0
        {
            return Err(MonsterTableError::Invalid(format!(
                "monster {} has invalid tier or height",
                monster.rank
            )));
        }
        let fields = [
            &monster.name,
            &monster.pack,
            &monster.mesh,
            &monster.idle,
            &monster.walk,
            &monster.hit,
            &monster.death,
            &monster.sound,
        ];
        if fields.iter().any(|value| value.trim().is_empty())
            || monster.attacks.is_empty()
            || monster
                .attacks
                .iter()
                .chain(&monster.parts)
                .any(|value| value.trim().is_empty())
        {
            return Err(MonsterTableError::Invalid(format!(
                "monster {} has an empty required field or asset path",
                monster.rank
            )));
        }
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../fixtures/monster-tiers.json");

    #[test]
    fn reads_source_rat_and_tier_multipliers() {
        let table = parse_monster_tiers(FIXTURE).unwrap();
        let rat = &table.monsters[0];
        assert_eq!((rat.rank, rat.name.as_str(), rat.tier), (1, "Rat", 1));
        assert_eq!(rat.ability, MonsterAbility::None);
        assert_eq!(table.tiers.health[rat.tier - 1], 0.5);
    }

    #[test]
    fn rejects_invalid_entries_and_tiers() {
        for invalid in [
            FIXTURE.replace("\"tier\": 1", "\"tier\": 0"),
            FIXTURE.replace("\"height\": 50.0", "\"height\": 0.0"),
            FIXTURE.replace(
                "\"attacks\": [\"/Game/Cartoon_Zombies_Pack/Animations/Rat_Zombie/Anim_Rat_Attack\"]",
                "\"attacks\": []",
            ),
            FIXTURE.replace("\"ability\": \"None\"", "\"ability\": \"Unknown\""),
            FIXTURE.replace("\"speed\": [1.0, 1.05, 1.1, 1.15, 1.2]", "\"speed\": [1.0]"),
        ] {
            assert!(parse_monster_tiers(&invalid).is_err());
        }
        let duplicate = FIXTURE.replace("\"monsters\": [", "\"monsters\": [ {\"rank\": 1, \"name\": \"x\", \"tier\": 1, \"pack\": \"x\", \"height\": 1, \"mesh\": \"x\", \"parts\": [], \"idle\": \"x\", \"walk\": \"x\", \"attacks\": [\"x\"], \"hit\": \"x\", \"death\": \"x\", \"sound\": \"x\", \"ability\": \"None\", \"weapon\": false},");
        assert!(parse_monster_tiers(&duplicate)
            .unwrap_err()
            .to_string()
            .contains("duplicate"));
    }
}
