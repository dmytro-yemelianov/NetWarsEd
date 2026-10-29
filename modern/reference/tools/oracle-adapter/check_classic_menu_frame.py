#!/usr/bin/env python3
"""Compare the DOS title and menu logical pixels with Rust GPU output."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('post', ROOT / 'tools/oracle-adapter/check_postgame_frame.py')
post = importlib.util.module_from_spec(spec)
spec.loader.exec_module(post)
fp = post.fp
out = ROOT / 'out/verification/classic-menu-frame'
if os.environ.get('NETWARS_WIREFRAME'):
    out = out / 'wire'
out.mkdir(parents=True, exist_ok=True)


def native(group, item):
    p = post.make_probe('title')
    p.put_i16(0x2cfa, 0)
    p.call(0x56a4)
    line_mode = bool(os.environ.get('NETWARS_WIREFRAME'))
    for off, value in ((0x2d02, int(group is not None)), (0x2cfe, group or 0),
                       (0x2d00, item), (0x2c28, 1), (0x2c2c, 0), (0x2c30, 0),
                       (0x2c58, 0), (0x2c5c, 1), (0x2c84, int(line_mode)), (0x2c88, int(not line_mode)),
                       (0x3bcd, 320), (0x3bcf, 175), (0x3bd5, 0)):
        p.put_i16(off, value)
    p.framebuffer = bytearray(640 * 350)
    p.call(0x4fbd)
    p.call(0x582a)
    table = struct.unpack('<H', p.read(0xa338, 2))[0]
    hint = struct.unpack('<H', p.read(table + 0x30, 2))[0]
    value = p.read(hint, 64).split(b'\0')[0]
    if value != b'Press F1 for help':
        raise AssertionError('unexpected original help prompt')
    p.call(0x8bce, [304 - len(value) * 8, -175, 15, hint, 0])
    return p


def main():
    scenarios = [('closed', None, 0)] + [(f'{group}-{item}', group, item)
                                         for group, count in enumerate((2, 3, 2, 2))
                                         for item in range(count)]
    results = {}
    for label, group, item in scenarios:
        env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()), NETWARS_FRAME_MENU=label)
        subprocess.run([str(ROOT / 'target/debug/examples/postgame_frame_trace'),
                        'title', str(out), '1'], env=env, capture_output=True, text=True, check=True)
        expected_probe = native(group, item)
        expected = b''.join(bytes(post.frame.PALETTE[index]) for index in expected_probe.framebuffer)
        gpu = (out / 'title-1.rgb').read_bytes()
        mismatches = [(i, expected[i:i+3], gpu[i:i+3]) for i in range(0, len(expected), 3)
                      if expected[i:i+3] != gpu[i:i+3]]
        if mismatches:
            (out / f'{label}-native.rgb').write_bytes(expected)
            i, original, actual = mismatches[0]
            pixel = i // 3
            raise AssertionError(f'{label}: {len(mismatches)} pixels differ; first at ({pixel % 640},{pixel // 640}) DOS={list(original)} Rust={list(actual)}')
        results[label] = {'pixels': 640 * 350, 'native_writes': expected_probe.calls}
        print(f'{label}: frame matched', flush=True)
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios': results, 'mismatches': 0, 'wireframe': bool(os.environ.get('NETWARS_WIREFRAME')),
              'scope': 'Controlled original title 4fbd and menu 582a including text and rectangles against Rust GPU output. The help prompt is invoked separately; startup, input driver, full 5419 loop and physical VGA excluded.'}
    (out / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
