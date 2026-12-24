#!/usr/bin/env python3
"""Compare generated spatial weapons with isolated original 16-bit DOS routines.

Physics code is unmodified. Match-score formatting (0x45c6) is replaced with RET;
zero observer basis suppresses rendering without replacing physics or explosion
updates. No original bytes/assets are written into repository fixtures.
"""
from __future__ import annotations
import argparse
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
import unicorn

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("missile_probe", ROOT / "tools/oracle-adapter/missile_probe.py")
assert spec and spec.loader
mp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mp)
# C near pointers to stack-local vectors must address the same segment as DS.
mp.fp.SS_SEG = mp.fp.DS_SEG

class PhysicsProbe(mp.fp.Probe):
    def reset(self):
        super().reset()
        self.uc.mem_write(mp.fp.BASE + 0x45C6, b"\xc3")

def initial_missile():
    return [0,64*65536,0, 0,0,16384,16384,0,0,0,16384,0, 0,0,0,1600,128,1600,100,1,0,0]

def bullet(p, values):
    p.reset()
    p.put_v64(0xBD6A, values[:3])
    p.put_v16(0xBD9A, values[3:6]); p.put_v16(0xBDA0, values[6:9]); p.put_v16(0xBDA6, values[9:12])
    p.put_v64(mp.TARGET + 2, values[12:15])
    p.write(mp.TARGET + 0x58, struct.pack("<H", 0x822A))  # Original model exponent 0.
    p.call(0x33DB, [0, mp.TARGET])
    return str(p.uc.reg_read(mp.fp.UC_X86_REG_AX) & 0xFFFF)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", type=Path, default=mp.fp.default_image())
    parser.add_argument("--rust-probe", type=Path, default=ROOT / "target/debug/examples/probe")
    parser.add_argument("--fixture", type=Path)
    args=parser.parse_args()
    p=PhysicsProbe(args.image)
    requests=[]; expected=[]; retained=[]
    counts={"missile":0,"bullet":0}
    def observe(command, values, retain=False):
        line=command+" "+" ".join(map(str,values))
        result=mp.update(p,values) if command=="missile" else bullet(p,values)
        requests.append(line); expected.append(result); counts[command]+=1
        if retain: retained.append(line+"\t"+result)
        return [int(v) for v in result.split()]
    # Native output, not Rust output, feeds every subsequent update.
    positions=[(0,0,4500),(1200,1600,4500),(-1200,-1600,4500),(0,0,-4500),
               (0,0,255),(0,0,256),(0,0,128),(0,0,0)]
    for trace, pos in enumerate(positions):
        state=initial_missile(); target=[x*65536 for x in pos]+[1,0,32]
        for tick in range(90):
            if trace==2 and tick==3: target[4]=-1  # Lose the actual bound target.
            out=observe("missile",state+target+[0,0,0], tick in [0,1,3,12,80])
            state=out[:22]; target[5]=out[23]; target[4]=out[24]
    for age in [-1,0,1,63,64,65]:
        state=initial_missile();state[20]=-1;state[21]=age
        observe("missile",state+[0,0,0,1,0,64]+[0,0,0],True)
    for value in [-(1<<63),(1<<63)-1,-1073807361,-1073807360,-536870913,-536870912,-1,0,1,536870911,536870912,1073807360]:
        state=initial_missile();state[0]=value
        observe("missile",state+[0,0,4500*65536,1,0,64]+[0,0,0],True)
    rng=random.Random(0x4E574D495353)
    for _ in range(128):
        state=initial_missile();state[15]=rng.randrange(-1000,1800)
        pos=[rng.randrange(-16000,16001)*65536 for _ in range(3)]
        observe("missile",state+pos+[1,0,64]+[0,0,0])
    basis=[0,0,16384,16384,0,0,0,16384,0]
    for axis, limit in [(0,96),(1,96),(2,512)]:
        for delta in [-limit-1,-limit,-limit+1,0,limit-1,limit,limit+1]:
            target=[0,0,0];target[axis]=delta*65536
            observe("bullet",[0,0,0]+basis+target,True)
    for _ in range(128):
        target=[rng.randrange(-600,601)*65536+rng.randrange(65536) for _ in range(3)]
        observe("bullet",[0,0,0]+basis+target)
    run=subprocess.run([str(args.rust_probe)],input="\n".join(requests)+"\n",capture_output=True,text=True,check=True)
    actual=run.stdout.splitlines()
    if len(actual)!=len(expected): raise RuntimeError("Rust response count mismatch")
    mismatches=[{"request":q,"dos":e,"rust":a} for q,e,a in zip(requests,expected,actual) if a!=e]
    report={"target_sha256":mp.fp.SHA256,"unicorn":unicorn.__version__,"stack":"SS=DS=0x2122; SP=0xf000", "score_formatter_stub":"0x145c6 RET; score/UI outside contract", "observer_basis":"zero to bypass rendering", "model_exponent":0, "counts":counts,"mismatches":len(mismatches),"examples":mismatches[:6]}
    report["generated_rust_sha256"] = hashlib.sha256((ROOT / "crates/netwars-spatial/src/lib.rs").read_bytes()).hexdigest()
    report["rust_probe_sha256"] = hashlib.sha256(args.rust_probe.read_bytes()).hexdigest()
    report["oracle_source_sha256"] = hashlib.sha256((ROOT / "tools/oracle-adapter/missile_probe.py").read_bytes()).hexdigest()
    report_path=ROOT / "out/verification/spatial-weapons/oracle-report.json"
    report_path.parent.mkdir(parents=True,exist_ok=True)
    report_path.write_text(json.dumps(report,indent=2)+"\n")
    if not mismatches and args.fixture:
        args.fixture.parent.mkdir(parents=True,exist_ok=True)
        header=("# Numeric observations from isolated original NetWars v2.06 routines.\n"
            "# MZ SHA256 "+mp.fp.SHA256+"; Unicorn "+unicorn.__version__+".\n"
            "# Full 66f0 missile update and 33db bullet contact; SS=DS; model exponent0; score formatter stubbed.\n"
            "# Zero observer basis bypasses graphics; no physics routine is replaced. Request TAB response.\n")
        args.fixture.write_text(header+"\n".join(retained)+"\n")
        report["fixture"]={"vectors":len(retained),"sha256":hashlib.sha256(args.fixture.read_bytes()).hexdigest()}
        report_path.write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,separators=(",",":")))
    return bool(mismatches)
if __name__=="__main__": raise SystemExit(main())
