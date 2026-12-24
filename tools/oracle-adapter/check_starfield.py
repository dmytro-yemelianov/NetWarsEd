#!/usr/bin/env python3
"""Compare DOS star projection, its original table, Lean and generated Rust."""
import hashlib
import importlib.util
import json
import random
import re
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP

ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(s);s.loader.exec_module(fp);fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();header=struct.unpack_from('<H',image,8)[0]*16
for start,end in ((0x46a3,0x4761),(0x8e8a,0x8f6d),(0x13522,0x13b22)):
    if image[header+start:header+end]!=p.initial_image[start:end]: raise RuntimeError('unexpected relocation')
table=list(struct.iter_unpack('<hhh',p.read(0x2302,1536)))
lean_text=(ROOT/'lean/NetWarsIR/StarTable.lean').read_text()
lean_table=[tuple(map(int,x)) for x in re.findall(r'\[(-?\d+), (-?\d+), (-?\d+)\]',lean_text)]
assert table==lean_table and len(table)==256
points=[]
def draw(uc,address,size,_):
    if address==fp.BASE+0x86f4:
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
        ret,x,y,_color=struct.unpack('<Hhhh',bytes(uc.mem_read(fp.Probe.linear(fp.SS_SEG,sp),8)))
        points.append([x,y])
        uc.reg_write(UC_X86_REG_ESP,sp+2)
        uc.reg_write(UC_X86_REG_EIP,ret)
p.uc.hook_add(UC_HOOK_CODE,draw)
def native(basis,star):
    p.reset();p.put_i16(0x22aa,1)
    p.put_v16(0x22ba,basis[:3]);p.put_v16(0x22c0,basis[3:6]);p.put_v16(0x22c6,basis[6:9])
    p.write(0x2302,struct.pack('<hhh',*star)+bytes(63*6))
    points.clear();p.call(0x46a3)
    if not points: return [0,0,0]
    assert len(points)==2 and points[1]==[points[0][0]+1,points[0][1]]
    return [1,*points[0]]

rng=random.Random(9172)
bases=[[0,0,16384,16384,0,0,0,16384,0], [16384,0,0,0,0,-16384,0,16384,0],
       [0,0,-16384,-16384,0,0,0,16384,0], [0,16384,0,16384,0,0,0,0,-16384]]
requests=[];expected=[]
for i in range(768):
    basis=bases[i%len(bases)]
    star=table[i%256] if i<512 else tuple(rng.randrange(-32768,32768) for _ in range(3))
    requests.append('star '+' '.join(map(str,basis+list(star))))
    expected.append(native(basis,star))
payload='\n'.join(requests)+'\n'
rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
assert len(rust)==len(lean)==len(requests)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
    r=[int(x) for x in r.split()];l=[int(x) for x in l.split()]
    if r!=want or l!=want: errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'source_sha256':hashlib.sha256(image).hexdigest(),'table_sha256':hashlib.sha256(p.initial_image[0x13522:0x13b22]).hexdigest(),
 'vectors':len(requests),'mismatches':len(errors),'examples':errors[:8],
 'scope':'DOS 46a3 with original math, a single isolated star, pixel drawing intercepted before clipping; not full VGA rendering.'}
(ROOT/'out/verification/spatial-raiders/star-oracle.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if errors: raise SystemExit(1)
(ROOT/'crates/netwars-spatial/tests/fixtures/dos-stars-v206.txt').write_text('# Original DOS 46a3 star projections, isolated pre-clipping\n'+
 ''.join(req+'\t'+' '.join(map(str,out))+'\n' for req,out in list(zip(requests,expected))[:128]))
