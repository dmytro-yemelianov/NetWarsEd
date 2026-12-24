#!/usr/bin/env python3
"""Compare DOS star pixels and complete fields, including VGA clipping masks."""
import hashlib
import importlib.util
import json
import random
import re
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
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
for start, end in ((0x86f4, 0x8766), (0x46a3, 0x4761)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def hook(uc, address, _size, _data):
    if address == fp.BASE+0x8748:
        p.pending = (uc.reg_read(UC_X86_REG_DI) & 0xffff, (uc.reg_read(UC_X86_REG_AX) >> 8) & 0xff)
    elif address == fp.BASE+0x8750:
        p.color = (uc.reg_read(UC_X86_REG_AX) >> 8) & 0xff
    elif address == fp.BASE+0x8753:
        offset, mask = p.pending
        if mask == 0 or mask & (mask-1) or p.color != 15:
            raise AssertionError(f'invalid original VGA pixel mask/color {mask} {p.color}')
        row, col = divmod(offset, 80)
        bit = next(i for i in range(8) if mask & (0x80 >> i))
        p.pixels.append((col*8+bit-320, row-175))
p.uc.hook_add(UC_HOOK_CODE, hook)

# The original routine draws the project's generated stars, not its own table.
STARS = [tuple(map(int, row)) for row in re.findall(
    r'\[(-?\d+), (-?\d+), (-?\d+)\]', (ROOT/'lean/NetWarsIR/StarTable.lean').read_text())]
assert len(STARS) == 256

def init():
    en.init(p)
    p.put_i16(0xb1f2, 0x7000)
    for routine in (0x85d0, 0x9404):
        p.uc.mem_write(fp.BASE+routine, b'\xc3')
    p.pixels, p.pending, p.color = [], None, None

def native_pixel(x, y, index):
    init()
    p.call(0x86f4, [x, y, 15])
    if index & 1 == 0:
        p.call(0x86f4, [((x+1+32768)%65536)-32768, y, 15])
    return p.pixels

def native_field(mode, basis):
    init()
    p.put_i16(0x22aa, mode)
    p.put_v16(0x22ba, basis[:3])
    p.put_v16(0x22c0, basis[3:6])
    p.put_v16(0x22c6, basis[6:9])
    p.write(0x2302, b''.join(struct.pack('<hhh', *star) for star in STARS))
    p.call(0x46a3)
    return p.pixels

def main():
    rng = random.Random(206)
    xs = [-32768,-321,-320,-319,-1,0,1,318,319,320,32767]
    ys = [-32768,-176,-175,-174,-1,0,1,173,174,175,32767]
    rows = [(x,y,index) for x in xs for y in ys for index in (0,1)]
    rows += [(rng.randint(-400,400), rng.randint(-230,230), rng.randint(-32768,32767)) for _ in range(1800)]
    rows += [(rng.randint(-32768,32767), rng.randint(-32768,32767), rng.randint(-32768,32767)) for _ in range(400)]
    expected = [native_pixel(*row) for row in rows]
    requests = [f'star_pixels {x} {y} {index}' for x,y,index in rows]
    payload = '\n'.join(requests)+'\n'
    for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
        actual = list(map(int,run.stdout.splitlines()))
        want = [sum(1 << j for j, point in enumerate(((x,y),(((x+1+32768)%65536)-32768,y))) if point in pixels and (j == 0 or index & 1 == 0))
                for (x,y,index),pixels in zip(rows,expected)]
        if actual != want:
            i = next((i for i,(a,b) in enumerate(zip(want,actual)) if a != b), min(len(want),len(actual)))
            raise AssertionError(f'{name} mask mismatch at {rows[i]}')
    bases = [[0,0,16384,16384,0,0,0,16384,0], [16384,0,0,0,0,-16384,0,16384,0],
             [0,0,-16384,-16384,0,0,0,16384,0], [0,16384,0,16384,0,0,0,0,-16384]]
    bases += [[rng.randint(-16384,16384) for _ in range(9)] for _ in range(20)]
    field_rows = [(mode,basis) for mode in (0,1) for basis in bases]
    field_expected = [native_field(mode,basis) for mode,basis in field_rows]
    queries = ['pixel '+' '.join(map(str,row)) for row in rows]
    queries += ['field '+' '.join(map(str,[mode]+basis)) for mode,basis in field_rows]
    run = subprocess.run([str(ROOT/'target/debug/examples/star_pixels_probe')], input='\n'.join(queries)+'\n',
                         text=True, capture_output=True, check=True)
    actual = [list(map(int,line.split())) for line in run.stdout.splitlines()]
    all_expected = expected+field_expected
    if len(actual) != len(all_expected):
        raise AssertionError('pixel probe omitted result')
    for query,pixels,result in zip(queries,all_expected,actual):
        want = [len(pixels)]+[n for point in pixels for n in point]
        if result != want:
            raise AssertionError(f'{query}: DOS={want[:40]} Rust={result[:40]}')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-star-pixels-v206.txt'
    fixture.write_text('# DOS 86f4 clipped star pixel mask\n'+''.join(f'{q}\t{mask}\n' for q,mask in list(zip(requests,want_masks(rows,expected)))[::8]))
    report = {'source_sha256':hashlib.sha256(image).hexdigest(), 'pixel_cases':len(rows), 'field_cases':len(field_rows),
              'field_pixels':sum(len(points) for points in field_expected), 'mismatches':0,
              'scope':'Original 86f4 clipping and VGA masks, and original 46a3 full starfields; 640x350, both star-count modes, drawing ports intercepted; no physical VGA or GPU output.'}
    out=ROOT/'out/verification/mission-trace/star-pixels-report.json'
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))

def want_masks(rows, expected):
    for (x,y,index), pixels in zip(rows,expected):
        value = int((x,y) in pixels)
        if index & 1 == 0 and (((x+1+32768)%65536)-32768,y) in pixels:
            value |= 2
        yield value

if __name__ == '__main__':
    main()
