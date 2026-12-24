#!/usr/bin/env python3
"""Compare PC speaker effect selectors during controlled DOS mission frames."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_BX
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('mission',ROOT/'tools/oracle-adapter/check_mission_trace.py')
assert spec and spec.loader
mission=importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp=mission.fp


def main():
    image=fp.default_image().read_bytes()
    header=struct.unpack_from('<H',image,8)[0]*16
    results={}
    for scenario,steps in (('duel',256),('maneuver',512),('complete',2000),('loss',4000)):
        p=mission.make_probe(scenario)
        if image[header+0x963c:header+0x9681]!=p.initial_image[0x963c:0x9681]:
            raise RuntimeError('unexpected speaker selector relocation')
        p.put_i16(0x2aca,1)
        p.events=[]
        def hook(uc,address,_size,_data):
            if address==fp.BASE+0x963c and p.i16(0x2aca)!=0 and p.i16(0x2af0)!=0:
                bx=uc.reg_read(UC_X86_REG_BX)&0xffff
                try:p.events.append({0xa2c4:0,0xa2e6:1,0xa2f8:2,0xa302:3,0xa314:4}[bx])
                except KeyError: raise AssertionError(f'unknown sound selector {bx:04x}')
        p.uc.hook_add(UC_HOOK_CODE,hook)
        run=subprocess.run([str(ROOT/'target/debug/examples/mission_speaker_trace'),str(steps),scenario],text=True,capture_output=True,check=True)
        rows=[line.split('\t') for line in run.stdout.splitlines()]
        total=0
        histogram=[0]*5
        for tick,(controls,output) in enumerate(rows,1):
            mission.set_inputs(p,[0]*749+[int(c) for c in controls])
            p.events=[]
            p.call(0x1dc6)
            native=[len(p.events)]+p.events
            actual=list(map(int,output.split()))
            total+=native[0]
            for event in p.events: histogram[event]+=1
            if native!=actual: raise AssertionError(f'{scenario} tick={tick}: DOS={native}, Rust={actual}')
        results[scenario]={'ticks':len(rows),'events':total,'by_kind':dict(zip(('explosion','damage','pickup','alert','shot'),histogram))}
        print(f'{scenario}: {len(rows)} frames, {total} speaker events matched',flush=True)
    cases=[(kind,shields) for kind in range(1,5) for shields in (0,1,16,32)]
    run=subprocess.run([str(ROOT/'target/debug/examples/pickup_speaker_probe')],
        input=''.join(f'{kind} {shields}\n' for kind,shields in cases), text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(cases): raise AssertionError('pickup probe omitted output')
    for (kind,shields),got in zip(cases,actual):
        p=mission.make_probe('idle')
        p.put_i16(0x2aca,1)
        p.put_i16(0x2af0,shields)
        body=mission.en.seed_entity(pos=(0,0,0),active=kind,phase=0,scale=0,
            forward=(0,0,16384),right=(16384,0,0),up=(0,16384,0),speed=0,turn=0,limit=0,accel=0)
        mission.en.put_entity(p,0xc28c,body)
        p.write(0xc2e4,struct.pack('<H',(0x6f92,0x8b76,0x78de,0x7d84)[kind-1]))
        p.events=[]
        def pickup_hook(uc,address,_size,_data):
            if address==fp.BASE+0x963c and p.i16(0x2aca)!=0 and p.i16(0x2af0)!=0:
                bx=uc.reg_read(UC_X86_REG_BX)&0xffff
                p.events.append({0xa2c4:0,0xa2e6:1,0xa2f8:2,0xa302:3,0xa314:4}[bx])
        p.uc.hook_add(UC_HOOK_CODE,pickup_hook)
        p.call(0x1dc6)
        expected=[len(p.events)]+p.events
        if got!=expected:raise AssertionError(f'pickup={kind} shields={shields}: DOS={expected}, Rust={got}')
    results['pickup_injected']={'cases':len(cases)}
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'scenarios':results,'mismatches':0,
            'scope':'Original 963c effect selection in controlled main-loop slices with sound enabled; no timer interrupts, speaker output, VGA, or startup.'}
    out=ROOT/'out/verification/mission-trace/speaker-events-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
