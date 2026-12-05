# Movement and collision foundation

`tbc-simulation::movement` is independent of the existing turn-based `Game`
and client. Call `move_with_walls` with a horizontal position and wall bounds
in cm, a dimensionless input vector, a speed in cm/s, elapsed seconds, and a
footprint half-width ("radius") in cm. There are no built-in speed or size
defaults. Input is divided by `max(1, length)` so analog magnitude below one
is retained and diagonal input is capped. Velocity changes immediately.

Walls are explicitly supplied solid, positive-area axis-aligned rectangles.
The player's footprint is a **square**, not a circle or capsule. Each wall is
expanded by the half-width and the centre is swept X then Y, clamping each
axis at the first wall and allowing the other axis to slide. Contact and
tangential motion are allowed; an initially overlapping footprint is rejected.
Sweeps prevent tunnelling along these axis-separated paths even for large time
steps. At corners this is conservative compared with a circle, and X-first
motion can differ from a smaller-step route or a true diagonal sweep.
Free motion and sliding against an uninterrupted straight wall are invariant
under step subdivision up to floating-point rounding; general geometry is not.
Given identical inputs and operations, the calculation is deterministic on a
given platform, but cross-platform bitwise floating-point identity is not promised.
Invalid inputs, embedded starts and non-finite arithmetic return errors.

Source context, not a runtime parity claim: `pipeline\unreal\620_tripo_character.py`
sets the parent capsule half-height to a default 82.5 cm and radius to 28 cm,
and defines `MoveScale` with the input normalization above. The child in
`pipeline\unreal\707_sfc_player.py` sets radius 36 cm. The source file
`claude_ue5\SourceArt\jrpg_fem5\speeds.txt` contains walk/run values
117.82/376.70 cm/s. These script/data values are not proof of actual Blueprint
or runtime settings for the dungeon hero. Acceleration, braking, slopes,
collision channels, and floor mechanics are not verified or modeled here.

Still needed for plan 02: establish dungeon-hero runtime measurements, translate
generated or authored dungeon geometry to walls with a defined scale, integrate
with a fixed-step simulation and client, and evaluate true capsule collision,
floor/vertical behavior, and the engine's movement response. This increment
does not change the playable prototype or complete plan 02.

Run the focused tests with `cargo test -p tbc-simulation`; they require no assets.
