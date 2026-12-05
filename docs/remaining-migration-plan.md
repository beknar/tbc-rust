# Remaining game migration plan

This plan organizes the remaining non-parity work requested after the
[combat slice](combat-enemy-plan.md). It refines, but does not replace, the
[migration execution plan](migration-execution-plan.md). The present client
is a single-section prototype with provisional movement, combat and loot.
Completing the combat slice does not complete the game.

Work in dependency order, with reviewed, independently testable PRs. Entries
are milestones, not promises that a whole subsystem fits in one PR: split
each into appropriately sized increments and record their PR links and
acceptance here. Keep unchecked any work that is partial or blocked. Source
references, exact behavior, configuration and limitations belong in each
increment; do not invent missing Unreal measurements.

## Milestones

- [x] **00 — Review and publish this plan**
  ([PR #35](https://github.com/beknar/tbc-rust/pull/35)).
- [x] **01 — Section adjacency** ([PR #36](https://github.com/beknar/tbc-rust/pull/36)):
  define and validate matching portals,
  coordinate overflow and deterministic neighboring sections without a
  renderer. Test all directions, boundary failures and multiple seeds.
- [x] **02 — Persistent section state** ([PR #38](https://github.com/beknar/tbc-rust/pull/38)):
  model visited sections and their enemy, loot and player state without losing
  prior state on a round trip; test deterministic replay and invalid transitions.
  The in-memory prototype pauses inactive sections and uses explicit portal
  commands; client traversal and disk saves remain separate milestones.
- [ ] **03 — Traversal in the real-time client:** cross portals using actual
  movement, update rendered geometry and camera, and test scripted routes,
  round trips, combat and restart. Keep existing single-section gameplay
  usable until the route is implemented.
  - [x] **03a — Simulation crossing** ([PR #39](https://github.com/beknar/tbc-rust/pull/39)):
    cross an open portal edge using fixed-tick movement and replay round trips.
    Client integration remains open.
  - [x] **03b — Opt-in client** ([PR #40](https://github.com/beknar/tbc-rust/pull/40)):
    update placeholder floor, actors and camera on transitions; test input
    round trips and restart from another section. Rendered combat validation
    followed separately.
  - [x] **03c — Rendered route smoke** ([PR #46](https://github.com/beknar/tbc-rust/pull/46)):
    drive combat, pickup, a portal round trip and restart with the renderer
    active and check captured frames. Broader traversal, visual inspection and
    platform checks remain open.
- [ ] **04 — Source item and loot tables:** identify and validate the actual
  source schemas and portable fixtures; add deterministic selection with
  explicit RNG state, errors and boundary tests.
  - [x] **04a — Consumable schema** ([PR #37](https://github.com/beknar/tbc-rust/pull/37)):
    validate the level-4 consumable definitions and expose a CLI check.
    Tiered loot, other item families and selection remain open.
  - [x] **04b — Consumable tiers** ([PR #41](https://github.com/beknar/tbc-rust/pull/41)):
    validate the level-5 name-prefix assignments against level-4 consumables.
    Other item families and source container rules remain open.
  - [x] **04c — Consumable selection** ([PR #42](https://github.com/beknar/tbc-rust/pull/42)):
    select from a tier-filtered consumable pool with explicit, resumable
    prototype RNG. Other item families and source RNG parity remain open.
  - [x] **04d — Weapon entries** ([PR #47](https://github.com/beknar/tbc-rust/pull/47)):
    validate level-5 weapon definitions. Selection, equipment and source hero
    restrictions remain separate work.
- [ ] **05 — Loot and inventory slice:** integrate initial source-derived
  drops, pickup, inventory capacity and basic equipment with HUD and
  deterministic end-to-end tests.
  - [x] **05a — Consumable stack foundation** ([PR #43](https://github.com/beknar/tbc-rust/pull/43)):
    ordered, checked consumable counts and a selection-to-inventory integration
    test. The capacity policy remains unverified.
  - [x] **05b — Opt-in simulated consumable drops** ([PR #44](https://github.com/beknar/tbc-rust/pull/44)):
    attach weighted items to provisional enemy loot, preserve them across
    sections and collect them into inventory. This is not source container
    parity; client integration followed separately.
  - [x] **05c — Opt-in client consumables** ([PR #45](https://github.com/beknar/tbc-rust/pull/45)):
    load source-format JSON, show drops and carried stacks, and restart without
    losing the selected mode. Equipment, item use and source container rules
    remain open.
- [ ] **06 — Versioned saves:** serialize and restore player, sections,
  enemies, loot and RNG state; validate malformed and unsupported versions,
  interrupted writes and continuation equivalence.
- [ ] **07 — Movement and combat expansion:** port additional source rules
  for collision, attacks, mitigation, effects, enemy turning and behavior
  in focused increments, with unit, replay and scenario tests. Keep
  measurements pending when they need Unreal.
- [ ] **08 — Hero and animation:** load a permitted hero and compatible
  locomotion, attack, hurt and death clips, report failures and test actual
  playback. Asset licensing and usable exported clips are prerequisites.
- [ ] **09 — Audio:** integrate the prepared sound index, source-mapped
  events, music lifecycle and missing-file errors. Test with synthetic
  fixtures; use licensed local audio only where permitted.
- [ ] **10 — Progression:** port consumables, derived stats, abilities,
  crafting, recipes and unlocks in bounded vertical slices, with data and
  gameplay tests.
- [ ] **11 — Dungeon content:** add heroes, enemy families, room themes,
  tiers, traps, bosses and variants incrementally, with fixtures, state
  persistence and complete encounter tests.
- [ ] **12 — Town:** port seeded town structure, buildings, doors, NPCs,
  services, trading, quests and schedules in separately reviewed slices.
  Test structure, transactions and save/restore.
- [ ] **13 — Wilderness:** add seeded terrain, biomes, roads, water and
  locations, then streaming, navigation, encounters and travel. Test chunk
  boundaries, deterministic generation, persistence and streaming cost.
- [ ] **14 — World and remaining areas:** add weather, day/night, swimming,
  animals, mounts, cities, interiors and the five city dungeons in bounded
  slices; exercise routes and state across transitions.
- [ ] **15 — WebGPU feasibility:** verify Bevy/toolchain and browser support,
  asset delivery, licenses and available browser/GPU test infrastructure.
- [ ] **16 — WebGPU client:** share the simulation with a browser client,
  implement input and delivery, and run build, browser smoke and a measured
  playable route.
- [ ] **17 — Android feasibility:** verify SDK, NDK, Bevy compatibility,
  licensing and available device/emulator infrastructure.
- [ ] **18 — Android client:** implement lifecycle, touch controls and
  packaging; verify a playable route and performance on a real device.
- [ ] **19 — Assets and effects:** complete provenance and redistribution
  decisions; import only permitted content, rebuild required materials and
  effects, and exercise reproducible local import without committing assets.
- [ ] **20 — Shipping packages:** produce Windows and Linux packages with
  distributable assets and notices, reproducible metadata, and clean-machine
  installation, startup, save and route checks. Executables alone are not
  shipping packages.
- [ ] **21 — Final non-parity verification:** run the full relevant test and
  performance suites, verify platform and packaging gates, document remaining
  limitations and link the completed PRs. Unreal source comparison remains
  separately tracked in execution-plan item 26.

## Dependencies and review

Milestones 01–06 build the next persistent dungeon route. Content milestones
07–14 depend on the appropriate data, state and save foundations; split them
by feature and avoid blocking independent source research or data validation.
Platform feasibility (15 and 17) and asset-rights investigation (19) can run
in parallel with engine-independent work. Browser and Android delivery depend
on their respective feasibility findings; shipping and final verification
depend on the applicable completed work and actual test infrastructure.

For every PR, inspect the source and actual diff, add focused unit and
integration tests and relevant performance probes, run farm checks where
possible, wait for the latest Linux and Windows CI, and fix review findings.
After merging, build and retain the exact merge revision's Linux and Windows
release executables. Do not transfer unlicensed assets to the farm.
Externally blocked work stays open; a release executable, placeholder
implementation, or unverified device does not satisfy its acceptance gate.
