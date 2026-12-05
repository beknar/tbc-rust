"""Import the inventoried source game's prepared audio without overwriting files."""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import tempfile


INVENTORY = Path(__file__).resolve().parents[1] / "docs" / "source-audio-sha256.json"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def import_audio(source, destination, inventory):
    if "sounds.json" not in inventory or "audio/index.json" not in inventory:
        raise ValueError("audio inventory is missing metadata")
    entries = []
    names = set()
    for relative, expected in inventory.items():
        path = PurePosixPath(relative)
        if (
            path.is_absolute()
            or ".." in path.parts
            or "\\" in relative
            or len(path.parts) not in (1, 2)
            or (len(path.parts) == 1 and relative != "sounds.json")
            or (len(path.parts) == 2 and path.parts[0] != "audio")
            or (relative != "sounds.json" and relative != "audio/index.json" and
                not re.fullmatch(r"audio/[A-Za-z0-9_]+\.wav", relative))
            or not isinstance(expected, str)
            or not re.fullmatch(r"[0-9a-f]{64}", expected)
            or path.name.casefold() in names
        ):
            raise ValueError(f"invalid inventory entry: {relative}")
        names.add(path.name.casefold())
        entries.append((source.joinpath(*path.parts), destination / path.name, expected))

    if len(entries) < 3:
        raise ValueError("audio inventory has no WAV files")
    for src, dst, expected in entries:
        if digest(src) != expected:
            raise ValueError(f"source SHA-256 mismatch: {src}")
        if dst.exists() and digest(dst) != expected:
            raise FileExistsError(f"refusing to overwrite {dst}")

    destination.mkdir(parents=True, exist_ok=True)
    for src, dst, expected in entries:
        if dst.exists():
            if digest(dst) != expected:
                raise FileExistsError(f"refusing to overwrite {dst}")
            continue
        with tempfile.TemporaryDirectory(prefix=".audio-import-", dir=destination) as tmp:
            temporary = Path(tmp) / "copy"
            with src.open("rb") as input_file, temporary.open("wb") as output_file:
                shutil.copyfileobj(input_file, output_file)
            if digest(temporary) != expected:
                raise ValueError(f"source changed during copy: {src}")
            try:
                os.link(temporary, dst)
            except FileExistsError:
                if digest(dst) != expected:
                    raise FileExistsError(f"refusing to overwrite {dst}") from None
    return len(entries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="source random_dungeon_combat directory")
    parser.add_argument("destination", type=Path, help="local audio destination directory")
    parser.add_argument(
        "--confirm-licenses",
        action="store_true",
        required=True,
        help="confirm applicable licenses and workstation conditions permit this import",
    )
    args = parser.parse_args()
    with INVENTORY.open(encoding="utf-8") as file:
        inventory = json.load(file)
    count = import_audio(args.source, args.destination, inventory)
    print(f"Verified {count - 2} audio files and two metadata files in {args.destination}")


if __name__ == "__main__":
    main()
