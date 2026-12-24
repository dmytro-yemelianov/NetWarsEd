#!/usr/bin/env python3
"""Observe the original timer hook and interrupt handler in isolated Unicorn."""
import hashlib
import importlib.util
import json
import struct
from pathlib import Path
from unicorn import UC_HOOK_CODE, UC_HOOK_INTR
from unicorn.x86_const import (UC_X86_REG_AX, UC_X86_REG_BX, UC_X86_REG_CX, UC_X86_REG_DX,
    UC_X86_REG_SI, UC_X86_REG_DI, UC_X86_REG_BP, UC_X86_REG_DS, UC_X86_REG_ES)

ROOT=Path(__file__).resolve().parents[2]
s=importlib.util.spec_from_file_location('fp',ROOT/'tools/oracle-adapter/flight_probe.py')
fp=importlib.util.module_from_spec(s);s.loader.exec_module(fp)
p=fp.Probe(fp.default_image())
image=fp.default_image().read_bytes()
header=struct.unpack_from('<H',image,8)[0]*16
if image[header+0x941e:header+0x9464] != p.initial_image[0x941e:0x9464]:
    raise RuntimeError('timer code modified by MZ relocations')

calls=[]
def interrupt(uc, number, _):
    if number != 0x21: raise RuntimeError(f'unexpected interrupt {number}')
    ax=uc.reg_read(UC_X86_REG_AX)&0xffff
    if ax == 0x351c:
        calls.append(['get', 0x1c])
        uc.reg_write(UC_X86_REG_ES,0x3456)
        uc.reg_write(UC_X86_REG_BX,0x789a)
    elif ax == 0x251c:
        calls.append(['set',0x1c,uc.reg_read(UC_X86_REG_DS)&0xffff,uc.reg_read(UC_X86_REG_DX)&0xffff])
    else: raise RuntimeError(f'unexpected DOS call {ax:04x}')
p.uc.hook_add(UC_HOOK_INTR,interrupt)
p.reset();p.call(0x9448)
old=struct.unpack('<HH',bytes(p.uc.mem_read(fp.BASE+0x9464,4)))
assert calls==[['get',0x1c],['set',0x1c,0x1000,0x941e]] and old==(0x789a,0x3456)

def stop_at_chain(uc,address,size,_):
    if address==fp.BASE+0x9443:
        p.returned=True
        uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE,stop_at_chain)
registers=[UC_X86_REG_AX,UC_X86_REG_BX,UC_X86_REG_CX,UC_X86_REG_DX,UC_X86_REG_SI,UC_X86_REG_DI,UC_X86_REG_BP]
rows=[]
for start in [0,1,32767,-32768,-1]:
    p.reset();p.put_i16(0x2aca,0);p.put_i16(0x3bc9,start)
    p.uc.mem_write(fp.BASE+0x9166,struct.pack('<H',fp.DS_SEG))
    before=[0x1234,0x2345,0x3456,0x4567,0x5678,0x6789,0x789a]
    for reg,value in zip(registers,before): p.uc.reg_write(reg,value)
    p.call(0x941e)
    after=[p.uc.reg_read(reg)&0xffff for reg in registers]
    value=p.i16(0x3bc9);expected=((start+1+32768)%65536)-32768
    assert value==expected and before==after
    rows.append([start,value])
report={'source_sha256':hashlib.sha256(image).hexdigest(), 'installed_interrupt':calls,
 'previous_vector':[hex(x) for x in old], 'counter_vectors':rows,
 'scope':'Original 9448 with simulated DOS vector calls; original 941e until chain jump, sound disabled, DS initialized. No BIOS/PIT or real-time execution.'}
out=ROOT/'out/verification/spatial-raiders/timer-oracle.json';out.write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report))
