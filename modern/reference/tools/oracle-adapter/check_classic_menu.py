#!/usr/bin/env python3
"""Compare single-player title-menu transitions with original 582a."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn.x86_const import UC_X86_REG_AX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('post', ROOT / 'tools/oracle-adapter/check_postgame_frame.py')
post = importlib.util.module_from_spec(spec)
spec.loader.exec_module(post)
fp = post.fp


def make_probe():
    p = post.make_probe('title')
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    if image[header + 0x582a:header + 0x5cdc] != p.initial_image[0x582a:0x5cdc]:
        raise RuntimeError('unexpected relocation in menu routine')
    p.put_i16(0x2cfa, 0)  # single-player hides Universe
    p.call(0x56a4)
    for off in (0x1792, 0x8bce):
        p.uc.mem_write(fp.BASE + off, b'\xc3')
        p.uc.ctl_remove_cache(fp.BASE + off, fp.BASE + off + 1)
    p.uc.mem_write(fp.BASE + 0x8d13, b'\xa1\x80\xd7\xc3')
    p.uc.ctl_remove_cache(fp.BASE + 0x8d13, fp.BASE + 0x8d17)
    for off, value in ((0x2d02, 0), (0x2cfe, 0), (0x2d00, 0), (0x2ac6, 0),
                       (0x3bd9, 0), (0x2aca, 1), (0x2ac8, 0), (0x22aa, 0),
                       (0x2bfc, 0), (0x2c00, 0), (0x2c28, 1), (0x2c2c, 0),
                       (0x2c30, 0), (0x2c58, 0), (0x2c5c, 1),
                       (0x2c84, 0), (0x2c88, 1)):
        p.put_i16(off, value)
    return p


def step(p, event):
    key, x, y, clicked = event
    for off, value in ((0xd780, key), (0x3bcd, x), (0x3bcf, y), (0x3bd5, int(clicked))):
        p.put_i16(off, value)
    p.call(0x582a)
    result = p.uc.reg_read(UC_X86_REG_AX) & 0xffff
    if result >= 0x8000:
        result -= 0x10000
    fields = [p.i16(off) for off in (0x2d02, 0x2cfe, 0x2d00, 0x2ac6, 0x3bd9,
                                     0x2aca, 0x2ac8, 0x22aa)]
    selected = [p.i16(off) for off in (0x2bfc, 0x2c00)] + [0]
    selected += [p.i16(off) for off in (0x2c28, 0x2c2c, 0x2c30)]
    selected += [p.i16(off) for off in (0x2c58, 0x2c5c)] + [0]
    selected += [p.i16(off) for off in (0x2c84, 0x2c88)] + [0]
    return [result] + fields + selected


def main():
    rng = random.Random(0x582a)
    scripted = [(ord('g'), 320, 175, 0), (0x5000, 320, 175, 0), (13, 320, 175, 0),
                (ord('c'), 320, 175, 0), (0x5000, 320, 175, 0), (0x5000, 320, 175, 0),
                (13, 320, 175, 0), (ord('s'), 320, 175, 0), (32, 320, 175, 0),
                (0x4d00, 320, 175, 0), (0x5000, 320, 175, 0), (13, 320, 175, 0)]
    keys = [0, 13, 27, 32, ord('g'), ord('c'), ord('s'), ord('r'),
            0x4800, 0x5000, 0x4b00, 0x4d00, 0x3b00]
    xs = [0, 1, 15, 16, 47, 64, 71, 72, 159, 160, 223, 224, 319, 320, 321, 639]
    ys = [0, 9, 10, 11, 12, 22, 23, 24, 34, 35, 36, 46, 47, 175, 349]
    events = scripted + [(rng.choice(keys), rng.choice(xs), rng.choice(ys), rng.randrange(4) == 0)
                         for _ in range(2500)]
    payload = ''.join(' '.join(map(str, (key, x, y, int(click)))) + '\n' for key, x, y, click in events)
    rust = subprocess.run([str(ROOT / 'target/debug/examples/classic_menu_probe')],
                          input=payload, capture_output=True, text=True, check=True).stdout.splitlines()
    if len(rust) != len(events):
        raise AssertionError('Rust menu probe omitted responses')
    p = make_probe()
    checked = 0
    fixture = []
    for i, (event, output) in enumerate(zip(events, rust), 1):
        expected = step(p, event)
        actual = list(map(int, output.split()))
        if expected != actual:
            raise AssertionError(f'event {i} {event}: DOS={expected}, Rust={actual}')
        checked += len(expected)
        fixture.append(' '.join(map(str, (event[0], event[1], event[2], int(event[3])))) + '\t' + ' '.join(map(str, expected)))
    fixture_path = ROOT / 'crates/netwars-client/tests/fixtures/dos-classic-menu-v206.txt'
    fixture_path.write_text('# Stateful DOS menu events and observed output; no original assets\n' + '\n'.join(fixture) + '\n')
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'events': len(events), 'field_comparisons': checked, 'mismatches': 0,
              'scope': 'Original 582a single-player menu state transitions against the Rust GUI input dispatcher for supplied keys, pointer coordinates and clicks; drawing, audio playback, mouse driver and full startup excluded.'}
    out = ROOT / 'out/verification/classic-menu/report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
