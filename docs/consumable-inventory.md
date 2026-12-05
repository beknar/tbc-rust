# Consumable inventory foundation

`ConsumableInventory` stores positive counts in first-pickup order. A later
pickup of the same name stacks; removing the last item removes that stack,
and picking it up again appends it. Names are trimmed and compared using Rust
lowercasing, consistent with consumable-table validation. Zero counts,
overflow and insufficient removals are explicit errors and do not mutate the
inventory.

The source `URDCombatComponent::AddItem` in `RDCombat.cpp` stacks ordinary
carried items and records insertion order; its item-use path removes exhausted
counts and their order entry. This is a prototype for consumables only, not a
claim of exact Unreal `FName` identity or signed-count behavior. The inspected
carried-item path does not establish a general capacity limit, so none is
invented here. Capacity policy, actual world pickups, equipment, use effects,
HUD and persistence remain open.

Run `cargo test --locked -p tbc-simulation` for stack behavior and the
deterministic selection-to-inventory integration test. The client does not yet
use this inventory.
