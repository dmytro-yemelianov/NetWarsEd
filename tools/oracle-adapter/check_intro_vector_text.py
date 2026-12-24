#!/usr/bin/env python3
"""Compare the original introduction's vector quantity line calls."""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP,UC_X86_REG_SS
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('stage',ROOT/'tools/oracle-adapter/check_stage_text.py')
stage=importlib.util.module_from_spec(spec)
spec.loader.exec_module(stage)
p=stage.p
fp=stage.fp
p.vector_lines=[]
def hook(uc,address,_size,_data):
    if address!=fp.BASE+0x8a45:return
    sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
    ss=uc.reg_read(UC_X86_REG_SS)
    p.vector_lines.extend(struct.unpack('<5h',bytes(uc.mem_read((ss<<4)+sp+2,10))))
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(quota):
    stage.en.init(p)
    p.write(0xa338,struct.pack('<H',0xa33b))
    for off,value in ((0x2aa8,12),(0x22b6,320),(0x22b8,175),(0xbf88,0),(0xc708,6),(0x31a2,500)):
        p.put_i16(off,value)
    for i,value in enumerate(quota):p.put_i16(0xbabe+i*2,value)
    for routine in (0x8815,0x8876,0x082c,0x0f8a,0x8a45,0x8bce,0xa150,0x9673):
        p.uc.mem_write(fp.BASE+routine,b'\xc3')
    p.calls=[];p.vector_lines=[]
    p.call(0x4c8a)
    return [len(p.vector_lines)//5]+p.vector_lines

def main():
    rng=random.Random(206)
    rows=[[8,0,0,0],[0,0,0,0],[8,8,8,8],[0,1,16,255]]
    rows += [[rng.randint(0,8) for _ in range(4)] for _ in range(96)]
    expected=[native(row) for row in rows]
    payload=''.join('intro 0 0 0 0 '+bytes(row).hex()+'\n' for row in rows)
    run=subprocess.run([str(ROOT/'target/debug/examples/classic_vector_font_probe')],input=payload,text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(rows):raise AssertionError('omitted response')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:
            i=next((i for i,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))
            raise AssertionError(f'{row}: difference {i}, DOS {left[i:i+10]}, Rust {right[i:i+10]}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'line_calls':sum(row[0] for row in expected),'mismatches':0,
            'scope':'Original 4c8a introduction quantity vector lines from 6b37 and 6a2a, with formatting stubbed and graphics intercepted before VGA.'}
    (ROOT/'out/verification/mission-trace/intro-vector-text-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
