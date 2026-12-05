# Real-time combat prototype

Run `cargo run --locked -p tbc-client`. WASD or arrows move and set facing;
the cyan marker shows the current direction. Hold Space to repeat attacks;
press R to restart after winning or dying. The HUD shows the enemy decision
and whether the player is attacking. A nearby enemy in front of the player
may be auto-targeted at the start of an attack, following the source's
surface-distance and forward-dot rules. Melee tests range and arc at hit time,
so turning away or moving out of reach can miss.

The 50 Hz simulation connects the standalone melee and enemy state machines.
The enemy only notices within its aggro distance when a tile path meets the
source-inspired path-length limit. It pursues using tile-centre waypoints;
once engaged, its hit is delayed until the attack timeline's hit event. Player
hits flinch and interrupt it, and lethal damage drops loot. The client stops
and displays simulation errors. Tick inputs and the seed determine the result.
The separate turn-based encounter is unchanged.

All values below are prototype configuration, not measured Rat, animation,
or weapon data. They are currently selected in `realtime.rs`:
Callers can override the enemy combat inputs with
`RealtimeGame::with_enemy_config`; `prototype_enemy_config` supplies the
client defaults. Player and movement inputs remain fixed prototype values.

| Input | Value |
|---|---|
| Tile size / actor horizontal radius | 300 / 36 cm |
| Player / enemy speed | 376.70 / 240 cm/s |
| Player melee reach / full arc / damage | 240 cm / 90 degrees / 10 |
| Player attack clip / weapon cooldown | 0.6 / 0 seconds |
| Enemy health / damage | 30 / 8 |
| Enemy notice / lose distance | 1000 / 2200 cm |
| Enemy reach / clip / hit / post-clip interval | 100 cm / 1.0 / 0.45 / 1.6 seconds |
| Enemy flinch / minimum interruption cooldown | 0.3 / 0.45 seconds |
| Loot pickup distance | 90 cm |

Aggro/lose distances reflect generator header defaults, not confirmed saved
Blueprint values. Collision uses square tile footprints, while melee uses
horizontal radii; vertical span is always zero. The enemy faces the player
instantly, including during a swing, and actors do not collide with each other.
There is no animation, line-of-sight test on a strike, patrol, turn
interpolation, effects, mitigation or full source AI. The player movement
speed is a provisional setting. Actual asset-derived collision and clip
measurements, complete combat, and Unreal comparison remain open.

Run `cargo test --locked -p tbc-simulation --test realtime` for deterministic
encounters, missed attacks, flinch interruption and death. The ignored
`realtime_performance_probe` measures idle ticks, while
`realtime_combat_performance_probe` runs scripted complete encounters.
Both are headless measurements, not graphics benchmarks.
`tbc-client --smoke` tests startup and fixed-tick progress
without requiring user input; it does not play an encounter.
