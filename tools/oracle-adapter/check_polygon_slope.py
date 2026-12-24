#!/usr/bin/env python3
"""Compare native 0714 edge slopes with executable Lean and generated Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_DX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
probe = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x0714, 0x073e), (0xb582, 0xb630)):
    if image[header + start:header + end] != probe.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

rng = random.Random(206)
edges = [(x0, y0, x1, y1) for x0 in (-32768, -1, 0, 1, 32767)
         for x1 in (-32768, -1, 0, 1, 32767)
         for y0, y1 in ((0, 1), (1, 0), (-32768, 32767), (32767, -32768), (-200, 175))]
while len(edges) < 2500:
    edge = tuple(rng.randint(-32768, 32767) for _ in range(4))
    if edge[1] != edge[3]:
        edges.append(edge)
expected = []
for edge in edges:
    probe.call(0x0714, list(edge))
    value = (probe.uc.reg_read(UC_X86_REG_AX) & 0xffff) | ((probe.uc.reg_read(UC_X86_REG_DX) & 0xffff) << 16)
    expected.append(value if value < 2**31 else value - 2**32)
requests = ['polygon_slope ' + ' '.join(map(str, edge)) for edge in edges]
payload = '\n'.join(requests) + '\n'
for name, command in (('Lean', [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']),
                      ('Rust', [str(ROOT / 'target/debug/examples/probe')])):
    run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
    actual = list(map(int, run.stdout.splitlines()))
    if actual != expected:
        i = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b), min(len(actual), len(expected)))
        raise AssertionError(f'{name} mismatch for {edges[i]}: DOS {expected[i]} versus {actual[i]}')
fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-polygon-slope-v206.txt'
fixture.write_text('# Original DOS 0714 signed edge slopes\n' +
                   ''.join(f'{request}\t{value}\n' for request, value in list(zip(requests, expected))[::10]))
report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'cases': len(edges), 'mismatches': 0,
          'scope': 'Original 0714 and signed 32-bit division versus executable Lean and generated Rust, including wrapped 16-bit differences; horizontal edges excluded.'}
output = ROOT / 'out/verification/mission-trace/polygon-slope-report.json'
output.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
