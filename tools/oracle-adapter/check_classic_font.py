#!/usr/bin/env python3
"""Compare DOS 8bce glyph row masks and byte offsets using a local verified image.

No original glyph pixels are written to the report or committed fixtures.
"""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_BX
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x8bce:header+0x8c87] != p.initial_image[0x8bce:0x8c87]:
    raise RuntimeError('unexpected relocation in original bitmap text routine')
for off in (0x85d0,0x9404):p.uc.mem_write(fp.BASE+off,b'\xc3')
for off,val in ((0x22b6,320),(0x22b8,175),(0xb1f2,0x7000)):
    p.put_i16(off,val)
p.rows=[]
def hook(uc,address,_size,_data):
    if address == fp.BASE+0x8c66:
        ax=uc.reg_read(UC_X86_REG_AX)&0xffff
        if ax&0xff != 8:raise AssertionError('unexpected VGA index')
        p.rows.extend((uc.reg_read(UC_X86_REG_BX)&0xffff,ax>>8))
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(row):
    x,y,center,text=row
    p.write(0x7000,text+b'\0')
    p.rows=[]
    p.call(0x8bce,[x,y,12,0x7000,center])
    pixels=[]
    for offset,mask in zip(p.rows[::2],p.rows[1::2]):
        for bit in range(8):
            if mask & (0x80 >> bit): pixels.extend(((offset%80)*8+bit,offset//80))
    return [len(p.rows)//2]+p.rows+[len(pixels)//2]+pixels

def main():
    rng=random.Random(206)
    samples=[b'Game Over',b'Press ENTER to restart',b'SCORE:      0',b'Level 1 Completed',b'Bonus 6 x 1000',b'A_B',b'__AB__']
    rows=[[0,0,center,bytes([c])] for c in range(1,256) for center in (0,1)]
    rows += [[x,y,center,s] for s in samples for x,y in ((0,0),(80,-160),(-200,-100)) for center in (0,1)]
    alphabet=b'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 _:-!'
    rows += [[rng.randint(-180,100),rng.randint(-150,140),rng.randint(0,1),bytes(rng.choice(alphabet) for _ in range(rng.randint(1,24)))] for _ in range(500)]
    expected=[native(row) for row in rows]
    payload=''.join(f'{x} {y} {center} {s.hex()}\n' for x,y,center,s in rows)
    run=subprocess.run([str(ROOT/'target/debug/examples/classic_font_probe')],input=payload,text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(expected):raise AssertionError('omitted response')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:raise AssertionError(f'row {row[:3]}, input length {len(row[3])}: first mismatch at '+str(next((i for i,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))))
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'rows':sum(v[0] for v in expected),
            'set_pixels':sum(v[1+2*v[0]] for v in expected),'mismatches':0,
            'scope':'Original 8bce positive-color byte offsets and VGA bit masks, expanded to logical pixels before VGA hardware and clipping; model/font loaded from local image; randomized inputs and characters 1..255.'}
    (ROOT/'out/verification/mission-trace/classic-font-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
