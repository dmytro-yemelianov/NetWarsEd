#!/usr/bin/env python3
"""Compare full explosion queues using directions from a local original image."""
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
for start, end in ((0x67f3, 0x6a2a), (0x0eb6, 0x0f8a), (0x919f, 0x9290)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def native(words):
    p.reset()
    p.put_v64(0x22d2, words[:3])
    for off, at in ((0x22ba, 3), (0x22c0, 6), (0x22c6, 9)):
        p.put_v16(off, words[at:at+3])
    p.put_i16(0x22aa, 0)
    p.put_i16(0x22ac, 0)
    p.put_i16(0xb1f4, 0x100)
    p.put_i16(0xb1f6, 0x7000)
    p.write(0xb238, b'\0'*4)
    entity = 0xc388
    p.put_v64(entity+2, words[12:15])
    p.put_i16(entity+0x32, words[15]-1)
    p.put_i16(entity+0x64, words[16])
    p.call(0x67f3, [entity])
    off, seg = struct.unpack('<HH', p.read(0xb238, 4))
    seen, faces = set(), []
    while off or seg:
        if seg != 0x7000 or off in seen or not 0x100 <= off < 0xf000:
            raise AssertionError(f'unexpected queue node {seg:04x}:{off:04x}')
        seen.add(off)
        raw = bytes(p.uc.mem_read((seg << 4) + off, 32))
        off, seg, kind, color, depth = struct.unpack_from('<HHhhi', raw)
        x, radius = struct.unpack_from('<hh', raw, 12)
        y = struct.unpack_from('<h', raw, 22)[0]
        assert kind == 0
        faces.extend([depth, color, x, y, radius])
    return [len(seen)] + faces

def main():
    rng = random.Random(0x206)
    bases = [[0,0,16384,16384,0,0,0,16384,0],
             [16384,0,0,0,0,-16384,0,16384,0],
             [11585,0,11585,11585,0,-11585,0,16384,0]]
    scenarios = []
    for z in (500, 1000, 8192, 16384, 32768, 65536, 100000):
        for age in (1, 16, 53, 54, 63, 64, 65):
            scenarios.append([0,0,0] + bases[0] + [0,0,z*65536,age])
    for _ in range(400):
        z = rng.randint(1000,80000)
        player = [rng.randint(-20000,20000)*65536 for _ in range(3)]
        pos = [player[0]+rng.randint(-z,z)*65536,
               player[1]+rng.randint(-z,z)*65536,player[2]+z*65536]
        scenarios.append(player+rng.choice(bases)+pos+[rng.randint(1,65)])
    scenarios = [row + [count] for row in scenarios for count in (12, 38)]
    expected = [native(words) for words in scenarios]
    request = ''.join(' '.join(map(str, words))+'\n' for words in scenarios)
    run = subprocess.run([str(ROOT/'target/debug/examples/explosion_queue_probe'), str(fp.default_image())],
                         input=request, capture_output=True, text=True, check=True)
    actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(actual) != len(expected):
        raise AssertionError(f'expected {len(expected)} queues, got {len(actual)}')
    for i, (left, right) in enumerate(zip(expected,actual)):
        if left != right:
            first = next((k for k, (a,b) in enumerate(zip(left,right)) if a != b),min(len(left),len(right)))
            raise AssertionError(f'case {i} difference at {first}: DOS={left[first:first+12]} Rust={right[first:first+12]}; input={scenarios[i]}')
    report = {'scenarios': len(scenarios), 'fragments': sum(row[0] for row in expected),
              'fragment_counts': {str(count): sum(result[0] for row,result in zip(scenarios,expected) if row[-1] == count)
                                  for count in (12,38)}, 'mismatches': 0,
              'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Actual 67f3 and 0edc with 12 missile/pickup and 38 high-detail NPC/linked fragments using locally loaded original directions and controlled observer, positions and ages; comparison before VGA, no whole game or audio.'}
    if report['fragments'] == 0:
        raise AssertionError('no fragments projected')
    out = ROOT/'out/verification/classic-models/explosion-queue-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
