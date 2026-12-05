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

## Remaining work

The level-used pack list in the source attribution document includes Unreal
assets and portable sources. Map individual referenced assets to survey
entries, check bundled-content exceptions and distribution conditions, and
convert or replace each format before declaring it imported. Do the same for
audio and fonts using their own licensing evidence. Source editor-dependent
exports and measured source parity remain deferred; no asset binaries belong
in Git.
