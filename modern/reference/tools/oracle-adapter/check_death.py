#!/usr/bin/env python3
"""Compare post-death controller and bounded countdown to DOS v2.06."""
import hashlib
import importlib.util
import itertools
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('ram',ROOT/'tools/oracle-adapter/check_spatial_ramming.py')
ram=importlib.util.module_from_spec(s);s.loader.exec_module(ram);fp=ram.fp
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();header=struct.unpack_from('<H',image,8)[0]*16
for a,b in ((0x1f3e,0x250f),(0x4761,0x488e)):
    if image[header+a:header+b]!=p.initial_image[a:b]: raise RuntimeError(f'relocation in {a:04x}..{b:04x}')

def skip_text(uc,address,size,_):
    if address==fp.BASE+0x8bce:
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
        ret=struct.unpack('<H',bytes(uc.mem_read(fp.Probe.linear(fp.SS_SEG,sp),2)))[0]
        uc.reg_write(UC_X86_REG_ESP,sp+2);uc.reg_write(UC_X86_REG_EIP,ret)
p.uc.hook_add(UC_HOOK_CODE,skip_text)
def native_countdown(value):
    p.reset();p.put_i16(0x2ae8,0);p.put_i16(0x2af0,0);p.put_i16(0x325a,value)
    p.write(0xa338,struct.pack('<H',0x7000));p.put_i16(0x2bd0,1);p.put_i16(0x2af4,0)
    p.write(0x3b63,bytes([0x80 if value>0 else 0]));p.put_i16(0x3bd5,0x81 if value>0 else 0)
    p.call(0x4761)
    if value>0: assert p.read(0x3b63,1)==b'\0' and p.i16(0x3bd5)==0
    return [p.i16(0x325a),int(value<=0)]

requests=[];expected=[]
for value in [-32768,-2,-1,0,1,2,63,64,65,32767]:
    requests.append(f'death_countdown {value}');expected.append(native_countdown(value))
base=[0,0,0,1000,-500,250,0,0,16384,16384,0,0,0,16384,0,0,0,40,1]
flags=list(itertools.product((0,1),repeat=7))
for lock,rates in ((0,(9,-10,11)),(1,(9,-10,11)),(48,(-9,10,-11)),(-1,(-9,10,-11))):
    state=base+[0,lock,48,*rates,1]
    for keys in flags:
        line='pilot '+' '.join(map(str,state+list(keys)))
        out=[int(x) for x in ram.pilot_words(p,line.split(),active=0).split()]
        requests.append('dead_pilot '+line.removeprefix('pilot '));expected.append(out);state=out[:26]
payload='\n'.join(requests)+'\n'
rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
assert len(requests)==len(rust)==len(lean)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
    r=[int(x) for x in r.split()];l=[int(x) for x in l.split()]
    if r!=want or l!=want: errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(requests),'mismatches':len(errors),'examples':errors[:6],
 'scope':'Original 1f3e at shields=0 and 4761 countdown with text drawing intercepted, no score exit or acknowledgement; not complete game.'}
(ROOT/'out/verification/spatial-raiders/death-oracle.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if errors: raise SystemExit(1)
fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-death-v206.txt'
subset=list(zip(requests,expected));picked=subset[:10]+subset[10::4]
fixture.write_text('# Original DOS 1f3e dead controller and 4761 countdown, isolated\n'+''.join(r+'\t'+' '.join(map(str,w))+'\n' for r,w in picked))
