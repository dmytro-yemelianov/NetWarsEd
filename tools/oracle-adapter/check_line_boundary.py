#!/usr/bin/env python3
"""Compare native 1050 clipping arithmetic with executable Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn.x86_const import UC_X86_REG_AX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
probe = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x1050, 0x10ed), (0xb582, 0xb630), (0xb8a7, 0xb8be)):
    if image[header + start:header + end] != probe.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
rng = random.Random(206)
values = [-32768, -321, -320, -175, -1, 0, 1, 174, 319, 320, 32767]
cases = [(x, a, x, b, boundary) for x in values for a, b, boundary in
         [(-32768, 32767, -320), (32767, -32768, 319), (0, 0, 0)]]
cases += [tuple(rng.choice(values) if rng.randrange(4) == 0 else rng.randint(-32768, 32767)
                for _ in range(5)) for _ in range(3000)]
expected = []
for case in cases:
    probe.call(0x1050, list(case))
    n = probe.uc.reg_read(UC_X86_REG_AX) & 0xffff
    expected.append(n if n < 32768 else n - 65536)
requests = ['line_boundary ' + ' '.join(map(str, case)) for case in cases]
payload = '\n'.join(requests) + '\n'
for name, command in (('Lean', [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']),
                      ('Rust', [str(ROOT / 'target/debug/examples/probe')])):
    run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
    actual = list(map(int, run.stdout.splitlines()))
    if actual != expected:
        i = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b), min(len(actual), len(expected)))
        raise AssertionError(f'{name} mismatch for {cases[i]}: DOS {expected[i]} versus {actual[i]}')
fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-line-boundary-v206.txt'
fixture.write_text('# Original DOS 1050 line/boundary interpolation\n' +
                   ''.join(f'{request}\t{value}\n' for request, value in list(zip(requests, expected))[::10]))
report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'cases': len(cases), 'mismatches': 0,
          'scope': 'Original 1050 signed 16-bit differences and separate truncating divisions versus executable Lean and generated Rust.'}
output = ROOT / 'out/verification/mission-trace/line-boundary-report.json'
output.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
