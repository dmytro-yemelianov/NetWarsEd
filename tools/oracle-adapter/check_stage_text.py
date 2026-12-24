#!/usr/bin/env python3
"""Compare original stage introduction and interstage text calls before rasterization."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
for start,end in ((0x4c8a,0x4fbd),(0x43a2,0x45c6)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation {start:x}..{end:x}')

def cstring(ptr):
    return p.read(ptr,128).split(b'\0')[0]
def signed(value):
    return struct.unpack('<h',struct.pack('<H',value))[0]
def hook(uc,address,_size,_data):
    if address in (fp.BASE+0x4f8a,fp.BASE+0x4590):
        p.write(0x3b63,b'\x80')
    if address not in (fp.BASE+0x8bce,fp.BASE+0x6b37,fp.BASE+0xa150): return
    sp=uc.reg_read(UC_X86_REG_ESP)&0xffff
    ss=uc.reg_read(UC_X86_REG_SS)
    raw=bytes(uc.mem_read((ss<<4)+sp+2,16))
    words=struct.unpack('<8H',raw)
    if address == fp.BASE+0xa150:
        dest,ptr,a,b=words[:4]
        fmt=cstring(ptr)
        if fmt == b'SCORE: %6ld':
            value=struct.unpack('<i',struct.pack('<HH',a,b))[0]
            result=f'SCORE: {value:6}'.encode('ascii')
        elif fmt == b'Bonus %d x %d':
            result=fmt % (signed(a),signed(b))
        elif fmt in (b'Level %d',b'Level %d Completed',b'Speed Factor    %d',b'Turn Factor     %d',b'Shield Strength %d',b'%d'):
            result=fmt % signed(a)
        else:
            raise AssertionError(f'unexpected DOS format: {fmt!r}')
        p.write(dest,result+b'\0')
    elif address == fp.BASE+0x8bce:
        x,y,color,ptr,center=struct.unpack('<hhHHH',raw[:10])
        p.calls.append((0,x,y,color,center,cstring(ptr)))
    else:
        x,y,color,scale,ptr=struct.unpack('<hhhHH',raw[:10])
        p.calls.append((1,x,y,color,scale,cstring(ptr)))
p.uc.hook_add(UC_HOOK_CODE,hook)

def native(row):
    en.init(p)
    p.write(0xa338,struct.pack('<H',0xa33b))
    for off,value in ((0x2aa8,12),(0x2ade,160),(0x2ae0,-160),(0x22b6,320),(0x22b8,175),(0x2aea,0),(0x2af0,32)):
        p.put_i16(off,value)
    for off in (0x8815,0x8876,0x082c,0x0f8a,0x8bce,0x6b37,0xa150,0x9673):
        p.uc.mem_write(fp.BASE+off,b'\xc3')
    mode,*w=row
    p.put_i16(0xbf88,w[0])
    if mode=='intro':
        for i,n in enumerate(w[1:5]): p.put_i16(0xbabe+i*2,n)
        p.put_i16(0x31a2,w[5])
        p.put_i16(0xc708,6)
        routine=0x4c8a
    else:
        p.put_i16(0xc708,w[1]);p.put_i32(0x2af2,w[2]);routine=0x43a2
    p.calls=[]
    p.call(routine)
    out=[len(p.calls)]
    for kind,x,y,color,align,value in p.calls:
        out.extend((kind,x,y,color,align,len(value),*value))
    return out

def main():
    rng=random.Random(206)
    rows=[['intro',stage,*quota,speed]
          for stage in (0,1,7,13,32) for quota in ((8,0,0,0),(8,8,2,6),(0,0,0,8))
          for speed in (500,1000)]
    rows += [['intro',rng.randint(0,30),*[rng.randint(0,8) for _ in range(4)],rng.randint(500,1000)] for _ in range(80)]
    rows += [['inter',stage,count,score] for stage in (0,1,7,13,32) for count in range(7) for score in (0,999900,1000000)]
    expected=[native(row) for row in rows]
    payload=''.join(' '.join(map(str,row))+'\n' for row in rows)
    run=subprocess.run([str(ROOT/'target/debug/examples/stage_text_probe')],input=payload,text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(expected):raise AssertionError('Rust omitted result')
    for row,left,right in zip(rows,expected,actual):
        if left!=right: raise AssertionError(f'{row}: DOS={left} Rust={right}')
    fixture=ROOT/'crates/netwars-client/tests/fixtures/dos-stage-text-v206.txt'
    fixture.write_text('# Original stage text calls, including numeric vector calls, before rasterization\n'+
        ''.join(' '.join(map(str,row))+'\t'+' '.join(map(str,out))+'\n' for row,out in list(zip(rows,expected))[::5]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),'calls':sum(item[0] for item in expected),'mismatches':0,
            'scope':'Original 4c8a and 43a2, one acknowledged frame per input; DOS format routine stubbed with observed format strings; font rasterization, VGA, audio and frame timing excluded.'}
    (ROOT/'out/verification/mission-trace/stage-text-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
