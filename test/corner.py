# A horizontal receiver extends half a texel behind a vertical partition.
# Run in background mode with --python-exit-code 1.
import sys
from pathlib import Path

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "blender"))
from smooth import filter_image, kernel

bpy.ops.wm.read_factory_settings(use_empty=True)
mesh = bpy.data.meshes.new("Corner")
floor = [(-.1, 0, 0), (.7, 0, 0), (.7, .8, 0), (-.1, .8, 0)]
wall = [(0, 0, 0), (0, .8, 0), (0, .8, .8), (0, 0, .8)]
order = [0, 1, 2, 0, 2, 3]
vertices = [plane[i] for plane in (floor, wall) for i in order]
mesh.from_pydata(vertices, [], [(i, i + 1, i + 2) for i in range(0, 12, 3)])
obj = bpy.data.objects.new("Corner", mesh)
bpy.context.scene.collection.objects.link(obj)
bpy.context.view_layer.update()
size = 24
square = np.array([[0, 0], [8, 0], [8, 8], [0, 8]])[order]
uv = np.vstack([square + 2, square + [14, 2]]) / size
image = bpy.data.images.new("Transport", size, size, float_buffer=True)
rgba = np.zeros((size, size, 4), np.float32)
rgba[2:10, 3:10] = 1
rgba[2:10, 14:22] = .2
image.pixels.foreach_set(rgba.ravel())
filter_image(image, size, *kernel(obj, uv, size))
pixels = np.array(image.pixels[:]).reshape(rgba.shape)
joint = pixels[5, 2:4, 0].mean()
assert abs(joint - 1) < 1e-5, joint
assert abs(pixels[5, 14, 0] - .2) < 1e-5
print("Corner passed", joint)
