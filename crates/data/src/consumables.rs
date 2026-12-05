use serde::Deserialize;
use std::collections::HashSet;
use std::error::Error;
use std::fmt;

/// Source-format consumable definitions, before tier and loot integration.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumableTable {
    #[serde(rename = "_note")]
    pub note: Option<String>,
    pub items: Vec<Consumable>,
}

/// One definition from `random_dungeon_magic4/items.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Consumable {
    pub name: String,
    pub kind: ConsumableKind,
    pub amount: f64,
    pub seconds: f64,
    /// Relative selection weight, called `rarity` in the source JSON.
    pub rarity: f64,
}

/// Supported kinds in the source's level-4 item importer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ConsumableKind {
    Healing,
    Mana,
    Speed,
    Food,
}

/// A malformed document or invalid consumable definitions.
#[derive(Debug)]
pub enum ConsumableTableError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ConsumableTableError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid consumable JSON: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid consumable table: {message}"),
        }
    }
}

impl Error for ConsumableTableError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse and validate the level-4 consumable table, preserving source order.
pub fn parse_consumables(json: &str) -> Result<ConsumableTable, ConsumableTableError> {
    let table: ConsumableTable = serde_json::from_str(json).map_err(ConsumableTableError::Json)?;
    if table.items.is_empty() {
        return Err(ConsumableTableError::Invalid(
            "items must not be empty".into(),
        ));
    }
    let mut names = HashSet::new();
    let mut total = 0.0;
    for (index, item) in table.items.iter().enumerate() {
        let name = item.name.trim();
        if name.is_empty() || !names.insert(name.to_lowercase()) {
            return Err(ConsumableTableError::Invalid(format!(
                "entry {index}: empty or duplicate name"
            )));
        }
        if !item.amount.is_finite()
            || item.amount <= 0.0
            || !item.seconds.is_finite()
            || item.seconds < 0.0
            || !item.rarity.is_finite()
            || item.rarity < 0.0
            || (matches!(item.kind, ConsumableKind::Speed | ConsumableKind::Food)
                && item.seconds == 0.0)
        {
            return Err(ConsumableTableError::Invalid(format!(
                "entry {index}: invalid amount, duration or weight"
            )));
        }
        total += item.rarity;
        if !total.is_finite() {
            return Err(ConsumableTableError::Invalid("weight sum overflows".into()));
        }
    }
    if total == 0.0 {
        return Err(ConsumableTableError::Invalid(
            "total weight must be positive".into(),
        ));
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = include_str!("../../../fixtures/consumables.json");

    #[test]
    fn accepts_source_shape_and_preserves_order() {
        let table = parse_consumables(TABLE).unwrap();
        assert_eq!(table.items.len(), 2);
        assert_eq!(table.items[0].kind, ConsumableKind::Healing);
        assert_eq!(table.items[1].kind, ConsumableKind::Food);
        assert_eq!(table.items[1].rarity, 1.0);
    }

    #[test]
    fn rejects_invalid_and_ambiguous_data() {
        for invalid in [
            r#"{"items":[]}"#.to_owned(),
            TABLE.replace("\"food\"", "\"unknown\""),
            TABLE.replace("\"Example food\"", "\" example RED \""),
            TABLE.replace("\"amount\": 0.2", "\"amount\": 0"),
            TABLE.replace("\"seconds\": 10", "\"seconds\": 0"),
            TABLE.replace("\"rarity\": 3", "\"rarity\": -1"),
            TABLE
                .replace("\"rarity\": 3", "\"rarity\": 0")
                .replace("\"rarity\": 1", "\"rarity\": 0"),
            TABLE.replace("\"amount\": 0.2", "\"amount\": 1e999"),
        ] {
            assert!(parse_consumables(&invalid).is_err(), "{invalid}");
        }
    }
}
