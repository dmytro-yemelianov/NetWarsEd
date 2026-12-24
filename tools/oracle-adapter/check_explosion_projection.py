#!/usr/bin/env python3
"""Compare one synthetic fragment of DOS 67f3 with Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_BP, UC_X86_REG_DI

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
p.selected = 0
p.observation = None


def hook(uc, address, _size, _data):
    if address == fp.BASE + 0x6a15 and uc.reg_read(UC_X86_REG_DI) == p.selected:
        bp = uc.reg_read(UC_X86_REG_BP) & 0xffff
        off, seg = struct.unpack('<HH', p.read((bp - 14) & 0xffff, 4))
        raw = bytes(uc.mem_read((seg << 4) + off, 32))
        kind, color, depth = struct.unpack_from('<hhi', raw, 4)
        x, radius = struct.unpack_from('<hh', raw, 12)
        y = struct.unpack_from('<h', raw, 22)[0]
        assert kind == 0
        p.observation = [1, color, x, y, depth, radius]


p.uc.hook_add(UC_HOOK_CODE, hook)


def native(words):
    p.put_v64(0x22d2, words[:3])
    for off, at in ((0x22ba, 3), (0x22c0, 6), (0x22c6, 9)):
        p.put_v16(off, words[at:at+3])
    p.put_i16(0x22aa, 0)
    p.put_i16(0x22ac, 0)
    p.put_i16(0xb1f4, 0x100)
    p.put_i16(0xb1f6, 0x7000)
    p.write(0xb238, b'\0'*4)
    entity, age, index = 0xc388, words[15], words[16]
    p.put_v64(entity+2, words[12:15])
    p.put_i16(entity+0x32, age-1)
    p.put_i16(entity+0x64, index+1)
    p.put_v16(0x2902 + index*6, words[17:20])
    p.selected = index
    p.observation = None
    p.call(0x67f3, [entity])
    if p.i16(entity+0x32) != age:
        raise AssertionError('original age increment differed')
    return ' '.join(map(str, p.observation or [0]*6))


def main():
    rng = random.Random(0x206)
    bases = [[0,0,16384,16384,0,0,0,16384,0],
             [16384,0,0,0,0,-16384,0,16384,0],
             [11585,0,11585,11585,0,-11585,0,16384,0]]
    vectors = []
    for z in (500, 1000, 8192, 16384, 32768, 65536, 100000):
        for age in (1, 16, 53, 54, 63, 64, 65):
            for index in (0, 5, 11, 12, 24, 37):
                vectors.append([0,0,0] + bases[0] + [0,0,z*65536,age,index,10,-10,5])
    for _ in range(2000):
        z = rng.randint(1000, 80000)
        player = [rng.randint(-20000, 20000)*65536 for _ in range(3)]
        pos = [player[0]+rng.randint(-z,z)*65536,
               player[1]+rng.randint(-z,z)*65536, player[2]+z*65536]
        vectors.append(player + rng.choice(bases) + pos + [rng.randint(1,65), rng.randint(0,37)] +
                       [rng.randint(-20,20) for _ in range(3)])
    records = [('explosion_projection ' + ' '.join(map(str, v)), native(v)) for v in vectors]
    request = ''.join(q+'\n' for q, _ in records)
    for name, cmd in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                      ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(cmd, input=request, capture_output=True, text=True, check=True)
        lines = run.stdout.splitlines()
        if len(lines) != len(records):
            raise AssertionError(f'{name} returned {len(lines)} lines')
        for (q, expected), actual in zip(records, lines):
            if expected != actual:
                raise AssertionError(f'{name}: {q}: DOS {expected}, got {actual}')
    visible = sum(a.startswith('1 ') for _, a in records)
    if not visible or visible == len(records):
        raise AssertionError('missing visible or culled fragments')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-explosion-projection-v206.txt'
    fixture.write_text('# original 67f3 using synthetic fragment directions\n' +
        f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
        ''.join(f'{q}\t{a}\n' for q,a in records[:294] + records[294::20]))
    report = {'vectors': len(records), 'visible': visible, 'mismatches': 0,
              'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Actual 67f3 with synthetic direction for selected fragment; queue intercepted before VGA, sound absent, positions and ages state-fed.'}
    out = ROOT/'out/verification/classic-models/explosion-projection-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
