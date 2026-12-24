#!/usr/bin/env python3
"""Compare DOS high-score write payload with the client's local file format."""
import importlib.util,json,random,struct,subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX,UC_X86_REG_ESP,UC_X86_REG_SS
ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('en',ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en=importlib.util.module_from_spec(s);s.loader.exec_module(en);fp=en.fp;fp.SS_SEG=fp.DS_SEG
p=fp.Probe(fp.default_image());image=fp.default_image().read_bytes();h=struct.unpack_from('<H',image,8)[0]*16
if image[h+0x55e4:h+0x5644]!=p.initial_image[0x55e4:0x5644]:raise RuntimeError('unexpected save routine relocation')
def hook(uc,address,_size,_data):
    if address==fp.BASE+0xa7dc:uc.reg_write(UC_X86_REG_AX,3)
    elif address==fp.BASE+0xb53b:
        sp=uc.reg_read(UC_X86_REG_ESP)&0xffff;ss=uc.reg_read(UC_X86_REG_SS)
        fd,ptr,size=struct.unpack('<3H',bytes(uc.mem_read((ss<<4)+sp+2,6)))
        if fd!=3 or size!=40:raise AssertionError('unexpected write')
        p.chunks.append(p.read(ptr,size));uc.reg_write(UC_X86_REG_AX,size)
p.uc.hook_add(UC_HOOK_CODE,hook)
def native(scores):
    en.init(p)
    for i,score in enumerate(scores):p.put_i32(0x2bce+4*i,score);p.write(0xc02a+4*i,bytes([65+i])*3+b'\0')
    for off in (0xad0d,0xacd4,0xa7dc,0xb53b,0xa793):p.uc.mem_write(fp.BASE+off,b'\xc3')
    p.chunks=[];p.call(0x55e4)
    if len(p.chunks)!=2:raise AssertionError(f'unexpected chunk count {len(p.chunks)}')
    return b''.join(p.chunks).hex()
def main():
    rng=random.Random(206);rows=[sorted(rng.randint(-2147483648,2147483647) for _ in range(10)) for _ in range(200)]
    expected=[native(row) for row in rows]
    run=subprocess.run([str(ROOT/'target/debug/examples/score_file_probe')],input=''.join(' '.join(map(str,row))+'\n' for row in rows),text=True,capture_output=True,check=True)
    actual=run.stdout.splitlines()
    if len(actual)!=len(rows):raise AssertionError('omitted response')
    for row,left,right in zip(rows,expected,actual):
        if left!=right:raise AssertionError(f'{row}: DOS={left}, Rust={right}')
    report={'source_sha256':fp.SHA256,'vectors':len(rows),'bytes_per_file':80,'mismatches':0,
            'scope':'Original 55e4 intercepted write buffers; synthetic sorted scores/initials; filename and DOS file services stubbed, no filesystem effects.'}
    (ROOT/'out/verification/mission-trace/score-file-report.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report))
if __name__=='__main__':main()
