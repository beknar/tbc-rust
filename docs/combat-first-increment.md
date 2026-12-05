# Standalone combat rules: first increment of item 03

`tbc_simulation::combat` models post-defense player health and one player
attack timeline without a renderer or assets. It is not connected to the
existing turn-based `Game`, replay adapter, or client. Run
`cargo test --locked -p tbc-simulation --test combat` for the focused tests.
Item 03 remains open.

## Source and inputs

Checked against the local `claude-ue5` source:

- `claude_ue5/Source/claude_ue5/RD/RDCombat.cpp`, `Init`, initializes both
  health and maximum from `PlayerMaxHealth`, or 100 without a generator.
  `ApplyDamage` ignores a dead player and nonpositive damage, applies multiple
  defenses, then clamps the remaining health at zero; a pact can prevent death.
- `RDTypes.h`, `FRDHeroDef` and `FRDWeaponDef`, define the hero maximum and
  per-clip attack starts, ends, hit times, and weapon play rate.
  `StartAttackWith` selects a clip, defaults its start to zero, uses its
  configured end only if greater than the start (otherwise clip length), and
  defaults the hit to their midpoint. Rate is `max(play_rate, 0.1) * (1 +
  haste)`; duration is `(end - start) / rate`, and the relative hit time is
  clamped with `FMath::Clamp` to 0.05 and duration.
- `TickComponent` adds the tick delta, checks the hit once, then checks attack
  completion. Hit and completion can therefore occur on the same tick.

The caller supplies the chosen player maximum and selected clip's values.
The model does not supply weapon damage or asset-specific clip timings. Health
accepts finite nonnegative maxima, treating zero as dead; damage must be
finite and is already resolved past defenses. Timing accepts finite inputs,
nonnegative clip length, and strictly positive finite computed rate and
duration. It rejects non-finite intermediate results and finite negative
elapsed time. Other timestamp values and negative play rates are not
artificially clamped; the source's end fallback and minimum play rate apply.
These validation rules and `f64` arithmetic are Rust model choices, not
assertions about Unreal input validation or `float` precision.

The installed UE 5.9 clamp returns 0.05 when duration is below 0.05, placing
the hit time *past* the duration. Thus a tick ending at
duration can finish without a hit, while a single oversized tick reaching
0.05 can emit both. Partition invariance is not guaranteed in that case, nor
at floating point rounding boundaries. For ordinary timelines with hit at or
before duration, tests compare equivalent exact binary time partitions.

## Limitations

No dodge, mitigation, pact, regeneration, animation playback, targeting,
damage computation, spells, attack eligibility, cooldown, interruption,
enemy behavior, or integrated gameplay is modeled. No Unreal trace or
asset-derived fixture was captured; these rules are source-informed, not a
claim of source parity.
