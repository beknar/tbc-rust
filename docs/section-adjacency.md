# Prototype section adjacency

The generated sections use edge portals at block lanes 1, 3 and 5. This
follows `RDDungeonGenerator.h` (`IsPortalBlock`) and `RDSection.cpp`
(`PortalNeighbour`): leaving an edge selects the adjacent section in that
direction. `Section::portal_destination` validates an open non-corner portal,
checks signed-coordinate overflow, and returns the opposite edge tile.
Generate or load the returned coordinates and call `PortalDestination::matches`
before traversing. That check does not verify which coordinates the caller
used to load the section; `Section` does not itself store coordinates.

The Rust generator uses prototype rectangular geometry and its own random
stream, not source-identical layouts. This API does not move an actor, retain
visited section state, stream a world or render a transition. Those are later
milestones, and source floor heights and stairs remain unmeasured.

Run `cargo test --locked -p tbc-generation --test portal_adjacency`.
