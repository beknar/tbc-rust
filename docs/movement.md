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

## Fixed-tick generated-section increment (02b)

`section_movement::SectionMovement` snapshots a generation `Section` and
converts its solid tiles to horizontal runs of wall rectangles once. The
section is bounded even at open portal tiles: this increment does not
transition to adjacent sections. Each tick scans a bounded number of walls
(at most `SECTION_TILES * SECTION_TILES + 4`), with no per-tick allocation or
loop over elapsed time. There is no spatial index or performance measurement.

The section-local horizontal origin is the south-west outer corner; X increases
east and Y north. Tile `(x,y)` spans `x*size..(x+1)*size` and
`y*size..(y+1)*size`, with positions and footprint half-widths in cm. A
footprint touching a solid tile or boundary is allowed, but overlap is not.
Radius must be between zero and half a tile. The prototype Bevy client's axes,
centering, and unit scale are different and are not connected to this API.

The caller supplies a nonzero `Duration`, tile size, radius, and walk/run
speeds. Each `step` applies one input and selected gait for exactly that
duration, increments the tick only on success, and makes no use of wall-clock
time. `FixedStepClock` can schedule these calls, but it does not supply or
record movement input: the caller must assign an input to every due tick and
bound any per-frame catch-up work. Replay requires the same configuration,
section and tick-indexed inputs. Different tick sizes can take different
routes around corners. Existing `ReplayRunner` drives only the turn-based
`Game`; it does not drive `SectionMovement`.

The source generator header documents a 300 cm tile size (see
[first-slice references](fixed-step-first-slice.md)); the previously noted
36 cm child capsule radius and 117.82/376.70 cm/s walk/run file values are
useful configuration examples, **not** verified dungeon runtime settings.
The prototype section layout and its mapping of entire solid tiles to walls are
approximations, not measured source collision geometry.

Source context, not a runtime parity claim: `pipeline\unreal\620_tripo_character.py`
sets the parent capsule half-height to a default 82.5 cm and radius to 28 cm,
and defines `MoveScale` with the input normalization above. The child in
`pipeline\unreal\707_sfc_player.py` sets radius 36 cm. The source file
`claude_ue5\SourceArt\jrpg_fem5\speeds.txt` contains walk/run values
117.82/376.70 cm/s. These script/data values are not proof of actual Blueprint
or runtime settings for the dungeon hero. Acceleration, braking, slopes,
collision channels, and floor mechanics are not verified or modeled here.

Still needed for plan 02: establish dungeon-hero runtime measurements, reproduce
source collision geometry, integrate the real-time client and section transitions,
and evaluate true capsule collision, floor/vertical behavior, and the engine's
movement response. This increment does not change the playable prototype or
complete plan 02.

Run the focused tests with `cargo test -p tbc-simulation`; they require no assets.
