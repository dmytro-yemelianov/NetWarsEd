#!/usr/bin/env python3
"""Compare single-player death exit and score insertion with original DOS."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT / 'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for a, b in ((0x4761, 0x488e), (0x5419, 0x5522)):
    if image[header+a:header+b] != p.initial_image[a:b]:
        raise RuntimeError(f'unexpected code relocation at {a:04x}')

def stop(uc, address, _size, _data):
    if address == fp.BASE + 0x5522:
        p.returned = True
        uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE, stop)


def reset():
    en.init(p)
    p.put_i16(0x2ae8, 0)
    p.put_i16(0x2af0, 0)
    p.write(0xa338, struct.pack('<H', 0x7000))
    p.uc.mem_write(fp.BASE + 0x8bce, b'\xc3')
    p.uc.mem_write(fp.BASE + 0x9673, b'\xc3')


def death(w, mouse=False):
    countdown, score, threshold, ack = w
    reset()
    p.put_i16(0x325a, countdown)
    p.put_i32(0x2af2, score)
    p.put_i32(0x2bce, threshold)
    p.write(0x3b63, bytes([0x80 if ack and not mouse else 0]))
    p.put_i16(0x3bd5, int(bool(ack and mouse)))
    p.call(0x4761)
    returned = p.uc.reg_read(UC_X86_REG_AX) & 0xffff
    action = 0 if countdown > 0 else 2 if returned and score > threshold else 3 if returned else 1
    pending = int(p.read(0x3b63, 1) != b'\0' or p.i16(0x3bd5) != 0)
    return [p.i16(0x325a), p.i16(0x2af0), action, pending]


def insert(w):
    reset()
    for i, score in enumerate(w[:10]):
        p.put_i32(0x2bce + 4*i, score)
    p.put_i32(0x2af2, w[10])
    p.put_i16(0x2bf8, 0)
    # Skip keyboard initialization and name copies, not score computation.
    p.uc.mem_write(fp.BASE + 0x92ff, b'\xc3')
    p.uc.mem_write(fp.BASE + 0x8d13, b'\x31\xc0\xc3')
    p.uc.mem_write(fp.BASE + 0xad0d, b'\xc3')
    p.call(0x5419)
    return [p.i32(0x2bce + 4*i) for i in range(10)] + [int(p.i16(0x2bf8) == -1)]


requests, expected = [], []
for countdown in (-32768, -1, 0, 1, 2, 64, 32767):
    for score, threshold in ((-2147483648, 2147483647), (-1, 0), (0, 0), (1000, 1000),
                             (1001, 1000), (65535, 65536), (65536, 65535),
                             (2147483647, -2147483648)):
        for ack in (0, 1):
            for mouse in (False, True):
                w = [countdown, score, threshold, ack]
                requests.append('death_resolve ' + ' '.join(map(str, w)))
                expected.append(death(w, mouse))
rng = random.Random(0x4e574445)
boards = [[1000*i for i in range(1, 11)], [7]*10,
          [-2147483648, -65537, -1, 0, 0, 65535, 65536, 1000000, 2147483646, 2147483647]]
for _ in range(60):
    boards.append(sorted(rng.randrange(-2147483648, 2147483648) for _ in range(10)))
for board in boards:
    for score in (board[0], board[0]+1 if board[0] < 2147483647 else board[0],
                  board[4], board[-1], -2147483648, 2147483647):
        w = board + [score]
        requests.append('score_insert ' + ' '.join(map(str, w)))
        expected.append(insert(w))
payload = '\n'.join(requests) + '\n'
rust = subprocess.run([str(ROOT/'target/debug/examples/probe')], input=payload, text=True, capture_output=True, check=True).stdout.splitlines()
lean = subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay'], input=payload, text=True, capture_output=True, check=True).stdout.splitlines()
if len(rust) != len(requests) or len(lean) != len(requests):
    raise RuntimeError('backend response count differs')
errors = []
for request, want, r, l in zip(requests, expected, rust, lean):
    r, l = list(map(int, r.split())), list(map(int, l.split()))
    if want != r or want != l:
        errors.append({'request': request, 'dos': want, 'rust': r, 'lean': l})
report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'vectors': len(requests),
          'mismatches': len(errors), 'examples': errors[:8],
          'scope': 'Original single-player 4761 and score-list portion of 5419; text, audio, keyboard init and player-name copies intercepted; no high-score file persistence.'}
out = ROOT/'out/verification/mission-trace/death-resolution-report.json'
out.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report, separators=(',', ':')))
if errors:
    raise SystemExit(1)
fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-death-resolution-v206.txt'
observations = list(zip(requests, expected))
fixture.write_text('# Original DOS single-player death exit and high-score table insertion\n' +
                   ''.join(request + '\t' + ' '.join(map(str, values)) + '\n' for request, values in observations[::3]))
