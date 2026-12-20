"""Write the two direct-sky comparison profiles into a copy of a native job.
Usage: python3 lab/sky_profile.py original/job.json > candidate/job.json
"""
import json
import math
import sys
from pathlib import Path


def environment(row):
    y = math.sin((row - 31.5) * math.pi / 64)
    if y < 0:
        return 0.32, 0.0
    s = y * y * (3 - 2 * y)
    return 0.85 * (1 - s), 0.85 * s


def profile(channel):
    # Each latitude has constant radiance across all 128 columns. Interpolate
    # in altitude first, then tabulate densely for piecewise linear lookup in Y.
    rows = [environment(i)[channel] for i in range(64)]
    table = []
    for i in range(63 * 32):
        row, sub = divmod(i, 32)
        altitude = (i / 32 - 31.5) * math.pi / 64
        value = rows[row] + (rows[row + 1] - rows[row]) * sub / 32
        table.append([math.sin(altitude), value])
    table.append([math.sin(31.5 * math.pi / 64), rows[-1]])
    return table


if __name__ == "__main__":
    job = json.loads(Path(sys.argv[1]).read_text())
    if [g["kind"] for g in job["groups"]] != ["sky", "sky"]:
        raise ValueError("Expected the comparison's horizon and zenith groups")
    for index, group in enumerate(job["groups"]):
        group["profile"] = profile(index)
    print(json.dumps(job))
