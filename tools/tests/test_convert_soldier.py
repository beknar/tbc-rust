import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location(
    "convert_soldier", Path(__file__).resolve().parents[1] / "convert_soldier.py"
)
converter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(converter)


class SoldierConversionTests(unittest.TestCase):
    def test_source_hash_mismatch_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "asset"
            path.write_bytes(b"actual")
            with patch.object(converter, "INPUTS", {"asset": hashlib.sha256(b"expected").hexdigest()}):
                with self.assertRaisesRegex(ValueError, "SHA-256"):
                    converter.verify_inputs(Path(tmp))

    def test_glb_rejects_missing_animation_and_external_images(self):
        doc = {
            "meshes": [{}],
            "skins": [{}],
            "animations": [{"channels": [{}]} for _ in range(39)],
            "images": [{"bufferView": 0} for _ in range(3)],
        }
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "sample.glb"

            def write_glb():
                body = json.dumps(doc).encode()
                path.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 20 + len(body), len(body), b"JSON") + body)

            write_glb()
            converter.verify_glb(path)
            doc["animations"].pop()
            write_glb()
            with self.assertRaisesRegex(ValueError, "animations"):
                converter.verify_glb(path)
            doc["animations"].append({"channels": [{}]})
            doc["images"][0] = {"uri": "outside.png"}
            write_glb()
            with self.assertRaisesRegex(ValueError, "embedded"):
                converter.verify_glb(path)

    def test_publish_is_idempotent_and_preserves_conflicting_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "temporary"
            dest = Path(tmp) / "dest"
            source.write_bytes(b"first")
            converter.publish(source, dest)
            converter.publish(source, dest)
            source.unlink()
            source.write_bytes(b"different")
            with self.assertRaises(FileExistsError):
                converter.publish(source, dest)
            self.assertEqual(dest.read_bytes(), b"first")


if __name__ == "__main__":
    unittest.main()
