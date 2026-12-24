#!/usr/bin/env python3
"""Compare local DOS sound tables and the original per-interrupt speaker output."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_INSN
from unicorn.x86_const import UC_X86_INS_IN,UC_X86_INS_OUT
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x9610:header+0x9681]!=p.initial_image[0x9610:0x9681]:raise RuntimeError('unexpected relocation in sound path')
p.ports=[]
def read_port(_uc,port,size,_):
    if (port,size)!=(0x61,1):raise AssertionError('unexpected input')
    return 0xa5
def write_port(_uc,port,size,value,_):p.ports.append((port,size,value))
p.uc.hook_add(UC_HOOK_INSN,read_port,None,1,0,UC_X86_INS_IN)
p.uc.hook_add(UC_HOOK_INSN,write_port,None,1,0,UC_X86_INS_OUT)

def main():
    p.put_i16(0x2aca,1)
    p.put_i16(0x2af0,32)
    run=subprocess.run([str(ROOT/'target/debug/examples/speaker_tables_probe'),str(fp.default_image())],text=True,capture_output=True,check=True)
    rows=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(rows)!=5:raise AssertionError('wrong table count')
    counts=[]
    for (entry,row) in zip((0x9657,0x965e,0x9665,0x966c,0x967a),rows):
        p.call(entry)
        n=p.i16(0xa2c0)
        if n!=row[0] or n!=len(row)-1:raise AssertionError('length mismatch')
        for expected in row[1:]:
            p.ports=[]
            p.call(0x9610)
            if p.ports!=[(0x42,1,expected&255),(0x42,1,expected>>8),(0x61,1,0xa7)]:
                raise AssertionError('divisor port output mismatch')
        p.ports=[]
        p.call(0x9610)
        if p.ports!=[(0x61,1,0xa4)]:raise AssertionError('speaker did not gate off')
        counts.append(n)
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'tables':len(rows),'ticks':sum(counts),'mismatches':0,
            'scope':'Original selectors and 9610 port sequence versus tables loaded locally by Rust; only counts saved, no original table bytes.'}
    out=ROOT/'out/verification/mission-trace/speaker-tables-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
