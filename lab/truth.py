# Render linear reference cameras for the room comparison.
# Geometry is supplied in scene traversal order.
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

def axes(v):
    return Vector((v[0], -v[2], v[1]))


def surface(color):
    material = bpy.data.materials.new("Surface")
    if material.node_tree is None:
        material.use_nodes = True
    nodes = material.node_tree.nodes
    shader = nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = color
    shader.inputs["Roughness"].default_value = 1
    return material


def geometry(parts, scene):
    mesh = bpy.data.meshes.new("Receiver")
    vertices, faces, slots = [], [], []
    materials = {}
    for part in parts:
        matrix = np.reshape(part["matrix"], (4, 4))
        xyz = np.array(part["xyz"]) @ matrix[:3, :3] + matrix[3, :3]
        start = len(vertices)
        vertices.extend(axes(v) for v in xyz)
        flipped = np.linalg.det(matrix[:3, :3]) < 0
        for i in range(start, len(vertices), 3):
            faces.append((i, i+2, i+1) if flipped else (i, i+1, i+2))
        key = tuple(part["color"])
        if key not in materials:
            materials[key] = len(materials)
            mesh.materials.append(surface(key))
        slots.extend([materials[key]] * (len(xyz) // 3))
    mesh.from_pydata(vertices, [], faces)
    mesh.polygons.foreach_set("material_index", np.array(slots, np.int32))
    obj = bpy.data.objects.new("Scene", mesh)
    scene.collection.objects.link(obj)
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.context.view_layer.update()
    return obj


def illuminate(scene, groups):
    for obj in list(scene.objects):
        if obj.type == "LIGHT":
            bpy.data.objects.remove(obj, do_unlink=True)
    background = scene.world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (1, 1, 1, 1)
    background.inputs["Strength"].default_value = 0
    for group in groups:
        if group["kind"] == "sky":
            background.inputs["Strength"].default_value = 1
            continue
        sun = group["kind"] == "sun"
        for point in ([group["direction"]] if sun else group["points"]):
            data = bpy.data.lights.new(group["id"], "SUN" if sun else "POINT")
            obj = bpy.data.objects.new(group["id"], data)
            scene.collection.objects.link(obj)
            data.energy = group.get("power", 1)
            data.color = group.get("color", (1, 1, 1))
            if sun:
                obj.rotation_euler = axes(point).to_track_quat("Z", "Y").to_euler()
            else:
                obj.location = axes(point)
                data.shadow_soft_size = .06


def reference(scene, groups, views, folder):
    illuminate(scene, [g for g in groups if g["kind"] != "sun"] +
               [next(g for g in groups if g["kind"] == "sun")])
    lens = bpy.data.cameras.new("Reference")
    camera = bpy.data.objects.new("Camera", lens)
    scene.collection.objects.link(camera)
    scene.camera = camera
    lens.sensor_fit = "VERTICAL"
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    scene.cycles.samples = max(32, scene.cycles.samples)
    for i, view in enumerate(views):
        scene.render.resolution_x = view["width"]
        scene.render.resolution_y = view["height"]
        lens.angle_y = math.radians(view["fov"])
        camera.location = axes(view["eye"])
        camera.rotation_euler = (axes(view["target"]) - camera.location).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = str(folder / f"{i}.exr")
        bpy.ops.render.render(write_still=True)
        img = bpy.data.images.load(scene.render.filepath)
        raw = np.empty(len(img.pixels), np.float32)
        img.pixels.foreach_get(raw)
        raw.tofile(folder / f"{i}.f32")


def main():
    folder = Path(sys.argv[-1])
    parts = json.loads((folder / "mesh.json").read_text())
    job = json.loads((folder / "job.json").read_text())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = job["threads"]
    print("Diffuse bounce limit", scene.cycles.diffuse_bounces)
    scene.cycles.seed = 0
    scene.cycles.samples = job["samples"]
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    scene.world = bpy.data.worlds.new("Environment")
    if scene.world.node_tree is None:
        scene.world.use_nodes = True
    geometry(parts, scene)
    reference(scene, job["groups"], job["views"], folder)


main()
