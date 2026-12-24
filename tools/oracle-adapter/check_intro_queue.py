#!/usr/bin/env python3
"""Compare actual stage-intro model queues with the Rust presentation.

Original model coordinates remain in memory and are never written to the report.
"""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_SS, UC_X86_REG_ESP, UC_X86_REG_EIP

ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
assert spec and spec.loader
en=importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp=en.fp
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
for start,end in ((0x4c8a,0x4fbd),(0x073e,0x0f8a),(0x8d92,0x8f49),(0x919f,0x9290)):
    if image[header+start:header+end]!=p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')


def hook(uc,address,_size,_data):
    if address==fp.BASE+0x0f8a:
        off,seg=struct.unpack('<HH',p.read(0xb238,4))
        queue=[]
        seen=set()
        while off or seg:
            if seg!=0x7000 or off in seen or not 0x100<=off<0xf000:
                raise AssertionError('invalid queue pointer')
            seen.add(off)
            raw=bytes(uc.mem_read((seg<<4)+off,32))
            off,seg,kind,color,depth=struct.unpack_from('<HHhhi',raw)
            if not 2<=kind<=5: raise AssertionError(f'invalid face {kind}')
            xs,ys=struct.unpack_from('<5h',raw,12),struct.unpack_from('<5h',raw,22)
            offset_x=p.i16(0x22b6)-320
            offset_y=p.i16(0x22b8)-175
            queue.extend([depth,color,kind]+[n for i in range(kind) for n in (xs[i]+offset_x,ys[i]+offset_y)])
        p.queues.append([len(seen)]+queue)
    if address==fp.BASE+0x4f8a:
        if len(p.queues)!=p.count:
            raise AssertionError(f'wrong queue count {len(p.queues)} vs {p.count}')
        p.frames.append([len(p.queues)]+[v for queue in p.queues for v in queue])
        p.queues=[]
        if len(p.frames)==p.frame_limit:
            p.write(0x3b63,b'\x80')
p.uc.hook_add(UC_HOOK_CODE,hook)


def native(count,frames):
    en.init(p)
    p.put_i16(0xc708,count)
    for off in (0x5854,0x5cfa,0x61a0,0x6646,0x6aec): p.put_i16(off,1)
    p.put_v64(0x22d2,[0,0,0])
    p.put_v16(0x22ba,[0,0,16384])
    p.put_v16(0x22c0,[16384,0,0])
    p.put_v16(0x22c6,[0,16384,0])
    p.put_i16(0xb200,0x100)
    p.put_i16(0xb202,0x7000)
    p.write(0xa338,struct.pack('<H',0x7000))
    for routine in (0x8815,0x8876,0x0f8a,0x8766,0x8bce,0xa150,0x9673,0x6b37):
        p.uc.mem_write(fp.BASE+routine,b'\xc3')
    p.count=4
    p.frame_limit=frames
    p.frames=[]
    p.queues=[]
    for reg,value in ((UC_X86_REG_CS,fp.LOAD_SEG),(UC_X86_REG_DS,fp.DS_SEG),
                      (UC_X86_REG_ES,fp.DS_SEG),(UC_X86_REG_SS,fp.SS_SEG),
                      (UC_X86_REG_ESP,0xf000),(UC_X86_REG_EIP,0x4c8a)):
        p.uc.reg_write(reg,value)
    p.uc.mem_write(fp.Probe.linear(fp.SS_SEG,0xf000),struct.pack('<H',fp.RET_IP))
    p.returned=False
    p.uc.emu_start(fp.BASE+0x4c8a,0,count=10_000_000)
    if not p.returned: raise RuntimeError(f'count={count}, frames observed={len(p.frames)}')
    if len(p.frames)!=frames: raise AssertionError('native frame count mismatch')
    return p.frames


def main():
    env=dict(os.environ,NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    results={}
    for count in (0,6):
        frames=128
        expected=native(count,frames)
        run=subprocess.run([str(ROOT/'target/debug/examples/stage_intro_queue_trace'),str(count),str(frames)],env=env,capture_output=True,text=True,check=True)
        actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
        if len(actual)!=frames: raise AssertionError('Rust frame count mismatch')
        for i,(left,right) in enumerate(zip(expected,actual),1):
            if left!=right:
                first=next((k for k,(a,b) in enumerate(zip(left,right)) if a!=b),min(len(left),len(right)))
                raise AssertionError(f'count={count} frame={i} first difference={first}, DOS={left[first:first+12]}, Rust={right[first:first+12]}')
        results[str(count)]={'frames':frames, 'models':4*frames}
    report={'source_sha256':hashlib.sha256(image).hexdigest(),'scenarios':results,'mismatches':0,
            'scope':'Actual 4c8a stage-intro model and observer rotation, projection and queue, with and without linked objects, 128 consecutive frames each; original model held locally; text, VGA and audio suppressed.'}
    out=ROOT/'out/verification/mission-trace/intro-queue-report.json'
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))

if __name__=='__main__': main()
