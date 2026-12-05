# First dungeon slice: asset candidates

This is an initial inventory, not an approved import list or a complete
license audit. The proposed slice uses Mistward Castle tier 1, the Warrior,
and one Rat enemy. Imported binary assets are local, ignored files and are not
committed. Locations were checked on the source machine on 2026-12-04.

The source [3D asset survey](https://github.com/beknar/claude-ue5/blob/main/docs/all3dassets.md)
and `asset_survey\ue_only.json` classify assets by engine restrictions. The
survey is evidence for choosing portable candidates, not a file conversion or
a blanket redistribution grant: its method notes unknown rows and bundled
Epic content, and manifests do not always identify the acquisition license.
Keep asset-specific distribution conditions and provenance with each import.

## Room shell: Dungeon Builder

- **Source:** Hivemind's
  [Dungeon Builder: Modular Top Down RPG Environment Kit](https://www.fab.com/listings/10cbf8dd-ef59-48f8-bbea-606a2b66774d),
  `MysticDungeon`.
- **Local inputs:** `E:\code\claude-ue5\claude_ue5\Content\MysticDungeon`
  and `I:\game assets\3d fab library data cache\VaultCache\DungeonB8d1de910e988V1`.
  The vault entry contains a manifest and `data` directory.
- **Source usage:** `pipeline\unreal\864_mistward_pieces.py` keeps the
  original dungeon pieces for tier 1; `pipeline\unreal\770_rd_level.py`
  selects MysticDungeon wall and floor meshes and torch effects.
- **License evidence:** the survey classifies this pack as not UE-only and
  records seller Hivemind and a checked Standard license. Record applicable
  distribution conditions and check for separately licensed bundled content;
  do not commit pack contents.
- **Conversion:** identify and export the required meshes and textures from
  the licensed local source, then verify scale, orientation, collisions, and
  materials in Bevy. Unreal materials and effects need replacements. Export
  and conversion are not yet tested.

## Hero: Warrior3

- **Source:** `E:\code\claude-ue5\ai models\Warrior3.glb`, present locally.
  The source project's `ai models\README.md` identifies this model as the
  Warrior used in the dungeon and describes its included clips.
- **License evidence:** that README licenses models in its directory under
  CC BY 4.0, with attribution to beknar; it excludes third-party Unreal
  content, weapons, and animation source packs from that license.
- **Attribution:** "Warrior3" by [beknar](https://github.com/beknar/claude-ue5),
  licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  The imported file is unmodified. Preserve this credit and the license link
  with any distribution; identify modifications if made.
- **Import:** the tool checks SHA-256
  `821ffa66753c301ce8c6ce86f94f03b66341a7f9bc01e10dff4ce88cff7a8687`
  and copies the original into the ignored `assets\tbc\warrior3.glb`.
  The GLB contains a scene, mesh, skin, embedded JPEG, and Tripo clips. The
  optional Bevy preview renders its static scene; animation playback, movement
  orientation, equipment and source scale parity are not yet implemented.
  The source game also uses retargeted clips and equipment whose licenses
  and conversion must be checked separately.

## Enemy: Rat

- **Source:** Bugrimov Maksim's
  [Cartoon Zombies (Pack)](https://www.fab.com/listings/fd32f1e2-3b21-4e3c-aa7a-4e8437f55997).
  `SourceArt\random_dungeon_magic5\monster_tiers.json` identifies the Rat as a
  tier-1 enemy and names its skeletal mesh and idle, walk, attack, hit, and
  death animations.
- **Local inputs:** the Rat mesh and animation directory are present under
  `E:\code\claude-ue5\claude_ue5\Content\Cartoon_Zombies_Pack`. The source
  `docs\assets.md` also records the vault copy as
  `I:\game assets\3d fab library data cache\VaultCache\CartoonZ036f52cb99cbV1`;
  that vault copy has not been checked here.
- **License evidence:** the survey classifies the pack as not UE-only.
  Record applicable distribution conditions and check for separately licensed
  bundled content; do not commit pack contents.
- **Conversion:** export the mesh and required animations, then test skeleton,
  timing, collision dimensions, and materials in Bevy. Export has not been
  tested. The source's named sound set also needs a separate inventory.

## Remaining gate work

Identify the exact piece set, weapons, UI, sound, music, and effects needed by
the slice; use survey classifications and check asset-specific exceptions and
conversion paths. `E:\code\claude-ue5\claude_ue5\SourceArt\fab_unity` contains
FBX sources for the Creatures Insects and Humanoids Monsters packs, which the
survey describes as non-UE-only Unity downloads under the Fab Standard license.
These sources are additional candidates, not an imported Rat or tested Bevy
assets. Record attribution and distribution obligations with every imported
asset. Until then, use explicitly identified placeholders and do not claim
asset or visual parity.
