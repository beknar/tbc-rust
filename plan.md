# Rust conversion plan

## Goal

Create a maintainable Rust implementation of the portable game design and
runtime behavior in `beknar/claude-ue5`, using the same locally available
assets where licensing and export formats permit. The result should be
reproducible from source, deterministic for a given seed, testable without
relying on visual inspection, and clear about any content that cannot be
redistributed.

This is a rewrite. Unreal Engine APIs, assets, editor automation, materials,
Niagara effects, physics, UI, audio, packaging, and level streaming do not
translate automatically.

## Source baseline

The source project currently contains:

- the Mistward Castle dungeon game with six heroes, tiered rooms, combat,
  loot, crafting, spells, traps, bosses, saves, and transitions;
- Brokenspire, a seeded town with NPCs, services, quests, and buildings;
- a large seeded wilderness with streamed terrain, cities, encounters,
  points of interest, caves, fast travel, maps, weather, animals, and mounts;
- five city dungeons (`vel_morrath`, `war_engine`, `sewers`, `kethrys_spire`,
  and `heaven_fortress`);
- a skyscraper level and a separate space-fighter project;
- extensive JSON tables under `claude_ue5\SourceArt`;
- scripted tests, probes, packaging, and reel-generation tools.

The source's `docs\godot-feasibility.md` is useful risk analysis, but this
project targets Rust and must make its own engine and renderer decision.

## Decisions and gates

### Gate 1: engine/runtime boundary

**Decision:** use a Rust-native Bevy client with engine-independent Rust
simulation and data. The user selected this approach. Bevy supports Windows
and Linux, 3D rendering, animation, UI, audio, glTF loading, and headless
application configurations. Collision and physics need an evaluated compatible
library or implementation; procedural instancing, packaging, and performance
must be proven in the vertical slice. Unreal materials and Niagara effects
must be rebuilt, and local assets must be licensed and converted first.

Godot with Rust could provide a mature editor and 3D tooling, but adds a
separate engine/runtime and Rust integration boundary. Retaining Unreal would
preserve more content and workflows, but would not meet the goal of replacing
its runtime with a Rust-native game. Neither alternative eliminates asset,
licensing, or automated-test work. The initial prototype pins Bevy 0.14.2 and
Rust 1.84.1; its 2D placeholder renderer does not yet validate the intended 3D,
animation, physics, or asset pipeline.

### Gate 2: asset and license inventory

Build an inventory from the source asset survey and local directories. For
each required pack or model, record:

- source path and owning project;
- mesh, animation, texture, material, effect, and audio formats;
- license and whether non-Unreal redistribution is allowed;
- export/conversion steps;
- replacement needed if the asset cannot move.

Do not make the first vertical slice depend on an unverified third-party pack.
Use source-owned data and permitted local models where possible.

### Gate 3: parity baseline

Select one deterministic seed and one short source-game route. Capture the
portable baseline: generated room layout, walkable cells, enemy placement,
combat values, loot result, save state, and timing assumptions. Treat these
measurements as parity fixtures, not as screenshots or guessed constants.

## Phases

### Phase 0 - repository and workspace foundation

- Create a Cargo workspace with separate crates or modules for:
  - `data`: schemas, validation, identifiers, and source JSON loading;
  - `generation`: seeded random streams, room graphs, pieces, and placement;
  - `simulation`: entities, movement, combat, inventory, saves, and quests;
  - `client`: renderer/input/audio integration;
  - `tools`: import, validation, probes, and fixture generation.
- Add formatting, linting, test, and CI commands.
- Establish ignored directories for local assets, exports, captures, and builds.
- Add a license/provenance record format without copying restricted assets.

**Exit:** a clean workspace loads a checked-in sample data fixture and fails
clearly on invalid schema or missing required fields.

### Phase 1 - data model and deterministic generation

- Convert only the minimum source tables needed for the slice.
- Define stable IDs for heroes, monsters, pieces, rooms, items, and abilities.
- Implement explicit seed handling and reproducible random streams.
- Implement a small room/section graph and walkable collision representation.
- Write snapshot-style, structure-aware tests for generated output.

**Exit:** the same seed produces the same sections, placements, and data
validation result across repeated runs.

### Phase 2 - playable dungeon vertical slice

- Add one hero with movement and camera controls.
- Add one enemy with detection, pursuit, attack, hit, and death states.
- Add collision, melee timing, damage, death, loot, and a minimal HUD.
- Add a start section, one generated room transition, and a restart path.
- Add headless simulation tests for combat and a short scripted play route.

**Exit:** a local build can start the slice, play the route, collect loot, and
produce a deterministic result without Unreal.

### Phase 3 - persistence and core progression

- Implement inventory, equipment, consumables, crafting, tier progression,
  abilities/spells, containers, and save/load.
- Preserve the source's carry state across level transitions.
- Test corrupted, old, partial, and incompatible save data explicitly.
- Add a basic menu/HUD abstraction without coupling simulation to rendering.

**Exit:** a saved run resumes with equivalent player, world, room, container,
monster, and progression state.

### Phase 4 - content scale-up

- Port the remaining heroes and combat roles.
- Add the source tables for weapons, armour, monsters, loot, spells, rings,
  recipes, traps, and boss encounters.
- Add room themes and dungeon variants one at a time.
- Keep each variant behind data/configuration where behavior is shared.

**Exit:** Mistward Castle's core dungeon loop is represented without requiring
the town or wilderness.

### Phase 5 - Brokenspire and wilderness

- Implement town plans, buildings, doors, containers, services, NPC schedules,
  quests, trades, maps, and day/night behavior.
- Implement seeded wilderness chunks, terrain/biome data, roads, water,
  towns, encounters, points of interest, caves, fast travel, and saves.
- Add streaming and level-of-detail policies only after a measurable baseline.
- Port swimming, animals, horse travel, weather, and world discovery in
  separate tested slices.

**Exit:** a saved player can travel from Brokenspire through the wilderness
into a dungeon and return with state intact.

### Phase 6 - cities, interiors, and remaining game areas

- Add Vel Morrath, Ashenreach, Graymourne, Kethrys Spire, and Heaven.
- Add their dungeon themes, unique enemies, city services, traffic, interiors,
  tower, fortress, and cave variants.
- Add the space fighter as a separate feature area only after the shared
  runtime boundaries are stable.

**Exit:** the main source game's route and major transitions are playable with
documented asset substitutions where exact parity is not possible.

### Phase 7 - asset pipeline, packaging, and performance

- Build repeatable import/conversion commands for permitted meshes,
  animations, textures, audio, and effects.
- Replace Unreal materials and Niagara effects with explicit Rust-side
  rendering/effect assets.
- Add Windows packaging, content manifests, and clean-machine validation.
- Reproduce source performance probes with fixed seeds, resolutions, and
  locations; document before/after measurements.

**Exit:** a clean checkout plus approved local/distributable assets can build a
  playable package, run automated smoke tests, and produce reproducible
  profiling output.

## Testing strategy

- Unit tests: schema validation, IDs, random streams, combat math, inventory,
  save serialization, and geometry helpers.
- Deterministic generation tests: room graphs, tile paths, placements,
  terrain/chunk boundaries, town plans, and encounter selection.
- Headless simulation tests: scripted movement, combat, loot, transitions,
  saves, and quest progression.
- Integration tests: asset import, renderer startup, input mapping, and
  package smoke tests.
- Performance probes: fixed seed/location/resolution comparisons with raw
  measurements checked into ignored local output and summarized in docs.

Tests must measure the behavior they claim. A generated flag or proxy value is
not evidence that a mesh moved, a collision works, a light affects a scene, or
an NPC reached a destination.

## Risks and mitigations

| Risk | Mitigation |
|---|---|
| Full engine replacement is too broad | Start with the dungeon vertical slice and keep simulation engine-independent |
| Assets cannot legally leave Unreal | Complete the license gate first; maintain replacement candidates |
| Unreal materials/Niagara do not export | Rebuild a small material/effect set before scaling content |
| Procedural geometry or collision differs | Use measured geometry fixtures and explicit collision representations |
| Source behavior is difficult to infer | Use source tests, JSON, docs, and deterministic baseline captures |
| Large content scope causes drift | Port one end-to-end route at a time and require an exit criterion |
| Local assets are unavailable on another machine | Keep manifests and import instructions in git; never make local binaries implicit |

## Immediate next actions

1. Decide and document the Rust rendering/runtime boundary.
2. Inventory the source JSON schemas used by the first dungeon slice.
3. Create the Cargo workspace and validation harness.
4. Select a source seed and record the first parity fixture.
5. Implement the minimal generated room, hero, enemy, combat, loot, and save
   route before importing broad third-party content.
