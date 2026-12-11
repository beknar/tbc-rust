"""Import CC0 Kenney Mini Dungeon 3D GLB pieces into ignored assets/tbc/dungeon.

License: CC0 1.0 Universal (Public Domain) — Kenney Game Assets All-in-1.
Usage:
    python tools/import_dungeon_kit.py "<Mini Dungeon dir>" assets
"""

import hashlib
import os
from pathlib import Path
import shutil
import struct
import sys

FILES = [
    "floor.glb",
    "floor-detail.glb",
    "wall.glb",
    "column.glb",
    "gate.glb",
    "chest.glb",
    "barrel.glb",
    "weapon-sword.glb",
]


def verify_glb(path: Path) -> None:
    data = path.read_bytes()
    if len(data) < 20:
        raise ValueError(f"truncated GLB: {path}")
    magic, version, length, size, kind = struct.unpack_from("<4sIII4s", data)
    if magic != b"glTF" or version != 2 or length != len(data) or kind != b"JSON" or size > length - 20:
        raise ValueError(f"invalid GLB header: {path}")


def copy_idempotent(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.exists():
        if hashlib.sha256(src.read_bytes()).digest() != hashlib.sha256(dst.read_bytes()).digest():
            raise FileExistsError(f"refusing to overwrite different file: {dst}")
        return
    shutil.copyfile(src, dst)


def main(source_dir: Path, asset_root: Path) -> None:
    glb_dir = source_dir / "Models" / "GLB format"
    if not glb_dir.is_dir():
        raise FileNotFoundError(f"expected GLB format directory under {source_dir}")
    dest_dir = asset_root / "tbc" / "dungeon"
    for name in FILES:
        src = glb_dir / name
        if not src.is_file():
            raise FileNotFoundError(f"missing source GLB: {src}")
        verify_glb(src)
    for name in FILES:
        copy_idempotent(glb_dir / name, dest_dir / name)
    textures_dir = glb_dir / "Textures"
    if textures_dir.is_dir():
        for tex in sorted(textures_dir.iterdir()):
            if tex.is_file():
                copy_idempotent(tex, dest_dir / "Textures" / tex.name)
    license_src = source_dir / "License.txt"
    if license_src.is_file():
        copy_idempotent(license_src, dest_dir / "LICENSE.txt")
    print(f"Verified {len(FILES)} CC0 dungeon GLBs and textures in {dest_dir}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: python tools/import_dungeon_kit.py <Mini Dungeon dir> <asset-root>")
    main(Path(sys.argv[1]), Path(sys.argv[2]))
