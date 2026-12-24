#!/usr/bin/env python3
"""CPU oracle for original NPC type-2 and hostile projectile routines."""
from __future__ import annotations
import argparse, hashlib, importlib.util, json, struct, subprocess, sys
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]; FP=ROOT/"tools/oracle-adapter/flight_probe.py"
s=importlib.util.spec_from_file_location("fp",FP); fp=importlib.util.module_from_spec(s); s.loader.exec_module(fp)
fp.SS_SEG=fp.DS_SEG
NPC=0xc388; ENEMY=0xc912; STRIDE=0x70; UPDATE_NPC=0x64fa; UPDATE_HOSTILE=0x79c6
RUST=ROOT/"target/debug/examples/probe"
REPORT=ROOT/"out/verification/spatial-enemies/oracle-report.json"
FIXTURE_DEFAULT=ROOT/"crates/netwars-spatial/tests/fixtures/dos-enemies-v206.txt"

def w16(p,o,v): p.put_i16(o,v)
def raw16(p,o,v): p.write(o,struct.pack("<H",v&0xffff))
def init(p):
 p.reset(); p.write(0xb04c,b"\0"*(0xd4fc-0xb04c)); w16(p,0x2aca,0); w16(p,0x2af0,32); w16(p,0xb20e,1)
 p.put_v16(0x22ba,[0,0,0]);p.put_v16(0x22c0,[0,0,0]);p.put_v16(0x22c6,[0,0,0])
def put_entity(p,b,a):
 p.put_v64(b+2,a[0:3]);p.put_v16(b+0x40,a[3:6]);p.put_v16(b+0x46,a[6:9]);p.put_v16(b+0x4c,a[9:12])
 for o,v in zip((0x52,0x54,0x56,0x5c,0x5e,0x60,0x62,0,0x5a,0x32),a[12:]):w16(p,b+o,v)
 raw16(p,b+0x58,0x5cfa);w16(p,b+0x64,12);w16(p,b+0x66,2)
def get_entity(p,b):
 return [*p.v64(b+2),*p.v16(b+0x40),*p.v16(b+0x46),*p.v16(b+0x4c),p.i16(b+0x52),p.i16(b+0x54),p.i16(b+0x56),p.i16(b+0x5c),p.i16(b+0x5e),p.i16(b+0x60),p.i16(b+0x62),p.i16(b),p.i16(b+0x5a),p.i16(b+0x32)]
def fighter(p,n):
 a=list(map(int,n));
 if len(a)!=27: raise fp.ProbeError("fighter requires 27 numbers")
 init(p);put_entity(p,NPC,a[:22]);p.put_v64(0x22d2,a[22:25]);raw16(p,0xbd46,a[25]);
 if not a[26]:
  for i in range(8):w16(p,ENEMY+i*0x44,1)
 p.call(UPDATE_NPC); out=get_entity(p,NPC); shot=[0]*15; fired=0
 if p.i16(ENEMY)==24 and a[26]:
  fired=1; shot=[*p.v64(ENEMY+2),*p.v16(ENEMY+0x32),*p.v16(ENEMY+0x38),*p.v16(ENEMY+0x3e)]
  p.call(0x9021,[ENEMY+0x32,0x22ea,12]);shot+=p.v64(0x22ea)
 return " ".join(map(str,out+[fired]+shot))
def hostile(p,n):
 a=list(map(int,n));
 if len(a)!=17: raise fp.ProbeError("hostile requires 17 numbers")
 init(p);p.put_v64(ENEMY+2,a[:3]);p.put_v16(ENEMY+0x32,a[3:6]);p.put_v16(ENEMY+0x38,a[6:9]);p.put_v16(ENEMY+0x3e,a[9:12]);w16(p,ENEMY,a[12]);p.put_v64(0x22d2,a[13:16]);w16(p,0x2af0,a[16]); before=p.i16(0x2af0);p.call(UPDATE_HOSTILE)
 return " ".join(map(str,[*p.v64(ENEMY+2),*p.v16(ENEMY+0x32),*p.v16(ENEMY+0x38),*p.v16(ENEMY+0x3e),p.i16(ENEMY),p.i16(0x2af0),int(p.i16(0x2af0)!=before)]))

def fighter_line(words): return "fighter " + " ".join(map(str,words))
def hostile_line(words): return "hostile " + " ".join(map(str,words))

def seed_entity(*, pos=(0,0,0), forward=(0,0,-16384), right=(-16384,0,0), up=(0,16384,0),
                pitch=0, roll=0, yaw=0, speed=700, turn=24, limit=800, accel=5,
                active=2, phase=0, scale=1):
    return [*pos,*forward,*right,*up,pitch,roll,yaw,speed,turn,limit,accel,active,phase,scale]

def batch_cases():
    """Yield isolated boundary protocol lines; continuous fighter traces are in check()."""
    unit=65536
    players=[(0,0,4500*unit),(4500*unit,0,0),(-4500*unit,0,0),
             (0,4500*unit,0),(0,-4500*unit,0)]
    # Non-pursuit and integer-boundary input domains.  These are single steps.
    specials=[
        seed_entity(active=0), seed_entity(phase=-1,scale=1),
        seed_entity(phase=-1,scale=63), seed_entity(phase=-1,scale=64),
        seed_entity(pos=(2**63-1,-2**63,2**62),speed=32767,turn=32767,limit=32767,accel=32767),
        seed_entity(pos=(-2**63,2**63-1,-2**62),speed=-32768,turn=-32768,limit=-32768,accel=-32768),
    ]
    for i,state in enumerate(specials):
        yield f"fighter-special-{i}", fighter_line(state+[0,0,4500*unit,65535 if i==0 else i, i&1])

    # Hostile vectors deliberately cover expiry and the asymmetric collision bands.
    offsets=(-1025,-1024,-1023,-257,-256,-255,-1,0,1,255,256,257,1023,1024,1025)
    seen=0
    for ttl in (0,1,24):
        for axis in range(3):
            for off in offsets:
                pos=[0,0,1024*unit]; player=[0,0,0]
                # Vary the target coordinate while preserving a normal forward basis.
                player[axis]=off*unit
                shields=(seen % 3 and 32) or 1
                yield f"hostile-band-{ttl}-{axis}-{off}", hostile_line(pos+[0,0,-16384,-16384,0,0,0,16384,0,ttl]+player+[shields])
                seen+=1

def native_line(p,line):
    q=line.split()
    return fighter(p,q[1:]) if q[0]=="fighter" else hostile(p,q[1:])

def rust_line(line):
    run=subprocess.run([str(RUST)],input=line+"\n",text=True,capture_output=True)
    if run.returncode:
        raise RuntimeError(f"Rust probe failed: {run.stderr.strip()}")
    return run.stdout.strip()

def check(fixture):
    if not RUST.is_file(): raise RuntimeError(f"missing Rust probe: {RUST}; build it first")
    p=fp.Probe(fp.default_image()); total=fighters=hostiles=mismatches=0; examples=[]; fighter_observations=[]; hostile_observations=[]
    def one(label,line):
        nonlocal total,fighters,hostiles,mismatches
        command=line.split()[0]
        native=[int(x) for x in native_line(p,line).split()]
        rust=[int(x) for x in rust_line(line).split()]
        total+=1; fighters+=command=="fighter"; hostiles+=command=="hostile"
        want=38 if command=="fighter" else 15
        if len(native)!=want or len(rust)!=want: raise RuntimeError(f"bad {command} wire for {label}: {len(native)}/{len(rust)}")
        if native!=rust:
            mismatches+=1
            if len(examples)<20: examples.append({"label":label,"input":line,"dos":native,"rust":rust})
        else:
            (fighter_observations if command=="fighter" else hostile_observations).append((line,native))
        return native

    # Five pursuit directions, both behavior phases, five visual ages.  Every
    # next request feeds the just-executed original CPU state, so traces test
    # accumulated integer behavior without a Python reimplementation.
    unit=65536; players=[(0,0,4500*unit),(4500*unit,0,0),(-4500*unit,0,0),(0,4500*unit,0),(0,-4500*unit,0)]
    seed=0
    for phase in (0,1):
      for scale in range(1,6):
       for player in players:
        state=seed_entity(phase=phase,scale=scale)
        for step in range(12):
            tick=65535 if seed==0 and step==0 else ((seed*97+step*4)&0xffff)
            native=one(f"fighter-trace-{seed}-{step}",fighter_line(state+list(player)+[tick,int((seed+step)%5 != 0)]))
            state=native[:22]
        seed+=1
    for item in batch_cases():
        one(*item)
    image=fp.default_image()
    report={"source_sha256":hashlib.sha256(image.read_bytes()).hexdigest(),"unicorn":"2.1.4","vectors":total,
            "fighter_vectors":fighters,"hostile_vectors":hostiles,"mismatches":mismatches,"examples":examples,
            "scope":"Isolated original 0x64fa type-2 NPC and 0x79c6 hostile-shot routines. SS=DS, BSS reset each vector, DS:b20e=1 disables body-ram/tumble, DS:2aca=0 disables sound, and zero observer basis suppresses rendering. This is not full-game conformance."}
    REPORT.parent.mkdir(parents=True,exist_ok=True); REPORT.write_text(json.dumps(report,indent=2)+"\n")
    if fixture and not mismatches:
        fixture.parent.mkdir(parents=True,exist_ok=True)
        header=["# Numeric observations from isolated NetWars v2.06 DOS routines.",f"# source_sha256={report['source_sha256']}; Unicorn=2.1.4; vectors={total}.","# Scope: type-2 fighter 0x64fa and hostile projectile 0x79c6; not full-game evidence.","# Each row is request TAB exact DOS response."]
        # Retain a compact cross-section: trajectories plus hostile TTL/boundary
        # cases.  All are raw CPU observations collected only after a clean run.
        fighter_pick=[fighter_observations[i] for i in range(0,len(fighter_observations),max(1,len(fighter_observations)//24))][:24]
        hostile_pick=[hostile_observations[i] for i in range(0,len(hostile_observations),max(1,len(hostile_observations)//24))][:24]
        fixture.write_text("\n".join(header+[f"{line}\t{' '.join(map(str,out))}" for line,out in fighter_pick+hostile_pick])+"\n")
        report["fixture"]=str(fixture); report["fixture_sha256"]=hashlib.sha256(fixture.read_bytes()).hexdigest()
        REPORT.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,separators=(",",":")))
    return 1 if mismatches else 0
def main():
 parser=argparse.ArgumentParser(); parser.add_argument("--check",action="store_true"); parser.add_argument("--fixture",type=Path)
 args=parser.parse_args()
 if args.check:
  try: return check(args.fixture or FIXTURE_DEFAULT)
  except Exception as e: print(f"enemy oracle check error: {e}",file=sys.stderr); return 1
 p=fp.Probe(fp.default_image())
 for i,line in enumerate(sys.stdin,1):
  try:
   q=line.split(); print(fighter(p,q[1:]) if q and q[0]=="fighter" else hostile(p,q[1:]) if q and q[0]=="hostile" else (_ for _ in ()).throw(fp.ProbeError("expected fighter or hostile")))
  except Exception as e: print(f"enemy oracle error line {i}: {e}",file=sys.stderr);return 1
 return 0
if __name__=="__main__":raise SystemExit(main())
