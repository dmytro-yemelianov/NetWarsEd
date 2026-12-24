#!/usr/bin/env python3
"""Compare the nine original title model queues; geometry stays local."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
for start, end in ((0x4fbd, 0x5203), (0x073e, 0x0f8a), (0x8d92, 0x8f49)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def hook(uc, address, _size, _data):
    if address == fp.BASE+0x5522 and getattr(p, 'stop_title_setup', False):
        p.returned = True
        uc.emu_stop()
        return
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
    p.queues.append([len(seen)]+queue)
    if getattr(p, 'selector_target', 0):
        p.selector_count += 1
        if p.selector_count == p.selector_target:
            p.put_i16(0xd780, 27)
p.uc.hook_add(UC_HOOK_CODE, hook)

def native(frames, selector_frames):
    en.init(p)
    for off in (0x45bc, 0x5854, 0x5cfa, 0x61a0, 0x6646, 0x86d0):
        p.put_i16(off, 1)
    p.put_i16(0xbfce, 0xc00)
    p.put_v16(0xbffa, [0, 0, 16384])
    p.put_v16(0xc000, [16384, 0, 0])
    p.put_v16(0xc006, [0, 16384, 0])
    p.put_i16(0xb200, 0x100)
    p.put_i16(0xb202, 0x7000)
    p.write(0xa338, struct.pack('<H', 0xa33b))
    p.call(0x3c08)
    for routine in (0x0f8a, 0x8766, 0x8bce, 0x8a45, 0x6b37, 0xa150, 0x8815, 0x8876, 0x9673, 0x92ff):
        p.uc.mem_write(fp.BASE+routine, b'\xc3')
    if selector_frames:
        p.selector_target, p.selector_count, p.queues = selector_frames, 0, []
        p.put_i16(0xd780, 0)
        p.uc.mem_write(fp.BASE+0x8d13, b'\xa1\x80\xd7\xc3')
        p.call(0x4110)
        if p.selector_count != selector_frames:
            raise AssertionError('original selector frame count differed')
        p.selector_target = 0
        p.put_i16(0xd780, 0)
        p.put_i32(0x2af2, 0)
        p.put_i32(0x2bce, 1000)
        p.stop_title_setup = True
        p.call(0x5419)
        p.stop_title_setup = False
    result = []
    for _ in range(frames):
        p.queues = []
        p.call(0x4fbd)
        if len(p.queues) != 9:
            raise AssertionError(f'expected nine title queues, got {len(p.queues)}')
        result.append([9]+[v for queue in p.queues for v in queue])
    return result

def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    details = {}
    for selector_frames, frames in ((0, 128), (1, 32), (7, 32), (32, 32)):
        expected = native(frames, selector_frames)
        command = [str(ROOT/'target/debug/examples/title_queue_trace'), str(frames)]
        if selector_frames:
            command.append(str(selector_frames))
        run = subprocess.run(command, env=env, capture_output=True, text=True, check=True)
        actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        if len(actual) != frames:
            raise AssertionError('Rust frame count mismatch')
        for i, (left, right) in enumerate(zip(expected, actual), 1):
            if left != right:
                first = next((k for k, (a, b) in enumerate(zip(left, right)) if a != b), min(len(left), len(right)))
                raise AssertionError(f'selector={selector_frames}, frame={i}, first difference={first}, DOS={left[first:first+15]}, Rust={right[first:first+15]}')
        details[str(selector_frames)] = {'frames': frames, 'queues': frames*9}
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'scenarios': details, 'mismatches': 0,
              'scope': 'Original 4fbd nine title model rotations, projection and queues, including return from selector; original models held locally; text, VGA and audio suppressed.'}
    out = ROOT/'out/verification/mission-trace/title-queue-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
