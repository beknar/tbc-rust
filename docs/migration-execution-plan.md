# Migration execution plan

This plan expands the five requested steps in dependency order. The target is a
Rust/Bevy implementation of the source game's behavior, not a mechanical
translation of Unreal code. Each item is intended as a separately reviewed PR;
split an item further if its diff or risks warrant it. Update its checkbox and
PR link in the PR that completes it. A checked item means its own acceptance
criteria passed, not that the whole game or source parity is complete.

## Starting point and constraints

The existing client is a real-time prototype with placeholder combat, loot,
and geometry. Generation is deterministic but not source-identical. Warrior3
is a static optional preview. Prepared source audio is locally imported but not
connected to the client. Inventory, persistence, town, wilderness, WebGPU and
Android are not implemented. See [the main plan](../plan.md), the
[asset inventory](source-game-assets.md), and the
[audio survey](third-party-audio-survey.md).

Use the source C++ and data as the behavioral references, with a specific file,
rule, and fixture recorded for each port. Preserve deterministic, headless
simulation boundaries. Temporary placeholders must be explicit, not presented
as measured Unreal parity. Never commit third-party assets or transfer them to
the farm unless their applicable licenses and machine conditions permit it.
The owner's confirmation for the local audio import does not grant blanket
rights to distribute assets or use them on the farm.

## Review and release protocol

For each PR: identify source behavior and scope; implement and add focused unit
and integration tests; run relevant tests and performance probes on the farm
when practical; review the actual diff; wait for Linux and Windows CI; fix
problems before merging. After each merge, build the merged revision in release
mode on Linux worker `192.168.1.59`, with checkout, Cargo cache, build output,
and temporary files under `/gpt/tbc-rust`. Build the Windows release executable
on a Windows runner and retain the artifact. Record build revision and results.
A release-mode executable is not a distributable game package; packaging,
assets, platform runtime dependencies, and clean-machine tests have separate
acceptance criteria.

Independent source research, data schemas, testing, and platform feasibility
can run in parallel when they do not conflict. Merge dependent PRs in order;
do not run multiple importers against the same asset destination. Build or
test without licensed assets on shared machines unless explicitly permitted.

## Ordered PRs

- [x] **00 — Execution plan and Windows release builds**
  ([PR #24](https://github.com/beknar/tbc-rust/pull/24)): publish and review
  this plan and add a Windows release-executable workflow. Linux release
  builds run on the designated farm worker. A successful build alone does not
  establish that either executable is a complete shipping package.

### 1. Movement, combat, and enemies

- [x] **01 — Source rules and deterministic harness**
  ([PR #25](https://github.com/beknar/tbc-rust/pull/25)): document the precise
  first-slice source implementation and fixtures; add a headless fixed-step
  harness with deterministic replay and source-independent tests.
- [ ] **02 — Movement and collision:** add time-based player motion and
  collision against explicit dungeon geometry; test blocked movement,
  corners, large steps, and fixed-timestep repeatability.
  - [x] **02a — Movement foundation**
    ([PR #26](https://github.com/beknar/tbc-rust/pull/26)): a standalone kinematic approximation
    with swept wall collision; see [movement approximation](movement.md).
  - [x] **02b — Fixed-tick generated-section movement**
    ([PR #29](https://github.com/beknar/tbc-rust/pull/29)): an opt-in simulation
    uses generated solid tiles as approximate walls; see
    [movement approximation](movement.md). Client integration, measured source
    collision and full acceptance remain open.
- [ ] **03 — Combat rules:** port documented player health, damage, cooldowns,
  and attack windows from source, separating them from rendering; cover
  boundaries, damage, death, and repeatability.
  - [x] **03a — Health and attack timing**
    ([PR #28](https://github.com/beknar/tbc-rust/pull/28)): standalone
    source-informed health and attack timing; see
    [combat limitations](combat-first-increment.md). Damage computation,
    cooldowns, targeting, and gameplay integration remain open.
- [ ] **04 — Enemy behavior:** port one source enemy's detection, pursuit,
  attack, hurt, and death behavior; test pathing and combat as an integrated
  encounter. State any missing asset/animation-dependent behavior.

### 2. Playable client and audio

- [ ] **05 — Real-time client:** integrate fixed-step input and movement,
  camera, collision, HUD, restart, and combat into Bevy; test headless
  commands and a bounded graphical smoke test.
  - [x] **05a — Real-time prototype encounter**
    ([PR #30](https://github.com/beknar/tbc-rust/pull/30)): replace the
    turn-based client loop with fixed-tick movement, placeholder enemy pursuit
    and melee, and loot. Source combat and enemy parity, transitions, and full
    acceptance remain open.
- [ ] **06 — Room transitions and loot:** add connected section transitions,
  initial source-derived loot, and an end-to-end scripted route covering combat and
  collection; maintain world state across transitions.
- [ ] **07 — Hero rendering and animation:** load an approved hero model,
  wire locomotion/attack clips and report loading failures; test actual scene
  and animation playback with permitted local assets.
- [ ] **08 — Audio integration:** load the imported sound index, trigger
  source-mapped effects and music, handle missing assets explicitly, and test
  selection and lifecycle without distributing or requiring licensed audio
  in CI.

### 3. Progression and content

- [ ] **09 — Item and loot data:** validate source item, weapon, armour, and
  loot tables; implement seeded loot with fixture and error tests.
- [ ] **10 — Inventory and equipment:** add stack, capacity, equip, unequip,
  consumable and derived-stat rules, with deterministic integration tests.
- [ ] **11 — Versioned saves:** save and restore player, dungeon, enemies,
  containers and RNG state; reject malformed and unsupported versions, and
  test interrupted/round-trip saves and transitions.
- [ ] **12 — Abilities and crafting:** port source abilities, resource costs,
  recipes and unlocks in bounded sub-slices, with data validation and
  headless scenario tests.
- [ ] **13 — Heroes and monsters:** extend the data-driven combat and client
  to the remaining roles and enemy families, adding source fixtures and
  deterministic encounter tests incrementally.
- [ ] **14 — Dungeon variants and bosses:** implement tier progression,
  traps, bosses, and each required dungeon variant in bounded sub-slices;
  test scripted paths and persistent progression.

### 4. Town and wilderness

- [ ] **15 — Town generation:** port Brokenspire plans, buildings, doors and
  container placement with fixed-seed structural tests.
- [ ] **16 — Town interactions:** add NPCs, services, trading, quests and
  schedules; test transactions and quest state across saves.
- [ ] **17 — Wilderness generation:** port seeded chunks, terrain/biomes,
  roads, water and points of interest; test chunk boundaries and determinism.
- [ ] **18 — Wilderness runtime:** add streaming, encounters, navigation,
  maps, fast travel and persistent travel between town and dungeon; test an
  end-to-end route and benchmark streaming.
- [ ] **19 — World features:** add weather, day/night, swimming, animals and
  mounts in focused sub-slices with relevant gameplay and save tests.
- [ ] **20 — Remaining areas:** port the named cities, five city dungeons,
  interiors and major transitions in bounded sub-slices; validate routes and
  clearly document any unavailable assets.

### 5. Platforms, packaging, and parity

- [ ] **21 — WebGPU feasibility:** verify the pinned Bevy and Rust/browser
  support, rendering requirements, asset delivery and licenses; select a
  tested configuration and document browser/GPU limits before committing to it.
- [ ] **22 — WebGPU client:** implement a browser build sharing the same
  simulation, input and rendering adaptations, plus automated build and
  browser smoke tests and a measured playable route.
- [ ] **23 — Android feasibility:** verify toolchain, Bevy compatibility,
  asset licensing/delivery, and available device test infrastructure.
- [ ] **24 — Android client:** implement lifecycle, touch controls and
  packaging, plus automated build and device/emulator route and performance
  tests. Do not claim device support without a device test.
- [ ] **25 — Shipping packages:** produce Windows and Linux packages with
  only distributable assets, required notices and reproducible build metadata;
  test installation, startup, saves and a route on clean machines.
- [ ] **26 — Source parity and final verification:** once Unreal Editor is
  available, capture source seed, layout, collision, combat, loot and timing
  measurements; compare against Rust, fix discrepancies, run all applicable
  platform and performance tests, and record remaining differences.

Items that require unavailable software, devices, rights, or measured source
fixtures stay unchecked; proceed with independent items where safe. Do not
claim the last item complete merely because a prototype or release executable
builds. Exact ordering may change when a prerequisite is discovered, but
record the reason and preserve review and build gates.
