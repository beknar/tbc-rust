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

These paths are local build inputs, not repository contents. Before using an
asset in a distributable Rust build, verify its license and whether its
materials, animations, and effects can be exported from Unreal. See
`claude-ue5\asset_survey\`, `claude-ue5\docs\assets.md`, and
`claude-ue5\docs\godot-feasibility.md` for the source project's inventory and
known portability risks.

## Repository guidance

See [`AGENTS.md`](AGENTS.md) for migration boundaries, Rust conventions,
asset handling, testing expectations, and source-project rules.

## Migration plan

The staged plan is in [`plan.md`](plan.md). It deliberately starts with data
and a deterministic vertical slice before committing to the complete renderer,
asset conversion, or all-world port.

## Source project references

- Source repository: `https://github.com/beknar/claude-ue5`
- Source overview: `claude-ue5\README.md`
- Architecture: `claude-ue5\docs\design.md`
- Requirements and pipeline: `claude-ue5\docs\pipeline.md`
- Game specification: `claude-ue5\docs\spec.md`
- Current capabilities: `claude-ue5\docs\capabilities.md`
- Open work and known limits: `claude-ue5\TODO.md`

## Current status

The destination repository is being initialized. No Rust runtime or asset
pipeline has been implemented yet.
