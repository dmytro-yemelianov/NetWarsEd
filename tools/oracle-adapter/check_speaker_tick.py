#!/usr/bin/env python3
"""Compare original PC speaker ISR's tick state with Lean and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_INSN
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x9610:header+0x963c]!=p.initial_image[0x9610:0x963c]:
    raise RuntimeError('unexpected relocation in speaker tick')
p.ports=[]
def read_port(_uc,port,size,_):
    if port!=0x61 or size!=1: raise AssertionError('unexpected input port')
    return 0xa5
def write_port(_uc,port,size,value,_):
    p.ports.append((port,size,value))
p.uc.hook_add(UC_HOOK_INSN,read_port,None,1,0,UC_X86_INS_IN)
p.uc.hook_add(UC_HOOK_INSN,write_port,None,1,0,UC_X86_INS_OUT)
def native(count,divisor):
    p.put_i16(0xa2c0,count)
    p.write(0xa2c2,struct.pack('<H',0xd800))
    p.put_i16(0xd800,divisor)
    p.ports=[]
    p.call(0x9610)
    if count==0:
        if p.ports!=[(0x61,1,0xa4)] or p.i16(0xa2c2)!=-10240: raise AssertionError('invalid disabled output')
        return [0,0,0]
    lo,hi=divisor&255,(divisor>>8)&255
    if p.ports!=[(0x42,1,lo),(0x42,1,hi),(0x61,1,0xa7)] or p.i16(0xa2c2)!=-10238:
        raise AssertionError(f'invalid enabled output {p.ports}')
    return [p.i16(0xa2c0),1,divisor]

def main():
    rng=random.Random(0x206)
    rows=[]
    for count in (-32768,-1,0,1,2,8,16,32767):
        for divisor in (-32768,-1,0,1,255,256,1024,32767):rows.append([count,divisor])
    for _ in range(2000):rows.append([rng.choice([0,1,2,rng.randint(-32768,32767)]),rng.randint(-32768,32767)])
    requests=['speaker_tick '+' '.join(map(str,row)) for row in rows]
    expected=[native(*row) for row in rows]
    payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        output=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
        if len(output)!=len(rows):raise AssertionError(f'{name} omitted output')
        for q,e,a in zip(requests,expected,output):
            actual=list(map(int,a.split()))
            if e!=actual:raise AssertionError(f'{name} {q} DOS={e} got={actual}')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-speaker-tick-v206.txt'
    fixture.write_text('# Synthetic speaker tick counts and divisors; DOS 9610\n'+''.join(q+'\t'+' '.join(map(str,e))+'\n' for q,e in list(zip(requests,expected))[::10]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),'mismatches':0,
            'scope':'Original 9610 with synthetic counts and divisors; observes PIT and speaker-gate port calls, without hardware waveform or timer scheduling.'}
    out=ROOT/'out/verification/mission-trace/speaker-tick-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
