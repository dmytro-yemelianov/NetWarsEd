#!/usr/bin/env python3
"""Compare postgame/level-selector text calls before font rendering."""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP,UC_X86_REG_SS
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(spec);spec.loader.exec_module(en)
fp=en.fp;fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
for a,b in ((0x4fbd,0x5203),(0x52e8,0x5419),(0x5203,0x52e8),(0x4110,0x43a2)):
    if image[h+a:h+b]!=p.initial_image[a:b]:raise RuntimeError(f'unexpected relocation {a:x}')
def cstring(ptr):return p.read(ptr,128).split(b'\0')[0]
def hook(uc,address,_size,_data):
    if address not in (fp.BASE+0x8bce,fp.BASE+0x6b37,fp.BASE+0xa150):return
    sp=uc.reg_read(UC_X86_REG_ESP)&0xffff;ss=uc.reg_read(UC_X86_REG_SS)
    raw=bytes(uc.mem_read((ss<<4)+sp+2,12));args=struct.unpack('<6H',raw)
    if address==fp.BASE+0xa150:
        dest,ptr,a,b=args[:4];fmt=cstring(ptr);val=struct.unpack('<h',struct.pack('<H',a))[0]
        if fmt==b'%8ld':
            score=struct.unpack('<i',struct.pack('<HH',a,b))[0];result=f'{score:8}'.encode()
        elif fmt in (b'Your score is ranked %d',b'%d'):result=fmt%val
        else:raise AssertionError(f'unexpected format {fmt!r}')
        p.write(dest,result+b'\0')
    elif address==fp.BASE+0x8bce:
        x,y,color,ptr,center=struct.unpack('<hhHHH',raw[:10]);p.calls.append((0,x,y,color,center,cstring(ptr)))
    else:
        x,y,color,scale,ptr=struct.unpack('<hhhHH',raw[:10]);p.calls.append((1,x,y,color,scale,cstring(ptr)))
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(row):
    en.init(p);p.write(0xa338,struct.pack('<H',0xa33b))
    for off,val in ((0x2aa8,12),(0x2aaa,10),(0x22b6,320),(0x22b8,175),(0x2ac6,0)):p.put_i16(off,val)
    for routine in (0x8bce,0x6b37,0x8a45,0xa150,0x8815,0x8876,0x082c,0x0f8a,0x9673):p.uc.mem_write(fp.BASE+routine,b'\xc3')
    mode=row[0]
    p.put_i16(0xd780,13 if mode=='level' else 0)
    p.uc.mem_write(fp.BASE+0x8d13,b'\xa1\x80\xd7\xc3')
    if mode=='initial':
        slot=int(row[1]);name=b'' if row[2]=='-' else bytes.fromhex(row[2]);p.put_i16(0xbfb8,slot);p.put_i16(0x2bf6,len(name));p.write(0xc308,name+b'\0');routine=0x52e8
    elif mode=='scores':
        for i,score in enumerate(row[1:]):
            p.put_i32(0x2bce+i*4,int(score));p.write(0xc02a+i*4,bytes([65+i])*3+b'\0')
        routine=0x5203
    elif mode=='title':routine=0x4fbd
    else:routine=0x4110
    p.calls=[];p.call(routine)
    out=[len(p.calls)]
    for kind,x,y,color,center,value in p.calls:out.extend((kind,x,y,color,center,len(value),*value))
    return out
def main():
    rng=random.Random(206)
    rows=[['initial',slot,name] for slot in range(10) for name in ('-','41','4142','414243')]
    rows += [['scores']+sorted(rng.randint(0,1000000) for _ in range(10)) for _ in range(40)]
    rows += [['level']]
    rows += [['title']]
    expected=[native(row) for row in rows]
    payload=''.join(' '.join(map(str,row))+'\n' for row in rows)
    run=subprocess.run([str(ROOT/'target/debug/examples/postgame_text_probe')],input=payload,text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(rows):raise AssertionError('omitted result')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:
            i=next((i for i,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))
            raise AssertionError(f'{row} difference {i}: DOS={left[i:i+20]} Rust={right[i:i+20]}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'text_calls':sum(r[0] for r in expected),'mismatches':0,
            'scope':'Original 4fbd title, 52e8 initials, 5203 score table and 4110 level-selector text calls; input and formatting stubbed; before font/VGA rendering.'}
    (ROOT/'out/verification/mission-trace/postgame-text-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
