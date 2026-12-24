#!/usr/bin/env python3
"""Compare the original 118a projectile queue entry with Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT/'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x118a, 0x139e), (0x0eb6, 0x0f8a), (0x919f, 0x9290)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')


def native(words):
    p.put_v64(0x22d2, words[:3])
    for off, at in ((0x22ba, 3), (0x22c0, 6), (0x22c6, 9)):
        p.put_v16(off, words[at:at+3])
    p.put_i16(0x22aa, 0)
    p.put_i16(0x22ac, 0)
    p.put_i16(0xb1de, 0)
    p.put_i16(0xb1f4, 0x100)
    p.put_i16(0xb1f6, 0x7000)
    p.write(0xb238, b'\0'*4)
    bullet = 0xc912
    p.put_i16(bullet, words[15])
    p.put_v64(bullet + 2, words[12:15])
    p.uc.mem_write(0x70100, bytes(32))
    p.call(0x118a, [bullet])
    off, seg = struct.unpack('<HH', p.read(0xb238, 4))
    if not off and not seg:
        return '0 0 0 0 0 0 0 0'
    if (off, seg) != (0x100, 0x7000):
        raise AssertionError('unexpected queue pointer')
    raw = bytes(p.uc.mem_read(0x70100, 32))
    kind, color, depth = struct.unpack_from('<hhi', raw, 4)
    x, outer = struct.unpack_from('<hh', raw, 12)
    y, inner = struct.unpack_from('<hh', raw, 22)
    return ' '.join(map(str, (1, kind, color, x, y, depth, outer, inner if kind else 0)))


def main():
    rng = random.Random(0x206)
    bases = [[0, 0, 16384, 16384, 0, 0, 0, 16384, 0],
             [16384, 0, 0, 0, 0, -16384, 0, 16384, 0],
             [11585, 0, 11585, 11585, 0, -11585, 0, 16384, 0]]
    vectors = []
    for z in (10, 100, 511, 512, 513, 2048, 16384, 32768, 65536, 100000, 500000):
        for ttl in (-8, -7, -4, -1, 1, 24, 0x101, 0x118):
            vectors.append([0, 0, 0] + bases[0] + [0, 0, z*65536, ttl])
    for _ in range(2200):
        z = rng.randint(100, 100000)
        player = [rng.randint(-20000, 20000)*65536 for _ in range(3)]
        delta = [rng.randint(-z, z)*65536, rng.randint(-z, z)*65536, z*65536]
        pos = [a+b for a, b in zip(player, delta)]
        ttl = rng.choice((-8,-7,-6,-5,-4,-3,-2,-1,1,4,12,24,0x101,0x118))
        vectors.append(player + rng.choice(bases) + pos + [ttl])
    records = [('projectile_projection ' + ' '.join(map(str, v)), native(v)) for v in vectors]
    request = ''.join(q + '\n' for q, _ in records)
    for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(command, input=request, capture_output=True, text=True, check=True)
        rows = run.stdout.splitlines()
        if len(rows) != len(records):
            raise AssertionError(f'{name} returned {len(rows)} rows')
        for (q, expected), got in zip(records, rows):
            if got != expected:
                raise AssertionError(f'{name}: {q}: DOS {expected}, got {got}')
    counts = {'culled': 0, 'shot': 0, 'impact': 0}
    for _, row in records:
        values = list(map(int, row.split()))
        counts['culled' if not values[0] else 'impact' if values[1] else 'shot'] += 1
    if not all(counts.values()):
        raise AssertionError(f'coverage incomplete: {counts}')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-projectile-projection-v206.txt'
    fixture.write_text('# original 118a projectile queue entries\n' +
                       f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                       ''.join(f'{q}\t{result}\n' for q, result in records[:88] + records[88::20]))
    report = {'vectors': len(records), 'outcomes': counts, 'mismatches': 0,
              'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Original 118a and queue insertion, color mode 0, synthetic projectile states; no VGA or complete game.'}
    out = ROOT/'out/verification/classic-models/projectile-projection-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
