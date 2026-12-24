#!/usr/bin/env python3
"""Compare title/score carousel transitions to original 5419 instructions."""
import hashlib
import importlib.util
import json
import random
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
if image[header+0x55b7:header+0x55e0] != p.initial_image[0x55b7:0x55e0]:
    raise RuntimeError('unexpected relocation in title/score cycle')

def hook(uc, address, _size, _data):
    if address == fp.BASE+0x5528:
        p.returned = True
        uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE, hook)

def native(screen, counter):
    en.init(p)
    p.put_i16(0x2bf8, screen)
    p.put_i16(0x3bc9, counter)
    p.call(0x55b7)
    return [p.i16(0x2bf8), p.i16(0x3bc9)]

def main():
    rng = random.Random(206)
    counters = [-32768, -1, 0, 1, 199, 200, 201, 202, 32767]
    counters += [rng.randint(-32768, 32767) for _ in range(800)]
    rows = [(screen, counter) for screen in (0, 1) for counter in counters]
    expected = [native(*row) for row in rows]
    requests = [f'menu_cycle {screen} {counter}' for screen, counter in rows]
    payload = '\n'.join(requests)+'\n'
    for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
        actual = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        if actual != expected:
            i = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b), min(len(expected), len(actual)))
            raise AssertionError(f'{name} mismatch at {rows[i]}: DOS={expected[i]} result={actual[i]}')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-title-cycle-v206.txt'
    fixture.write_text('# DOS 55b7 title/score timer cycle\n'+
                       ''.join(f'{q}\t{a[0]} {a[1]}\n' for q, a in list(zip(requests, expected))[::8]))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'vectors': len(rows), 'mismatches': 0,
              'scope': 'Original 55b7 title/score counter transition compared with Lean and Rust; synthetic signed timer counter, no real-time interrupt or menu rendering.'}
    out = ROOT/'out/verification/mission-trace/title-cycle-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
