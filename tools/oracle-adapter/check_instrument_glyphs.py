#!/usr/bin/env python3
"""Compare V and S line calls from the real DOS instrument routine."""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP,UC_X86_REG_SS
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
original=image[header+0x250f:header+0x2cc6]
loaded=bytearray(p.initial_image[0x250f:0x2cc6])
loaded[0x2537-0x250f]=original[0x2537-0x250f]
if original!=loaded:raise RuntimeError('unexpected HUD relocation')
p.uc.mem_write(fp.BASE+0x2537,original[0x2537-0x250f:0x2538-0x250f])
for routine in (0x8a45,0x8bce,0xa150):p.uc.mem_write(fp.BASE+routine,b'\xc3')
p.write(0xa338,struct.pack('<H',0xa33b))
for off,value in ((0x2aa6,4),(0x2aaa,10),(0x2aa8,12),(0x2ac6,0),(0x2ae6,0),(0x22aa,0),(0x2b84,0),(0x2b8e,0)):
    p.put_i16(off,value)
p.capture=False
p.lines=[]
def hook(uc,address,_size,_data):
    if address==fp.BASE+0x6a2a:p.capture=True
    elif address==fp.BASE+0x6b36:p.capture=False
    elif address==fp.BASE+0x8a45 and p.capture:
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
        ss=uc.reg_read(UC_X86_REG_SS)
        p.lines.extend(struct.unpack('<5h',bytes(uc.mem_read((ss<<4)+sp+2,10))))
p.uc.hook_add(UC_HOOK_CODE,hook)
def main():
    rng=random.Random(206)
    rows=[]
    for _ in range(200):
        values=[rng.randint(-112,144),rng.randint(1,32),rng.randint(-32768,32767),rng.randint(-32768,32767),rng.randint(-32768,32767),rng.randint(0,256),rng.randint(0,4096)]
        for off,value in zip((0x2aec,0x2af0,0xc052,0xc054,0xc056,0x2b8a,0x2b8c),values):p.put_i16(off,value)
        p.lines=[];p.capture=False;p.call(0x250f)
        rows.append([len(p.lines)//5]+p.lines)
    run=subprocess.run([str(ROOT/'target/debug/examples/classic_vector_font_probe')],input='hud 0 0 0 0 00\n'*len(rows),text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(rows)!=len(actual):raise AssertionError('omitted response')
    for i,(native,rust) in enumerate(zip(rows,actual)):
        if native!=rust:raise AssertionError(f'case {i}: DOS {native} != Rust {rust}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'line_calls':sum(r[0] for r in rows),'mismatches':0,
            'scope':'Original 250f V/S glyph lines from 6a2a under synthetic HUD inputs; before VGA and clipping.'}
    (ROOT/'out/verification/mission-trace/instrument-glyphs-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
