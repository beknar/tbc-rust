# Consumable table foundation

`tbc-data::parse_consumables` reads the source-format
`SourceArt/random_dungeon_magic4/items.json`: name, kind, amount, duration
and rarity weight. `pipeline/unreal/825_rdm4_level.py` maps those four kinds
into the source item definitions and uses rarity as a selection weight.
The validator rejects empty or duplicate names, unknown kinds, invalid
numbers, zero-duration timed effects and tables with no positive weight.
Definitions remain in source order.

Run `cargo run --locked -p tbc-tools -- --items <path-to-items.json>` and
`cargo test --locked -p tbc-data`. This is a schema increment only: it does
not implement tier filtering, RNG, item use, inventory, drops, or source
parity. Later loot tables contain additional item families and must not be
silently treated as this format.
