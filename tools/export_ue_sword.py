"""Headless UnrealEditor-Cmd script to export Warrior's SM_Sword_1 to GLB/FBX.

Usage:
    UnrealEditor-Cmd.exe E:\code\claude-ue5\claude_ue5\claude_ue5.uproject -run=pythonscript -script="E:\code\tbc-rust\tbc-rust\tools\export_ue_sword.py"
"""
import os
import unreal

ASSET_PATH = "/Game/Medieval_Weapons/Meshes/VOL2/SM_Sword_1"
OUT_DIR = r"E:\code\tbc-rust\tbc-rust\assets\tbc"
OUT_GLB = os.path.join(OUT_DIR, "warrior-sword.glb")
OUT_FBX = os.path.join(OUT_DIR, "warrior-sword.fbx")

os.makedirs(OUT_DIR, exist_ok=True)
asset = unreal.EditorAssetLibrary.load_asset(ASSET_PATH)
assert asset is not None, f"Failed to load {ASSET_PATH}"

exported = False
if hasattr(unreal, "GLTFExporter"):
    opts = unreal.GLTFExportOptions()
    sel = set()
    ok = unreal.GLTFExporter.export_to_gltf(asset, OUT_GLB, opts, sel)
    if ok and os.path.isfile(OUT_GLB):
        unreal.log(f"EXPORT_SWORD_OK GLB {OUT_GLB}")
        exported = True

if not exported:
    task = unreal.AssetExportTask()
    task.object = asset
    task.filename = OUT_FBX
    task.selected = False
    task.replace_identical = True
    task.prompt = False
    task.automated = True
    ok = unreal.Exporter.run_asset_export_task(task)
    assert ok and os.path.isfile(OUT_FBX), f"FBX export failed for {ASSET_PATH}"
    unreal.log(f"EXPORT_SWORD_OK FBX {OUT_FBX}")
