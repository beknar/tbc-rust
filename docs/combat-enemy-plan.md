# Combat and enemy implementation plan

This plan advances the real-time dungeon encounter, not the entire source
game's combat system. At the start of this plan, the client used a fixed 20 ms
tick, placeholder health and damage, unconditional pursuit, instantaneous
enemy hits, and no player-facing check. The separate turn-based `Game`
remains supported.

## Source references and boundaries

- `claude_ue5/Source/claude_ue5/RD/RDCombat.cpp`, `StartAttackWith`,
  `TickComponent`, `Strike`, and `GetDamageOf`: attack eligibility and clip
  timing; the hit fires once before completion; melee checks reach from the
  target's outer radius and an arc, except targets within 40 cm of that
  surface. Weapon damage has many conditional modifiers.
- `RDMonster.cpp`, `ApplyDamageEx`, `TickCombat` and `Die`: damage can
  interrupt a swing; an unaggroed enemy notices based on distance and path,
  loses pursuit beyond a distance, starts a swing in reach, tests reach and
  facing at its hit time, then starts its interval after the clip ends.
- `SourceArt/random_dungeon_magic5/monster_tiers.json` identifies the tier-1
  Rat. `pipeline/unreal/859_rdm5_monsters_tiers.py` derives its capsule,
  walking speed, reach and attack clip hit time from Unreal assets and sets
  tier multipliers. Effective generator settings, clip durations, and measured
  capsule data are not yet available as portable fixtures.

Implement a clearly labelled, configurable Rat-like single-enemy slice:
source-informed algorithms where inputs are explicit, with prototype numbers
and geometry where measurements are unavailable. Do not invent animation
measurements, claim Unreal physics parity, or reproduce Unreal engine code.
Spells, status effects, mitigation, pacts, many monsters, animation, and actual
source captures remain outside this slice and must remain unchecked in the
broader migration plan.

## PRs and acceptance

- [x] **00 — Reviewed plan** ([PR #31](https://github.com/beknar/tbc-rust/pull/31)):
  publish this plan, identify dependencies and unknowns, and build the merged
  Linux and Windows release executables.
- [x] **01 — Player melee rules** ([PR #32](https://github.com/beknar/tbc-rust/pull/32)):
  implement and test input validation,
  distance/radius/arc and vertical-span hit boundaries, including close
  targets, zero direction, dead targets and multiple targets. Cover the
  attack-in-progress eligibility and per-weapon cooldown measured from attack
  start, with explicit damage inputs; distinguish melee from spell-only rules
  and do not pretend to implement every bonus. Keep behavior deterministic.
- [x] **02 — Enemy combat state** ([PR #33](https://github.com/beknar/tbc-rust/pull/33)):
  implement a deterministic, configurable
  single-enemy state machine for noticing, path-gated aggro, loss of aggro,
  windup/hit/end, cooldown, damage interruption, and death. Verify exact
  boundary/order cases and invalid configurations; omit unsupported source
  branches explicitly. The source clip timing and speed inputs are supplied,
  not guessed from unavailable assets.
- [x] **03 — Integrate and verify** ([PR #34](https://github.com/beknar/tbc-rust/pull/34)):
  wire player facing, melee and enemy
  behavior into the real-time encounter and client. Keep observable errors,
  restart, collision and loot working. Cover headless replay and complete
  encounters (including a missed attack, interruption, death, and multiple
  seeds), farm performance probe, client tests and graphical smoke. Document
  configuration, any provisional numbers, and what remains unported.

PR 01 and PR 02 have independent engine-free rule work, but integration
depends on both. Merge 00 first and integrate the remaining branches in
dependency order. Split further if review shows a slice is too large; record
new PRs here rather than marking unfinished criteria complete.

## Review, validation and release gates

Before each merge review the actual diff against the named source behavior,
run focused format, Clippy, unit and integration checks on `192.168.1.59`
under `/gpt`, and wait for Linux and Windows CI. Do not transfer licensed
assets to the farm. After each merge build the exact merge revision in release
mode on Linux and Windows and retain both binaries with their revision.
Executables alone are not complete redistributable shipping packages: licensed
assets, notices, installation and clean-machine verification remain gated by
the broader plan's item 25. Actual Unreal comparison remains gated by item 26.
