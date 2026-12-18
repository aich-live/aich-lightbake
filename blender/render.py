# Bake diffuse transport for independent emitters and optionally render reference cameras.
# The atlas stays in glTF row order throughout the encoder handoff.
import json
import math
import sys
import time
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).parent))
from smooth import filter_image, kernel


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
    nodes.active = nodes.new("ShaderNodeTexImage")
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


def atlas(mesh, parts, folder, size):
    mesh.uv_layers.new(name="Atlas")
    order = np.array([loop.vertex_index for loop in mesh.loops])
    if parts[0]["uv"] is None:
        # Margin is a percentage. Reserve up to three pixels around each chart.
        margin = min(1.0, 300 / size)
        bpy.ops.uv.lightmap_pack(PREF_CONTEXT="ALL_FACES", PREF_NEW_UVLAYER=False, PREF_MARGIN_DIV=margin)
        flat = np.empty(len(order) * 2, np.float32)
        mesh.uv_layers.active.data.foreach_get("uv", flat)
        uv = flat.reshape(-1, 2)[np.argsort(order)].clip(0, 1)
        uv.tofile(folder / "uv.bin")
    else:
        uv = np.concatenate([part["uv"] for part in parts]).astype(np.float32)
    if not ((uv >= 0) & (uv <= 1)).all():
        raise ValueError("Atlas coordinates must lie in the unit square")
    mesh.uv_layers.active.data.foreach_set("uv", uv[order].flatten())
    mesh.update()
    return uv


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


def bake(scene, obj, size, weights, path):
    image = bpy.data.images.new("Pass", size, size, float_buffer=True)
    for mat in obj.data.materials:
        mat.node_tree.nodes.active.image = image
    scene.render.bake.use_pass_color = False
    scene.render.bake.use_pass_direct = True
    scene.render.bake.use_pass_indirect = True
    scene.render.bake.margin = 0
    bpy.ops.object.bake(type="DIFFUSE")
    filter_image(image, size, *weights)
    pixels = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(pixels)
    half = pixels.reshape(-1, 4)[:, :3].clip(0, 65504).astype(np.float16)
    error = np.abs(half.astype(np.float32) - pixels.reshape(-1, 4)[:, :3])
    print("Half max absolute error", float(error.max()))
    rgb = half.astype(np.float32)
    exponent = np.frexp(rgb.max(axis=1))[1]
    rgbe = np.zeros((len(rgb), 4), np.uint8)
    rgbe[:, :3] = np.ldexp(rgb, 8 - exponent[:, None])
    rgbe[:, 3] = np.where(rgb.any(axis=1), exponent + 128, 0)
    header = f"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {size} +X {size}\n"
    path.write_bytes(header.encode() + rgbe.tobytes())
    bpy.data.images.remove(image)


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
    size = job["size"]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = job["threads"]
    scene.cycles.seed = 0
    scene.cycles.samples = job["samples"]
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    scene.world = bpy.data.worlds.new("Environment")
    if scene.world.node_tree is None:
        scene.world.use_nodes = True
    start = time.monotonic()
    obj = geometry(parts, scene)
    uv = atlas(obj.data, parts, folder, size)
    weights = kernel(obj, uv, size)
    for index, group in enumerate(job["groups"]):
        illuminate(scene, [group])
        bake(scene, obj, size, weights, folder / f"{index}.hdr")
    report = dict(blender=bpy.app.version_string, size=size, samples=scene.cycles.samples,
                  referenceSamples=max(32, scene.cycles.samples),
                  seed=scene.cycles.seed, threads=scene.render.threads,
                  bakeSeconds=round(time.monotonic() - start, 2))
    (folder / "bake.json").write_text(json.dumps(report))
    print(json.dumps(report), flush=True)
    if job.get("views"):
        reference(scene, job["groups"], job["views"], folder)


main()
