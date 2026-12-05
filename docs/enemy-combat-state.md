# Source-informed enemy combat state

`tbc_simulation::enemy` models a single foe and emits decisions without moving
actors, choosing clips, or rendering. The caller supplies the current distance,
capsule gap, facing dot, vertical span, and path length in centimetres.
`RDMonster.cpp` notices a same-section foe when its path passes the source's
`tiles * tile size <= 2 * distance + 1200` check, loses it beyond the
configured distance or height, starts melee at 70% of reach, checks reach and
facing again at the hit, and begins the interval when the clip ends.

A positive hit provokes the enemy; a flinching hit cancels a swing, applies a
minimum 0.45 second cooldown and a supplied stun duration. Lethal damage
cancels combat. Clip length and hit time must be supplied, not inferred from
the Rat asset. A target that disappears cancels the attack. Invalid input
returns an error.

This is a deterministic subset, not the complete source AI: there is no
patrol, path refresh timer, turning, perception delay, animations, ranged
attack, abilities, status effects, boss poise, allies, doors, or corpse
rendering. Notice path length and collision are caller-provided approximations.
The source's random initial attack cooldown is not modeled. The real-time
prototype uses this state with provisional inputs; see
[real-time combat](realtime-combat.md). Run
`cargo test --locked -p tbc-simulation --test enemy`.
