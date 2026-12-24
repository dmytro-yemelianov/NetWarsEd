#!/usr/bin/env python3
"""Compare original selector model queues; original geometry stays local."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_SS, UC_X86_REG_ESP, UC_X86_REG_EIP

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
for start, end in ((0x4110, 0x43a2), (0x073e, 0x0f8a), (0x8d92, 0x8f49)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def hook(uc, address, _size, _data):
    if address != fp.BASE+0x0f8a:
        return
    off, seg = struct.unpack('<HH', p.read(0xb238, 4))
    queue, seen = [], set()
    while off or seg:
        if seg != 0x7000 or off in seen or not 0x100 <= off < 0xf000:
            raise AssertionError('invalid queue pointer')
        seen.add(off)
        raw = bytes(uc.mem_read((seg << 4)+off, 32))
        off, seg, kind, color, depth = struct.unpack_from('<HHhhi', raw)
        if not 2 <= kind <= 5:
            raise AssertionError(f'invalid face {kind}')
        xs, ys = struct.unpack_from('<5h', raw, 12), struct.unpack_from('<5h', raw, 22)
        dx, dy = p.i16(0x22b6)-320, p.i16(0x22b8)-175
        queue.extend([depth, color, kind]+[n for i in range(kind) for n in (xs[i]+dx, ys[i]+dy)])
    p.frames.append([len(seen)]+queue)
    if len(p.frames) == p.frame_limit:
        p.put_i16(0xd780, 13)

p.uc.hook_add(UC_HOOK_CODE, hook)

def native(frames):
    en.init(p)
    p.put_i16(0x45bc, 1)
    p.put_i16(0xb200, 0x100)
    p.put_i16(0xb202, 0x7000)
    p.put_i16(0x22b6, 320)
    p.put_i16(0x22b8, 175)
    p.write(0xa338, struct.pack('<H', 0x7000))
    p.put_i16(0xd780, 0)
    p.uc.mem_write(fp.BASE+0x8d13, b'\xa1\x80\xd7\xc3')
    for routine in (0x8815, 0x8876, 0x0f8a, 0x8766, 0x8bce, 0x8a45, 0xa150, 0x9673, 0x6b37):
        p.uc.mem_write(fp.BASE+routine, b'\xc3')
    p.frames, p.frame_limit = [], frames
    for reg, value in ((UC_X86_REG_CS, fp.LOAD_SEG), (UC_X86_REG_DS, fp.DS_SEG),
                       (UC_X86_REG_ES, fp.DS_SEG), (UC_X86_REG_SS, fp.SS_SEG),
                       (UC_X86_REG_ESP, 0xf000), (UC_X86_REG_EIP, 0x4110)):
        p.uc.reg_write(reg, value)
    p.uc.mem_write(fp.Probe.linear(fp.SS_SEG, 0xf000), struct.pack('<H', fp.RET_IP))
    p.returned = False
    p.uc.emu_start(fp.BASE+0x4110, 0, count=10_000_000)
    if not p.returned or len(p.frames) != frames:
        raise AssertionError(f'original selector returned={p.returned}, frames={len(p.frames)}')
    return p.frames

def main():
    frames = 128
    expected = native(frames)
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    run = subprocess.run([str(ROOT/'target/debug/examples/level_selector_queue_trace'), str(frames)],
                         env=env, capture_output=True, text=True, check=True)
    actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(actual) != frames:
        raise AssertionError('Rust frame count mismatch')
    for i, (left, right) in enumerate(zip(expected, actual), 1):
        if left != right:
            first = next((k for k, (a, b) in enumerate(zip(left, right)) if a != b), min(len(left), len(right)))
            raise AssertionError(f'frame={i}, first difference={first}, DOS={left[first:first+12]}, Rust={right[first:first+12]}')
    face_count = sum(frame[0] for frame in expected)
    if min(frame[0] for frame in expected) == 0:
        raise AssertionError('selector model queue unexpectedly empty')
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'frames': frames, 'mismatches': 0,
              'faces': face_count,
              'scope': 'Original 4110 selector model and observer rotation, projection and queue; 128 consecutive frames; original model held locally; text, VGA and audio suppressed.'}
    out = ROOT/'out/verification/mission-trace/level-selector-queue-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
