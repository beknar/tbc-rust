# Opt-in real-time consumable drops

`RealtimeWorld::with_consumable_drops` takes the level-4 consumable table,
level-5 tier assignments, a tier and an explicit loot seed. It validates the
pool before starting. On a prototype enemy's death, a weighted selection is
attached to the existing placeholder loot; automatic pickup adds it to the
ordered consumable inventory. Uncollected drops stay in their section and
the inventory and stream stay with the world across portal travel. The
existing constructors and single-section client keep their previous behavior.

Run `cargo test --locked -p tbc-simulation --test realtime_world` for
combat, section round trips, pickup and replay. Inputs can be read with
`tbc-data::parse_consumables` and `parse_consumable_tiers`; the client does
not yet load those inputs or show this inventory.
For a narrow idle-tick timing probe, run `cargo test --release --locked -p
tbc-simulation --test realtime_world consumable_world_idle_performance_probe
-- --ignored --nocapture`. This is not a full gameplay or rendering benchmark.

The source `RDDungeonGenerator.cpp::LootListOf` selects container contents,
not this prototype enemy drop. The enemy drop, pickup radius, fixed tier,
single world stream and SplitMix64 sequence are provisional; this is not
Unreal drop or random-stream parity. Container generation, chance and count,
item use, capacity, HUD, equipment and disk saves remain open. As with other
world tick errors, a failed tick can have partially advanced; callers must
stop rather than retry it.
