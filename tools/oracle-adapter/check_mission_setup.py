#!/usr/bin/env python3
"""Compare DOS stage-setup instruction range with Lean IR and generated Rust."""
import hashlib
import importlib.util
import json
import subprocess
import struct
from pathlib import Path
from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
p = en.fp.Probe(en.fp.default_image())
image = en.fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
if image[header+0x1bf4:header+0x1ce3] != p.initial_image[0x1bf4:0x1ce3]:
    raise RuntimeError('relocated stage-setup bytes differ from source')

def stop(uc, address, size, data):
    if address == en.fp.BASE + 0x1ce3:
        p.returned = True
        uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE, stop)

requests, expected = [], []
for stage in list(range(-10,45)) + [-32768,-32767,-20000,16383,16384,20000,32766,32767]:
    for linked in (0,1,6,-1):
        en.init(p)
        p.put_i16(0xbf88, stage)
        p.put_i16(0xc708, linked)
        p.call(0x1bf4)
        expected.append([p.i16(0xbabe+i*2) for i in range(4)] + [p.i16(o) for o in (0xbfb6,0xc306,0x31a2,0xc2fc,0xc058)])
        requests.append(f'mission_setup {stage} {linked}')
payload='\n'.join(requests)+'\n'
rust=subprocess.run([str(ROOT/'target/debug/examples/probe')],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
lean=subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'),'replay'],input=payload,text=True,capture_output=True,check=True).stdout.splitlines()
assert len(requests)==len(rust)==len(lean)
errors=[]
for line,want,r,l in zip(requests,expected,rust,lean):
    r=[int(x) for x in r.split()]; l=[int(x) for x in l.split()]
    if want!=r or want!=l: errors.append({'request':line,'dos':want,'rust':r,'lean':l})
report={'vectors':len(requests),'mismatches':len(errors),'examples':errors[:8],
 'source_sha256':hashlib.sha256(en.fp.default_image().read_bytes()).hexdigest(),
 'scope':'Original instructions 1bf4..1ce3; stage and linked count supplied; stops before intro; not full-game execution.'}
(ROOT/'out/verification/spatial-raiders/mission-setup-oracle.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report))
if errors: raise SystemExit(1)
(ROOT/'crates/netwars-spatial/tests/fixtures/dos-mission-setup-v206.txt').write_text(
 '# Original DOS stage setup, instructions 1bf4..1ce3; source SHA-256 '+report['source_sha256']+'\n'+
 ''.join(r+'\t'+' '.join(map(str,w))+'\n' for r,w in zip(requests,expected)))
