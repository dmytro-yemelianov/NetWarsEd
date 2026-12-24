#!/usr/bin/env python3
"""Compare isolated DOS 5d86 spawning with typed Lean IR and generated Rust."""
from __future__ import annotations
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT / 'tools/oracle-adapter/check_spatial_enemies.py')
assert spec and spec.loader
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
NPC = 0xc388

def native(p, w):
    assert len(w) == 44
    en.init(p)
    en.put_entity(p, NPC, w[:22])
    p.put_i16(NPC + 0x66, w[42])
    p.put_v64(0x22d2, w[22:25])
    p.put_v16(0x22ba, w[25:28])
    p.put_v16(0x22c0, w[28:31])
    p.put_v16(0x22c6, w[31:34])
    for i in range(4): p.put_i16(0xbabe + i * 2, w[34 + i])
    for off, value in [(0xc2fc, w[38]), (0xc058, w[39]), (0xc708, w[40]),
                       (0xc306, int(w[41] != 0)), (0x31a2, w[43])]:
        p.put_i16(off, value)
    p.call(0x5d86)
    return en.get_entity(p, NPC) + [p.i16(0xbabe+i*2) for i in range(4)] + [
        p.i16(0xc2fc), p.i16(0xc058), p.i16(NPC+0x66), int(w[41] != 0 and p.i16(NPC) > 0)]

def run():
    rng = random.Random(440961)
    p = en.fp.Probe(en.fp.default_image())
    image = en.fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    for start, end in ((0x5d86, 0x5efb), (0x8f85, 0x9064)):
        if image[header+start:header+end] != p.initial_image[start:end]:
            raise RuntimeError(f'relocated bytes differ from source in {start:04x}..{end:04x}')
    report = {'vectors': 0, 'mismatches': 0, 'examples': []}
    fixtures = []
    requests = []
    expected_rows = []
    axes = [[0,0,16384,16384,0,0,0,16384,0], [10000,-9000,7000,-16000,12000,-3000,15000,5000,-12000],
            [0,0,-32768,-32768,32767,-1,32767,-32768,1]]
    for i in range(2048):
        slot = en.seed_entity(pos=(rng.randrange(-10**9,10**9),0,0), active=0, phase=rng.choice([-1,0,1,4]),
             scale=rng.choice([-4,0,65]), pitch=rng.randrange(-100,100), roll=rng.randrange(-100,100), yaw=rng.randrange(-100,100))
        player = [rng.choice([-(2**63), 2**63-1, 0, rng.randrange(-10**9,10**9)]) for _ in range(3)]
        quotas = [rng.choice([-1,0,0,1,2,8]) for _ in range(4)]
        w = slot + player + axes[i%len(axes)] + quotas + [rng.choice([-32768,-1,0,1,2,3,4,32767]),
            rng.choice([-32768,-1,0,1,2,3,4,32767]), rng.choice([0,1,6]), int(i%7 != 0), rng.randrange(-4,12),
            rng.choice([500,600,900,1000])]
        line = 'spawn_npc ' + ' '.join(map(str,w))
        requests.append(line)
        expected_rows.append(native(p,w))
    payload = '\n'.join(requests)+'\n'
    rust = subprocess.run([str(ROOT/'target/debug/examples/probe')], input=payload, capture_output=True, text=True, check=True)
    lean = subprocess.run([str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay'], input=payload, capture_output=True, text=True, check=True)
    rust_rows, lean_rows = rust.stdout.splitlines(), lean.stdout.splitlines()
    if len(rust_rows) != len(requests) or len(lean_rows) != len(requests): raise RuntimeError('missing probe response')
    for line, expected, rust_line, lean_line in zip(requests, expected_rows, rust_rows, lean_rows):
        actual = [int(x) for x in rust_line.split()]
        interpreted = [int(x) for x in lean_line.split()]
        report['vectors'] += 1
        if expected != actual or expected != interpreted:
            report['mismatches'] += 1
            if len(report['examples']) < 8: report['examples'].append({'request':line, 'dos':expected,'rust':actual,'lean':interpreted})
        elif len(fixtures) < 96: fixtures.append((line, expected))
    report.update(source_sha256=hashlib.sha256(en.fp.default_image().read_bytes()).hexdigest(), unicorn='2.1.4',
      scope='Original 5d86; single available NPC slot or zero slot bound; isolated fresh BSS, configurable quotas, position and player basis; not full game.')
    out = ROOT/'out/verification/spatial-raiders/spawn-oracle-report.json'
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
    if report['mismatches']: raise SystemExit(1)
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-npc-spawn-v206.txt'
    fixture.write_text('# Original DOS 5d86 isolated spawn observations; source SHA-256 '+report['source_sha256']+'\n' +
        ''.join(line+'\t'+' '.join(map(str,out))+'\n' for line,out in fixtures))

if __name__ == '__main__': run()
