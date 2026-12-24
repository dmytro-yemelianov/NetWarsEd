#!/usr/bin/env python3
"""Compare instrument lines through consecutive controlled DOS mission frames."""
import hashlib
import importlib.util
import json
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
    image=fp.default_image().read_bytes()
    header=struct.unpack_from('<H',image,8)[0]*16
    results={}
    for scenario,steps in (('duel',256),('maneuver',512),('complete',2000)):
        p=mission.make_probe(scenario)
        original=image[header+0x250f:header+0x2cc6]
        loaded=bytearray(p.initial_image[0x250f:0x2cc6])
        loaded[0x2537-0x250f]=original[0x2537-0x250f]
        if original!=loaded: raise RuntimeError('unexpected HUD relocation')
        p.uc.mem_write(fp.BASE+0x250f,p.initial_image[0x250f:0x2510])
        p.uc.mem_write(fp.BASE+0x2537,original[0x2537-0x250f:0x2538-0x250f])
        p.uc.mem_write(fp.BASE+0x8a45,b'\xc3')
        p.uc.mem_write(fp.BASE+0x6a2a,b'\xc3')
        p.put_i16(0x2aa6,4)
        p.put_i16(0x2aaa,10)
        p.put_i16(0x2aa8,12)
        p.put_i16(0x22aa,0)
        p.capture=False
        p.lines=[]
        def hook(uc,address,_size,_data):
            if address==fp.BASE+0x2793: p.capture=True
            if address==fp.BASE+0x8a45 and p.capture:
                sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
                ss=uc.reg_read(UC_X86_REG_SS)
                p.lines.extend(struct.unpack('<5h',bytes(uc.mem_read((ss<<4)+sp+2,10))))
        p.uc.hook_add(UC_HOOK_CODE,hook)
        run=subprocess.run([str(ROOT/'target/debug/examples/mission_instrument_trace'),str(steps),scenario],text=True,capture_output=True,check=True)
        rows=[line.split('\t') for line in run.stdout.splitlines()]
        total=0
        for tick,(controls,output) in enumerate(rows,1):
            mission.set_inputs(p,[0]*749+[int(c) for c in controls])
            p.capture=False
            p.lines=[]
            p.call(0x1dc6)
            native=[len(p.lines)//5]+p.lines
            actual=list(map(int,output.split()))
            total+=native[0]
            if native!=actual:
                first=next((k for k,(a,b) in enumerate(zip(native[1:],actual[1:]),1) if a!=b),min(len(native),len(actual)))
                raise AssertionError(f'{scenario} tick={tick} diff={first} DOS={native[first:first+15]} Rust={actual[first:first+15]} counts={native[0]}/{actual[0]}')
        results[scenario]={'ticks':len(rows),'lines':total}
        print(f'{scenario}: {len(rows)} frames, {total} instrument lines matched',flush=True)
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'scenarios':results,'mismatches':0,
            'scope':'Controlled original mission loop and 250f instrument lines, before VGA; text and unrelated screen drawing suppressed; no startup or audio.'}
    out=ROOT/'out/verification/mission-trace/mission-instruments-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
