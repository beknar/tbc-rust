# Level-5 weapon table

`tbc-tools --weapons <weapons_table.json>` validates the entries of
`SourceArt/random_dungeon_magic5/weapons_table.json` in source order. The
schema checks names, weapon categories, 1–10 ratings, nonzero durability,
nonnegative weight, distinct positive tiers and gallery identifiers.

The source importer `pipeline/unreal/855_rdm5_weapons_level.py` turns these
entries into equipment and container items. This increment does not implement
equipment, selection, hero restrictions, damage or animation. The document's
descriptive `rules` are required but not interpreted or validated; gallery
identifiers do not verify asset presence or licensing.
