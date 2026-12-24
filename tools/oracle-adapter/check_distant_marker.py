#!/usr/bin/env python3
"""Compare DOS 8766 marker clipping and VGA bit masks to Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_DI

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
if image[header+0x8766:header+0x8815] != p.initial_image[0x8766:0x8815]:
    raise RuntimeError('unexpected relocation in distant marker routine')

def hook(uc, address, _size, _data):
    offsets = {0x87d4: 80, 0x87e1: 81, 0x87f7: 0, 0x87fe: 160}
    if address == fp.BASE+0x87c6:
        p.colors.append((uc.reg_read(UC_X86_REG_AX) >> 8) & 0xff)
    relative = address-fp.BASE
    if relative in offsets:
        di = uc.reg_read(UC_X86_REG_DI) & 0xffff
        mask = (uc.reg_read(UC_X86_REG_AX) >> 8) & 0xff
        p.writes.append((di+offsets[relative], mask))
p.uc.hook_add(UC_HOOK_CODE, hook)

def native(x, y):
    en.init(p)
    p.put_i16(0xb1f2, 0x7000)
    p.colors, p.writes = [], []
    p.call(0x8766, [x, y, 15])
    pixels = set()
    for offset, mask in p.writes:
        row, col = divmod(offset, 80)
        for bit in range(8):
            if mask & (0x80 >> bit):
                pixels.add((col*8+bit-320, row-175))
    if pixels and p.colors != [15]:
        raise AssertionError(f'unexpected color {p.colors}')
    return sorted(pixels, key=lambda q: (q[1], q[0]))

def main():
    rng = random.Random(206)
    xs = [-32768, -321, -320, -319, -318, -1, 0, 1, 317, 318, 319, 320, 32767]
    ys = [-32768, -176, -175, -174, -173, -1, 0, 1, 172, 173, 174, 175, 32767]
    rows = [(x, y) for x in xs for y in ys]
    rows += [(rng.randint(-400, 400), rng.randint(-230, 230)) for _ in range(1500)]
    rows += [(rng.randint(-32768, 32767), rng.randint(-32768, 32767)) for _ in range(500)]
    expected = [native(x, y) for x, y in rows]
    requests = [f'distant_marker {x} {y}' for x, y in rows]
    payload = '\n'.join(requests)+'\n'
    for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
        actual = list(map(int, run.stdout.splitlines()))
        want = [int(bool(pixels)) for pixels in expected]
        if actual != want:
            i = next((i for i, (a, b) in enumerate(zip(want, actual)) if a != b), min(len(want), len(actual)))
            raise AssertionError(f'{name} visibility mismatch at {rows[i]}')
    pixel_payload = ''.join(f'{x} {y}\n' for x, y in rows)
    run = subprocess.run([str(ROOT/'target/debug/examples/distant_marker_probe')], input=pixel_payload,
                         text=True, capture_output=True, check=True)
    actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    for i, (pixels, result) in enumerate(zip(expected, actual)):
        want = [len(pixels)]+[n for pair in pixels for n in pair]
        if result != want:
            raise AssertionError(f'pixel mismatch at {rows[i]}: DOS={want}, Rust={result}')
    if len(actual) != len(rows):
        raise AssertionError('pixel probe omitted result')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-distant-marker-v206.txt'
    fixture.write_text('# DOS 8766 marker visibility\n'+
                       ''.join(f'{q}\t{int(bool(p))}\n' for q, p in list(zip(requests, expected))[::8]))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'vectors': len(rows),
              'visible': sum(bool(p) for p in expected), 'mismatches': 0,
              'scope': 'Original 8766 clipping, color and VGA bit masks decoded to five logical pixels, against Lean visibility and Rust pixels; fixed 640x350 viewport, no physical VGA or GPU output.'}
    out = ROOT/'out/verification/mission-trace/distant-marker-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
