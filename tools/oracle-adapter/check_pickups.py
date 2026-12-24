#!/usr/bin/env python3
"""CPU comparison for DOS normal-mode pickup spawn and update."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(s);s.loader.exec_module(en);fp=en.fp
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
for a,b in [(0x6c79,0x703b),(0x9d4b,0x9d71)]:
    if image[h+a:h+b] != p.initial_image[a:b]:raise RuntimeError(f'code relocation in {a:x}')
BASE=0xc28c

def initialise(w):
    en.init(p);en.put_entity(p,BASE,w[:22]);p.write(BASE+0x58,struct.pack('<H',0x6f92))
    p.put_i16(BASE+0x64,12);p.put_i16(0x2ae8,0);p.put_i16(0x2aca,0)
    p.write(0xa338,struct.pack('<H',0x7000))

def spawn(w):
    initialise(w);p.put_i16(0x2b80,w[22]);p.write(0xaef8,struct.pack('<I',w[23]));p.call(0x6c79)
    return en.get_entity(p,BASE)+[p.i16(0x2b80),struct.unpack('<I',p.read(0xaef8,4))[0],int(w[19]==0)]

def update(w):
    initialise(w);p.put_v64(0x22d2,w[22:25]);p.put_i16(0xb20e,w[25]);p.put_i16(0x2ae6,int(not w[26]))
    for off,value in zip((0x2af0,0x2b8e,0x2b8c,0x2b8a),w[27:31]):p.put_i16(off,value)
    before=p.i16(BASE);p.call(0x6e6a)
    collected=int(before>0 and p.i16(BASE)==0 and p.i16(BASE+0x32)>6 and w[25]==0 and w[26]!=0)
    return en.get_entity(p,BASE)+[p.i16(x) for x in (0x2af0,0x2b8e,0x2b8c,0x2b8a)]+[collected]

rng=random.Random(62139);requests=[];expected=[]
base=en.seed_entity(active=0,phase=0,scale=0,forward=(0,0,16384),right=(16384,0,0),up=(0,16384,0),speed=0,turn=0,limit=0,accel=0)
for i in range(1024):
    body=base.copy();body[19]=[0,0,0,1,-1][i%5];body[21]=[-1,0,64,65][i%4]
    w=body+[[-32768,-1,0,1,2,3,32767][i%7],rng.randrange(2**32)]
    requests.append('pickup_spawn '+' '.join(map(str,w)));expected.append(spawn(w))
for i in range(1280):
    body=base.copy();body[19]=[-1,0,1,2,3,4][i%6];body[21]=[-1,0,63,64,65][i%5]
    delta=[0,1,127,128,511,512,1000,10000,32000,64000][(i//6)%10]
    body[0]=delta*65536
    w=body+[0,0,0,[-1,0,1][(i//60)%3],int((i//180)%2==0),
       [0,1,24,32,32767][i%5],[0,15,29,32,32767][i%5],[0,100,3800,4096,32767][i%5],[0,100,250,256,32767][i%5]]
    requests.append('pickup '+' '.join(map(str,w)));expected.append(update(w))
payload='\n'.join(requests)+'\n'
rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
assert len(requests)==len(rust)==len(lean)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
    r=[int(x) for x in r.split()];l=[int(x) for x in l.split()]
    if r!=want or l!=want:errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(requests),'mismatches':len(errors),'examples':errors[:6],
 'scope':'Isolated 6c79 and normal 6e6a; observer basis zero suppresses rendering and its RNG effects; sound off; not full game.'}
(ROOT/'out/verification/spatial-raiders/pickup-oracle.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if errors:raise SystemExit(1)
fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-pickups-v206.txt'
subset=list(zip(requests,expected));picked=subset[:64]+subset[1024::19][:64]
fixture.write_text('# Isolated DOS normal-mode pickup spawn and update\n'+''.join(r+'\t'+' '.join(map(str,w))+'\n' for r,w in picked))
