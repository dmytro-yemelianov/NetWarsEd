#!/usr/bin/env python3
"""Compare DOS radar marker projection with executable Lean IR and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x2fb7:header+0x302a]!=p.initial_image[0x2fb7:0x302a]:
    raise RuntimeError('unexpected relocation in radar routine')
p.uc.mem_write(fp.BASE+0x8a45,b'\xc3')
p.uc.mem_write(fp.BASE+0x8766,b'\xc3')
p.observations=[]
def hook(uc,address,_size,_data):
    if address in (fp.BASE+0x8a45,fp.BASE+0x8766):
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
        ss=uc.reg_read(UC_X86_REG_SS)
        n=5 if address==fp.BASE+0x8a45 else 3
        args=struct.unpack('<'+'h'*n,bytes(uc.mem_read((ss<<4)+sp+2,n*2)))
        p.observations.append((address-fp.BASE,args))
p.uc.hook_add(UC_HOOK_CODE,hook)

def native(w):
    p.put_v16(0xd800,w[:3])
    p.put_i16(0x2acc,w[4])
    p.put_i16(0x2ace,232)
    p.put_i16(0x2ad0,110)
    p.observations=[]
    p.call(0x2fb7,[0xd800,w[3],10])
    if not p.observations: return [0,0,0,0]
    if len(p.observations)!=2: raise AssertionError('unexpected radar calls')
    (line, a),(marker,b)=p.observations
    if line!=0x8a45 or marker!=0x8766 or a[0]!=a[2] or b!=(a[2],a[3],a[4]):
        raise AssertionError('unexpected radar primitive sequence')
    return [1,a[0],a[1],a[3]]

def main():
    rng=random.Random(0x206)
    rows=[]
    for level in range(-6,3):
        for scale in range(-10,11):
            for v in (-32768,-16385,-1,0,1,16384,32767):
                rows.append([v,-v-1,v,scale,level])
    for _ in range(3000):
        rows.append([rng.randint(-32768,32767) for _ in range(3)]+[rng.randint(-40,40),rng.randint(-8,4)])
    requests=['radar_blip '+' '.join(map(str,row)) for row in rows]
    expected=[native(row) for row in rows]
    payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        output=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
        if len(output)!=len(rows): raise AssertionError(f'{name} omitted results')
        for q,e,a in zip(requests,expected,output):
            actual=list(map(int,a.split()))
            if e!=actual: raise AssertionError(f'{name}: {q}: DOS {e}, actual {actual}')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-radar-blip-v206.txt'
    fixture.write_text('# Original 2fb7 with synthetic view-space coordinates\n'+''.join(q+'\t'+' '.join(map(str,e))+'\n' for q,e in list(zip(requests,expected))[::20]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),
            'visible':sum(e[0] for e in expected),'mismatches':0,
            'scope':'Actual 2fb7 with synthetic cached projection words, radar zoom and fixed center; primitive calls intercepted before VGA rasterization.'}
    out=ROOT/'out/verification/mission-trace/radar-blip-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__': main()
