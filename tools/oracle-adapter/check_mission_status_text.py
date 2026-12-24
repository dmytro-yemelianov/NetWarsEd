#!/usr/bin/env python3
"""Compare DOS mission HUD text calls before font rendering.

The original formatter is stubbed because its DOS C runtime needs initialization;
we interpret only the two verified format strings at the formatter boundary.
"""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p = fp.Probe(fp.default_image())
p.write(0xa338, struct.pack('<H', 0xa33b))
for address in (0x8a45, 0x6a2a, 0x8bce, 0xa150):
    p.uc.mem_write(fp.BASE + address, b'\xc3')
p.uc.mem_write(fp.BASE + 0x2537, p.initial_image[0x2537:0x2538])
for off, value in ((0x2aa6, 4), (0x2aaa, 10), (0x2aa8, 12), (0x2ac6, 0),
                   (0x2ae6, 0), (0x22aa, 0), (0x2b84, 0), (0x2aea, 0)):
    p.put_i16(off, value)

def cstring(ptr):
    return p.read(ptr, 128).split(b'\0')[0]

def hook(uc, address, _size, _data):
    if address not in (fp.BASE + 0x8bce, fp.BASE + 0xa150):
        return
    sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
    ss = uc.reg_read(UC_X86_REG_SS)
    args = bytes(uc.mem_read((ss << 4) + sp + 2, 10))
    if address == fp.BASE + 0xa150:
        dest, fmt, low, high, _ = struct.unpack('<5H', args)
        template = cstring(fmt)
        if template == b'SCORE: %6ld':
            value = struct.unpack('<i', struct.pack('<HH', low, high))[0]
            result = f'SCORE: {value:6}'.encode('ascii')
        elif template == b'MISSILES: %d':
            value = struct.unpack('<h', struct.pack('<H', low))[0]
            result = f'MISSILES: {value}'.encode('ascii')
        else:
            raise AssertionError(f'unexpected formatter input: {template!r}')
        p.write(dest, result + b'\0')
    else:
        x, y, color, ptr, centered = struct.unpack('<hhHHH', args)
        s = cstring(ptr)
        p.lines.append((x, y, color, centered, s))

p.uc.hook_add(UC_HOOK_CODE, hook)

def native(row):
    score, ammo, gun, boost, shields = row
    p.put_i32(0x2af2, score)
    for off, value in ((0x2b8e, ammo), (0x2b8a, gun), (0x2b8c, boost), (0x2af0, shields)):
        p.put_i16(off, value)
    p.call(0x45c6, [0, 0])
    p.lines = []
    # 1e7a draws the score; 250f is called only while the ship is alive.
    p.call(0x8bce, [160, -160, 12, 0xbf8a, 0])
    if shields > 0:
        p.call(0x250f)
    out = [len(p.lines)]
    for x, y, color, centered, s in p.lines:
        out.extend((x, y, color, centered, len(s), *s))
    return out

def main():
    rng = random.Random(0x206)
    rows = [[score, ammo, gun, boost, shields]
            for score in (0, 1, 999999, 1000000)
            for ammo in (-1, 0, 1, 16)
            for gun, boost in ((0, 0), (1, 0), (0, 1), (1, 1))
            for shields in (0, 1, 32)]
    rows += [[rng.randint(0, 1000000), rng.randint(0, 16), rng.randint(0, 256),
              rng.randint(0, 4096), rng.randint(0, 32)] for _ in range(512)]
    expected = [native(row) for row in rows]
    run = subprocess.run([str(ROOT / 'target/debug/examples/mission_status_probe')],
                         input=''.join(' '.join(map(str, row)) + '\n' for row in rows),
                         text=True, capture_output=True, check=True)
    actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(actual) != len(rows):
        raise AssertionError('omitted result')
    for row, left, right in zip(rows, expected, actual):
        if left != right:
            raise AssertionError(f'{row}: DOS={left} Rust={right}')
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-mission-status-v206.txt'
    fixture.write_text('# score ammo gun boost shields TAB text calls from DOS before font rasterization\n' +
                       ''.join(' '.join(map(str, row)) + '\t' + ' '.join(map(str, output)) + '\n'
                               for row, output in list(zip(rows, expected))[::7]))
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'vectors': len(rows), 'text_calls': sum(item[0] for item in expected), 'mismatches': 0,
              'scope': 'DOS 45c6 score and 250f normal-mode HUD text calls; original formatter stubbed at a150 using the observed format strings; excludes font rasterization, optional cloak and notices.'}
    out = ROOT / 'out/verification/mission-trace/mission-status-text-report.json'
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
