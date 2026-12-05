# tbc-rust

Rust rewrite of [`beknar/claude-ue5`](https://github.com/beknar/claude-ue5),
the Mistward Castle procedural dungeon game and its Brokenspire wilderness.

This repository starts as a clean Rust destination. The source project is an
Unreal Engine 5.9 game, not a Rust library: its runtime is C++ in the `RD`,
`RT`, `IV`, and `SS` modules; its worlds and gameplay are generated at runtime;
and its editor/content pipeline is driven by Python, Blender, and PowerShell.
The conversion is therefore a behavioral rewrite, not an automatic source
translation.

## Intended result

The Rust project will progressively reproduce the current game's portable
rules and player-visible loop:

- seeded procedural dungeon rooms and streamed wilderness
- heroes, enemies, movement, collision, combat, abilities, loot, crafting,
  saves, quests, towns, and level transitions
- data-driven content from the source project's small JSON tables
- deterministic tests and measured performance/parity checks
- a reproducible local asset import pipeline

The initial success criterion is a small vertical slice: one generated dungeon
tier, one hero, one enemy, melee combat, loot, a basic HUD, and a save/load
round trip. Full parity with Mistward Castle, Brokenspire, the five city
dungeons, caves, Heaven, and the space fighter comes later.

## Local assets

The source repository intentionally excludes Unreal content, source-art
binaries, sounds, music, renders, and third-party packs. The local machine's
asset inputs are expected at:

| Input | Location |
|---|---|
| Asset library and surveys | `I:\game assets` |
| Fab vault download archives (ZIPs) | `I:\game assets\3d fab library data cache` |
| Source JSON and exported source art | `E:\code\claude-ue5\claude_ue5\SourceArt` |
| Owner-created AI models | `E:\code\claude-ue5\ai models` |

The verified Fab vault root is `I:\game assets\3d fab library data cache`,
which contains the 11 downloaded Fab ZIP archives. The separate
`I:\game assets\3d fab library data cache\VaultCache` directory contains the
unpacked/cache data and does not contain those ZIP archives.

These paths are local build inputs, not repository contents. The source
project's [3D asset survey](https://github.com/beknar/claude-ue5/blob/main/docs/all3dassets.md)
classifies assets as UE-only, not UE-only, or unknown. Use its classification
and notes to select non-Unreal candidates; check any bundled Epic content,
asset-specific terms, and distribution conditions separately. A license that
permits other engines does not by itself provide a portable file or convert
Unreal materials, animations, and effects. The source `asset_survey\README.md`
describes the survey's method and limitations.

### Optional Warrior3 preview

From the workspace root on the source machine, import the inventoried model:

```powershell
cargo run --locked -p tbc-tools -- --import-warrior "E:\code\claude-ue5\ai models\Warrior3.glb" assets
$env:BEVY_ASSET_ROOT = (Get-Location).Path
cargo run --locked -p tbc-client -- --warrior
```

The importer verifies the source SHA-256, never replaces a different file, and
is safe to rerun. The resulting `assets\tbc\warrior3.glb` is ignored by Git.
`BEVY_ASSET_ROOT` points Bevy at the workspace root (which contains `assets`);
set it for each shell or launch environment. Without `--warrior`, the client
uses the original placeholder. With it, load failures are shown in the HUD and
logged; `--warrior --smoke` fails if the scene and a mesh do not load.
The model has an 8192-pixel embedded texture, so debug loading can take a
minute or more on software rendering; input waits until the model is ready.

"Warrior3" by [beknar](https://github.com/beknar/claude-ue5) is licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The preview uses
the unmodified model; include that attribution and license link with any
distribution. See the [asset inventory](docs/first-slice-assets.md) for
provenance and limitations. Other local content is not covered by this license.

To import all 19 inventoried source-used, owner-licensed GLB models:

```powershell
cargo run --locked -p tbc-tools -- --import-owned-models "E:\code\claude-ue5\ai models" assets
```

See the [source-game asset inventory](docs/source-game-assets.md) for the batch,
credits, and remaining asset work. Only Warrior3 is currently wired into the
client; importing the other files does not imply they are playable.

The [third-party audio survey](docs/third-party-audio-survey.md) records
source sound and music provenance, local license evidence, and restrictions.
After verifying your own licenses and workstation conditions, import the
source game's already-prepared sounds and music locally:

```powershell
python tools\import_audio.py "E:\code\claude-ue5\claude_ue5\SourceArt\random_dungeon_combat" "assets\tbc\audio" --confirm-licenses
```

The importer verifies the inventoried SHA-256 hashes, does not overwrite
different files, and keeps audio under ignored `assets`. An I/O error can
leave a partial import; resolve the error and rerun. It copies 360 WAVs
across 77 source sound sets, plus their source manifest and prepared index;
it does not import entire libraries or configure playback in the Rust client.
Do not copy the files to the compute farm or distribute them without checking
the applicable terms.

The source game's SIL Open Font License fonts and their copyright/license
notices can also be imported:

```powershell
cargo run --locked -p tbc-tools -- --import-fonts "E:\code\claude-ue5\claude_ue5\SourceArt\random_dungeon_magic4\fonts" assets
```

The client does not yet use these fonts. Keep the accompanying notices when
distributing them; see the [inventory](docs/source-game-assets.md).

The source-used Dystopia Soldier 02 can be converted locally with Blender 5.1:

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.1\blender.exe" -b --factory-startup --python-exit-code 1 --python tools\convert_soldier.py -- "E:\code\claude-ue5\claude_ue5\SourceArt" assets
```

This produces an ignored GLB with the source-built skin, clips and albedo
textures; see the [inventory](docs/source-game-assets.md) for rights and
conversion limitations. It is not yet used by the client.

## Remote Linux compute farm

The local LAN has six prepared Linux workers for Rust builds, deterministic
simulation, headless playability tests, and CI-style checks:

| Address | Hostname | OS | CPU | RAM | Root free | Vulkan device |
|---|---|---|---:|---:|---:|---|
| `192.168.1.58` | `pyburn2` | Ubuntu 24.04.2 | 4 | 29.3 GiB | 112 GiB | AMD Radeon Vega 3 |
| `192.168.1.59` | `pyburn3` | Ubuntu 25.04 | 4 | 14.1 GiB | 5.0 GiB | Intel HD Graphics 4600 |
| `192.168.1.60` | `pyburn4` | Ubuntu 24.04.4 | 4 | 15.5 GiB | 74 GiB | Intel HD Graphics 530 |
| `192.168.1.61` | `pyburn5` | Ubuntu 24.04.4 | 4 | 31.2 GiB | 35 GiB | Intel HD Graphics 530 |
| `192.168.1.32` | `pydev1` | Ubuntu 24.04.2 | 4 | 30.3 GiB | 77 GiB | AMD Radeon R7E |
| `192.168.1.33` | `pydev2` | Ubuntu 24.04.4 | 2 | 15.1 GiB | 44 GiB | llvmpipe software Vulkan |

Each worker has Rust/Cargo, Rustfmt, Clippy, GCC/build tools, `pkg-config`,
Git, Xvfb, Mesa Vulkan drivers, and `vulkan-tools`. Smoke checks confirmed a
native Rust compile, Xvfb startup, and Vulkan device discovery on every host.
The packaged Rust on most workers is older than this workspace's pinned
toolchain; those workers need Rust 1.84.1 before building the current workspace.

Use the farm for `cargo check`, `cargo build`, `cargo test`, Clippy, data
validation, deterministic combat simulations, scripted headless playability
tests, and non-visual benchmarks. Use Xvfb or a true headless renderer for
client tests. `pydev2` is suitable for logic and software-rendered smoke tests
but not graphics performance comparisons; `pyburn3` has only about 5 GiB free
on its root filesystem. On `pyburn3` (`192.168.1.59`), keep project checkouts
and build artifacts under `/gpt/tbc-rust` rather than the root filesystem; set
`CARGO_TARGET_DIR=/gpt/tbc-rust/target` when running Cargo. Put `CARGO_HOME` and
`TMPDIR` under `/gpt/tbc-rust` as well to keep dependency downloads and
temporary build files off the nearly full root filesystem. Create those
directories before running Cargo. Verify free space before large jobs. The
hosts use different Ubuntu and Rust package versions, so
reproducible project builds must pin the Rust toolchain and dependencies in the
repository.

## Repository guidance

See [`AGENTS.md`](AGENTS.md) for migration boundaries, Rust conventions,
asset handling, testing expectations, and source-project rules.

## Migration plan

The staged plan is in [`plan.md`](plan.md). It deliberately starts with data
and a deterministic vertical slice before committing to the complete renderer,
asset conversion, or all-world port.
The [execution plan](docs/migration-execution-plan.md) breaks the current
five-step migration request into reviewed PRs and release-build gates.
The [first-slice asset inventory](docs/first-slice-assets.md) records initial
local candidates and unresolved license and export checks.

## Source project references

- Source repository: `https://github.com/beknar/claude-ue5`
- Source overview: `claude-ue5\README.md`
- Architecture: `claude-ue5\docs\design.md`
- Requirements and pipeline: `claude-ue5\docs\pipeline.md`
- Game specification: `claude-ue5\docs\spec.md`
- Current capabilities: `claude-ue5\docs\capabilities.md`
- Open work and known limits: `claude-ue5\TODO.md`

## Current status

The workspace validates source tables and provides an initial playable,
3D Bevy prototype backed by an engine-independent, real-time simulation.
This is not the finished 3D game: the following overhead view uses placeholder
floor tiles and enemy, the combat numbers and loot are placeholders, and only
the optional Warrior3 import is available. The workspace pins
Rust 1.84.1 and Bevy 0.14.2; its minimum Rust version is 1.84.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --locked -p tbc-tools -- fixtures\dungeon-chain.json
cargo run --locked -p tbc-tools -- --monsters fixtures\monster-tiers.json
cargo run --locked -p tbc-tools -- --section 20261011 13422 0 0
cargo run --locked -p tbc-tools -- --route 20261011 13422 0 0
cargo run --locked -p tbc-tools -- --encounter 20261011 13422
cargo run --release --locked -p tbc-tools -- --bench-encounter 20261011 13422 1000
cargo test --locked -p tbc-simulation
cargo run --locked -p tbc-client
```

In the client, hold WASD or arrows to move and face, hold Space to attack, and
press R to restart. The cyan marker shows facing. Once the enemy notices the
player, it can pursue and attack an idle player. Defeat the red cuboid and
move onto the gold loot to win. The cyan cuboid is the default player. With
no flags, only generated colored shapes are used; no local assets are needed. The
optional Warrior3 preview is a static model and does not animate yet.
`--encounter` still runs the earlier, separate turn-based deterministic
fight and loot collection headlessly. The client uses a 50 Hz fixed-tick
real-time prototype with a bounded 200 ms per-frame catch-up; excess frame
time is dropped with a warning. Its enemy, health, attack timing, damage,
and loot are placeholders, not measured source combat or physics. There are
no enemy/player body collisions or animation. The opt-in `--world` mode adds
prototype section transitions and persistent in-memory encounters; see
[persistent sections](docs/persistent-sections.md). The default mode remains
the single-section encounter. See
[real-time combat](docs/realtime-combat.md) for the implemented rules and limits.
The benchmark runs the same scripted encounter repeatedly, including section
generation and pathfinding, and reports total and mean wall-clock nanoseconds.
Use a release build, record the worker, toolchain, seeds, iteration count and
host load when comparing runs, and do not treat these timings as renderer or
Unreal parity measurements. The start section currently ignores the session
seed; repeating this benchmark is not a survey of different layouts.
On 2026-12-04, `192.168.1.59` (Intel i5-4570T, Rust 1.84.1, Linux
6.14.0-32-generic) ran the command above in 72,107,921 ns and 66,077,443 ns
across two runs. The preceding one-minute load averages were 0.30 and 0.75;
these shared-host samples are an initial baseline, not a performance guarantee.

The real-time simulation has a separate manual performance probe:
`cargo test --release --locked -p tbc-simulation --test realtime realtime_performance_probe -- --ignored --nocapture`.
Before the combat integration, on `192.168.1.59` on 2026-12-05 it ran 6,000
idle pursuit ticks over 20 generated encounters in 72.7 ms (12,120 ns/tick
including generation; 1-minute load 1.04). This is one shared-host sample, not
a graphics benchmark or guarantee.

The simulation crate also exposes an engine-independent fixed-duration clock
and tick-indexed replay adapter around the unchanged turn-based `Game::step`.
Ticks with no recorded action do not advance a game turn. This harness is not
continuous movement or source gameplay; its source research and limitations
are recorded in [the first-slice fixed-step note](docs/fixed-step-first-slice.md).
Run its focused tests with `cargo test --locked -p tbc-simulation`.

The client needs a graphical desktop and a compatible graphics driver; on
Linux, `xvfb-run -a cargo run --locked -p tbc-client -- --smoke` performs a
bounded window-startup smoke test when Xvfb and a Vulkan driver are available.

The fixture contains two entries from
`claude_ue5\SourceArt\dungeons\chain.json`; the source's
`pipeline\unreal\905_dungeon_keys.py` consumes that table. The tool accepts
the complete source table as well as the fixture and reports errors for
missing fields or invalid progression. No local or third-party assets are
needed for these commands. The monster fixture contains the Rat entry and
the tier multipliers from `SourceArt\random_dungeon_magic5\monster_tiers.json`;
the validator also accepts the complete table. It validates source data, not
the collision, movement, or attack timing measured from Unreal assets by
`pipeline\unreal\859_rdm5_monsters_tiers.py`.

The section command takes an explicit start seed, session seed, and signed
section coordinates. It prints a walkable tile map (`.` walkable, `#` solid).
Its 7 by 7 block layout, central start-room dimensions, connected graph with loops, and
fixed edge portals follow the source's documented topology. It uses a different
random stream, rectangular placeholder rooms and no furnishings, shaped rooms,
doors, height, enemy placement, or collisions from assets. Its layouts are
**not** source-parity fixtures; compare against measured source output before
claiming parity. The start section uses the start seed and other sections use
the session seed, but section seed derivation also differs from the source.
The route command prints a shortest four-directional tile path from the center
room's lane to the western portal. It is deterministic prototype navigation,
not the source game's movement, collision physics, or a playability test.

For each imported asset, record its source and owner, applicable license,
permitted engine use and redistribution, and reproducible conversion steps.
Keep restricted binaries outside Git; `.gitignore` is a safeguard, not a
substitute for checking staged files and licenses.
