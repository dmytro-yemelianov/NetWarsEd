#!/usr/bin/env python3
"""Run DOS 082c on one synthetic vertex and compare Lean/Rust projection."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_BP

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x073e, 0x0dc7), (0x8e8a, 0x8eca), (0x919f, 0x9290)):
    if image[header + start:header + end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
# Point rendering is suppressed; all projection/normalization instructions run.
p.uc.mem_write(fp.BASE + 0x8766, b'\xc3')
p.vertex_depth = 0


def hook(uc, address, _size, _data):
    if address == fp.BASE + 0x0a52:
        bp = uc.reg_read(UC_X86_REG_BP) & 0xffff
        p.vertex_depth = p.i16((bp - 12) & 0xffff)


p.uc.hook_add(UC_HOOK_CODE, hook)


def native(values):
    player, basis = values[:3], values[3:12]
    pos, object_basis, exponent, vertex = values[12:15], values[15:24], values[24], values[25:28]
    p.put_v64(0x22d2, player)
    for at, offset in ((0x22ba, 0), (0x22c0, 3), (0x22c6, 6)):
        p.put_v16(at, basis[offset:offset+3])
    entity, model = 0xc388, 0xd800
    p.put_v64(entity + 2, pos)
    for at, offset in ((0x40, 0), (0x46, 3), (0x4c, 6)):
        p.put_v16(entity + at, object_basis[offset:offset+3])
    p.write(entity + 0x58, struct.pack('<H', model))
    p.put_i16(entity + 0x68, 0)
    p.put_i16(entity + 0x6a, 0)
    p.put_i16(model, exponent)
    p.put_i16(model + 2, 1)
    p.put_i16(model + 4, 0)
    p.put_v16(model + 6, vertex)
    p.write(0xb04c, b'\0\0')
    p.write(0xb0ac, b'\0\0')
    p.write(0xb10c, b'\0' * 4)
    p.put_i16(0x22aa, 0)
    p.vertex_depth = 0
    p.call(0x082c, [entity, 0])
    scale = p.i16(entity + 0x32)
    mode = 0 if not p.i16(entity + 0x6c) else 1 if scale < 0 else 2
    result = [mode, scale, p.i16(entity + 0x3a), p.i16(entity + 0x3c),
              p.i16(entity + 0x3e), p.i16(entity + 0x68), p.i16(entity + 0x6a)]
    key = p.i32(0xb10c) if mode == 2 else 0
    if mode == 2 and p.vertex_depth > 512:
        result += [1, p.i16(0xb04c), p.i16(0xb0ac), p.vertex_depth, key]
    else:
        result += [0, 0, 0, 0, 0]
    return ' '.join(map(str, result))


def main():
    rng = random.Random(0x206)
    bases = [
        [0, 0, 16384, 16384, 0, 0, 0, 16384, 0],
        [16384, 0, 0, 0, 0, -16384, 0, 16384, 0],
        [0, 0, 16384, -16384, 0, 0, 0, -16384, 0],
        [11585, 0, 11585, 11585, 0, -11585, 0, 16384, 0],
    ]
    vectors = [[0, 0, 0] + bases[0] + [0, 0, 100*65536] + bases[0] + [0, 0, 0, -100],
               [0, 0, 0] + bases[0] + [0, 0, 511*65536] + bases[0] + [1, 0, 0, -511]]
    for exponent in (0, 1):
        for z in (32, 64, 100, 511, 512, 513, 1024, 2048):
            for dz in (-z, -z + 1, -z + 10):
                vectors.append([0, 0, 0] + bases[0] + [0, 0, z*65536] + bases[0] +
                               [exponent, 0, 0, dz])
    for exponent in (0, 1):
        for z in (1, 2, 100, 511, 512, 513, 1024, 2048, 8192, 32768, 65536, 131072, 1000000):
            for x, y in ((0, 0), (z//2, 0), (0, z//4), (z*2, 0)):
                vectors.append([0, 0, 0] + bases[0] + [x*65536, y*65536, z*65536] +
                               bases[0] + [exponent, 10, -10, 5])
    for _ in range(1500):
        z = rng.randint(400, 40000)
        player = [rng.randint(-20000, 20000) * 65536 for _ in range(3)]
        delta = [rng.randint(-z, z)*65536, rng.randint(-z//2, z//2)*65536, z*65536]
        pos = [a+b for a, b in zip(player, delta)]
        vectors.append(player + rng.choice(bases) + pos + rng.choice(bases) +
                       [rng.randrange(2)] + [rng.randint(-15, 15) for _ in range(3)])
    records = [('model_projection ' + ' '.join(map(str, v)), native(v)) for v in vectors]
    request = ''.join(f'{q}\n' for q, _ in records)
    for name, command in (('Lean', [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT / 'target/debug/examples/probe')])):
        run = subprocess.run(command, input=request, capture_output=True, text=True, check=True)
        actual = run.stdout.splitlines()
        if len(actual) != len(records):
            raise AssertionError(f'{name} returned {len(actual)} rows')
        for (q, expected), got in zip(records, actual):
            if got != expected:
                raise AssertionError(f'{name}: {q}: DOS {expected}, got {got}')
    outcomes = {'outside': 0, 'point': 0, 'vertex_visible': 0, 'vertex_clipped': 0}
    for _, row in records:
        values = list(map(int, row.split()))
        if values[0] == 0:
            outcomes['outside'] += 1
        elif values[0] == 1:
            outcomes['point'] += 1
        elif values[7] == 0:
            outcomes['vertex_clipped'] += 1
        else:
            outcomes['vertex_visible'] += 1
    if not all(outcomes.values()):
        raise AssertionError(f'missing projection coverage: {outcomes}')
    fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-model-projection-v206.txt'
    fixture.write_text('# DOS 082c synthetic one-vertex model, no faces\n' +
                       f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                       ''.join(f'{q}\t{a}\n' for q, a in records[:152] + records[152::20]))
    report = {'vectors': len(records), 'mismatches': 0, 'outcomes': outcomes,
              'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Actual 082c with one synthetic vertex, zero faces, point drawing intercepted, exponents 0/1; no VGA or whole-model ordering.'}
    out = ROOT / 'out/verification/classic-models/projection-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
