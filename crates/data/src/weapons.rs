use std::collections::HashSet;
use std::error::Error;
use std::fmt;

use serde::Deserialize;

/// Weapon entries from the level-5 source table. Its descriptive rules are not interpreted.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponTable {
    #[serde(rename = "_note")]
    pub note: Option<String>,
    #[serde(rename = "rules")]
    _rules: serde::de::IgnoredAny,
    pub weapons: Vec<Weapon>,
}

/// A source weapon definition; gallery is an identifier, not a loaded asset.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: WeaponKind,
    pub speed: u8,
    pub damage: u8,
    pub tiers: Vec<u32>,
    pub durability: u32,
    pub rarity: f64,
    pub gallery: String,
}

/// Weapon categories used by the level-5 importer.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub enum WeaponKind {
    #[serde(rename = "short sword")]
    ShortSword,
    #[serde(rename = "one handed sword")]
    OneHandedSword,
    #[serde(rename = "two handed sword")]
    TwoHandedSword,
    #[serde(rename = "curved and eastern sword")]
    CurvedAndEasternSword,
    #[serde(rename = "short blades")]
    ShortBlades,
    #[serde(rename = "ranged")]
    Ranged,
}

#[derive(Debug)]
pub enum WeaponTableError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for WeaponTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid weapon JSON: {error}"),
            Self::Invalid(error) => write!(f, "invalid weapon table: {error}"),
        }
    }
}

impl Error for WeaponTableError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse and validate level-5 weapon entries in source order.
pub fn parse_weapons(json: &str) -> Result<WeaponTable, WeaponTableError> {
    let table: WeaponTable = serde_json::from_str(json).map_err(WeaponTableError::Json)?;
    if table.weapons.is_empty() {
        return Err(WeaponTableError::Invalid(
            "weapons must not be empty".into(),
        ));
    }
    let mut names = HashSet::new();
    for (index, weapon) in table.weapons.iter().enumerate() {
        let mut tiers = HashSet::new();
        if weapon.name.trim().is_empty()
            || !names.insert(weapon.name.trim().to_lowercase())
            || weapon.gallery.trim().is_empty()
            || !(1..=10).contains(&weapon.speed)
            || !(1..=10).contains(&weapon.damage)
            || weapon.durability == 0
            || !weapon.rarity.is_finite()
            || weapon.rarity < 0.0
            || weapon.tiers.is_empty()
            || weapon
                .tiers
                .iter()
                .any(|tier| *tier == 0 || !tiers.insert(*tier))
        {
            return Err(WeaponTableError::Invalid(format!(
                "entry {index}: invalid weapon"
            )));
        }
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = include_str!("../../../fixtures/weapons.json");

    #[test]
    fn accepts_source_entries_in_order() {
        let table = parse_weapons(TABLE).unwrap();
        assert_eq!(table.weapons[0].kind, WeaponKind::ShortBlades);
        assert_eq!(table.weapons[0].tiers, [1, 2]);
    }

    #[test]
    fn rejects_invalid_entries() {
        for invalid in [
            TABLE.replace("\"speed\": 10", "\"speed\": 11"),
            TABLE.replace("\"damage\": 1", "\"damage\": 0"),
            TABLE.replace("[1, 2]", "[1, 1]"),
            TABLE.replace("[1, 2]", "[]"),
            TABLE.replace("\"durability\": 50", "\"durability\": 0"),
            TABLE.replace("\"rarity\": 3", "\"rarity\": -1"),
            TABLE.replace("\"short blades\"", "\"unknown\""),
            TABLE.replace("\"gallery\": \"example\"", "\"gallery\": \" \""),
            r#"{"rules":{},"weapons":[]}"#.to_owned(),
        ] {
            assert!(parse_weapons(&invalid).is_err(), "{invalid}");
        }
    }
}
