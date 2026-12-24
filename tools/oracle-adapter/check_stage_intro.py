#!/usr/bin/env python3
"""Compare original stage-intro orientation with Lean IR and Rust."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT / 'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
if image[header + 0x4c8a:header + 0x4fbd] != p.initial_image[0x4c8a:0x4fbd]:
    raise RuntimeError('unexpected relocation in the stage-intro routine')


def acknowledge(uc, address, _size, _data):
    if address == fp.BASE + 0x4f8a:
        p.write(0x3b63, b'\x80')

p.uc.hook_add(UC_HOOK_CODE, acknowledge)


def native(w):
    en.init(p)
    p.put_v64(fp.POSITION, w[0:3])
    p.put_v64(fp.VELOCITY, w[3:6])
    for off, vec in ((fp.FORWARD, w[6:9]), (fp.RIGHT, w[9:12]), (fp.UP, w[12:15])):
        p.put_v16(off, vec)
    p.put_i16(fp.PITCH, w[15]); p.put_i16(fp.YAW, w[16])
    p.put_i32(fp.THROTTLE, w[17]); p.put_i16(fp.FIRE_GATE, w[18])
    p.write(0xa338, struct.pack('<H', 0x7000))
    # Intercept screen/text/audio only. Rotation/cross products are native.
    for off in (0x8815, 0x8876, 0x082c, 0x0f8a, 0x8bce, 0xa150, 0x6b37, 0x9673):
        p.uc.mem_write(fp.BASE + off, b'\xc3')
    p.call(0x4c8a)
    if p.read(0x3b63, 1) != b'\0':
        raise RuntimeError('original did not clear acknowledgement')
    return p.v64(fp.POSITION) + p.v64(fp.VELOCITY) + p.v16(fp.FORWARD) + p.v16(fp.RIGHT) + p.v16(fp.UP) + [
        p.i16(fp.PITCH), p.i16(fp.YAW), p.i32(fp.THROTTLE), p.i16(fp.FIRE_GATE)]


states = [
    [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0],
    [1, -2, 3, 4, -5, 6, 0, 16384, 0, 16384, 0, 0, 0, 0, -16384, -12, 23, 144, 2],
    [7, 8, 9, -10, 11, -12, -16384, 0, 0, 0, 16384, 0, 0, 0, -16384, 4, -4, -112, 0],
    [2**63 - 1, -2**63, 1, -1, 100, -200, 8000, -6000, 12000, -7000, 14000, 1000, 10000, 8000, -4000, -32768, 32767, -2**31, -1],
]
requests, expected = [], []
for state in states:
    for _ in range(128):
        requests.append('stage_intro ' + ' '.join(map(str, state)))
        state = native(state)
        expected.append(state)
payload = '\n'.join(requests) + '\n'
rust = subprocess.run([str(ROOT / 'target/debug/examples/probe')], input=payload, text=True, capture_output=True, check=True).stdout.splitlines()
lean = subprocess.run([str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay'], input=payload, text=True, capture_output=True, check=True).stdout.splitlines()
if len(rust) != len(requests) or len(lean) != len(requests):
    raise RuntimeError('a backend did not answer every request')
errors = []
for line, want, r, l in zip(requests, expected, rust, lean):
    r, l = list(map(int, r.split())), list(map(int, l.split()))
    if want != r or want != l:
        errors.append({'request': line, 'dos': want, 'rust': r, 'lean': l})
report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'vectors': len(requests), 'mismatches': len(errors),
          'examples': errors[:5], 'scope': 'Original 4c8a, one frame with injected acknowledgement; display and audio calls intercepted; no VGA timing claim.'}
out = ROOT / 'out/verification/mission-trace/intro-report.json'
out.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report, separators=(',', ':')))
if errors:
    raise SystemExit(1)
fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-stage-intro-v206.txt'
fixture.write_text('# Original DOS stage-intro orientation, one acknowledged frame\n' +
                   ''.join(request + '\t' + ' '.join(map(str, values)) + '\n'
                           for request, values in list(zip(requests, expected))[::4]))
