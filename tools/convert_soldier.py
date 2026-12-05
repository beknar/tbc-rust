"""Convert the inventoried source soldier with Blender, without overwriting assets."""

import hashlib
import json
import os
from pathlib import Path
import struct
import sys
import tempfile


INPUTS = {
    "dystopia_soldier02/SK_Dystopia_Soldier_02.fbx": "bf01797579d5bfb123f0454345867e71017457c11a4b10ab00572fff2e4d7537",
    "dystopia_soldier02_src/Textures/Body/Dystopia_Soldier_02_Body_Albedo.tga": "22e0ce6f10a487850d4025df09168df5e4c154bdebd307a6bfd3d266f5e12d61",
    "dystopia_soldier02_src/Textures/Details/Dystopia_Soldier_02_Details_Albedo.tga": "96e0cd52d168e400363c3d38d7647f4297a811ebee7aafea886319f9c24f6138",
    "dystopia_soldier02_src/Textures/Weapons/FireGun_Albedo.tga": "c7419a45ac19a8f2b02507588260dba62f940ee68d8dedb044644dd3159f31c4",
}


def verify_inputs(root):
    for relative, expected in INPUTS.items():
        path = root / relative
        actual = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual != expected:
            raise ValueError(f"source does not match inventoried SHA-256: {path}")


def verify_glb(path):
    data = path.read_bytes()
    if len(data) < 20:
        raise ValueError("truncated GLB")
    magic, version, length, size, kind = struct.unpack_from("<4sIII4s", data)
    if magic != b"glTF" or version != 2 or length != len(data) or kind != b"JSON" or size > length - 20:
        raise ValueError("invalid GLB header")
    doc = json.loads(data[20 : 20 + size])
    animations = doc.get("animations", [])
    if not doc.get("meshes") or not doc.get("skins") or len(animations) != 39:
        raise ValueError("GLB is missing soldier meshes, skin, or animations")
    if any(not a.get("channels") for a in animations):
        raise ValueError("GLB has an empty animation")
    if len(doc.get("images", [])) != 3 or any("bufferView" not in image for image in doc["images"]):
        raise ValueError("GLB is missing embedded albedo textures")
    if any("uri" in entry for entry in doc.get("buffers", [])):
        raise ValueError("GLB references an external buffer")


def publish(temp, destination):
    try:
        os.link(temp, destination)
    except FileExistsError:
        if hashlib.sha256(temp.read_bytes()).digest() != hashlib.sha256(destination.read_bytes()).digest():
            raise FileExistsError(f"refusing to overwrite {destination}")


def main(source, asset_root):
    import bpy

    verify_inputs(source)
    dest = asset_root / "tbc" / "dystopia-soldier-02.glb"
    dest.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(source / "dystopia_soldier02/SK_Dystopia_Soldier_02.fbx"))
    if len(bpy.data.actions) != 39:
        raise ValueError("source FBX does not contain the expected 39 actions")

    textures = {
        "M_Soldier_Body": "dystopia_soldier02_src/Textures/Body/Dystopia_Soldier_02_Body_Albedo.tga",
        "M_Soldier_Details": "dystopia_soldier02_src/Textures/Details/Dystopia_Soldier_02_Details_Albedo.tga",
        "M_Soldier_FireGun": "dystopia_soldier02_src/Textures/Weapons/FireGun_Albedo.tga",
    }
    for name, relative in textures.items():
        material = bpy.data.materials[name]
        material.use_nodes = True
        shader = material.node_tree.nodes.get("Principled BSDF")
        image = material.node_tree.nodes.new("ShaderNodeTexImage")
        image.image = bpy.data.images.load(str(source / relative))
        material.node_tree.links.new(image.outputs["Color"], shader.inputs["Base Color"])

    with tempfile.TemporaryDirectory(prefix=".soldier-import-", dir=dest.parent) as tmp:
        output = Path(tmp) / "soldier.glb"
        result = bpy.ops.export_scene.gltf(
            filepath=str(output),
            export_format="GLB",
            export_animations=True,
            export_animation_mode="ACTIONS",
            export_force_sampling=True,
            export_yup=True,
        )
        if "FINISHED" not in result:
            raise RuntimeError(f"glTF export failed: {result}")
        verify_glb(output)
        publish(output, dest)
    print(f"Verified soldier GLB: {dest}")


if __name__ == "__main__":
    if "--" not in sys.argv or len(sys.argv[sys.argv.index("--") + 1 :]) != 2:
        raise SystemExit("usage: blender -b --python-exit-code 1 --python tools/convert_soldier.py -- <SourceArt> <asset-root>")
    source, asset_root = sys.argv[sys.argv.index("--") + 1 :]
    main(Path(source), Path(asset_root))
