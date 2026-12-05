import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location(
    "import_audio", Path(__file__).resolve().parents[1] / "import_audio.py"
)
importer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(importer)


class AudioImportTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.source = self.root / "source"
        self.destination = self.root / "destination"
        (self.source / "audio").mkdir(parents=True)
        self.contents = {"sounds.json": b"manifest", "audio/index.json": b"index", "audio/clip.wav": b"sound"}
        self.inventory = {}
        for name, contents in self.contents.items():
            (self.source / name).write_bytes(contents)
            self.inventory[name] = hashlib.sha256(contents).hexdigest()

    def test_import_and_repeat(self):
        self.assertEqual(importer.import_audio(self.source, self.destination, self.inventory), 3)
        self.assertEqual(importer.import_audio(self.source, self.destination, self.inventory), 3)
        for name, contents in self.contents.items():
            self.assertEqual((self.destination / Path(name).name).read_bytes(), contents)

    def test_preflight_rejects_modified_source_without_copying(self):
        (self.source / "audio" / "clip.wav").write_bytes(b"modified")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            importer.import_audio(self.source, self.destination, self.inventory)
        self.assertFalse(self.destination.exists())

    def test_preflight_preserves_conflicting_destination(self):
        self.destination.mkdir()
        target = self.destination / "clip.wav"
        target.write_bytes(b"existing")
        with self.assertRaisesRegex(FileExistsError, "refusing to overwrite"):
            importer.import_audio(self.source, self.destination, self.inventory)
        self.assertEqual(target.read_bytes(), b"existing")
        self.assertEqual(list(self.destination.iterdir()), [target])

    def test_conflict_after_preflight_is_not_silently_accepted(self):
        copy = importer.shutil.copyfileobj

        def copy_with_conflict(source, target):
            (self.destination / "clip.wav").write_bytes(b"concurrent")
            copy(source, target)

        with patch.object(importer.shutil, "copyfileobj", side_effect=copy_with_conflict):
            with self.assertRaisesRegex(FileExistsError, "refusing to overwrite"):
                importer.import_audio(self.source, self.destination, self.inventory)
        self.assertEqual((self.destination / "clip.wav").read_bytes(), b"concurrent")

    def test_rejects_unsafe_or_colliding_names(self):
        for name in ("audio/../../outside.wav", r"audio\outside.wav", "audio/SOUNDS.json"):
            with self.subTest(name=name):
                inventory = dict(self.inventory, **{name: "a" * 64})
                with self.assertRaisesRegex(ValueError, "invalid inventory"):
                    importer.import_audio(self.source, self.destination, inventory)

    def test_requires_index_and_audio(self):
        for inventory in ({}, {"sounds.json": "a" * 64, "audio/index.json": "b" * 64}):
            with self.subTest(inventory=inventory):
                with self.assertRaises(ValueError):
                    importer.import_audio(self.source, self.destination, inventory)


if __name__ == "__main__":
    unittest.main()
