use std::collections::{BTreeMap, HashSet};
use std::error::Error;
use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use crate::consumables::ConsumableTable;

#[derive(Deserialize)]
struct TierDocument {
    tiers: BTreeMap<String, Value>,
}

/// Validated level-5 name-prefix assignments for level-4 consumables.
#[derive(Debug)]
pub struct ConsumableTiers {
    prefixes: BTreeMap<String, Vec<u32>>,
}

#[derive(Debug)]
pub enum ConsumableTiersError {
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for ConsumableTiersError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid tier JSON: {error}"),
            Self::Invalid(error) => write!(f, "invalid consumable tiers: {error}"),
        }
    }
}

impl Error for ConsumableTiersError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Invalid(_) => None,
        }
    }
}

/// Parse only `tiers` from the level-5 loot document; other families are not validated.
pub fn parse_consumable_tiers(json: &str) -> Result<ConsumableTiers, ConsumableTiersError> {
    let document: TierDocument = serde_json::from_str(json).map_err(ConsumableTiersError::Json)?;
    let mut prefixes = BTreeMap::new();
    for (name, value) in document.tiers {
        if name == "_note" {
            if !value.is_string() {
                return Err(ConsumableTiersError::Invalid(
                    "_note must be a string".into(),
                ));
            }
            continue;
        }
        if name.is_empty() || name.trim() != name || name.starts_with('_') {
            return Err(ConsumableTiersError::Invalid(format!(
                "invalid prefix {name:?}"
            )));
        }
        let tiers: Vec<u32> = serde_json::from_value(value).map_err(ConsumableTiersError::Json)?;
        let mut unique = HashSet::new();
        if tiers.is_empty() || tiers.iter().any(|tier| *tier == 0 || !unique.insert(*tier)) {
            return Err(ConsumableTiersError::Invalid(format!(
                "invalid tiers for {name}"
            )));
        }
        prefixes.insert(name, tiers);
    }
    if prefixes.is_empty() {
        return Err(ConsumableTiersError::Invalid("no prefixes".into()));
    }
    Ok(ConsumableTiers { prefixes })
}

impl ConsumableTiers {
    /// Resolve exact names or a prefix followed by a space, as in the source importer.
    /// Missing and ambiguous matches are errors.
    pub fn for_name(&self, name: &str) -> Result<&[u32], ConsumableTiersError> {
        let mut matches = self.prefixes.iter().filter(|(prefix, _)| {
            name == prefix.as_str()
                || name
                    .strip_prefix(prefix.as_str())
                    .is_some_and(|rest| rest.starts_with(' '))
        });
        let Some((_, tiers)) = matches.next() else {
            return Err(ConsumableTiersError::Invalid(format!(
                "no tier for {name:?}"
            )));
        };
        if matches.next().is_some() {
            return Err(ConsumableTiersError::Invalid(format!(
                "ambiguous tier for {name:?}"
            )));
        }
        Ok(tiers)
    }

    /// Require every consumable to resolve to one tier assignment.
    pub fn validate_table(&self, table: &ConsumableTable) -> Result<(), ConsumableTiersError> {
        for item in &table.items {
            self.for_name(&item.name)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consumables::parse_consumables;

    #[test]
    fn resolves_source_style_names_and_validates_consumables() {
        let tiers = parse_consumable_tiers(
            r#"{"tiers":{"_note":"example","Example":[1],"Example food":[2]}}"#,
        )
        .unwrap();
        assert_eq!(tiers.for_name("Example").unwrap(), &[1]);
        assert_eq!(tiers.for_name("Example red").unwrap(), &[1]);
        assert!(tiers.for_name("Example food").is_err());
        assert!(tiers.for_name("Examples").is_err());
        let tiers = parse_consumable_tiers(
            r#"{"tiers":{"Example red":[1],"Example food":[2]},"components":{}}"#,
        )
        .unwrap();
        tiers
            .validate_table(
                &parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap(),
            )
            .unwrap();
        assert!(tiers.for_name("unknown").is_err());
    }

    #[test]
    fn rejects_invalid_prefixes_and_tiers() {
        for json in [
            r#"{"tiers":{}}"#,
            r#"{"tiers":{"_note":1}}"#,
            r#"{"tiers":{" bad":[1]}}"#,
            r#"{"tiers":{"A":[]}}"#,
            r#"{"tiers":{"A":[0]}}"#,
            r#"{"tiers":{"A":[1,1]}}"#,
            r#"{"tiers":{"A":[-1]}}"#,
        ] {
            assert!(parse_consumable_tiers(json).is_err(), "{json}");
        }
    }
}
