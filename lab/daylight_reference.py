"""Run in Blender with a copy of aich's tools/light/blender in ref_input.
Keep raw linear samples for the same pre-filter comparison as direct sky.
"""
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path.cwd() / "ref_input"))
import bake

source, output, seed = bake.lab.arguments()
source = Path(source)
lighting = bake.lab.read_json(source / "bake-lighting.json")
objects, _ = bake.load_scene(source / "scene.glb", lighting["albedo"], probes=True)
targets = [objects[key] for key in ("baked", "probes") if key in objects]
for obj in targets:
    obj.data.uv_layers.active = obj.data.uv_layers["lm"]
scene = bpy.context.scene
bake.lab.cycles(scene, 2048)
scene.cycles.device = "CPU"
scene.cycles.seed = int(seed)
print("total/diffuse/glossy", scene.cycles.max_bounces, scene.cycles.diffuse_bounces,
      scene.cycles.glossy_bounces, flush=True)
nodes = bake.target_nodes(targets)
sun = np.array([0.35, 1.6, 1.0])
suns = [{"id": "sun-default", "direction": (sun / np.linalg.norm(sun)).tolist()}]
raw = bake.bake_skies(scene, targets, nodes, 1024)
raw.update(bake.bake_suns(scene, targets, nodes, 1024, suns))
for name, (pixels, record) in raw.items():
    with (Path(output) / (name + ".f16")).open("xb") as stream:
        pixels.astype("<f2").tofile(stream)
    print(name, record, flush=True)
