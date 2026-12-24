#!/usr/bin/env python3
"""Compare boost controller, gun consumption and hit damage to DOS v2.06."""
import hashlib, importlib.util, itertools, json, struct, subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('ram',ROOT/'tools/oracle-adapter/check_spatial_ramming.py');ram=importlib.util.module_from_spec(s);s.loader.exec_module(ram);fp=ram.fp
s2=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py');en=importlib.util.module_from_spec(s2);s2.loader.exec_module(en)
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
for a,b in [(0x1f3e,0x250f),(0x302a,0x33db)]:
 if image[h+a:h+b]!=p.initial_image[a:b]:raise RuntimeError(f'relocation in {a:x}')
requests=[];expected=[]
flags=list(itertools.product((0,1),repeat=7))
base=[0,0,0,120*65536,-80*65536,400*65536,0,0,16384,16384,0,0,0,16384,0,0,0,120,0]
for boost,lock in [(0,0),(1,0),(2,0),(1024,0),(4096,0),(-1,0),(1024,48)]:
 state=base+[0,lock,0,9,-10,11,1]
 for keys in flags:
  words=state+list(keys);out=[int(x) for x in ram.pilot_words(p,('pilot '+' '.join(map(str,words))).split(),boost=boost).split()]
  requests.append('powered_pilot '+' '.join(map(str,state+[boost]+list(keys))));expected.append(out)
  state=out[:26];boost=out[26]
for boost in [0,1,2,3,4,1024,-1]:
 for x in [-33,-32,-31,0,31,32,33]:
  for y in [-33,0,33]:
   state=base.copy();state[3:6]=[x*65536,y*65536,40*65536];state[17]=0
   state += [0,0,0,0,0,0,1]
   keys=[0]*7;line='pilot '+' '.join(map(str,state+keys))
   out=[int(v) for v in ram.pilot_words(p,line.split(),boost=boost).split()]
   requests.append('powered_pilot '+' '.join(map(str,state+[boost]+keys)));expected.append(out)
for power in [-32768,-1,0,1,2,64,256,32767]:
 en.init(p);p.put_i16(0x2b8a,power);p.call(0x302a)
 requests.append(f'gun_charge {power}');expected.append([p.i16(0x2b8a)])
 for hp in [-32768,-1,0,1,2,3,10,32767]:
  en.init(p);p.put_i16(0x2b8a,power);p.put_i16(0xbd68,24)
  p.put_v64(0xbd6a,[0,0,0]);p.put_v64(0xbd82,[0,0,0]);p.put_v16(0xbd9a,[0,0,16384]);p.put_v16(0xbda0,[16384,0,0]);p.put_v16(0xbda6,[0,16384,0])
  enemy=en.seed_entity(pos=(0,0,0),active=2,phase=0);en.put_entity(p,0xc388,enemy);p.put_i16(0xc3ee,hp)
  p.write(0xa338,struct.pack('<H',0x7000));p.uc.mem_write(fp.BASE+0x45c6,b'\xc3')
  p.call(0x3114)
  requests.append(f'powered_gun {hp} 0 {power}');expected.append([p.i16(0xc3ee),p.i16(0xc3e2)])
payload='\n'.join(requests)+'\n';rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines();lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines();assert len(requests)==len(rust)==len(lean)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
 r=[int(x) for x in r.split()];l=[int(x) for x in l.split()]
 if r!=want or l!=want:errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(requests),'mismatches':len(errors),'examples':errors[:8], 'scope':'Original 1f3e with boost, 302a gun launch and 3114 gun impact; score formatter stubbed, sound off; not full game.'}
(ROOT/'out/verification/spatial-raiders/powered-oracle.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if errors:raise SystemExit(1)
fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-powered-v206.txt';pairs=list(zip(requests,expected));selected=pairs[:896:8]+pairs[896:1043:4]+pairs[1043:]
fixture.write_text('# Original DOS boosted control and gun behavior, isolated\n'+''.join(q+'\t'+' '.join(map(str,w))+'\n' for q,w in selected))
