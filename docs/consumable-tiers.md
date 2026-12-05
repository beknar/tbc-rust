# Consumable tier assignments

The level-5 `random_dungeon_magic5\loot_table.json` assigns tiers to level-4
consumables by name. `pipeline\unreal\857_rdm5_loot_crafting.py` matches an
exact name or a prefix followed by a space. `parse_consumable_tiers` reads
only that document's `tiers` object, checks nonempty positive tier lists and
resolves names against the validated level-4 consumable table. It rejects
missing and ambiguous assignments rather than relying on object order.

Run `cargo run --locked -p tbc-tools -- --item-tiers <items.json> <loot_table.json>`
to validate both inputs and every assignment. Other fields and item families
in the loot document are not validated or imported here. This does not select
loot, implement RNG, or establish source parity.
