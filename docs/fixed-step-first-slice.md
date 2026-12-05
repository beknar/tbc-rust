# Fixed-step harness: first slice

PR 01 adds an engine-independent clock and replay adapter in
`crates/simulation/src/fixed_step.rs`. `FixedStepClock` accumulates exact
`Duration` values, advances integer ticks at a configured nonzero interval, and
retains the fractional remainder rather than dropping time. `Replay` stores
at most one action per strictly increasing, one-based tick. `ReplayRunner`
applies recorded actions when those ticks become due, using the existing
`Game::step` unchanged. Empty scheduler ticks do not act on the game, so this
is a deterministic input/replay harness around the current turn-based
prototype, not a new real-time simulation. A failed game action halts that
runner.

Run the focused checks with `cargo test --locked -p tbc-simulation`. Unit tests
cover duration boundaries, remainders, overflow and replay tick validation;
the integration test compares the same action log under different elapsed
frame partitions and verifies that game turns remain action-driven.

## What this slice does not claim

- The interval is caller-configured, not measured from Unreal.
- The replay harness itself adds no continuous movement, collision, attack
  cooldown, hit window, animation timing, or frame-delta gameplay. A separate
  [standalone combat model](combat-first-increment.md) now models attack
  timing but is not integrated into the harness.
- The Rust encounter's health/damage values, enemy placement and AI, tile
  navigation, loot and outcome are still prototype behavior. Replay does not
  make them source-accurate.
- The timing harness does not implement or measure source Unreal parity.

## Verified source rules and references for subsequent slices

Source facts below were checked in the local `claude-ue5` source tree, rather
than inferred from the Rust prototype:

- `docs/levels/random_dungeon_level.md` describes a 252 m square start section
  with 49 interconnected rooms, a fixed-seed saved start section, runtime
  sections generated with a fresh seed each play, and wandering monsters in
  40% of rooms. It documents room purposes and example enemy kinds; it does not
  specify a fixed simulation frequency.
- `claude_ue5/Source/claude_ue5/RD/RDDungeonGenerator.h` sets `TileSize` to
  300 cm, `SectionTiles` to 84, `BlockTiles` to 12, and `StartSeed` to
  20261011. Its `FixedSessionSeed` defaults to 0 (random per play).
  `RDDungeonGenerator.cpp`, `ARDDungeonGenerator::SectionSeed`, uses the start
  seed for the start section and the session seed for other coordinates, then
  hashes the two coordinate expressions. This is not the current Rust
  generator's seed derivation.
- `RDSection.cpp`, `ARDSection::Plan`, lays out the grid in blocks and builds a
  connected block graph using a shuffled edge list, a spanning-tree pass, and
  a 0.3 chance of retaining an edge that closes a loop. It also draws room
  kinds, sizes, and corridor/portal tiles. This generator behavior is a future
  source target; the present Rust section is explicitly a different
  placeholder, not a source layout fixture.
- `RDCombat.cpp`, `URDCombatComponent::StartAttackWith` and
  `TickComponent`, initializes an attack's hit time from weapon/animation data
  (including rate adjustment and a clamp between 0.05 seconds and attack
  length), advances attack time by component `Dt`, applies the hit once at the
  configured point, and ends the attack at its configured animation-derived
  length. This is animation/data-driven timing, not evidence of a globally
  fixed source tick. See [the standalone combat increment](combat-first-increment.md)
  for the short-duration clamp case and its limitations.
- `RDMonster.cpp`, `ARDMonster::Setup`, initializes health and damage using
  generator values and monster definition factors, sets reach/attack interval
  from the definition, and initializes an attack cooldown from 0 to 0.6
  seconds. `ARDMonster::FollowPlayer` replans chase paths when its chase timer
  expires or its path is empty, resetting that timer to 0.5 seconds.
  `ARDMonster::TickCombat` checks the attack hit time, reach, vertical span,
  and facing. These details depend on source definitions, runtime state, and
  Unreal movement/collision; they are not enough to assert exact combat or
  movement parity.

Concrete next-port references:

| Future behavior | Source files and entry points | Evidence/data still needed |
|---|---|---|
| Section seeds and topology | `RDDungeonGenerator.h`; `RDDungeonGenerator.cpp` (`SectionSeed`); `RDSection.cpp` (`Plan`, `Generate`); `docs/levels/random_dungeon_level.md` | Fixed-seed captured layouts and collision/portal measurements from Unreal |
| Player hit points, weapon damage, attack windows | `RDCombat.h`; `RDCombat.cpp` (`StartAttackWith`, `TickComponent`, `ApplyDamage`); weapon and hero definitions referenced by the component | Selected hero/weapon definitions, animation clips and measured attack traces |
| Monster health, attacks, pursuit and hurt/death | `RDMonster.h`; `RDMonster.cpp` (`Setup`, `FollowPlayer`, `TickCombat`, `ApplyDamageAt`, `Die`); generator monster definitions | Chosen monster fixture, movement/capsule parameters, attack/animation data and scripted Unreal traces |

These are source implementation facts and research pointers. No Unreal
measurements, asset-derived fixture, combat parity result, or integrated
real-time gameplay implementation is included.
