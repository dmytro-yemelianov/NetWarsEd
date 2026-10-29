#!/usr/bin/env python3
"""Compare vector glyph/text line calls using the verified local DOS image."""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP,UC_X86_REG_SS
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x6a2a:header+0x6ba6]!=p.initial_image[0x6a2a:0x6ba6]:
    raise RuntimeError('unexpected relocation in vector text routines')
p.uc.mem_write(fp.BASE+0x8a45,b'\xc3')
p.lines=[]
def hook(uc,address,_size,_data):
    if address!=fp.BASE+0x8a45:return
    sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
    ss=uc.reg_read(UC_X86_REG_SS)
    p.lines.extend(struct.unpack('<5h',bytes(uc.mem_read((ss<<4)+sp+2,10))))
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(row):
    kind,x,y,color,scale,value=row
    p.lines=[]
    if kind=='glyph': p.call(0x6a2a,[x,y,color,scale,value[0]])
    else:
        p.write(0x7000,value+b'\0')
        p.call(0x6b37,[x,y,color,scale,0x7000])
    return [len(p.lines)//5]+p.lines

def main():
    rng=random.Random(0x206)
    rows=[['glyph',-314,46,4,scale,bytes([c])] for c in range(32,128) for scale in (-2,-1,0,1,2,3)]
    rows += [['glyph',-266,46,4,1,b'S'],['glyph',-314,46,4,1,b'V']]
    alphabet=b'0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ- _'
    rows += [['text',rng.randint(-200,200),rng.randint(-140,140),rng.randint(1,15),rng.randint(-2,3),
              bytes(rng.choice(alphabet) for _ in range(rng.randint(1,15)))] for _ in range(500)]
    rows += [['text',x,y,12,0,str(n).encode()] for x in (-128,-129) for y in (-96,-32,32,96) for n in (0,1,8,16,123,-1)]
    expected=[native(row) for row in rows]
    payload=''.join(f'{kind} {x} {y} {color} {scale} {value.hex()}\n' for kind,x,y,color,scale,value in rows)
    run=subprocess.run([str(ROOT/'target/debug/examples/classic_vector_font_probe')],input=payload,text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(expected):raise AssertionError('omitted response')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:
            i=next((i for i,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))
            raise AssertionError(f'{row}: first mismatch {i}, DOS={left[i:i+10]} Rust={right[i:i+10]}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'line_calls':sum(v[0] for v in expected),'mismatches':0,
            'scope':'Original 6a2a glyph and 6b37 vector text line calls before VGA; verified local vector data; scales -2..3 and supported/unsupported characters; no glyph data exported.'}
    (ROOT/'out/verification/mission-trace/classic-vector-font-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
