#!/usr/bin/env python3
"""JSONL CPU oracle for the isolated NetWars v2.06 player-impact handler."""
from __future__ import annotations
import argparse, hashlib, importlib.util, json, struct, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("flight_probe", ROOT / "tools/oracle-adapter/flight_probe.py")
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec); spec.loader.exec_module(fp)
# Original helpers dereference near stack pointers through DS.
fp.SS_SEG = fp.DS_SEG

IMPACT=0x3560; RNG_STATE=0xAEF8; PLAYER_SLOT=0x2AEA; IMPACT_VECTOR_BASE=0x2B1A
RESTORE_STATE=0x2AB4; IMPACT_REF_PTR=0xA338; TUMBLE_RESTORE=0xBFAA
TUMBLE_EFFECT=0xB20E; TUMBLE_TIMER=0xC05A; IMPACT_TIMER=0x2B82
SPIN_PITCH,SPIN_ROLL,SPIN_YAW=0x2B7A,0x2B7C,0x2B7E
NPC=0xC388; ENEMY=0xC912; NPC_UPDATE=0x64FA; SCALE=0x9021
RUST=ROOT/"target/debug/examples/probe"; REPORT=ROOT/"out/verification/spatial-ramming/oracle-report.json"
FIXTURE=ROOT/"crates/netwars-spatial/tests/fixtures/dos-ramming-v206.txt"

def u32(p, o): return struct.unpack("<I",p.read(o,4))[0]
def put_u32(p,o,v,name):
    if not isinstance(v,int) or isinstance(v,bool) or not 0<=v<=0xffffffff: raise fp.ProbeError(f"{name} must be unsigned 32-bit")
    p.write(o,struct.pack("<I",v))
def i16(v,name): return fp.integer(v,16,name)

def initialise(p,item):
    p.reset(); p.write(0xB04C,b"\0"*(0xD4FC-0xB04C)); p.put_i16(0x2ACA,0)
    p.set_state({"basis":item.get("basis",{}),"position":item.get("position",[0,0,0]),"velocity":item.get("player_velocity",[0,0,0]),"throttle":item.get("throttle",0),"pitch":item.get("pitch",0),"yaw":item.get("yaw",0),"roll":item.get("roll",0),"fire_gate":item.get("fire_gate",0),"active":item.get("active",1),"keys":item.get("keys",{})})
    slot=i16(item.get("slot",0),"slot")
    if not 0<=slot<4: raise fp.ProbeError("slot must be in [0,3]")
    p.put_i16(PLAYER_SLOT,slot); p.put_v64(IMPACT_VECTOR_BASE+24*slot,fp.vec(item.get("impact_velocity",item.get("slot_velocity",[0,0,0])),64,"impact_velocity"))
    p.put_i16(RESTORE_STATE,i16(item.get("restore_state",0),"restore_state"))
    p.write(IMPACT_REF_PTR,struct.pack("<H",0x7000)); p.put_i16(0x7012,i16(item.get("impact_ref",0),"impact_ref"))
    put_u32(p,RNG_STATE,item.get("rng_seed",1),"rng_seed")

def collision(p):
    return [p.i16(TUMBLE_EFFECT),p.i16(TUMBLE_TIMER),p.i16(IMPACT_TIMER),p.i16(SPIN_PITCH),p.i16(SPIN_ROLL),p.i16(SPIN_YAW),u32(p,RNG_STATE)]

def snapshot(p):
    return {"basis":{"forward":p.v16(fp.FORWARD),"right":p.v16(fp.RIGHT),"up":p.v16(fp.UP)},"position":p.v64(fp.POSITION),"velocity":p.v64(fp.VELOCITY),"throttle":p.i32(fp.THROTTLE),"roll":p.i16(fp.ROLL),"pitch":p.i16(fp.PITCH),"yaw":p.i16(fp.YAW),"active":p.i16(fp.ACTIVE),"counters":{"effect":p.i16(TUMBLE_EFFECT),"timer":p.i16(TUMBLE_TIMER),"restore_state":p.i16(0x2AE4),"impact_ref":p.i16(TUMBLE_RESTORE),"impact_timer":p.i16(IMPACT_TIMER),"random_pitch":p.i16(SPIN_PITCH),"random_roll":p.i16(SPIN_ROLL),"random_yaw":p.i16(SPIN_YAW)},"rng_state":u32(p,RNG_STATE)}

def impact(p,item):
    initialise(p,item); before=snapshot(p); p.call(IMPACT); return {"before":before,"after":snapshot(p)}

def impact_words(p, words):
    """`impact` Flight19 + CollisionState7 + history velocity i64x3 -> Flight19 + CollisionState7."""
    if len(words)!=30 or words[0]!="impact": raise fp.ProbeError("impact requires 29 words")
    w=[int(x,10) for x in words[1:]]
    if not 0<=w[25]<=0xffffffff: raise fp.ProbeError("impact rng must be u32")
    item={"position":w[0:3],"player_velocity":w[3:6],"basis":{"forward":w[6:9],"right":w[9:12],"up":w[12:15]},"pitch":w[15],"yaw":w[16],"throttle":w[17],"fire_gate":w[18],"slot":0,"slot_velocity":w[26:29],"restore_state":0,"impact_ref":0,"rng_seed":w[25]}
    initialise(p,item)
    # CollisionState7 ordering: immunity, control lock, effect ticks, pitch,
    # roll, yaw, rng. These are all faithfully overwritten by 0x3560 as needed.
    p.put_i16(TUMBLE_EFFECT,i16(w[19],"immunity")); p.put_i16(TUMBLE_TIMER,i16(w[20],"control_lock")); p.put_i16(IMPACT_TIMER,i16(w[21],"effect_ticks")); p.put_i16(SPIN_PITCH,i16(w[22],"collision_pitch")); p.put_i16(SPIN_ROLL,i16(w[23],"collision_roll")); p.put_i16(SPIN_YAW,i16(w[24],"collision_yaw"))
    p.call(IMPACT)
    b={"forward":p.v16(fp.FORWARD),"right":p.v16(fp.RIGHT),"up":p.v16(fp.UP)}
    out=p.v64(fp.POSITION)+p.v64(fp.VELOCITY)+b["forward"]+b["right"]+b["up"]+[p.i16(fp.PITCH),p.i16(fp.YAW),p.i32(fp.THROTTLE),p.i16(fp.FIRE_GATE)]+collision(p)
    return " ".join(map(str,out))

def pilot_words(p, words, active=1, boost=None):
    """`pilot` Flight19+Collision7+flags7 -> Flight19+Collision7+fired+shot6."""
    if len(words)!=34 or words[0]!="pilot": raise fp.ProbeError("pilot requires 33 words")
    w=[int(x,10) for x in words[1:]]
    if not 0<=w[25]<=0xffffffff: raise fp.ProbeError("pilot rng must be u32")
    flags=w[26:33]
    if any(x not in (0,1) for x in flags): raise fp.ProbeError("pilot flags must be 0 or 1")
    item={"position":w[0:3],"player_velocity":w[3:6],"basis":{"forward":w[6:9],"right":w[9:12],"up":w[12:15]},"pitch":w[15],"yaw":w[16],"throttle":w[17],"fire_gate":w[18],"keys":dict(zip(("up","down","left","right","shift_left","ctrl","fire"),[bool(x) for x in flags])),"slot":0,"impact_velocity":[0,0,0],"rng_seed":w[25],"active":active}
    initialise(p,item)
    if boost is not None: p.put_i16(0x2b8c,i16(boost,"boost"))
    p.put_i16(TUMBLE_EFFECT,i16(w[19],"immunity")); p.put_i16(TUMBLE_TIMER,i16(w[20],"control_lock")); p.put_i16(IMPACT_TIMER,i16(w[21],"effect_ticks")); p.put_i16(SPIN_PITCH,i16(w[22],"collision_pitch")); p.put_i16(SPIN_ROLL,i16(w[23],"collision_roll")); p.put_i16(SPIN_YAW,i16(w[24],"collision_yaw"))
    p.call(fp.CONTROLLER)
    shot=[0]*6; fired=0
    if p.i16(fp.PROJECTILE_BASE)==24:
        fired=1; shot=p.v64(fp.PROJECTILE_BASE+2)+p.v64(fp.PROJECTILE_BASE+0x1a)
    power = [] if boost is None else [p.i16(0x2b8c)]
    return " ".join(map(str,flight(p)+collision(p)+power+[fired]+shot))

def put_fighter(p,w):
    p.put_v64(NPC+2,w[0:3]); p.put_v16(NPC+0x40,w[3:6]); p.put_v16(NPC+0x46,w[6:9]); p.put_v16(NPC+0x4c,w[9:12])
    for off,v in zip((0x52,0x54,0x56,0x5c,0x5e,0x60,0x62,0,0x5a,0x32),w[12:22]): p.put_i16(NPC+off,i16(v,"fighter"))
    p.write(NPC+0x58,struct.pack("<H",0x5cfa)); p.put_i16(NPC+0x64,12)

def fighter(p):
    return p.v64(NPC+2)+p.v16(NPC+0x40)+p.v16(NPC+0x46)+p.v16(NPC+0x4c)+[p.i16(NPC+x) for x in (0x52,0x54,0x56,0x5c,0x5e,0x60,0x62,0,0x5a,0x32)]

def flight(p):
    return p.v64(fp.POSITION)+p.v64(fp.VELOCITY)+p.v16(fp.FORWARD)+p.v16(fp.RIGHT)+p.v16(fp.UP)+[p.i16(fp.PITCH),p.i16(fp.YAW),p.i32(fp.THROTTLE),p.i16(fp.FIRE_GATE)]

def ram_words(p, words):
    """`ram` fighter22+Flight19+Collision7+impact_velocity3+HP/tick/pool ->67."""
    if len(words)!=56 or words[0]!="ram": raise fp.ProbeError("ram requires 55 words")
    w=[int(x,10) for x in words[1:]]
    if not 0<=w[47]<=0xffffffff: raise fp.ProbeError("ram rng must be u32")
    p.reset(); p.write(0xB04C,b"\0"*(0xD4FC-0xB04C)); p.put_i16(0x2ACA,0)
    put_fighter(p,w[:22]); p.put_i16(NPC+0x66,i16(w[51],"enemy_hp"))
    f=w[22:41]; p.put_v64(fp.POSITION,f[0:3]); p.put_v64(fp.VELOCITY,f[3:6]); p.put_v16(fp.FORWARD,f[6:9]); p.put_v16(fp.RIGHT,f[9:12]); p.put_v16(fp.UP,f[12:15]); p.put_i16(fp.PITCH,i16(f[15],"pitch")); p.put_i16(fp.YAW,i16(f[16],"yaw")); p.put_i32(fp.THROTTLE,fp.integer(f[17],32,"throttle")); p.put_i16(fp.FIRE_GATE,i16(f[18],"fire_gate"))
    p.put_i16(TUMBLE_EFFECT,i16(w[41],"immunity")); p.put_i16(TUMBLE_TIMER,i16(w[42],"control_lock")); p.put_i16(IMPACT_TIMER,i16(w[43],"effect_ticks")); p.put_i16(SPIN_PITCH,i16(w[44],"collision_pitch")); p.put_i16(SPIN_ROLL,i16(w[45],"collision_roll")); p.put_i16(SPIN_YAW,i16(w[46],"collision_yaw")); put_u32(p,RNG_STATE,w[47],"rng")
    p.put_i16(PLAYER_SLOT,0); p.put_v64(IMPACT_VECTOR_BASE,w[48:51]); p.put_i16(0x2AF0,i16(w[52],"player_hp"))
    if not 0<=w[53]<=0xffff: raise fp.ProbeError("tick must be u16")
    p.write(0xBD46,struct.pack("<H",w[53])); available=i16(w[54],"available")!=0
    if not available:
        for i in range(8): p.put_i16(ENEMY+i*0x44,1)
    # 0x64fa does not alter pilot basis in this bounded path.  Use a zero
    # observer basis only during the native call to suppress renderer branches,
    # then restore the protocol's externally supplied Flight19 basis.
    observer_basis=(f[6:9],f[9:12],f[12:15]); p.put_v16(fp.FORWARD,[0,0,0]); p.put_v16(fp.RIGHT,[0,0,0]); p.put_v16(fp.UP,[0,0,0])
    before_hp=p.i16(0x2AF0); p.call(NPC_UPDATE)
    p.put_v16(fp.FORWARD,observer_basis[0]); p.put_v16(fp.RIGHT,observer_basis[1]); p.put_v16(fp.UP,observer_basis[2])
    shot=[0]*15; fired=0
    if available and p.i16(ENEMY)==24:
        fired=1; shot=p.v64(ENEMY+2)+p.v16(ENEMY+0x32)+p.v16(ENEMY+0x38)+p.v16(ENEMY+0x3e); p.call(SCALE,[ENEMY+0x32,0x22ea,12]); shot+=p.v64(0x22ea)
    return " ".join(map(str,fighter(p)+flight(p)+collision(p)+[p.i16(NPC+0x66),p.i16(0x2AF0),int(p.i16(0x2AF0)!=before_hp),fired]+shot))

def run_check():
    if not RUST.is_file(): raise fp.ProbeError(f"missing Rust probe: {RUST}")
    p=fp.Probe(fp.default_image()); total=bad=0; examples=[]; observations=[]
    def one(line,label):
        nonlocal total,bad
        q=line.split(); native=(impact_words(p,q) if q[0]=="impact" else pilot_words(p,q) if q[0]=="pilot" else ram_words(p,q)).split()
        r=subprocess.run([str(RUST)],input=line+"\n",text=True,capture_output=True)
        if r.returncode: raise fp.ProbeError(f"Rust probe {label}: {r.stderr.strip()}")
        rust=r.stdout.split(); total+=1
        if native!=rust:
            bad+=1
            if len(examples)<12: examples.append({"label":label,"input":line,"dos":native,"rust":rust})
        else: observations.append((line,native))
        return [int(x) for x in native]
    base=[0,0,0,0,0,0,0,0,16384,16384,0,0,0,16384,0,0,0,0,0]
    # Direct raw handler: zero initialization, ordinary, and u32 state edges.
    seeds=[0]+[((0x9e3779b9*i+0x1234567)&0xffffffff) for i in range(1,129)]
    for seed in seeds: one("impact "+" ".join(map(str,base+[0,0,0,0,0,0,seed,0,0,4194304])),f"impact-{seed}")
    # CPU-fed controller traces cover all key flags, forced positive/negative
    # spin rates, and control-lock boundaries.
    import itertools
    flags=list(itertools.product((0,1),repeat=7))
    for lock,rates in ((0,(9,-10,11)),(1,(9,-10,11)),(48,(-9,10,-11)),(-1,(-9,10,-11))):
        state=base+[0,lock,48,*rates,1]
        for step in range(128):
            out=one("pilot "+" ".join(map(str,state+list(flags[step%len(flags)]))),f"pilot-{lock}-{step}")
            state=out[:26]
    f=[0,0,0,0,0,-16384,-16384,0,0,0,16384,0,0,0,0,0,24,800,0,2,2,1]
    for axis in range(3):
      for coordinate in (-129,-128,-127,0,127,128,129):
       for immune in (0,1,-1):
        for php in (0,1,32):
         for ehp in (1,2):
            fighter_state=f.copy(); fighter_state[axis]=coordinate*65536
            one("ram "+" ".join(map(str,fighter_state+base+[immune,0,0,0,0,0,1,0,0,4194304,ehp,php,0,0])),f"ram-{axis}-{coordinate}-{immune}-{php}-{ehp}")
    # Explicit non-contact activation/death states, outside the contact grid.
    for active,phase in ((0,2),(2,-1)):
        fighter_state=f.copy(); fighter_state[19]=active; fighter_state[20]=phase
        one("ram "+" ".join(map(str,fighter_state+base+[0,0,0,0,0,0,1,0,0,4194304,2,32,0,0])),f"ram-inactive-{active}-{phase}")
    report={"source_sha256":fp.SHA256,"unicorn":"2.1.4","vectors":total,"mismatches":bad,"examples":examples,"scope":"Isolated original impact 0x3560, controller 0x1f3e, and one-NPC 0x64fa contact. Fresh BSS per request; sound/render suppressed; not full-game conformance."}
    REPORT.parent.mkdir(parents=True,exist_ok=True); REPORT.write_text(json.dumps(report,indent=2)+"\n")
    if not bad:
        # A compact evenly-spaced corpus, retained only after a fully green run.
        picked=[observations[i] for i in range(0,len(observations),max(1,len(observations)//64))][:64]
        FIXTURE.parent.mkdir(parents=True,exist_ok=True)
        header=["# Raw numeric observations from isolated NetWars v2.06 impact/pilot/ram routines.",f"# source_sha256={fp.SHA256}; Unicorn=2.1.4; batch_vectors={total}.","# Scope: isolated 0x3560, 0x1f3e, one-NPC 0x164fa; not full-game equivalence.","# request TAB exact original DOS CPU response."]
        FIXTURE.write_text("\n".join(header+[f"{line}\t{' '.join(out)}" for line,out in picked])+"\n")
        report["fixture"]=str(FIXTURE); report["fixture_sha256"]=hashlib.sha256(FIXTURE.read_bytes()).hexdigest(); REPORT.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,separators=(",",":"))); return 1 if bad else 0

def main():
    parser=argparse.ArgumentParser(); parser.add_argument("--check",action="store_true"); args=parser.parse_args()
    if args.check:
        try: return run_check()
        except Exception as e: print(f"ramming oracle check error: {e}",file=sys.stderr); return 1
    p=fp.Probe(fp.default_image())
    for n,line in enumerate(sys.stdin,1):
        try:
            if line.split() and line.split()[0]=="impact":
                print(impact_words(p,line.split())); continue
            if line.split() and line.split()[0]=="pilot":
                print(pilot_words(p,line.split())); continue
            if line.split() and line.split()[0]=="ram":
                print(ram_words(p,line.split())); continue
            item=json.loads(line)
            if not isinstance(item,dict) or item.get("op","impact")!="impact": raise fp.ProbeError("record must be an object with op impact")
            print(json.dumps({"target_sha256":fp.SHA256,"op":"impact","result":impact(p,item)},separators=(",",":")))
        except Exception as e: print(f"ramming oracle error line {n}: {e}",file=sys.stderr); return 1
    return 0
if __name__=="__main__": raise SystemExit(main())
