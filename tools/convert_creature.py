"""Convert Humanoids_Monsters_Pack Monster_01 (bipedal humanoid enemy) + standing melee animations to GLB via Blender.

Usage:
    blender -b --factory-startup --python-exit-code 1 --python tools/convert_creature.py -- <SourceArt> <asset-root>
"""

import hashlib
import json
import os
from pathlib import Path
import struct
import sys
import tempfile

# Standing two-legged humanoid animation clips (Set_01 shares the exact Monster_01 skeleton).
CLIPS = {
    "idle": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Idle_1.FBX",
    "walk": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Walk.FBX",
    "run": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Run.FBX",
    "attack": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Attack_1.FBX",
    "attack_2": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Attack_2.FBX",
    "hit": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Get_Hit.FBX",
    "dead": "fab_unity/Creatures_Insects_Pack/Assets/Creatures_Insects_Pack/Animations/Set_01/Creature@Dead_1.FBX",
}

MESH_REL = "fab_unity/Humanoids_Monsters_Pack/Assets/Humanoids_Monsters_Pack/Moldes/Monster_01/Mesh/Monster_01_Mesh.FBX"
ALBEDO_REL = "fab_unity/Humanoids_Monsters_Pack/Assets/Humanoids_Monsters_Pack/Moldes/Monster_01/Textures/Monster_01_Albedo.tga"
NORMAL_REL = "fab_unity/Humanoids_Monsters_Pack/Assets/Humanoids_Monsters_Pack/Moldes/Monster_01/Textures/Monster_01_Normals.tga"


def verify_glb(path: Path) -> None:
    data = path.read_bytes()
    if len(data) < 20:
        raise ValueError("truncated GLB")
    magic, version, length, size, kind = struct.unpack_from("<4sIII4s", data)
    if magic != b"glTF" or version != 2 or length != len(data) or kind != b"JSON" or size > length - 20:
        raise ValueError("invalid GLB header")
    doc = json.loads(data[20 : 20 + size])
    if not doc.get("meshes") or not doc.get("skins"):
        raise ValueError("GLB is missing humanoid monster meshes or skin")
    anim_names = set()
    for anim in doc.get("animations", []):
        name = anim.get("name")
        anim_names.add(name)
        max_t = max(
            (doc["accessors"][s["input"]].get("max", [0.0])[0] for s in anim.get("samplers", [])),
            default=0.0,
        )
        if max_t < 0.25:
            raise ValueError(f"GLB animation {name!r} is too short ({max_t:.3f}s); slot/keys not bound")
    for req in ("idle", "walk", "run", "attack"):
        if req not in anim_names:
            raise ValueError(f"GLB is missing required animation {req!r}; found {sorted(anim_names)}")
    if not doc.get("images"):
        raise ValueError("GLB is missing embedded textures")


def publish(temp: Path, destination: Path) -> None:
    try:
        os.link(temp, destination)
    except FileExistsError:
        if hashlib.sha256(temp.read_bytes()).digest() != hashlib.sha256(destination.read_bytes()).digest():
            raise FileExistsError(f"refusing to overwrite {destination}")


def strip_object_fcurves(action) -> None:
    """Keep only pose-bone fcurves so clips never overwrite the armature's 0.01 scale or upright orientation."""
    # Blender 5.x layered actions expose fcurves through layers -> strips -> channelbags,
    # while Blender 4.x exposes action.fcurves directly.
    if hasattr(action, "layers") and action.layers:
        for layer in action.layers:
            for strip in layer.strips:
                for bag in getattr(strip, "channelbags", []):
                    for fc in list(bag.fcurves):
                        if not fc.data_path.startswith("pose.bones["):
                            bag.fcurves.remove(fc)
    elif hasattr(action, "fcurves"):
        for fc in list(action.fcurves):
            if not fc.data_path.startswith("pose.bones["):
                action.fcurves.remove(fc)


def main(source: Path, asset_root: Path) -> None:
    import bpy

    mesh_path = source / MESH_REL
    albedo_path = source / ALBEDO_REL
    normal_path = source / NORMAL_REL
    for p in [mesh_path, albedo_path, normal_path] + [source / rel for rel in CLIPS.values()]:
        if not p.is_file():
            raise FileNotFoundError(f"missing source input: {p}")

    dest = asset_root / "tbc" / "dungeon-monster.glb"
    dest.parent.mkdir(parents=True, exist_ok=True)

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(mesh_path))

    armature = None
    for obj in list(bpy.data.objects):
        if obj.type == "ARMATURE":
            armature = obj
        elif obj.type == "MESH" and "stand" in obj.name.lower():
            bpy.data.objects.remove(obj, do_unlink=True)
    if armature is None:
        raise RuntimeError("No armature found in humanoid monster FBX")

    # Wire PBR albedo + normal textures on monster materials.
    albedo_img = bpy.data.images.load(str(albedo_path))
    normal_img = bpy.data.images.load(str(normal_path))
    normal_img.colorspace_settings.name = "Non-Color"
    for mat in bpy.data.materials:
        tree = mat.node_tree
        if tree is None:
            continue
        shader = tree.nodes.get("Principled BSDF")
        if shader is None:
            continue
        tex_albedo = tree.nodes.new("ShaderNodeTexImage")
        tex_albedo.image = albedo_img
        tree.links.new(tex_albedo.outputs["Color"], shader.inputs["Base Color"])

        tex_norm = tree.nodes.new("ShaderNodeTexImage")
        tex_norm.image = normal_img
        norm_map = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(tex_norm.outputs["Color"], norm_map.inputs["Color"])
        tree.links.new(norm_map.outputs["Normal"], shader.inputs["Normal"])

    for act in list(bpy.data.actions):
        bpy.data.actions.remove(act)

    for clip_name, rel in CLIPS.items():
        before_objs = set(bpy.data.objects)
        before_acts = set(bpy.data.actions)
        bpy.ops.import_scene.fbx(filepath=str(source / rel))
        new_acts = [a for a in bpy.data.actions if a not in before_acts]
        new_objs = [o for o in bpy.data.objects if o not in before_objs]
        # Pick the action bound to the imported armature (not the extra IK locator empties).
        act = None
        for obj in new_objs:
            if obj.type == "ARMATURE" and obj.animation_data and obj.animation_data.action:
                act = obj.animation_data.action
                break
        if act is None:
            raise RuntimeError(f"No armature action found in {rel}")
        for extra in new_acts:
            if extra is not act:
                bpy.data.actions.remove(extra)
        strip_object_fcurves(act)
        act.name = clip_name
        act.use_fake_user = True
        if armature.animation_data is None:
            armature.animation_data_create()
        track = armature.animation_data.nla_tracks.new()
        track.name = clip_name
        strip = track.strips.new(clip_name, int(act.frame_range[0]), act)
        if hasattr(strip, "action_slot") and hasattr(act, "slots") and len(act.slots) > 0:
            strip.action_slot = act.slots[0]
        strip.frame_end = act.frame_range[1]
        strip.action_frame_start = act.frame_range[0]
        strip.action_frame_end = act.frame_range[1]
        for obj in new_objs:
            bpy.data.objects.remove(obj, do_unlink=True)

    # Keep the armature upright at 0.01 scale (metres, ~1.95 m tall) with identity rotation.
    armature.rotation_euler = (0.0, 0.0, 0.0)
    armature.scale = (0.01, 0.01, 0.01)

    with tempfile.TemporaryDirectory(prefix=".creature-import-", dir=dest.parent) as tmp:
        output = Path(tmp) / "dungeon-monster.glb"
        result = bpy.ops.export_scene.gltf(
            filepath=str(output),
            export_format="GLB",
            export_animations=True,
            export_animation_mode="NLA_TRACKS",
            export_force_sampling=True,
            export_yup=True,
        )
        if "FINISHED" not in result:
            raise RuntimeError(f"glTF export failed: {result}")
        verify_glb(output)
        publish(output, dest)
    print(f"Verified bipedal humanoid monster GLB: {dest}")


if __name__ == "__main__":
    if "--" not in sys.argv or len(sys.argv[sys.argv.index("--") + 1 :]) != 2:
        raise SystemExit(
            "usage: blender -b --factory-startup --python-exit-code 1 --python tools/convert_creature.py -- <SourceArt> <asset-root>"
        )
    source, asset_root = sys.argv[sys.argv.index("--") + 1 :]
    main(Path(source), Path(asset_root))
