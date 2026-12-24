#!/usr/bin/env python3
"""JSONL observation oracle for original NetWars NPC types 1, 3, and 4."""
from __future__ import annotations
import argparse, hashlib, importlib.util, json, struct, subprocess, sys
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location("enemies",ROOT/"tools/oracle-adapter/check_spatial_enemies.py")
assert spec and spec.loader
en=importlib.util.module_from_spec(spec); spec.loader.exec_module(en)
fp=en.fp; fp.SS_SEG=fp.DS_SEG
NPC,ENEMY,MISSILE,UPDATE=0xc388,0xc912,0xcb32,0x64fa
RUST=ROOT/"target/debug/examples/probe"; REPORT=ROOT/"out/verification/spatial-guards/oracle-report.json"; FIXTURE=ROOT/"crates/netwars-spatial/tests/fixtures/dos-guards-v206.txt"

def u32(p,o): return struct.unpack("<I",p.read(o,4))[0]
def put_u32(p,o,v):
 if not isinstance(v,int) or not 0<=v<=0xffffffff: raise fp.ProbeError("rng must be u32")
 p.write(o,struct.pack("<I",v))

def run(p,item):
 entity=item.get("entity")
 if not isinstance(entity,list) or len(entity)!=22: raise fp.ProbeError("entity must contain 22 words")
 if entity[19] not in (1,3,4): raise fp.ProbeError("entity active/type must be 1, 3, or 4")
 en.init(p) # fresh BSS, sound disabled, zero observer basis, b20e=1
 en.put_entity(p,NPC,entity)
 p.put_i16(NPC+0x66,int(item.get("hp",2))); p.put_v64(0x22d2,item.get("player_pos",[0,0,0]))
 p.put_i16(0xbd46,int(item.get("tick",0))&0xffff); put_u32(p,0xaef8,item.get("rng",1))
 # Caller-controlled target pointer is preserved as raw state; default null.
 p.write(NPC+0x6e,struct.pack("<H",int(item.get("target_ptr",0))&0xffff))
 before={"entity":en.get_entity(p,NPC),"hp":p.i16(NPC+0x66),"rng":u32(p,0xaef8)}
 p.call(UPDATE)
 return {"before":before,"after":{"entity":en.get_entity(p,NPC),"hp":p.i16(NPC+0x66),"rng":u32(p,0xaef8),"enemy_slots":[p.i16(ENEMY+i*0x44) for i in range(8)],"missile_slots":[p.i16(MISSILE+i*0x70) for i in range(4)],"player_hp":p.i16(0x2af0)}}

def guard(p,q):
 if len(q)!=31 or q[0]!="guard": raise fp.ProbeError("guard requires 30 words")
 w=list(map(int,q[1:])); entity=w[:22]
 if entity[19] not in (0,3): raise fp.ProbeError("guard entity active/type must be 0 or 3")
 en.init(p); en.put_entity(p,NPC,entity); p.write(NPC+0x58,struct.pack("<H",0x61a0)); p.put_i16(NPC+0x66,4)
 p.put_v64(0x22d2,w[22:25]);
 if not 0<=w[25]<=0xffff: raise fp.ProbeError("tick must be u16")
 p.write(0xbd46,struct.pack("<H",w[25])); p.put_v64(0x31d0,w[27:30])
 if not w[26]:
  for i in range(8): p.put_i16(ENEMY+i*0x44,1)
 p.call(UPDATE); out=en.get_entity(p,NPC); shot=[0]*15; fired=0
 if w[26] and p.i16(ENEMY)==24:
  fired=1; shot=p.v64(ENEMY+2)+p.v16(ENEMY+0x32)+p.v16(ENEMY+0x38)+p.v16(ENEMY+0x3e); p.call(0x9021,[ENEMY+0x32,0x22ea,12]); shot+=p.v64(0x22ea)
 return " ".join(map(str,out+[fired]+shot))

def check():
 if not RUST.is_file(): raise fp.ProbeError("missing Rust probe")
 p=fp.Probe(fp.default_image()); total=bad=0; examples=[]; good=[]
 def one(line,label):
  nonlocal total,bad
  dos=guard(p,line.split()).split(); r=subprocess.run([str(RUST)],input=line+"\n",text=True,capture_output=True)
  if r.returncode: raise fp.ProbeError(r.stderr.strip())
  rust=r.stdout.split(); total+=1
  if dos!=rust:
   bad+=1
   if len(examples)<12: examples.append({"label":label,"input":line,"dos":dos,"rust":rust})
  else: good.append((line,dos))
  return list(map(int,dos))
 base=[0,0,0,0,0,-16384,-16384,0,0,0,16384,0,0,0,0,700,32,1100,0,3,0,1]
 # Native-fed phase-0 traces across far/near/behind/vertical waypoints.
 ways=[(0,0,0),(0,0,300000000),(0,300000000,0),(0,0,-300000000),(300000000,0,0)]
 for n,way in enumerate(ways):
  state=base.copy()
  for step in range(84):
   out=one("guard "+" ".join(map(str,state+[0,0,0]+[65535 if step==0 else (n*80+step)&65535,step%2]+list(way))),f"trace-{n}-{step}")
   state=out[:22]
 # Single boundary inputs: alignment, signed speed/position, phase and pool.
 for phase in (0,1,-1):
  for speed in (-100,0,1,1100):
   for x in (-257,-256,-255,0,255,256,257):
    s=base.copy();s[0]=x*(1<<40);s[15]=speed;s[20]=phase
    one("guard "+" ".join(map(str,s+[0,0,0,4,1,0,0,0])),f"bound-{phase}-{speed}-{x}")
 for age in (63,64):
  s=base.copy();s[20]=-1;s[21]=age;one("guard "+" ".join(map(str,s+[0,0,0,0,1,0,0,0])),f"dead-{age}")
 # Waypoint-relative dot boundaries, not merely body-coordinate boundaries.
 for x in (-257,-256,-255,0,255,256,257):
  for y in (-256,0,256):
   s=base.copy();s[15]=0
   one("guard "+" ".join(map(str,s+[0,0,4096*(1<<16),1,1,x*(1<<16),y*(1<<16),8192*(1<<16)])),f"dot-{x}-{y}")
 for speed in (-32768,-100,-50,0,1,50,100,1100,32767):
  for z in (0,4095,4096,4097):
   s=base.copy();s[15]=speed
   one("guard "+" ".join(map(str,s+[0,0,4096*(1<<16),1,1,0,0,z*(1<<16)])),f"phase-{speed}-{z}")
 for tick,available in ((0,1),(1,1),(2,1),(3,1),(1,0),(65535,1)):
  s=base.copy();s[20]=1;s[15]=0
  one("guard "+" ".join(map(str,s+[0,0,4096*(1<<16),tick,available,0,0,0])),f"phase1-{tick}-{available}")
 report={"source_sha256":fp.SHA256,"unicorn":"2.1.4","vectors":total,"mismatches":bad,"examples":examples,"scope":"Original 0x64fa with one type-3 NPC/model61a0; fresh BSS, sound/render/body-ram suppressed; not full-game conformance."}
 REPORT.parent.mkdir(parents=True,exist_ok=True); REPORT.write_text(json.dumps(report,indent=2)+"\n")
 if not bad:
  pick=[good[i] for i in range(0,len(good),max(1,len(good)//64))][:64]; FIXTURE.parent.mkdir(parents=True,exist_ok=True)
  FIXTURE.write_text("\n".join(["# Raw isolated NetWars v2.06 type-3 guard observations.",f"# source_sha256={fp.SHA256}; Unicorn=2.1.4; vectors={total}.","# request TAB exact DOS CPU response."]+[f"{a}\t{' '.join(b)}" for a,b in pick])+"\n")
  report["fixture_sha256"]=hashlib.sha256(FIXTURE.read_bytes()).hexdigest(); REPORT.write_text(json.dumps(report,indent=2)+"\n")
 print(json.dumps(report,separators=(",",":"))); return 1 if bad else 0

def main():
 parser=argparse.ArgumentParser();parser.add_argument("--check",action="store_true");args=parser.parse_args()
 if args.check:
  try:return check()
  except Exception as e:print(f"guard check error: {e}",file=sys.stderr);return 1
 p=fp.Probe(fp.default_image())
 for n,line in enumerate(sys.stdin,1):
  try:
   if line.split() and line.split()[0]=="guard": print(guard(p,line.split())); continue
   item=json.loads(line)
   if not isinstance(item,dict): raise fp.ProbeError("record must be object")
   print(json.dumps({"target_sha256":fp.SHA256,"op":"npc","result":run(p,item)},separators=(",",":")))
  except Exception as e: print(f"npc oracle error line {n}: {e}",file=sys.stderr); return 1
 return 0
if __name__=="__main__": raise SystemExit(main())
