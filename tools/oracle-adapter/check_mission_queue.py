#!/usr/bin/env python3
"""Compare real mission-frame primitive queues, before rasterization.

The controlled scenario starts at the same seeded state as the mission trace.
Original geometry is held in memory only, and the report contains counts only.
"""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT/'tools/oracle-adapter/check_mission_trace.py')
assert spec and spec.loader
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp = mission.fp


def native_queue(p):
    off, seg = struct.unpack('<HH', p.read(0xb238, 4))
    seen, faces = set(), []
    while off or seg:
        if seg != 0x7000 or off in seen or not 0x100 <= off < 0xf000:
            raise AssertionError(f'unexpected queue pointer {seg:04x}:{off:04x}')
        seen.add(off)
        raw = bytes(p.uc.mem_read((seg << 4) + off, 32))
        off, seg, kind, color, depth = struct.unpack_from('<HHhhi', raw)
        if not 0 <= kind <= 5 or not 0 <= color <= 15:
            raise AssertionError(f'invalid primitive {kind} {color}')
        xs, ys = struct.unpack_from('<5h',raw,12), struct.unpack_from('<5h',raw,22)
        points = [xs[0],ys[0],xs[1],ys[1] if kind == 1 else 0] if kind < 2 else [n for i in range(kind) for n in (xs[i],ys[i])]
        faces.extend([depth,color,kind]+points)
    return [len(seen)]+faces


def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    results = {}
    for scenario, steps in (('duel',256),('maneuver',512),('complete',2000)):
        p = mission.make_probe(scenario, render_queue=True)
        wireframe = bool(os.environ.get('NETWARS_WIREFRAME'))
        if wireframe:
            mission.configure_wireframe(p)
        image = fp.default_image().read_bytes()
        header = struct.unpack_from('<H', image, 8)[0]*16
        for start, end in ((0x073e,0x0f8a), (0x118a,0x139e), (0x67f3,0x6a2a), (0x919f,0x9290)):
            if image[header+start:header+end] != p.initial_image[start:end]:
                raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
        run = subprocess.run([str(ROOT/'target/debug/examples/mission_queue_trace'),str(steps),scenario],
                             env=env,text=True,capture_output=True,check=True)
        rows = [line.split('\t') for line in run.stdout.splitlines()]
        total = 0
        for tick,(controls,output) in enumerate(rows,1):
            mission.set_inputs(p, [0]*749+[int(c) for c in controls])
            p.call(0x1dc6)
            expected, actual = native_queue(p), list(map(int,output.split()))
            total += expected[0]
            if expected != actual:
                first = next((k for k,(a,b) in enumerate(zip(expected[1:],actual[1:]), 1) if a != b),min(len(expected),len(actual)))
                raise AssertionError(f'{scenario} tick {tick}: first difference {first}, native entries {expected[0]}, Rust entries {actual[0]}, DOS={expected[first:first+15]} Rust={actual[first:first+15]}')
        results[scenario] = {'ticks':len(rows),'entries':total}
        if not rows or not total: raise AssertionError('empty trace')
        print(f'{scenario}: {len(rows)} frames, {total} queue entries matched', flush=True)
    report = {'source_sha256':hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios':results,'mismatches':0,
              'wireframe':wireframe,
              'scope':'Controlled original main-loop slices with original model/projectile/explosion queue enabled, before rasterization; original startup, hardware, VGA and audio not executed.'}
    out = ROOT/('out/verification/mission-queue/wire-report.json' if wireframe else 'out/verification/mission-queue/report.json')
    out.parent.mkdir(parents=True,exist_ok=True)
    out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__': main()
