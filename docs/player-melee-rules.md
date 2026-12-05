# Source-informed player melee rules

`tbc_simulation::melee` separates target tests and attack timing from the
client. `RDCombat.cpp`'s `Strike` tests target radius, a 260 cm vertical span,
weapon reach, and half its configured arc; target surface gaps at or below
40 cm bypass the arc. It checks every living target and does not itself test
line of sight. The caller supplies facing and target geometry, including the
already-resolved vertical span. Invalid or overflowing inputs return errors.

`AttackController` models one active timeline and independent weapon
cooldowns begun on successful attack start, matching `StartAttackWith`.
The caller supplies the remaining eligibility and clip inputs; interruption
does not undo a started cooldown. The underlying attack model preserves the
short-clip clamp edge case described in [combat timing](combat-first-increment.md).
`damage` computes the base weapon, combined melee/type bonus, resolved other
multiplier and optional mana-blade bonus. It does not determine the modifiers,
apply defenses, wear equipment, or consume mana.

The real-time prototype uses these rules with provisional inputs; see
[real-time combat](realtime-combat.md). No measured clip, collision, weapon,
or damage parity is implied. Verify with
`cargo test --locked -p tbc-simulation --test melee`.
