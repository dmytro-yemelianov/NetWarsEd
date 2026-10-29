#!/usr/bin/env python3
"""Compare DOS 250f instrument line calls with the Rust mission HUD."""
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
original=image[header+0x250f:header+0x2cc6]
loaded=bytearray(p.initial_image[0x250f:0x2cc6])
loaded[0x2537-0x250f]=original[0x2537-0x250f]
if original!=loaded: raise RuntimeError('unexpected HUD relocation')
p.uc.mem_write(fp.BASE+0x2537,original[0x2537-0x250f:0x2538-0x250f])
for routine in (0x8a45,0x6a2a,0x8bce,0xa150): p.uc.mem_write(fp.BASE+routine,b'\xc3')
p.capture=False
p.lines=[]
def hook(uc,address,_size,_data):
    if address==fp.BASE+0x2793: p.capture=True
    if address==fp.BASE+0x8a45 and p.capture:
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
        ss=uc.reg_read(UC_X86_REG_SS)
        p.lines.append(struct.unpack('<5h',bytes(uc.mem_read((ss<<4)+sp+2,10))))
p.uc.hook_add(UC_HOOK_CODE,hook)

def native(row):
    throttle,shield,right,up,forward,gun,boost=row
    for off,value in ((0x2aec,throttle),(0x2af0,shield),(0xc052,right),(0xc054,up),
                      (0xc056,forward),(0x2b8a,gun),(0x2b8c,boost),(0x2aa6,4),(0x2aaa,10),
                      (0x2aa8,12),(0x2ac6,0),(0x2ae6,0),(0x22aa,0),(0x2b84,0),(0x2b8e,0)):
        p.put_i16(off,value)
    p.write(0xa338,struct.pack('<H',0x7000))
    p.capture=False
    p.lines=[]
    p.call(0x250f)
    return [len(p.lines)]+[v for line in p.lines for v in line]

def main():
    rng=random.Random(0x206)
    rows=[]
    for throttle in (-112,-3,-2,-1,0,1,2,3,144):
        for shield in (0,1,16,31,32):
            for gun,boost in ((0,0),(1,1),(63,1023),(64,1024),(65,1025),(192,3072),(256,4096)):
                rows.append([throttle,shield,-31,37,-55,gun,boost])
    for _ in range(1000):
        rows.append([rng.randint(-112,144),rng.randint(0,32)]+[rng.randint(-32768,32767) for _ in range(3)]+[rng.randint(0,256),rng.randint(0,4096)])
    expected=[native(row) for row in rows]
    run=subprocess.run([str(ROOT/'target/debug/examples/instrument_probe')],input=''.join(' '.join(map(str,row))+'\n' for row in rows),text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(rows): raise AssertionError('omitted result')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:
            first=next((k for k,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))
            raise AssertionError(f'{row}: difference {first}, DOS={left[first:first+15]}, Rust={right[first:first+15]}')
    fixture=ROOT/'crates/netwars-client/tests/fixtures/dos-instruments-v206.txt'
    fixture.write_text('# synthetic throttle shields velocities gun boost TAB original 250f line calls\n'+''.join(' '.join(map(str,q))+'\t'+' '.join(map(str,a))+'\n' for q,a in list(zip(rows,expected))[::10]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),'lines':sum(x[0] for x in expected),'mismatches':0,
            'scope':'Original 250f normal color-mode instrument lines with synthetic values; excludes reticle, text, VGA and optional 2b84 indicator.'}
    out=ROOT/'out/verification/mission-trace/instruments-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__': main()
