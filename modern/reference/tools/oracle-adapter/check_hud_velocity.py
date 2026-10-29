#!/usr/bin/env python3
"""Compare HUD's pre-correction velocity projections with DOS, Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn.x86_const import UC_X86_REG_AX

ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x8e8a:header+0x8eca]!=p.initial_image[0x8e8a:0x8eca]:
    raise RuntimeError('unexpected dot-product relocation')
def signed16(n): return ((n+32768)&65535)-32768

def native(w):
    p.put_v16(0xd800,[signed16(v>>16) for v in w[3:6]])
    out=[]
    for at in (9,12,6):
        p.put_v16(0xd806,w[at:at+3])
        p.call(0x8e8a,[0xd800,0xd806])
        out.append(signed16(p.uc.reg_read(UC_X86_REG_AX)))
    return out

def main():
    rng=random.Random(0x206)
    bases=[[0,0,16384,16384,0,0,0,16384,0],
           [11585,0,11585,11585,0,-11585,0,16384,0],
           [32767,-32768,32767,-32768,32767,-32768,32767,32767,-32768]]
    rows=[]
    for _ in range(2500):
        v=[rng.randrange(-2**63,2**63) for _ in range(3)]
        basis=rng.choice(bases) if rng.randrange(2) else [rng.randint(-32768,32767) for _ in range(9)]
        rows.append([0,0,0]+v+basis+[0,0,0,0])
    requests=['hud_velocity '+' '.join(map(str,w)) for w in rows]
    expected=[native(w) for w in rows]
    payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        output=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
        if len(output)!=len(rows): raise AssertionError(f'{name} omitted responses')
        for q,e,a in zip(requests,expected,output):
            actual=list(map(int,a.split()))
            if e!=actual: raise AssertionError(f'{name}: {q} DOS={e} actual={actual}')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-hud-velocity-v206.txt'
    fixture.write_text('# Original 8e8a pre-correction HUD velocity projections, synthetic\n'+''.join(q+'\t'+' '.join(map(str,a))+'\n' for q,a in list(zip(requests,expected))[::20]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),'mismatches':0,
            'scope':'Original 8e8a invoked with synthetic pre-correction velocity words and supplied basis; full-controller timing checked separately.'}
    out=ROOT/'out/verification/mission-trace/hud-velocity-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__': main()
