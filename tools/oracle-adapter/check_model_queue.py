#!/usr/bin/env python3
"""Compare DOS and Rust queues for locally supplied original whole models.

The script outputs counts and hashes only: model vertices and faces remain local.
The original VGA rasterizer is not called.
"""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x073e, 0x0f8a), (0x8e8a, 0x8eca), (0x919f, 0x9290)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
OFFSETS = (0x5854, 0x5cfa, 0x61a0, 0x6646, 0x6aec, 0x86d0, 0x822a, 0x3c70,
           0x4116, 0x6f92, 0x8b76, 0x78de, 0x7d84)
SYNTHETIC_VERTICES = ((-100, -100, 0), (100, -100, 0), (100, 100, 0), (-100, 100, 0), (0, 0, 180))
SYNTHETIC_FACES = ((4, (0, 1, 2, 3)), (5, (2, 1, 0)), (6, (0, 4, 1)), (7, (1, 4, 2)),
                   (8, (2, 4, 3)), (9, (3, 4, 0)), (10, (0, 4)))


def native(words, wireframe=False):
    p.reset()
    p.uc.mem_write(fp.BASE + 0x8766, b'\xc3')
    p.put_v64(0x22d2, words[:3])
    for offset, index in ((0x22ba, 3), (0x22c0, 6), (0x22c6, 9)):
        p.put_v16(offset, words[index:index+3])
    p.put_i16(0x22aa, int(wireframe))
    p.put_i16(0x22ac, 0)
    p.put_i16(0xb1de, 0)
    p.put_i16(0xb1f4, 0x100)
    p.put_i16(0xb1f6, 0x7000)
    p.write(0xb238, b'\0' * 4)
    synthetic = 0xd800
    p.put_i16(synthetic + 2, len(SYNTHETIC_VERTICES))
    p.put_i16(synthetic + 4, len(SYNTHETIC_FACES))
    for i, vertex in enumerate(SYNTHETIC_VERTICES):
        p.put_v16(synthetic + 6 + i*6, list(vertex))
    for i, (color, indices) in enumerate(SYNTHETIC_FACES):
        face = synthetic + 0x126 + i*14
        p.put_i16(face, color)
        p.put_i16(face + 2, len(indices))
        for j, index in enumerate(indices):
            p.put_i16(face + 4 + j*2, index)
    for i in range(words[12]):
        at = 13 + i * 14
        kind, pos, basis, exponent = words[at], words[at+1:at+4], words[at+4:at+13], words[at+13]
        if kind == len(OFFSETS) + 1:
            p.put_i16(0xc912, exponent)  # This field carries projectile TTL.
            p.put_v64(0xc914, pos)
            p.call(0x118a, [0xc912])
            continue
        entity, model = 0xc388, OFFSETS[kind] if kind < len(OFFSETS) else synthetic
        p.put_i16(model, exponent)
        p.put_v64(entity + 2, pos)
        for off, idx in ((0x40, 0), (0x46, 3), (0x4c, 6)):
            p.put_v16(entity + off, basis[idx:idx+3])
        p.write(entity + 0x58, struct.pack('<H', model))
        p.call(0x082c, [entity, 0])
    current_off, current_seg = struct.unpack('<HH', p.read(0xb238, 4))
    faces, seen = [], set()
    while current_off or current_seg:
        if current_seg != 0x7000 or current_off in seen or not 0x100 <= current_off < 0xf000:
            raise AssertionError(f'unexpected queue node {current_seg:04x}:{current_off:04x}')
        seen.add(current_off)
        raw = bytes(p.uc.mem_read((current_seg << 4) + current_off, 32))
        next_off, next_seg, length, color, depth = struct.unpack_from('<HHhhi', raw)
        if not 0 <= length <= 5 or not 0 <= color <= 15:
            raise AssertionError('unexpected model primitive')
        xs = struct.unpack_from('<5h', raw, 12)
        ys = struct.unpack_from('<5h', raw, 22)
        if length < 2:
            faces.append([depth, color, length, xs[0], ys[0], xs[1], ys[1] if length else 0])
        else:
            faces.append([depth, color, length] + [n for i in range(length) for n in (xs[i], ys[i])])
        current_off, current_seg = next_off, next_seg
    return [len(faces)] + [v for face in faces for v in face]


def main():
    rng = random.Random(0x206)
    bases = [
        [0, 0, 16384, 16384, 0, 0, 0, 16384, 0],
        [16384, 0, 0, 0, 0, -16384, 0, 16384, 0],
        [0, 0, 16384, -16384, 0, 0, 0, -16384, 0],
        [11585, 0, 11585, 11585, 0, -11585, 0, 16384, 0],
    ]
    scenarios = []
    # Each actual model at multiple distances, translated positions and orientations.
    for kind in range(len(OFFSETS)):
        for z in (1500, 4000, 12000, 32000):
            for b in bases:
                player = [rng.randint(-5000, 5000) * 65536 for _ in range(3)]
                delta = [rng.randint(-z//3, z//3)*65536, rng.randint(-z//4, z//4)*65536, z*65536]
                pos = [x+y for x, y in zip(player, delta)]
                exponent = int(kind < 6)
                scenarios.append(player + bases[0] + [1, kind] + pos + b + [exponent])
    # Multiple overlapping real models exercise cross-object ordering and ties.
    for _ in range(120):
        count = rng.randint(2, 6)
        words = [0, 0, 0] + bases[0] + [count]
        for i in range(count):
            kind = rng.randrange(len(OFFSETS))
            z = rng.choice((2000, 5000, 10000, 20000))
            words += [kind, rng.randint(-z//4, z//4)*65536, rng.randint(-z//5, z//5)*65536,
                      z*65536] + rng.choice(bases) + [int(kind < 6)]
        scenarios.append(words)
    original_scenarios = len(scenarios)
    for i in range(128):
        count = 1 + i % 4
        words = [0, 0, 0] + bases[0] + [count]
        for j in range(count):
            z = (100, 511, 1500, 4000, 12000, 32000)[(i + j) % 6]
            x = rng.randint(-z, z) // 3
            y = rng.randint(-z, z) // 4
            words += [len(OFFSETS), x*65536, y*65536, z*65536] + rng.choice(bases) + [i % 2]
        scenarios.append(words)
    expected = [native(words) for words in scenarios]
    request = ''.join(' '.join(map(str, words)) + '\n' for words in scenarios)
    run = subprocess.run([str(ROOT/'target/debug/examples/classic_queue_probe'), str(fp.default_image())],
                         input=request, capture_output=True, text=True, check=True)
    actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(actual) != len(expected):
        raise AssertionError(f'expected {len(expected)} queues, got {len(actual)}')
    for i, (left, right) in enumerate(zip(expected, actual)):
        if left != right:
            first = next((k for k, (a, b) in enumerate(zip(left, right)) if a != b), min(len(left), len(right)))
            raise AssertionError(f'case {i}: first difference at word {first}; DOS len={len(left)} Rust len={len(right)}; DOS={left[first:first+12]} Rust={right[first:first+12]}; input={scenarios[i]}')
    report = {'scenarios': len(scenarios), 'faces': sum(row[0] for row in expected), 'mismatches': 0,
              'models': len(OFFSETS), 'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Actual 082c and 0edc using locally loaded original models, controlled position/bases, filled mode, point drawing intercepted; comparison before VGA and without projectile/explosion queue entries.'}
    if report['faces'] == 0:
        raise AssertionError('test did not project any faces')
    fixture = ROOT/'crates/netwars-client/tests/fixtures/dos-synthetic-face-queue-v206.txt'
    fixture.write_text('# synthetic model scenes TAB original 082c/0edc face queue\n' +
                       f'# source_sha256={report["source_sha256"]}\n' +
                       ''.join(' '.join(map(str, words)) + '\t' + ' '.join(map(str, output)) + '\n'
                               for words, output in zip(scenarios[original_scenarios:], expected[original_scenarios:])))
    report['original_scenarios'] = original_scenarios
    report['synthetic_scenarios'] = len(scenarios) - original_scenarios
    out = ROOT/'out/verification/classic-models/queue-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
