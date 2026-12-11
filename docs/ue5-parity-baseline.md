# Unreal Engine 5.9 Parity Baseline (Gate 3)

Captured from `claude-ue5` running in Unreal Engine `5.9.0-60738873+++UE5+Release-5.9` on
`random_dungeonmagic_level5` (`Hero=Warrior`, `rd.HeroMenu 0`, `StartSeed=20261011`,
`FixedSessionSeed=13422`).

- **Fixture:** [`fixtures/ue5-parity-baseline.json`](../fixtures/ue5-parity-baseline.json)
- **Capture scripts:** [`tools/capture_ue_parity.py`](../tools/capture_ue_parity.py) and
  [`tools/run_ue_parity_capture.ps1`](../tools/run_ue_parity_capture.ps1)
- **Schema & CLI check:** `cargo run --locked -p tbc-tools -- --parity fixtures\ue5-parity-baseline.json`
- **Automated parity tests:** `cargo test --locked -p tbc-simulation --test ue5_parity`

## Verified Matches (Rust vs. UE5.9)

| Measurement | UE5.9 Baseline | Rust (`tbc-rust`) | Status |
|---|---|---|---|
| Tile size / section tiles / block tiles | `300 cm` / `84` / `12` | `300 cm` / `84` / `12` | Exact match |
| Room count & reachability | `49` rooms, `49` reachable | `49` rooms, all reachable | Exact match |
| Edge portals (`(0, 0)`) | 12 portals at `[0\|83, 18\|42\|66]` & `[18\|42\|66, 0\|83]` | Identical 12 tile coordinates | Exact match |
| Warrior capsule (`BP_RDM5_Warrior3Character_C`) | Radius `36.0 cm`, half-height `82.5 cm` | Radius `36.0 cm` | Exact match |
| Warrior Dagger swing timing (`play_rate=1.7552`) | First hit `0.2911 s`, duration `0.5960 s` | Hit `0.285 s`, duration `0.595 s` (5 ms step) | Within 1 PIE frame |
| Warrior Dagger 4-hit kill (`49 HP` target, `14.3` dmg) | `57.2` total damage, dead in 4 hits | `57.2` total damage, dead in 4 hits | Exact match |
| Tier-1 Rat attack timing (`AttackInterval=1.6`, `tier1=1.15`) | Clip `0.9333 s`, hit `0.42 s`, reach `95 cm` | Accepted by `Enemy::new`; hit at `0.42 s` | Exact match |
| Aggro / lose distances | `1000 cm` / `2200 cm` | `1000 cm` / `2200 cm` | Exact match |

## Measured Deltas Remaining Open

These measured UE5 values differ from the current Rust prototype defaults in
`crates/simulation/src/realtime.rs` and `crates/generation/src/lib.rs`:

| Area | UE5.9 Measured Value | Current Rust Prototype | Notes |
|---|---|---|---|
| Start section `(0, 0)` layout & RNG | `SectionSeed=1054231855`, `2116` walkable tiles (`FRandomStream`), `279` doors, `849` containers | SplitMix64 rectangular rooms, no doors/containers | Seed hashing (`HashCombine`) and `RDSection::Plan` not yet ported |
| Start room wall bounds | East/South `1465.2 cm`, North/West `1479.31 cm` from `(0, 0)` | Exact tile bounds (`±1500 cm`) | UE5 wall thickness reduces clear interior by ~20–35 cm |
| Warrior max health | `140.0` | `100.0` | Level-5 hero table (`Warrior` hero stats) |
| Warrior max walk/run speed | `353.39 cm/s` | `376.70 cm/s` | Prototype used `jrpg_fem5/speeds.txt` |
| Warrior starting weapon | `Dagger`: base `11.0` dmg (+30% `MeleeBonus` = `14.3`), reach `150 cm`, arc `110°`, `play_rate=1.7552` | Placeholder: `10.0` dmg, reach `240 cm`, arc `90°`, `0.6 s` clip | Needs hero/weapon data wiring (Milestone 05) |
| Warrior armour mitigation | `12.0` incoming → `11.52` taken (`4%` reduction) | No mitigation | Mitigation tracked in Milestone 07 |
| Tier-1 Rat stats | Capsule `40 cm` radius / `90 cm` half-height, walk `90 cm/s` (chase `144 cm/s`), reach `95 cm`, `health_factor=0.8`, `damage_factor=0.8` | Placeholder: `36 cm` radius, `240 cm/s`, reach `100 cm`, `30 HP`, `8 dmg` | Can now be configured directly from fixture |
| Monster spawning & containers | `monster_coverage=0.3` (`14` monsters in `(0, 0)`), `container_loot_chance=0.33`, `max_items_per_container=6` | 1 placeholder enemy per section, enemy-drop loot | Container loot & multi-monster spawning remain open |
| Adjacent section `(1, 0)` | Sealed behind tier-1 grating until tier-1 progression unlocks | Open portals by default | Tier seal rules not yet ported |
| Carry / save state | `URDCombatComponent::GetStateLines` (`hp`, `mana`, `quick`, `stat` lines) | No disk save/load yet | Tracked in Milestone 06 |
