"""Run the native daylight comparison on the original split direct-sky passes.
Arguments are the experiment root, a fresh output directory and the native executable.
"""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys

import numpy as np

GROUPS = ("sky-horizon", "sky-zenith", "sun-default")
TEMPLATES = ("backyard-cottage", "brick-family-house-with-garage")


def read_glb(path):
    data = path.read_bytes()
    end = 20 + struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:end]), data[end:]


def material(record, overrides):
    factor = record.get("pbrMetallicRoughness", {}).get("baseColorFactor", [0.8] * 3)
    if "class" not in record.get("extras", {}):
        factor = overrides.get(record.get("name"), factor)
    return {"pbrMetallicRoughness": {"baseColorFactor": [*factor[:3], 1], "metallicFactor": 0}}


def restore(source, prepared, output):
    # Each placement became one mesh, with receiver and blocker subsets
    # consecutive in the original primitive order. Consume their index counts.
    doc, blob = read_glb(prepared)
    original, _ = read_glb(source / "scene.glb")
    overrides = json.loads((source / "bake-lighting.json").read_text())["albedo"]
    doc["materials"] = [material(m, overrides) for m in original["materials"]]
    placements = (original["meshes"][node["mesh"]] for node in original["nodes"]
                  if "mesh" in node and not node["extras"].get("aich", {}).get("probe")
                  for _ in node["extras"].get("furnishingInstances", [None]))
    for mesh, src in zip(doc["meshes"], placements, strict=True):
        parts = iter(mesh["primitives"])
        for prim in src["primitives"]:
            remaining = original["accessors"][prim["indices"]]["count"]
            while remaining > 0:
                part = next(parts)
                if part["attributes"]["POSITION"] != prim["attributes"]["POSITION"]:
                    raise ValueError("Unexpected split order")
                part["material"] = prim["material"]
                remaining -= doc["accessors"][part["indices"]]["count"]
            if remaining:
                raise ValueError("Unexpected split index count")
        if next(parts, None) is not None:
            raise ValueError("Unmatched split primitive")
    data = json.dumps(doc).encode()
    data += b" " * (-len(data) % 4)
    header = struct.pack("<4sIII4s", b"glTF", 2, 20 + len(data) + len(blob), len(data), b"JSON")
    output.write_bytes(header + data + blob)


def render(binary, folder, job, threads):
    job["threads"] = threads
    (folder / "job.json").write_text(json.dumps(job))
    subprocess.run([binary, folder], check=True)
    return [hashlib.sha256((folder / f"{i}.hdr").read_bytes()).hexdigest() for i in range(len(GROUPS))]


def merge(folder, owner, index):
    # Same RGBE decoding and last-owner selection as the direct-sky merge.
    dest = np.zeros((len(owner), 4), "<f2")
    for n in range(owner.max() + 1):
        path = folder / f"pass-{n:03d}" / f"{index}.hdr"
        hdr = np.fromfile(path, np.uint8)[-4194304:].reshape(-1, 4)
        take = np.maximum(owner, 0) == n
        dest[take, :3] = np.ldexp(hdr[take, :3].astype(float), hdr[take, 3, None].astype(int) - 136)
    dest[:, 3] = 1
    dest.tofile(folder / (GROUPS[index] + ".f16"))


def compare(work, folder, owner):
    sys.path.insert(0, str(work / "lightbake-prep"))
    from compare import brightness

    reference = work / "daylight" / folder.name
    passed = 0
    for name in GROUPS:
        filename = name + ".f16"
        ref = brightness(reference / "0" / filename)
        mask = (owner >= 0) & (ref > 0)

        def errors(path):
            candidate = brightness(path / filename)
            return np.percentile(abs(candidate[mask] - ref[mask]) / ref[mask], [50, 90]) * 100

        bar = errors(reference / "1")
        native = errors(folder)
        passed += int(native[0] <= bar[0])
        print(folder.name, name, mask.sum(), "seed1", bar, "native", native, flush=True)
    return passed


def run(work, folder, binary):
    original = work / "footprint-6173" / "final" / folder.name
    owner = np.load(original / "owner.npy").ravel()
    for n in range(owner.max() + 1):
        base = original / f"pass-{n:03d}"
        out = folder / base.name
        out.mkdir(parents=True)
        restore(work / "inputs" / folder.name, base / "input.glb", out / "input.glb")
        job = json.loads((base / "job.json").read_text())
        job["maxBounces"] = 4
        job["groups"].append(dict(kind="sun", direction=[0.35, 1.6, 1], indirectOnly=True))
        hashes = render(binary, out, job, 2)
        print(folder.name, n, hashes, flush=True)
        if hashes != render(binary, out, job, 1):
            raise RuntimeError("Thread-dependent HDR")
    for i in range(len(GROUPS)):
        merge(folder, owner, i)
    return compare(work, folder, owner)


if __name__ == "__main__":
    root, output, executable = map(Path, sys.argv[1:])
    total = sum(run(root, output / slug, executable) for slug in TEMPLATES)
    print("Passed", total, "of 6")
    sys.exit(int(total != 6))
