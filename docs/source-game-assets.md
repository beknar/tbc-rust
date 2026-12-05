# Source-game asset inventory

The source project's [asset attribution](https://github.com/beknar/claude-ue5/blob/main/docs/assets.md)
identifies packs used by levels, sound libraries, characters, and project-made
content. Its [3D asset survey](https://github.com/beknar/claude-ue5/blob/main/docs/all3dassets.md)
and `asset_survey\ue_only.json` classify engine restrictions. The attribution
document identifies 95 level-used 3D pack rows in the local snapshot; those
rows are pack-level candidates, not an exhaustive per-mesh dependency list.
The inventory also includes audio, fonts, generated geometry, and other content
not covered by the 3D survey. Do not equate a referenced pack with every asset
inside that pack being used or licensed identically.

## Level-used 3D pack survey cross-reference

The [pack cross-reference](source-level-pack-survey.csv) records each of the
95 rows in the source attribution's level-used section, including the source
line, pack listing, usage, survey keys, decisions, and survey notes. It uses
the source documents at revision
[`0e7ac1da7939e4768de3ea5bdd9e9ffb3747ceb6`](https://github.com/beknar/claude-ue5/tree/0e7ac1da7939e4768de3ea5bdd9e9ffb3747ceb6).
For the three Unity rows without backticked folder names, the matched keys are
`Content/Soldier`, `Content/Creatures_Insects_Pack`, and
`Content/Humanoids_Monsters_Pack`, respectively.

Each row has at least one matched key classified **Not UE only**. Two rows
also name folders without corresponding survey keys: Office's `StarterContent`
and the Asian Spirit Tree Temple's generic `Levels`, `LevelSequence`,
`Blueprints`, and `VFX` folders. Missing keys are explicitly marked, not
classified by inference. The survey flags bundled Epic Starter Content in Dark
Fantasy Weapons, House On A Hill, Office, and Mountain; the Soldier key flags
Quinn-retargeted locomotion. These exceptions are not cleared by the pack's
general classification. The survey's notes are preserved in the CSV.

These are pack or folder classifications, not proof of each acquisition's
license, file-level eligibility, portable format, or runtime import. Several
rows group multiple listings, and some entries reference only galleries.
Apart from Soldier 02 below, the third-party packs have not been imported by
this cross-reference. The separate sound, music, font, engine, and project-made
sections of the source attribution require their own review.

The separate [third-party audio survey](third-party-audio-survey.md) records
local license evidence and unresolved terms for the source sound and music
libraries. On the source machine, 360 prepared WAVs across all 77 manifest
sets were imported into ignored `assets\tbc\audio` after the owner confirmed
the applicable licenses and workstation conditions. Their source manifest and
prepared index are retained alongside them. The
[SHA-256 inventory](source-audio-sha256.json) allows reproducible,
non-overwriting imports of that exact snapshot. It does not independently
establish licensing or prove audio playback or source-game parity.

## Portable source-used models

The following unmodified GLBs are in `E:\code\claude-ue5\ai models` and are
identified as used in source levels by that directory's README. The source
README licenses these model files under CC BY 4.0, with credit to beknar
([source project](https://github.com/beknar/claude-ue5),
[license](https://creativecommons.org/licenses/by/4.0/)). The survey marks
them not UE-only. Preserve attribution and license information in distributions.

| Models | Source use |
|---|---|
| `Warrior.glb`, `Warrior3.glb`, `Mage.glb`, `Warlock.glb`, `Rogue.glb`, `Rogue2.glb` | Player characters across the source levels |
| `Summoner.glb`, `Summoner2.glb`, `Summoner3.glb`, `Summoner4.glb`, `Summoner5.glb` | Earlier and later versions of the Summoner |
| `MartialArtist2.glb`, `MartialArtist3.glb` | Martial Artist player character |
| `Aurorim Low.glb` | Mistward tier-5 boss source model |
| `chicken.glb`, `goat.glb`, `pig.glb`, `rabbit.glb`, `ridinghorse.glb` | Town and wilderness animals |

`--import-owned-models` verifies a SHA-256 per file, checks the whole batch
for missing or changed sources and conflicting destinations, then copies
unchanged files into ignored `assets\tbc` with lowercase names. It is
idempotent and never replaces an existing different file. I/O failures during
copying can leave an incomplete batch; fix the error and rerun. Only the
Warrior3 static preview is currently wired into the client. The other models
are imported inputs, not verified in-game characters, animations, or parity.

The source game also uses additional generated rigs, retargeted clips,
equipment, and other content beyond the contents of these GLBs. Their license
does not cover separate third-party content.
In particular, importing `Summoner2.glb` does not import the separately
licensed MetaHuman fitted to it.

## Source UI fonts

The source attribution lists Cinzel, Alegreya, and Alegreya SC for the
level 4 and 5 UI. The source folder
`E:\code\claude-ue5\claude_ue5\SourceArt\random_dungeon_magic4\fonts` contains
eight TTF files and three copyright/license notices, all under the SIL Open
Font License 1.1. `--import-fonts` preflights and verifies all 11 files by
SHA-256 before copying them, unchanged, to ignored `assets\tbc\fonts` with
lowercase names. It refuses to overwrite different files and can be rerun.
Retain the matching copyright and license notices when distributing the fonts
and follow the other OFL conditions. These fonts are not yet wired into the
Rust client. Arial and Segoe UI Symbol are separate Microsoft fonts used in
source reels and galleries, not part of this batch.

## Dystopia Soldier 02

[Dystopia Soldiers (Pack)](https://www.fab.com/listings/3be8756a-724d-4fca-a67f-8442a1fcb833),
by Bugrimov Maksim, supplies Soldier 02 for the source `soldier_level` and
retargeted animation work. The survey classifies the
`SourceArt\dystopia_soldier02_src` Unity download as **not UE-only**, under
the Fab Standard license. This is not a license to redistribute the source
pack as a standalone asset; follow the applicable Fab terms. The survey notes
that the separate Unreal `Content\Soldier` also uses locomotion retargeted
from Epic's Quinn; this conversion uses the prepared Unity-source FBX, not
those separately classified Unreal animations.

The Blender conversion uses the source project's prepared
`SourceArt\dystopia_soldier02\SK_Dystopia_Soldier_02.fbx` and the three albedo
textures in `dystopia_soldier02_src\Textures`, verifying their SHA-256 hashes
before conversion. It writes ignored `assets\tbc\dystopia-soldier-02.glb`
without replacing a different existing file. Blender 5.1 exported 34 meshes,
a skin, three embedded albedo textures and 39 clips; the file was validated
structurally but has not been rendered or tested in the Bevy client.
The output is a conversion, not the original. Only base-color textures are
connected; normal, metallic, occlusion, emissive and alpha behavior, visual
appearance, scale, skinning, animation timing and source parity remain to be
validated. Blender reported reducing some vertices to four joint influences.

## Remaining work

The level-used pack list in the source attribution document includes Unreal
assets and portable sources. Map individual referenced assets to survey
entries, check bundled-content exceptions and distribution conditions, and
convert or replace each format before declaring it imported. Do the same for
audio and fonts using their own licensing evidence. Source editor-dependent
exports and measured source parity remain deferred; no asset binaries belong
in Git.
