#!/usr/bin/env python3
"""Compare original keyboard level-selection transitions to Lean and Rust."""
import importlib.util,json,random,struct,subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(s);s.loader.exec_module(en);fp=en.fp;fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
if image[h+0x4110:h+0x43a2]!=p.initial_image[0x4110:0x43a2]:raise RuntimeError('unexpected level selector relocation')
def hook(uc,address,_size,_data):
    if address==fp.BASE+0x4290:p.put_i16(0xbf88,p.level)
    if address==fp.BASE+0x437a and p.key not in (13,27):
        p.returned=True;uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(level,key):
    en.init(p);p.level=level;p.key=key;p.put_i16(0x2ac6,0);p.write(0xa338,struct.pack('<H',0xa33b));p.put_i16(0xd780,key)
    p.uc.mem_write(fp.BASE+0x8d13,b'\xa1\x80\xd7\xc3')
    for off in (0x8815,0x8876,0x082c,0x0f8a,0x8a45,0x6b37,0x8bce,0xa150,0x9673):p.uc.mem_write(fp.BASE+off,b'\xc3')
    p.call(0x4110)
    action=0 if key not in (13,27) else 1 if p.uc.reg_read(UC_X86_REG_AX)&0xffff==0 else 2
    return [p.i16(0xbf88),action]
def main():
    rng=random.Random(206)
    rows=[[level,key] for level in (-32768,-1,0,1,6,7,8,32767) for key in (0,8,13,27,18432,20480,-1)]
    rows += [[rng.randint(-32768,32767),rng.choice((0,13,27,18432,20480,rng.randint(-32768,32767)))] for _ in range(500)]
    expected=[native(*r) for r in rows];requests=['level_select '+' '.join(map(str,r)) for r in rows];payload='\n'.join(requests)+'\n'
    for name,cmd in (('Lean',[str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay']),('Rust',[str(ROOT/'target/debug/examples/probe')])):
        run=subprocess.run(cmd,input=payload,text=True,capture_output=True,check=True);actual=[list(map(int,s.split())) for s in run.stdout.splitlines()]
        if len(actual)!=len(rows):raise AssertionError('omitted response')
        for row,left,right in zip(rows,expected,actual):
            if left!=right:raise AssertionError(f'{name} {row}: DOS={left} Rust={right}')
    fixture=ROOT/'crates/netwars-spatial/tests/fixtures/dos-level-select-v206.txt'
    fixture.write_text('# DOS 4110 keyboard level selection; rendering stubbed\n'+''.join(q+'\t'+' '.join(map(str,v))+'\n' for q,v in zip(requests,expected)))
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'mismatches':0,'scope':'Original 4110 single keyboard selection frame; initial selected level injected after original reset; rendering and mouse mode stubbed.'}
    (ROOT/'out/verification/mission-trace/level-select-report.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
