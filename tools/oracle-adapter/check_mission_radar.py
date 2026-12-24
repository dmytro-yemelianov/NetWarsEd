#!/usr/bin/env python3
"""Compare original and Rust radar primitives on consecutive mission frames."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('mission',ROOT/'tools/oracle-adapter/check_mission_trace.py')
assert spec and spec.loader
mission=importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp=mission.fp

def main():
    env=dict(os.environ,NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    image=fp.default_image().read_bytes()
    header=struct.unpack_from('<H',image,8)[0]*16
    results={}
    for scenario,steps in (('duel',256),('maneuver',512),('complete',2000)):
        p=mission.make_probe(scenario,render_queue=True)
        for start,end in ((0x2cc6,0x302a),(0x073e,0x0f8a),(0x919f,0x9290)):
            if image[header+start:header+end]!=p.initial_image[start:end]:
                raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
        p.uc.mem_write(fp.BASE+0x2cc6,p.initial_image[0x2cc6:0x2cc7])
        p.uc.mem_write(fp.BASE+0x8a45,b'\xc3')
        p.radar=False
        p.events=[]
        def hook(uc,address,_size,_data):
            if address==fp.BASE+0x2cc6: p.radar=True
            elif address==fp.BASE+0x250f: p.radar=False
            elif p.radar and address in (fp.BASE+0x8a45,fp.BASE+0x8766):
                sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
                ss=uc.reg_read(UC_X86_REG_SS)
                count=5 if address==fp.BASE+0x8a45 else 3
                args=struct.unpack('<'+'h'*count,bytes(uc.mem_read((ss<<4)+sp+2,count*2)))
                if count==5: p.events.extend([0,*args])
                else: p.events.extend([1,args[0],args[1],0,0,args[2]])
        p.uc.hook_add(UC_HOOK_CODE,hook)
        run=subprocess.run([str(ROOT/'target/debug/examples/mission_radar_trace'),str(steps),scenario,'zoom'],env=env,text=True,capture_output=True,check=True)
        rows=[line.split('\t') for line in run.stdout.splitlines()]
        total=0
        for tick,(controls,zoom,output) in enumerate(rows,1):
            mission.set_inputs(p,[0]*749+[int(c) for c in controls])
            p.put_i16(0x2acc,int(zoom))
            p.events=[]
            p.radar=False
            p.call(0x1dc6)
            native=[len(p.events)//6]+p.events
            actual=list(map(int,output.split()))
            total+=native[0]
            if native!=actual:
                first=next((k for k,(a,b) in enumerate(zip(native[1:],actual[1:]),1) if a!=b),min(len(native),len(actual)))
                raise AssertionError(f'{scenario} tick {tick} first difference {first}: DOS {native[first:first+15]} Rust {actual[first:first+15]} entries {native[0]}/{actual[0]}')
        results[scenario]={'ticks':len(rows),'primitives':total}
        print(f'{scenario}: {len(rows)} frames, {total} radar calls matched',flush=True)
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'scenarios':results,'mismatches':0,
            'scope':'Controlled mission main-loop slices with injected radar zoom, original model updates and 2cc6 radar enabled; compares line and marker calls before VGA; no startup, audio or rasterization.'}
    out=ROOT/'out/verification/mission-trace/radar-scene-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__': main()
