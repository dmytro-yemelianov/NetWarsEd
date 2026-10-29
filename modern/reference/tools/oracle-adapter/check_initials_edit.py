#!/usr/bin/env python3
"""Compare initials-entry key handling to original 52e8, Lean IR, and Rust."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(spec);spec.loader.exec_module(en)
fp=en.fp;fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x52e8:header+0x5419]!=p.initial_image[0x52e8:0x5419]:raise RuntimeError('unexpected relocation in initials routine')
def native(length,key):
    en.init(p)
    p.write(0xa338,struct.pack('<H',0xa33b))
    p.put_i16(0x2bf6,length);p.put_i16(0x2bf8,-1);p.put_i16(0xbfb8,0)
    p.put_i32(0x2af2,1234)
    p.write(0xc308,b'ABC'[:length]+b'\0')
    # Keep injected instructions constant between runs: Unicorn may cache code
    # blocks even when their immediate bytes are rewritten.
    p.write(0xd780,struct.pack('<h',key))
    p.uc.mem_write(fp.BASE+0x8d13,b'\xa1\x80\xd7\xc3')
    for routine in (0x8bce,0x8a45,0xa150,0x55e4):p.uc.mem_write(fp.BASE+routine,b'\xc3')
    p.call(0x52e8)
    after=p.i16(0x2bf6)
    action=3 if p.i16(0x2bf8)==1 else 1 if after>length else 2 if after<length else 0
    if action==3:
        assert p.i32(0x2af2)==0, 'DOS did not reset the completed score'
        assert p.read(0xc02a,4)==(b'ABC'[:length]+b'\0'*(4-length)), 'DOS did not copy the initials'
    else:
        assert p.i32(0x2af2)==1234, 'DOS changed the score before initials were committed'
    return [after,action]
def main():
    rng=random.Random(206)
    keys=list(range(256))+[-32768,-1,256,0x4800,0x5000,0x5300,32767]
    rows=[[length,key] for length in range(4) for key in keys]
    rows += [[rng.randrange(4),rng.randint(-32768,32767)] for _ in range(500)]
    expected=[native(*row) for row in rows]
    requests=['initials_edit '+' '.join(map(str,row)) for row in rows]
    payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        run=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True)
        actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
        if len(actual)!=len(rows):raise AssertionError(f'{name} omitted result')
        for row,left,right in zip(rows,expected,actual):
            if left!=right:raise AssertionError(f'{name} {row}: DOS={left}, result={right}')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-initials-edit-v206.txt'
    fixture.write_text('# DOS 52e8 initials length and action; save and drawing stubbed\n'+''.join(q+'\t'+' '.join(map(str,a))+'\n' for q,a in list(zip(requests,expected))[::7]))
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'vectors':len(rows),'mismatches':0,
            'scope':'Original 52e8 initials key/length action, score reset and initials copy on commit with keyboard injected; drawing, formatting and persistence stubbed; tested lengths 0..3.'}
    (ROOT/'out/verification/mission-trace/initials-edit-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
