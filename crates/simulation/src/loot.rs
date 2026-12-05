//! Provisional deterministic weighted selection for source-format consumables.

use std::error::Error;
use std::fmt;

use tbc_data::{Consumable, ConsumableTable, ConsumableTiers, ConsumableTiersError};
use tbc_generation::Stream;

#[derive(Debug)]
pub enum LootError {
    Tiers(ConsumableTiersError),
    InvalidTier,
    InvalidWeight,
    EmptyPool,
}

impl fmt::Display for LootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tiers(error) => write!(f, "loot tiers: {error}"),
            Self::InvalidTier => write!(f, "loot tier must be positive"),
            Self::InvalidWeight => write!(f, "invalid loot weight or weight sum"),
            Self::EmptyPool => write!(f, "loot tier has no positive-weight consumables"),
        }
    }
}

impl Error for LootError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Tiers(error) => Some(error),
            _ => None,
        }
    }
}

/// A validated, tier-filtered pool borrowing definitions in source order.
pub struct ConsumablePool<'a> {
    items: Vec<&'a Consumable>,
    total: f64,
}

impl<'a> ConsumablePool<'a> {
    /// Validate definitions and build a pool for one room tier.
    pub fn new(
        table: &'a ConsumableTable,
        tiers: &ConsumableTiers,
        tier: u32,
    ) -> Result<Self, LootError> {
        if tier == 0 {
            return Err(LootError::InvalidTier);
        }
        let mut items = Vec::new();
        let mut total = 0.0;
        for item in &table.items {
            if !item.rarity.is_finite() || item.rarity < 0.0 {
                return Err(LootError::InvalidWeight);
            }
            let assigned = tiers.for_name(&item.name).map_err(LootError::Tiers)?;
            if assigned.contains(&tier) && item.rarity > 0.0 {
                total += item.rarity;
                if !total.is_finite() {
                    return Err(LootError::InvalidWeight);
                }
                items.push(item);
            }
        }
        if items.is_empty() || total == 0.0 {
            return Err(LootError::EmptyPool);
        }
        Ok(Self { items, total })
    }

    /// Draw one item with replacement, advancing the supplied stream once.
    pub fn draw(&self, random: &mut Stream) -> &'a Consumable {
        self.pick(random.unit())
    }

    fn pick(&self, unit: f64) -> &'a Consumable {
        let mut remainder = unit * self.total;
        for item in &self.items {
            if remainder < item.rarity {
                return item;
            }
            remainder -= item.rarity;
        }
        self.items[self.items.len() - 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbc_data::{parse_consumable_tiers, parse_consumables};

    #[test]
    fn weighted_boundaries_and_tier_filtering() {
        let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers = parse_consumable_tiers(r#"{"tiers":{"Example red":[1],"Example food":[1,2]}}"#)
            .unwrap();
        let pool = ConsumablePool::new(&items, &tiers, 1).unwrap();
        assert_eq!(pool.pick(0.0).name, "Example red");
        assert_eq!(pool.pick(0.749).name, "Example red");
        assert_eq!(pool.pick(0.75).name, "Example food");
        let second = ConsumablePool::new(&items, &tiers, 2).unwrap();
        assert_eq!(second.pick(0.0).name, "Example food");
        assert!(matches!(
            ConsumablePool::new(&items, &tiers, 3),
            Err(LootError::EmptyPool)
        ));
    }

    #[test]
    fn streams_can_be_replayed_and_resumed() {
        let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers =
            parse_consumable_tiers(r#"{"tiers":{"Example red":[1],"Example food":[1]}}"#).unwrap();
        let pool = ConsumablePool::new(&items, &tiers, 1).unwrap();
        let mut known = Stream::new(0);
        assert_eq!(pool.draw(&mut known).name, "Example food");
        assert_eq!(pool.draw(&mut known).name, "Example red");
        let mut first = Stream::new(9);
        let mut second = Stream::new(9);
        for _ in 0..20 {
            assert_eq!(pool.draw(&mut first).name, pool.draw(&mut second).name);
        }
        let mut resumed = Stream::new(first.state());
        for _ in 0..20 {
            assert_eq!(pool.draw(&mut first).name, pool.draw(&mut resumed).name);
        }
    }

    #[test]
    fn invalid_pools_fail_before_a_draw() {
        let mut items =
            parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers = parse_consumable_tiers(r#"{"tiers":{"Example red":[1]}}"#).unwrap();
        assert!(matches!(
            ConsumablePool::new(&items, &tiers, 1),
            Err(LootError::Tiers(_))
        ));
        assert!(matches!(
            ConsumablePool::new(&items, &tiers, 0),
            Err(LootError::InvalidTier)
        ));
        items.items[0].rarity = f64::NAN;
        assert!(matches!(
            ConsumablePool::new(&items, &tiers, 1),
            Err(LootError::InvalidWeight)
        ));
    }

    #[test]
    fn zero_weights_are_excluded_and_overflow_is_rejected() {
        let mut items =
            parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers =
            parse_consumable_tiers(r#"{"tiers":{"Example red":[1],"Example food":[1]}}"#).unwrap();
        items.items[0].rarity = 0.0;
        let pool = ConsumablePool::new(&items, &tiers, 1).unwrap();
        assert_eq!(pool.pick(0.0).name, "Example food");
        items.items[0].rarity = f64::MAX;
        items.items[1].rarity = f64::MAX;
        assert!(matches!(
            ConsumablePool::new(&items, &tiers, 1),
            Err(LootError::InvalidWeight)
        ));
    }

    #[test]
    #[ignore = "manual release-mode performance probe"]
    fn consumable_selection_performance_probe() {
        let items = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let tiers =
            parse_consumable_tiers(r#"{"tiers":{"Example red":[1],"Example food":[1]}}"#).unwrap();
        let pool = ConsumablePool::new(&items, &tiers, 1).unwrap();
        let mut random = Stream::new(9);
        let start = std::time::Instant::now();
        for _ in 0..1_000_000 {
            std::hint::black_box(pool.draw(&mut random));
        }
        eprintln!("one million two-item draws in {:?}", start.elapsed());
    }
}
