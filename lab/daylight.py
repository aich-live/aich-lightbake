"""Run the native daylight comparison on the original split direct-sky passes.
Arguments are the experiment root, a fresh output directory and the native executable.
Optionally supply a baseline executable for two-thread timing.
"""
import ast
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
from time import perf_counter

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
    start = perf_counter()
    subprocess.run([binary, folder], check=True)
    seconds = perf_counter() - start
    hashes = [hashlib.sha256((folder / f"{i}.hdr").read_bytes()).hexdigest() for i in range(len(GROUPS))]
    return hashes, seconds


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


def reference_times(log):
    times = {}
    if log.exists():
        for line in log.read_text(errors="replace").splitlines():
            name, _, record = line.partition(" ")
            if name in GROUPS and record.startswith("{"):
                times[name] = ast.literal_eval(record)["seconds"]
    return times


def compare(work, folder, owner, seconds):
    sys.path.insert(0, str(work / "lightbake-prep"))
    from compare import brightness

    reference = work / "daylight" / folder.name
    times = reference_times(reference / "0" / "log")
    passed = 0
    for name in GROUPS:
        filename = name + ".f16"
        ref = brightness(reference / "0" / filename)
        mask = (owner >= 0) & (ref > 0)

        def errors(candidate):
            return np.percentile(abs(candidate[mask] - ref[mask]) / ref[mask], [50, 90]) * 100

        bar = errors(brightness(reference / "1" / filename))
        candidate = brightness(folder / filename)
        native = errors(candidate)
        covered = owner >= 0
        ratio = candidate[covered].sum(dtype=float) / ref[covered].sum(dtype=float)
        speed = f"{times[name] / seconds:.2f}x" if name in times else "unknown"
        passed += int(native[0] <= bar[0])
        print(folder.name, name, mask.sum(), "seed1", bar, "native", native,
              "total ratio", round(ratio, 5), "Cycles / joint native", speed, flush=True)
    return passed


def run(work, folder, binary, baseline=None):
    before = after = 0.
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
        if baseline:
            before += render(baseline, out, job, 2)[1]
        hashes, seconds = render(binary, out, job, 2)
        after += seconds
        print(folder.name, n, hashes, flush=True)
        if hashes != render(binary, out, job, 1)[0]:
            raise RuntimeError("Thread-dependent HDR")
    for i in range(len(GROUPS)):
        merge(folder, owner, i)
    return compare(work, folder, owner, after), before, after


if __name__ == "__main__":
    root, output, executable, *baseline = map(Path, sys.argv[1:])
    results = {slug: run(root, output / slug, executable, *baseline) for slug in TEMPLATES}
    total = sum(row[0] for row in results.values())
    print("Passed", total, "of 6")
    for slug, (_, before, after) in results.items():
        print(slug, "native seconds (2 threads) before", round(before, 2) if baseline else "unknown",
              "after", round(after, 2))
    sys.exit(int(total != 6))
