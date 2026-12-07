"""Export the motion-kit hardware props (CPU, RAM, shield, GPU) as GLB files for the landing page.

Run headless (Blender 5.3):
  blender -b --factory-startup -P scripts/export-glb.py -- <motion-kit>/blender/hardware.py <out dir>

Each prop is exported upright, facing glTF +Z (towards a default three.js camera), with modifiers applied
and text converted to meshes. Spinning and placement happen on the page.
"""
import math
import os
import sys

import bpy

src, out = sys.argv[sys.argv.index("--") + 1 :][:2]
os.makedirs(out, exist_ok=True)

# reuse the prop builders of hardware.py without running its render loop (its last line is main())
code = open(src, encoding="utf-8").read().rsplit("\nmain()", 1)[0]
ns = {"__file__": src, "__name__": "hardware"}
exec(compile(code, src, "exec"), ns)
for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob, do_unlink=True)
TILT = ns["TILT"]
roots = [build() for build in ns["BUILD"].values()]
print("@@ roots", [r.name for r in roots])

for root in roots:
    if root.animation_data:
        root.animation_data_clear()
    root.rotation_mode = "XYZ"
    root.rotation_euler = (TILT[root.name], 0, 0)
    bpy.context.view_layer.update()

    # text objects -> meshes, so the exporter keeps the labels
    for ob in list(root.children_recursive):
        if ob.type == "FONT" and not ob.hide_render:
            bpy.ops.object.select_all(action="DESELECT")
            ob.hide_set(False)
            ob.select_set(True)
            bpy.context.view_layer.objects.active = ob
            bpy.ops.object.convert(target="MESH")

    bpy.ops.object.select_all(action="DESELECT")
    keep = [root] + [ob for ob in root.children_recursive if not ob.hide_render and not ob.name.endswith("_cut")]
    for ob in keep:
        ob.hide_set(False)
        ob.select_set(True)
    path = os.path.join(out, f"{root.name}.glb")
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_apply=True,
        export_yup=True,
        export_animations=False,
        export_cameras=False,
        export_lights=False,
    )
    print(f"@@ {root.name} -> {path} ({os.path.getsize(path) // 1024} KB, {len(keep)} objects)")
