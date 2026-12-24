#!/usr/bin/env python3
"""Compare DOS score, stage completion and slot resets to Lean/Rust."""
import hashlib, importlib.util, json, random, struct, subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EIP,UC_X86_REG_ESP,UC_X86_REG_BP
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py');en=importlib.util.module_from_spec(s);s.loader.exec_module(en);fp=en.fp
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
for a,b in [(0x43a2,0x43f4),(0x45c6,0x462e),(0x5ce6,0x5d86),(0x7718,0x786e)]:
 if image[h+a:h+b]!=p.initial_image[a:b]:raise RuntimeError(f'relocation in {a:x}')
bonus=[0]
def hook(uc,address,size,_):
 if address==fp.BASE+0xa150:
  sp=uc.reg_read(UC_X86_REG_ESP)&0xffff;ret=struct.unpack('<H',bytes(uc.mem_read(fp.Probe.linear(fp.SS_SEG,sp),2)))[0]
  uc.reg_write(UC_X86_REG_ESP,sp+2);uc.reg_write(UC_X86_REG_EIP,ret)
 elif address==fp.BASE+0x43d6:
  bp=uc.reg_read(UC_X86_REG_BP)&0xffff;bonus[0]=struct.unpack('<i',bytes(uc.mem_read(fp.Probe.linear(fp.SS_SEG,bp-4),4)))[0]
 elif address==fp.BASE+0x43f4:
  p.returned=True;uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE,hook)
def init(score=0):
 en.init(p);p.put_i16(0x2aea,0);p.write(0x2af2,struct.pack('<i',score));p.write(0xa338,struct.pack('<H',0x7000))
def score():return struct.unpack('<i',p.read(0x2af2,4))[0]
def native_score(old,delta):
 init(old);p.call(0x45c6,[delta&65535,(delta>>16)&65535]);return [score()]
def native_finish(stage,linked,old,shield):
 init(old);p.put_i16(0xbf88,stage);p.put_i16(0xc708,linked);p.put_i16(0x2af0,shield);bonus[0]=0;p.call(0x43a2)
 return [score(),p.i16(0x2af0),bonus[0]]
def native_enemy(w):
 init();en.put_entity(p,0xc388,w);p.call(0x5ce6);return en.get_entity(p,0xc388)
def native_linked(w,restore):
 init();en.put_entity(p,0xccf2,w)
 if restore:p.call(0x7718)
 p.call(0x773e);return en.get_entity(p,0xccf2)
def enemy_score(old,kind):
 init(old);p.put_i16(0x2b8a,0);p.put_i16(0xbd68,24)
 p.put_v64(0xbd6a,[0,0,0]);p.put_v64(0xbd82,[0,0,0]);p.put_v16(0xbd9a,[0,0,16384]);p.put_v16(0xbda0,[16384,0,0]);p.put_v16(0xbda6,[0,16384,0])
 enemy=en.seed_entity(pos=(0,0,0),active=kind,phase=0);en.put_entity(p,0xc388,enemy);p.put_i16(0xc3ee,1);p.call(0x3114)
 assert p.i16(0xc3e2)==-1
 return [score()]
def missile_kill_score(old,kind):
 init(old)
 enemy=en.seed_entity(pos=(0,0,0),active=kind,phase=0);en.put_entity(p,0xc388,enemy);p.put_i16(0xc3ee,1)
 missile=en.seed_entity(pos=(0,0,0),active=1,phase=0,speed=1600,turn=128,limit=1600,accel=100)
 en.put_entity(p,0xcb32,missile);p.write(0xcba0,struct.pack('<H',0xc388));p.put_i16(0xcb96,12)
 p.call(0x66f0);assert p.i16(0xc3e2)==-1
 return [score()]
def intercept_score(old):
 init(old);p.put_i16(0xbd68,24)
 p.put_v64(0xbd6a,[0,0,0]);p.put_v64(0xbd82,[0,0,0]);p.put_v16(0xbd9a,[0,0,16384]);p.put_v16(0xbda0,[16384,0,0]);p.put_v16(0xbda6,[0,16384,0])
 body=en.seed_entity(pos=(0,0,0),active=1,phase=0);en.put_entity(p,0xc752,body)
 p.call(0x3114);assert p.i16(0xc7ac)==-1
 return [score()]
rng=random.Random(20261028);requests=[];expected=[]
def add(command,w,result):requests.append(command+' '+' '.join(map(str,w)));expected.append(result)
values=[-2147483648,-1000001,-1,0,1,999999,1000000,1000001,1999999,2147483647]
for _ in range(720):
 a=rng.choice(values+[rng.randrange(-2147483648,2147483648)]);d=rng.choice(values+[rng.randrange(-2147483648,2147483648)])
 add('score_add',[a,d],native_score(a,d))
for i in range(400):
 stage=rng.choice([-32768,-1,0,1,3,7,13,32767]);linked=rng.choice([-32768,-1,0,1,5,6,32767]);old=rng.choice(values);shield=rng.choice([-32768,-1,0,1,24,32,32767])
 add('finish_stage',[stage,linked,old,shield],native_finish(stage,linked,old,shield))
for kind in range(1,5):
 for old in [0,999900,1000000,-1,2147483647]:
  add('enemy_score',[old,kind],enemy_score(old,kind));add('enemy_score',[old,kind],missile_kill_score(old,kind))
for old in [0,999975,1000000,-1,2147483647]:add('score_add',[old,25],intercept_score(old))
# Determine the actual original first object home with the original initializer.
init();p.call(0x7718);p.call(0x773e);home=p.v64(0xccf4)
for i in range(256):
 body=en.seed_entity(pos=(rng.randrange(-100000000,100000000),17,-31),forward=(0,0,-16384),right=(-16384,0,0),up=(0,16384,0),
  pitch=rng.randrange(-300,300),roll=rng.randrange(-300,300),yaw=rng.randrange(-300,300),speed=rng.randrange(-1000,1000),turn=32,limit=700,accel=10,
  active=[-1,0,1,4][i%4],phase=[-1,0,1,3][i%4],scale=[-5,0,10,64][i%4])
 add('reset_enemy',body,native_enemy(body))
 restore=i%2;add('reset_linked',body+home+[restore],native_linked(body,restore))
payload='\n'.join(requests)+'\n';rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines();lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines();assert len(requests)==len(rust)==len(lean)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
 r=[int(x) for x in r.split()];l=[int(x) for x in l.split()]
 if r!=want or l!=want:errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(requests),'mismatches':len(errors),'examples':errors[:8], 'scope':'45c6 score, 43a2 before interstage display, 3114 gun kills, 5ce6 and 7718/773e; text formatting intercepted, sound off; not full game.'}
(ROOT/'out/verification/spatial-raiders/interstage-oracle.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if errors:raise SystemExit(1)
fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-interstage-v206.txt';pairs=list(zip(requests,expected));picked=pairs[:720:8]+pairs[720:1120:5]+pairs[1120:1165]+pairs[1165::8]
fixture.write_text('# Original DOS score and interstage slot resets, isolated\n'+''.join(q+'\t'+' '.join(map(str,w))+'\n' for q,w in picked))
