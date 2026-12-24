#!/usr/bin/env python3
"""Compare score/name insertion through DOS 5419 and the Rust mission scene."""
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(spec);spec.loader.exec_module(en)
fp=en.fp;fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
if image[h+0x5419:h+0x5522]!=p.initial_image[0x5419:0x5522]:raise RuntimeError('unexpected score insertion relocation')
def hook(uc,address,_size,_data):
    if address==fp.BASE+0x5522:p.returned=True;uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(row):
    en.init(p)
    for i,value in enumerate(row[:10]):
        p.put_i32(0x2bce+4*i,value);p.write(0xc02a+4*i,bytes([65+i])*3+b'\0')
    p.put_i32(0x2af2,row[10]);p.put_i16(0x2bf8,0);p.write(0xa338,struct.pack('<H',0xa33b))
    p.uc.mem_write(fp.BASE+0x92ff,b'\xc3');p.uc.mem_write(fp.BASE+0x8d13,b'\x31\xc0\xc3')
    p.call(0x5419)
    slot=p.i16(0xbfb8) if p.i16(0x2bf8)==-1 else -1
    names=bytearray(p.read(0xc02a,40))
    if slot>=0:names[slot*4:slot*4+4]=b'\0'*4
    return [p.i32(0x2bce+4*i) for i in range(10)]+[slot]+list(names)
def main():
    rng=random.Random(206)
    boards=[[1000*i for i in range(1,11)],[7]*10]
    boards += [sorted(rng.randint(-1000000,1000000) for _ in range(10)) for _ in range(80)]
    rows=[board+[score] for board in boards for score in (board[0],board[0]+1,board[4],board[-1],board[-1]+1)]
    expected=[native(row) for row in rows]
    run=subprocess.run([str(ROOT/'target/debug/examples/high_score_names_probe')],input=''.join(' '.join(map(str,r))+'\n' for r in rows),text=True,capture_output=True,check=True)
    actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
    if len(actual)!=len(rows):raise AssertionError('omitted response')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:raise AssertionError(f'{row}: DOS={left}, Rust={right}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'mismatches':0,
            'scope':'Original 5419 score and associated name shifts before initials entry, versus scene death transition; blank placeholder applied to pending Rust name; no file IO or startup.'}
    (ROOT/'out/verification/mission-trace/highscore-names-report.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
