#!/usr/bin/env python3
"""Compare original 0239 scanlines with the Rust polygon rasterizer."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location(
    "projectile", ROOT / "tools/oracle-adapter/check_projectile_raster.py"
)
projectile = importlib.util.module_from_spec(spec)
spec.loader.exec_module(projectile)
probe = projectile.p
image = projectile.fp.default_image().read_bytes()
header = struct.unpack_from("<H", image, 8)[0] * 16
for start, end in ((0x0239, 0x0671), (0x0714, 0x073E), (0xB582, 0xB630)):
    if image[header + start : header + end] != probe.initial_image[start:end]:
        raise RuntimeError(f"unexpected relocation in {start:04x}..{end:04x}")


def native(points):
    projectile.en.init(probe)
    probe.put_i16(0xB1F2, 0x7000)
    probe.spans, probe.marker_colors, probe.expected_color = [], [], 12
    polygon = bytearray(32)
    struct.pack_into("<hh", polygon, 4, len(points), 12)
    for index, (x, y) in enumerate(points):
        struct.pack_into("<h", polygon, 12 + 2 * index, x)
        struct.pack_into("<h", polygon, 22 + 2 * index, y)
    probe.uc.mem_write(0x70100, bytes(polygon))
    probe.call(0x0239, [0x0100, 0x7000])
    return probe.spans.copy()


def hull(points):
    def cross(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    points = sorted(set(points))
    if len(points) < 3:
        return []
    halves = []
    for seq in (points, reversed(points)):
        side = []
        for point in seq:
            while len(side) >= 2 and cross(side[-2], side[-1], point) <= 0:
                side.pop()
            side.append(point)
        halves.extend(side[:-1])
    return halves


def cases():
    fixed = [
        [(0, 0), (4, 0), (0, 4)],
        [(-4, -4), (4, -4), (4, 4), (-4, 4)],
        [(-320, -175), (319, -175), (0, 174)],
        [(-400, -300), (400, -300), (400, 300), (-400, 300)],
        [(-10, -200), (0, -175), (10, -200)],
        [(0, 0), (1, 0), (2, 0)],
        [(321, 0), (322, 20), (321, 40)],
        [(-32768, -32768), (32767, -32768), (32767, 32767), (-32768, 32767)],
        [(-32768, -32768), (32767, 0), (-32768, 32767)],
        [(32767, -32768), (-32768, -174), (32767, 32767)],
    ]
    rows = []
    for polygon in fixed:
        for k in range(len(polygon)):
            rows.append(polygon[k:] + polygon[:k])
            rows.append(list(reversed(rows[-1])))
    rng = random.Random(206)
    while len(rows) < 1500:
        center_x = rng.randint(-500, 500)
        center_y = rng.randint(-300, 300)
        polygon = hull([(center_x + rng.randint(-250, 250), center_y + rng.randint(-160, 160))
                        for _ in range(rng.randint(3, 8))])
        if not 3 <= len(polygon) <= 5:
            continue
        k = rng.randrange(len(polygon))
        polygon = polygon[k:] + polygon[:k]
        if rng.randrange(2):
            polygon.reverse()
        rows.append(polygon)
    return rows


def main():
    polygons = cases()
    expected = [native(points) for points in polygons]
    payload = ''.join(' '.join(str(n) for point in points for n in point) + '\n' for points in polygons)
    run = subprocess.run([str(ROOT / 'target/debug/examples/polygon_spans_probe')],
                         input=payload, text=True, capture_output=True, check=True)
    outputs = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(outputs) != len(polygons):
        raise AssertionError('Rust probe omitted results')
    for points, want, raw in zip(polygons, expected, outputs):
        if len(raw) != 1 + 3 * raw[0]:
            raise AssertionError('invalid Rust scanline output')
        actual = [tuple(raw[i:i + 3]) for i in range(1, len(raw), 3)]
        if want != actual:
            for index, (a, b) in enumerate(zip(want, actual)):
                if a != b:
                    raise AssertionError(f'{points} row {index}: DOS={a} Rust={b}')
            raise AssertionError(f'{points}: DOS={want[:4]} Rust={actual[:4]}')
    samples = list(zip(polygons, expected))[:42] + list(zip(polygons, expected))[42::10]
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-polygon-raster-v206.txt'
    fixture.write_text('# Synthetic DOS 0239 clipped inclusive scanlines\n' + ''.join(
        ' '.join(str(n) for point in points for n in point) + '\t' + str(len(spans))
        + ''.join(' ' + ' '.join(map(str, span)) for span in spans) + '\n'
        for points, spans in samples))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'cases': len(polygons),
              'visible_cases': sum(bool(s) for s in expected),
              'scanlines': sum(len(s) for s in expected), 'mismatches': 0,
              'scope': 'Synthetic convex 3–5 vertex faces, native 0239/0714/8627 versus Rust logical spans; final VGA writes and GPU excluded.'}
    output = ROOT / 'out/verification/mission-trace/polygon-raster-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
