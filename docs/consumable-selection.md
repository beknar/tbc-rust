# Consumable selection prototype

`ConsumablePool` filters validated level-4 consumables by the level-5
name-based tier assignments, excludes zero weights and draws with replacement
in source order. The source's `RDDungeonGenerator.cpp` filters eligible items,
sums positive weights and subtracts each weight from a random draw. This
prototype uses the existing Rust SplitMix64 stream, not Unreal's `FRandomStream`,
and its `f64` calculations do not claim identical source results.

Callers supply and retain the stream explicitly; its state can be saved and
restored. Invalid tiers, weights, assignments and empty pools are errors before
any draw. Run `cargo test --locked -p tbc-simulation loot::tests` for weighted
boundaries, tier filtering and stream replay. Other item kinds, per-container
seeding, loot chance and count, game drops, inventory and saves remain open.
