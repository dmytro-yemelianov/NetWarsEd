#!/usr/bin/env python3
"""Compare the 43a2 interstage model's rotation with Lean and Rust."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
assert spec and spec.loader
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H',image,8)[0]*16
for start,end in ((0x43a2,0x45c6),(0x8d92,0x8f49)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')


def hook(_uc, address, _size, _data):
    if address == fp.BASE+0x445c:
        for off, at in ((0xbffa,6),(0xc000,9),(0xc006,12)):
            p.put_v16(off,p.input[at:at+3])
    if address == fp.BASE+0x4590:
        p.write(0x3b63,b'\x80')
p.uc.hook_add(UC_HOOK_CODE,hook)


def native(state):
    en.init(p)
    p.write(0xa338,struct.pack('<H',0x7000))
    p.put_i16(0xc708,0)
    for routine in (0x8815,0x8876,0x082c,0x0f8a,0x8bce,0xa150,0x9673):
        p.uc.mem_write(fp.BASE+routine,b'\xc3')
    p.input=state
    p.call(0x43a2)
    out = state.copy()
    out[6:15]=p.v16(0xbffa)+p.v16(0xc000)+p.v16(0xc006)
    return out


def main():
    states = [[0,0,0,0,0,0,0,0,16384,16384,0,0,0,16384,0,0,0,0,0],
              [1,-2,3,4,-5,6,0,16384,0,16384,0,0,0,0,-16384,-12,23,144,2],
              [7,8,9,-10,11,-12,-16384,0,0,0,16384,0,0,0,-16384,4,-4,-112,0],
              [2**63-1,-2**63,1,-1,100,-200,8000,-6000,12000,-7000,14000,1000,10000,8000,-4000,-32768,32767,-2**31,-1]]
    requests, expected = [], []
    for state in states:
        for _ in range(128):
            requests.append('interstage_model '+' '.join(map(str,state)))
            state=native(state)
            expected.append(state)
    payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        result=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
        if len(result)!=len(requests): raise AssertionError(f'{name} omitted results')
        for request,want,row in zip(requests,expected,result):
            actual=list(map(int,row.split()))
            if actual!=want: raise AssertionError(f'{name}: {request}: DOS {want}, got {actual}')
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(requests),'mismatches':0,
            'scope':'Actual 43a2 model rotation with synthetic injected starting bases; text, sound and rasterization suppressed; not a full interstage display.'}
    out=ROOT/'out/verification/mission-trace/interstage-model-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-interstage-model-v206.txt'
    fixture.write_text('# Original 43a2 interstage model rotation, synthetic starting bases\n'+''.join(q+'\t'+' '.join(map(str,a))+'\n' for q,a in list(zip(requests,expected))[::4]))
    print(json.dumps(report))

if __name__ == '__main__': main()
