# Measure radiance from a point one metre above a white diffuse plane.
# The camera covers a small central patch to minimize angular falloff.
import math
import tempfile
import bpy
import numpy as np

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 32
scene.cycles.use_denoising = False
scene.render.resolution_percentage = 100
scene.render.resolution_x = 16
scene.render.resolution_y = 16
scene.render.image_settings.file_format = "OPEN_EXR"
scene.render.image_settings.color_depth = "32"
bpy.ops.mesh.primitive_plane_add()
mat = bpy.data.materials.new("White")
if mat.node_tree is None:
    mat.use_nodes = True
nodes = mat.node_tree.nodes
shader = nodes.new("ShaderNodeBsdfDiffuse")
shader.inputs["Color"].default_value = (1, 1, 1, 1)
mat.node_tree.links.new(shader.outputs[0], nodes.get("Material Output").inputs[0])
bpy.context.object.data.materials.append(mat)
bpy.ops.object.light_add(type="POINT", location=(0, 0, 1))
lamp = bpy.context.object.data
lamp.energy = 24
lamp.shadow_soft_size = 0
bpy.ops.object.camera_add(location=(0, 0, 0.5))
scene.camera = bpy.context.object
scene.camera.data.type = "ORTHO"
scene.camera.data.ortho_scale = 0.01
with tempfile.TemporaryDirectory() as folder:
    scene.render.filepath = folder + "/lamp.exr"
    bpy.ops.render.render(write_still=True)
    pixels = bpy.data.images.load(scene.render.filepath).pixels
    observed = np.mean(np.array(pixels).reshape(-1, 4)[:, :3])
    expected = 24 / (4 * math.pi ** 2)
    print("Lamp radiance", observed, expected)
    assert abs(observed - expected) < 0.001
