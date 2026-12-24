#!/usr/bin/env python3
"""Compare DOS selector and timer ISR sequences, including replacement mid-tone."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_INSN
from unicorn.x86_const import UC_X86_INS_IN,UC_X86_INS_OUT,UC_X86_REG_BX
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
for start,end in ((0x9610,0x9657),):
    if image[header+start:header+end]!=p.initial_image[start:end]:raise RuntimeError('unexpected speaker relocation')
bases=(0xa2c4,0xa2e6,0xa2f8,0xa302,0xa314)
lengths=[struct.unpack('<H',p.read(base,2))[0] for base in bases]
p.gate=0xa4
p.divisor=0
p.pending=[]
def read_port(_uc,port,size,_):
    if port!=0x61 or size!=1:raise AssertionError('unexpected input port')
    return p.gate
def write_port(_uc,port,size,value,_):
    if size!=1:raise AssertionError('unexpected port width')
    if port==0x42:
        p.pending.append(value)
        if len(p.pending)==2:
            p.divisor=p.pending[0]|(p.pending[1]<<8)
            p.pending=[]
    elif port==0x61:p.gate=value
    else:raise AssertionError(f'unexpected port {port:x}')
p.uc.hook_add(UC_HOOK_INSN,read_port,None,1,0,UC_X86_INS_IN)
p.uc.hook_add(UC_HOOK_INSN,write_port,None,1,0,UC_X86_INS_OUT)
def reset():
    p.put_i16(0xa2c0,0);p.write(0xa2c2,b'\0\0');p.gate=0xa4;p.divisor=0;p.pending=[]
def state():
    ptr=struct.unpack('<H',p.read(0xa2c2,2))[0]
    selected=-1;index=0
    for i,(base,length) in enumerate(zip(bases,lengths)):
        if base+2<=ptr<=base+2+2*length and (ptr-base-2)%2==0:
            selected=i;index=(ptr-base-2)//2;break
    if ptr and selected<0:raise AssertionError(f'unexpected pointer {ptr:x}')
    enabled=int((p.gate&3)==3)
    return [p.i16(0xa2c0),selected,index,enabled,p.divisor if enabled else 0]
def native(command):
    parts=command.split()
    if parts[0]=='r':reset()
    elif parts[0]=='t':p.call(0x9610)
    else:
        _,kind,enabled,shields=parts
        p.put_i16(0x2aca,int(enabled));p.put_i16(0x2af0,int(shields));p.uc.reg_write(UC_X86_REG_BX,bases[int(kind)]);p.call(0x963c)
    return state()
def main():
    rng=random.Random(0x206)
    commands=['r','s 0 1 32','t','s 1 1 32','s 2 0 32','t','s 3 1 0','t','t']
    for _ in range(10000):
        choice=rng.randrange(100)
        if choice<3:commands.append('r')
        elif choice<45:commands.append(f's {rng.randrange(5)} {rng.randrange(2)} {rng.choice((-1,0,1,32))}')
        else:commands.append('t')
    expected=[native(q) for q in commands]
    run=subprocess.run([str(ROOT/'target/debug/examples/speaker_sequence_probe')],input='\n'.join(commands)+'\n',text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(commands):raise AssertionError('omitted response')
    for i,(q,left,right) in enumerate(zip(commands,expected,actual)):
        if left!=right:raise AssertionError(f'step {i} {q}: DOS={left} Rust={right}')
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'operations':len(commands),'mismatches':0,
            'scope':'Original 963c selector and 9610 interrupt instructions with simulated port state; table divisors stay local; no audio-device or actual interrupt scheduling.'}
    (ROOT/'out/verification/mission-trace/speaker-sequence-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
