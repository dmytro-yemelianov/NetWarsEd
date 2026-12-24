#!/usr/bin/env python3
"""Compare local Rust model decoding to the pinned DOS bytes, without retaining art."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
probe = fp.Probe(fp.default_image())
offsets = (0x5854, 0x5cfa, 0x61a0, 0x6646, 0x6aec, 0x86d0, 0x822a, 0x3c70, 0x4116,
           0x6f92, 0x8b76, 0x78de, 0x7d84)
expected = []
polygon_counts = {'polygons': 0, 'concave': 0, 'degenerate_first_three': 0, 'nonplanar': 0}

def sub(a, b):
    return tuple(x-y for x, y in zip(a, b))

def cross(a, b):
    return (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])

def dot(a, b):
    return sum(x*y for x, y in zip(a, b))

for base in offsets:
    vertices, faces = probe.i16(base + 2), probe.i16(base + 4)
    values = [vertices, faces]
    points = []
    for i in range(vertices):
        point = probe.v16(base + 6 + i * 6)
        points.append(point)
        values.extend(point)
    for i in range(faces):
        off = base + 0x126 + i * 14
        color, length = probe.i16(off), probe.i16(off + 2)
        indices = [probe.i16(off + 4 + 2*j) for j in range(length)]
        values.extend([color, length] + indices)
        if length >= 3:
            polygon_counts['polygons'] += 1
            poly = [points[index] for index in indices]
            normal = cross(sub(poly[1], poly[0]), sub(poly[2], poly[0]))
            if normal == (0, 0, 0):
                polygon_counts['degenerate_first_three'] += 1
                continue
            if any(dot(normal, sub(point, poly[0])) for point in poly[3:]):
                polygon_counts['nonplanar'] += 1
            turns = [dot(normal, cross(sub(poly[(i+1) % length], poly[i]),
                                       sub(poly[(i+2) % length], poly[(i+1) % length])))
                     for i in range(length)]
            if min(turns) < 0 < max(turns):
                polygon_counts['concave'] += 1
    expected.append(values)
result = subprocess.run([str(ROOT / 'target/debug/examples/classic_models_probe'), str(fp.default_image())],
                        text=True, capture_output=True, check=True)
actual = [list(map(int, line.split())) for line in result.stdout.splitlines()]
if actual != expected:
    raise SystemExit('Rust model decoding differs from DOS image')
report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
          'models': len(offsets), 'vertices': sum(v[0] for v in expected),
          'faces': sum(v[1] for v in expected), 'mismatches': 0,
          'polygon_geometry': polygon_counts,
          'scope': 'Model records decoded from a verified local image; no rendered-pixel or original VGA equivalence claim.'}
out = ROOT / 'out/verification/classic-models/report.json'
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report, separators=(',', ':')))
