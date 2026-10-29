#!/usr/bin/env python3
"""Compare original projectile/circle scanlines before final VGA writes."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_CX, UC_X86_REG_DI, UC_X86_REG_DX, UC_X86_REG_EIP

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H',image,8)[0]*16
for start,end in ((0x139e,0x1641), (0x8627,0x86f4), (0x8766,0x8815), (0x9566,0x9585)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def signed(value):
    return ((value+32768) % 65536)-32768

def hook(uc,address,_size,_data):
    if address == fp.BASE+0x8662:
        left = signed(uc.reg_read(UC_X86_REG_DX)&0xffff)
        right = signed(uc.reg_read(UC_X86_REG_CX)&0xffff)
        p.spans.append((left,right,p.i16(0xb236)))
        if p.i16(0xb1cc) != p.expected_color:
            raise AssertionError('unexpected original scanline color')
        # Original clipping has completed; skip only final VGA port writes.
        uc.reg_write(UC_X86_REG_EIP,0x86f1)
    relative = address-fp.BASE
    offsets = {0x87d4:80,0x87e1:81,0x87f7:0,0x87fe:160}
    if relative == 0x87c6:
        p.marker_colors.append((uc.reg_read(UC_X86_REG_AX)>>8)&0xff)
    if relative in offsets:
        off = (uc.reg_read(UC_X86_REG_DI)&0xffff)+offsets[relative]
        mask = (uc.reg_read(UC_X86_REG_AX)>>8)&0xff
        row,col = divmod(off,80)
        for bit in range(8):
            if mask & (0x80>>bit):
                x = col*8+bit-320
                p.spans.append((x,x,row-175))
p.uc.hook_add(UC_HOOK_CODE,hook)

def normalized(spans):
    result = []
    for left,right,y in sorted(spans,key=lambda s:(s[2],s[0],s[1])):
        if result and result[-1][2] == y and left <= result[-1][1]+1:
            old_left,old_right,_ = result[-1]
            result[-1] = (old_left,max(old_right,right),y)
        else:
            result.append((left,right,y))
    return result

def native(row, color=12):
    kind,x,y,outer,inner = row
    en.init(p)
    p.put_i16(0xb1f2,0x7000)
    p.spans, p.marker_colors, p.expected_color = [], [], color
    args = [x,y,outer,color] if kind == 0 else [x,y,outer,inner,color]
    p.call(0x139e if kind == 0 else 0x1496,args)
    if p.marker_colors and p.marker_colors != [color]:
        raise AssertionError('unexpected original marker color')
    return normalized(p.spans)

def main():
    rng = random.Random(206)
    points = [(0,0),(-320,0),(319,0),(-319,-174),(318,173),(-321,175),
              (32767,0),(-32768,0),(0,32767),(0,-32768)]
    rows = [(kind,x,y,r,inner) for kind in (0,1) for x,y in points
            for r,inner in ((0,0),(1,0),(2,0),(2,1),(7,4),(32,16),(128,64),(129,64))]
    rows += [(rng.randrange(2),rng.randint(-500,500),rng.randint(-260,260),
              rng.choice((0,1,2,3,7,16,32,64,128,129)),rng.randint(0,128)) for _ in range(800)]
    rows += [(rng.randrange(2),rng.randint(-500,500),rng.randint(-260,260),
              rng.choice((-32768,-12345,-1,0,1,2,128,129,32767)),
              rng.choice((-32768,-12345,-1,0,1,127,128,129,32767))) for _ in range(300)]
    expected = [native(row) for row in rows]
    payload = ''.join(' '.join(map(str,row))+'\n' for row in rows)
    run = subprocess.run([str(ROOT/'target/debug/examples/projectile_spans_probe')],
                         input=payload,text=True,capture_output=True,check=True)
    outputs = [list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(outputs) != len(rows): raise AssertionError('Rust probe omitted results')
    for row,want,raw in zip(rows,expected,outputs):
        if len(raw) != 1+3*raw[0]: raise AssertionError('invalid Rust scanline output')
        actual = normalized([tuple(raw[i:i+3]) for i in range(1,len(raw),3)])
        if want != actual:
            raise AssertionError(f'{row}: DOS={want[:20]} Rust={actual[:20]}')
    fixture = ROOT/'crates/netwars-client/tests/fixtures/dos-projectile-raster-v206.txt'
    samples = list(zip(rows,expected))[:160]+list(zip(rows,expected))[160::12]
    fixture.write_text('# DOS 139e/1496 normalized clipped scanlines\n'+
                       ''.join(' '.join(map(str,row))+'\t'+str(len(spans))+
                               ''.join(' '+' '.join(map(str,span)) for span in spans)+'\n'
                               for row,spans in samples))
    report = {'source_sha256':hashlib.sha256(image).hexdigest(),'cases':len(rows),
              'visible_cases':sum(bool(x) for x in expected),'scanlines':sum(len(x) for x in expected),
              'mismatches':0,'scope':'Original 139e/1496, 9566 and 8627 clipping versus Rust logical scanlines, including small 8766 masks; final VGA writes and GPU excluded.'}
    out = ROOT/'out/verification/mission-trace/projectile-raster-report.json'
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
