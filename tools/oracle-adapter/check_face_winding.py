#!/usr/bin/env python3
"""Compare original DOS projected-face winding instructions with Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_BP, UC_X86_REG_SI

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x0b1f, 0x0bd2), (0xb8a7, 0xb8e0)):
    if image[header + start:header + end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
p.result = None


def hook(uc, address, _size, _data):
    if address in (fp.BASE + 0x0bd2, fp.BASE + 0x0db3):
        p.result = int(address == fp.BASE + 0x0bd2)
        p.returned = True
        uc.emu_stop()


p.uc.hook_add(UC_HOOK_CODE, hook)


def native(values):
    for i in range(3):
        p.put_i16(0xb04c + 2*i, values[i])
        p.put_i16(0xb0ac + 2*i, values[i+3])
        p.put_i16(0xd004 + 2*i, i)
    p.uc.reg_write(UC_X86_REG_BP, 0xe000)
    p.uc.reg_write(UC_X86_REG_SI, 0xd000)
    p.result = None
    p.call(0x0b1f)
    assert p.result is not None
    return str(p.result)


def main():
    rng = random.Random(0x206)
    vectors = [
        [0, 100, 0, 0, 0, 100],
        [0, 0, 100, 0, 100, 0],
        [0, 1, 2, 0, 1, 2],
        [-32768, 32767, 0, 32767, -32768, 0],
    ]
    vectors.extend([[rng.randint(-32768, 32767) for _ in range(6)] for _ in range(2000)])
    vectors.extend([[rng.randint(-600, 600) for _ in range(6)] for _ in range(1000)])
    records = [('face_winding ' + ' '.join(map(str, v)), native(v)) for v in vectors]
    request = ''.join(f'{q}\n' for q, _ in records)
    for name, command in (
        ('Lean', [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']),
        ('Rust', [str(ROOT / 'target/debug/examples/probe')]),
    ):
        run = subprocess.run(command, input=request, capture_output=True, text=True, check=True)
        actual = run.stdout.splitlines()
        if len(actual) != len(records):
            raise AssertionError(f'{name} returned {len(actual)} rows')
        for (q, expected), got in zip(records, actual):
            if got != expected:
                raise AssertionError(f'{name}: {q}: DOS {expected}, got {got}')
    fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-face-winding-v206.txt'
    fixture.write_text('# DOS 0b1f projected-face winding, signed screen words\n' +
                       f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                       ''.join(f'{q}\t{a}\n' for q, a in records[:4] + records[4::24]))
    report = {'vectors': len(records), 'mismatches': 0,
              'source_sha256': hashlib.sha256(image).hexdigest(),
              'scope': 'Original 0b1f..0bd2/0db3 with preprojected signed words, first three vertices only; no full renderer or VGA.'}
    out = ROOT / 'out/verification/classic-models/face-winding-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
