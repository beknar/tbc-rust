//! Ordered stack counts for prototype consumables.

use std::error::Error;
use std::fmt;

use tbc_data::Consumable;

/// A named consumable and its positive carried count.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stack {
    name: String,
    count: u32,
}

impl Stack {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn count(&self) -> u32 {
        self.count
    }
}

/// Consumable stacks ordered by their first pickup.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ConsumableInventory {
    stacks: Vec<Stack>,
}

/// Rejected inventory mutation; the inventory is left unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventoryError {
    /// The item name is empty after trimming.
    InvalidName,
    /// The requested count is zero.
    InvalidCount,
    /// Adding the count would exceed the representation.
    CountOverflow,
    /// The item is absent or its count is too small.
    NotEnough,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => write!(f, "item name must be nonempty"),
            Self::InvalidCount => write!(f, "item count must be positive"),
            Self::CountOverflow => write!(f, "item count overflow"),
            Self::NotEnough => write!(f, "not enough items in inventory"),
        }
    }
}

impl Error for InventoryError {}

fn key(name: &str) -> Result<String, InventoryError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(InventoryError::InvalidName);
    }
    Ok(name.to_lowercase())
}

impl ConsumableInventory {
    /// Ordered, nonempty stacks; a new stack is appended when first picked up.
    pub fn stacks(&self) -> &[Stack] {
        &self.stacks
    }

    /// Add a positive count of a source-defined consumable.
    pub fn add(&mut self, item: &Consumable, count: u32) -> Result<(), InventoryError> {
        let name_key = key(&item.name)?;
        if count == 0 {
            return Err(InventoryError::InvalidCount);
        }
        if let Some(stack) = self
            .stacks
            .iter_mut()
            .find(|stack| stack.name.to_lowercase() == name_key)
        {
            stack.count = stack
                .count
                .checked_add(count)
                .ok_or(InventoryError::CountOverflow)?;
        } else {
            self.stacks.push(Stack {
                name: item.name.trim().to_owned(),
                count,
            });
        }
        Ok(())
    }

    /// Remove a positive count atomically; exhausted stacks leave the order.
    pub fn remove(&mut self, name: &str, count: u32) -> Result<(), InventoryError> {
        let name_key = key(name)?;
        if count == 0 {
            return Err(InventoryError::InvalidCount);
        }
        let index = self
            .stacks
            .iter()
            .position(|stack| stack.name.to_lowercase() == name_key)
            .ok_or(InventoryError::NotEnough)?;
        let stack = &mut self.stacks[index];
        if stack.count < count {
            return Err(InventoryError::NotEnough);
        }
        stack.count -= count;
        if stack.count == 0 {
            self.stacks.remove(index);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbc_data::parse_consumables;

    #[test]
    fn stacks_and_preserves_pickup_order() {
        let mut table =
            parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let mut inventory = ConsumableInventory::default();
        inventory.add(&table.items[0], 2).unwrap();
        inventory.add(&table.items[1], 1).unwrap();
        table.items[0].name = " example RED ".into();
        inventory.add(&table.items[0], 3).unwrap();
        assert_eq!(
            inventory
                .stacks()
                .iter()
                .map(|s| (s.name(), s.count()))
                .collect::<Vec<_>>(),
            vec![("Example red", 5), ("Example food", 1)]
        );
        inventory.remove("EXAMPLE RED", 5).unwrap();
        inventory.add(&table.items[0], 1).unwrap();
        assert_eq!(
            inventory
                .stacks()
                .iter()
                .map(Stack::name)
                .collect::<Vec<_>>(),
            vec!["Example food", "example RED"]
        );
    }

    #[test]
    fn rejects_invalid_or_impossible_changes_without_mutation() {
        let mut table =
            parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
        let mut inventory = ConsumableInventory::default();
        inventory.add(&table.items[0], u32::MAX).unwrap();
        let before = inventory.clone();
        assert_eq!(
            inventory.add(&table.items[0], 1),
            Err(InventoryError::CountOverflow)
        );
        assert_eq!(
            inventory.remove("missing", 1),
            Err(InventoryError::NotEnough)
        );
        assert_eq!(
            inventory.remove("Example red", 0),
            Err(InventoryError::InvalidCount)
        );
        table.items[0].name = " ".into();
        assert_eq!(
            inventory.add(&table.items[0], 1),
            Err(InventoryError::InvalidName)
        );
        assert_eq!(inventory, before);
    }
}
