# Persistent section prototype

`RealtimeWorld` wraps the existing fixed-tick encounter in an in-memory map
of visited sections. An explicit `enter_portal` command requires the player
to be on a valid portal tile and checks the neighboring section's matching
portal before changing state. Fixed-tick movement also crosses automatically
when the player's footprint reaches an open portal edge while moving outward.
The player appears at the destination portal's
centre; health, facing, attack timeline, tick and prototype pickup count
travel with them. Enemies and uncollected loot stay in their sections.
Inactive sections are paused, including enemy AI and attack timers.

Each section uses the existing provisional one-enemy encounter and placeholder
loot. Pickups in a world do not end the run; the standalone `RealtimeGame`
retains its existing win-on-pickup behavior. World state is not saved to disk.
The Bevy client defaults to the standalone encounter. Run `tbc-client --world`
for the multi-section prototype: the floor and camera follow the active section,
and R starts a new world. Geometry and actors are still placeholders. An
[opt-in consumable mode](realtime-consumables.md) connects source-format data
to prototype loot and HUD counts; source container loot, disk saves and parity
remain future work.
