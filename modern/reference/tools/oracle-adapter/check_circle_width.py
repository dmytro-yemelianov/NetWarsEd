#!/usr/bin/env python3
"""Compare DOS 9566 lookup with Lean and Rust for every input word."""
import bisect
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn.x86_const import UC_X86_REG_AX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT/'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
if image[header+0x9566:header+0x9585] != p.initial_image[0x9566:0x9585]:
    raise RuntimeError('unexpected relocation in width lookup')
table = list(struct.unpack('<256H', p.read(0x20aa, 512)))
if table != [(i*3//4)**2 for i in range(256)]:
    raise AssertionError('unexpected original width table')
values = list(range(65536)) + [-1, -32768, -65536, 65536, 2**31-1, -2**31]
expected = [bisect.bisect_right(table, value & 0xffff)-1 for value in values]
rng = random.Random(206)
native_values = sorted(set([0,1,65535]+table+[min(65535,n+1) for n in table]+[rng.randrange(65536) for _ in range(1000)]))
for value in native_values:
    p.call(0x9566, [value])
    actual = p.uc.reg_read(UC_X86_REG_AX)&0xffff
    want = bisect.bisect_right(table,value)-1
    if actual != want:
        raise AssertionError(f'DOS {value}: {actual} != {want}')
requests = [f'circle_width {value}' for value in values]
payload = '\n'.join(requests)+'\n'
for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),
                      ('Rust', [str(ROOT/'target/debug/examples/probe')])):
    run = subprocess.run(command,input=payload,text=True,capture_output=True,check=True)
    actual = list(map(int,run.stdout.splitlines()))
    if actual != expected:
        i = next((i for i,(a,b) in enumerate(zip(expected,actual)) if a != b), min(len(actual),len(expected)))
        raise AssertionError(f'{name} mismatch at {values[i]}')
fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-circle-width-v206.txt'
fixture.write_text('# DOS 9566 original aspect-corrected square lookup\n'+
                   ''.join(f'{q}\t{n}\n' for q,n in list(zip(requests,expected))[::257]))
report = {'source_sha256':hashlib.sha256(image).hexdigest(),'native_cases':len(native_values),
          'input_words':65536,'mismatches':0,
          'scope':'Original 9566 instructions on sampled values, original 256-word table checked, every unsigned input compared with executable Lean and generated Rust; no drawing.'}
out = ROOT/'out/verification/mission-trace/circle-width-report.json'
out.write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report))
