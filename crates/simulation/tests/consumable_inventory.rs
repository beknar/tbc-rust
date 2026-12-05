use tbc_data::{parse_consumable_tiers, parse_consumables};
use tbc_generation::Stream;
use tbc_simulation::inventory::{ConsumableInventory, InventoryError};
use tbc_simulation::loot::ConsumablePool;

#[test]
fn selected_items_can_be_stacked_removed_and_replayed() {
    let table = parse_consumables(include_str!("../../../fixtures/consumables.json")).unwrap();
    let tiers =
        parse_consumable_tiers(include_str!("../../../fixtures/consumable-tiers.json")).unwrap();
    let pool = ConsumablePool::new(&table, &tiers, 1).unwrap();
    let run = || {
        let mut inventory = ConsumableInventory::default();
        let mut random = Stream::new(4);
        for _ in 0..3 {
            inventory.add(pool.draw(&mut random), 1).unwrap();
        }
        inventory
    };
    let mut inventory = run();
    assert_eq!(inventory, run());
    assert_eq!(inventory.stacks()[0].name(), "Example red");
    assert_eq!(inventory.stacks()[0].count(), 3);
    let before = inventory.clone();
    assert_eq!(
        inventory.remove("Example red", 4),
        Err(InventoryError::NotEnough)
    );
    assert_eq!(inventory, before);
    inventory.remove("Example red", 3).unwrap();
    assert!(inventory.stacks().is_empty());
}
