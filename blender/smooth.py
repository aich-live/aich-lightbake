# Reconstruct surface samples at pixel centers in UV space.
# Bound the neighborhood per sample even for very dense atlases.
from math import exp

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree


def samples(mesh, uv, size):
    points = np.array([v.co[:] for v in mesh.vertices])
    xyz = np.zeros((size, size, 3))
    normal = np.zeros_like(xyz)
    for face, triangle, vertices in zip(mesh.polygons, uv.reshape(-1, 3, 2), points.reshape(-1, 3, 3)):
        a, b, c = triangle * size
        axes = np.stack([b - a, c - a])
        if abs(np.linalg.det(axes)) < 1e-10:
            continue
        left, bottom = np.floor(triangle.min(0) * size).astype(int)
        right, top = np.ceil(triangle.max(0) * size).astype(int)
        row, col = np.mgrid[bottom:top, left:right]
        coords = (np.stack([col, row], axis=-1) + .5 - a) @ np.linalg.inv(axes)
        mask = (coords.min(2) >= -1e-7) & (coords.sum(2) <= 1.0000001)
        index = row[mask], col[mask]
        xyz[index] = vertices[0] + coords[mask] @ (vertices[1:] - vertices[0])
        normal[index] = face.normal[:]
    index = np.nonzero(np.any(normal, axis=2))
    return index, list(map(Vector, xyz[index])), list(map(Vector, normal[index]))


def crosses_boundary(bvh, start, delta, distance):
    direction = delta.normalized()
    hit, side, _, _ = bvh.ray_cast(start, direction, distance)
    if hit is None:
        return False, False
    # Leaving a solid through a back face identifies the buried side.
    # Require the same boundary from the donor to exclude thin barriers.
    if side.dot(direction) > 0:
        reverse = bvh.ray_cast(start + delta, -direction, distance)[0]
        return True, reverse is not None and (reverse - hit).length < 1e-5
    return True, False


def candidates(tree, point, donors, factors, i):
    # Crowded corners can fill the first search with perpendicular faces.
    count = len(donors)
    yield from tree.find_n(point, min(count, 16))
    if count > 16 and donors[i] == i and np.count_nonzero(factors[i]) < 5:
        yield from tree.find_n(point, min(count, 64))[16:]


def kernel(obj, uv, size):
    index, points, normals = samples(obj.data, uv, size)
    count = len(points)
    if not count:
        raise ValueError("Empty atlas")
    tree = KDTree(count)
    for i, point in enumerate(points):
        tree.insert(point, i)
    tree.balance()
    bvh = BVHTree.FromObject(obj, bpy_graph())
    ids = np.zeros((count, 16), np.int32)
    factors = np.zeros_like(ids, dtype=np.float32)
    donors = np.arange(count)
    reach = np.zeros(count)
    for i, point in enumerate(points):
        normal = normals[i]
        start = point + .005 * normal
        for k, (_, j, distance) in enumerate(candidates(tree, point, donors, factors, i)):
            if distance > .24 or (k >= 16 and donors[i] != i):
                break
            delta = points[j] - point
            if normals[j].dot(normal) < .999 or abs(delta.dot(normal)) > .001:
                continue
            if distance > 1e-6:
                blocked, buried = crosses_boundary(bvh, start, delta, distance)
                if buried and donors[i] == i:
                    donors[i] = j
                if blocked:
                    continue
            if k >= 16:
                continue
            reach[i] = max(reach[i], distance)
            ids[i, k] = j
            factors[i, k] = exp(-distance ** 2 / .02)
    factors /= factors.sum(axis=1, keepdims=True)
    area = sum(face.area for face in obj.data.polygons)
    print("Covered texels, RMS texels/m, median reach (m), median effective taps",
          count, np.sqrt(count / area), np.median(reach), np.median(1 / (factors ** 2).sum(1)))
    buried = np.flatnonzero(donors != np.arange(count))
    print("Extended boundary samples", len(buried))
    return index, ids, factors, buried, donors[buried]


def bpy_graph():
    import bpy
    return bpy.context.evaluated_depsgraph_get()


def filter_image(image, size, index, ids, factors, buried, donors):
    rgba = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(rgba)
    pixels = rgba.reshape(size, size, 4)
    values = pixels[index]
    total = np.zeros_like(values)
    for neighbors, weights in zip(ids.T, factors.T):
        total += values[neighbors] * weights[:, None]
    total[buried] = total[donors]
    pixels[index] = total
    mask = np.zeros((size, size), bool)
    mask[index] = True
    for _ in range(4):
        old = mask.copy()
        for axis in (0, 1):
            for step in (-1, 1):
                take = np.roll(old, step, axis) & ~mask
                if axis == 0:
                    take[min(0, step)] = False
                else:
                    take[:, min(0, step)] = False
                pixels[take] = np.roll(pixels, step, axis)[take]
                mask |= take
    image.pixels.foreach_set(rgba)
