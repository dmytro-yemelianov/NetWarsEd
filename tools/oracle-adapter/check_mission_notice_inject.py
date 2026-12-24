#!/usr/bin/env python3
"""Compare collision and pickup notices in controlled DOS mission frames."""
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT / 'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp = mission.fp

def main():
    fixture = []
    counts = {}
    for kind in range(1, 7):
        p = mission.make_probe('idle')
        p.write(0xa338, struct.pack('<H', 0xa33b))
        p.put_i16(0x2aaa, 10)
        if kind <= 4 or kind == 6:
            pickup = 3 if kind == 6 else kind
            body = mission.en.seed_entity(pos=(0,0,0), active=pickup, phase=0, scale=0,
                forward=(0,0,16384), right=(16384,0,0), up=(0,16384,0), speed=0, turn=0, limit=0, accel=0)
            mission.en.put_entity(p, 0xc28c, body)
            p.write(0xc2e4, struct.pack('<H', (0x6f92,0x8b76,0x78de,0x7d84)[pickup-1]))
        if kind >= 5:
            body = mission.en.seed_entity(pos=(0,0,0), active=2, phase=0, scale=0,
                forward=(0,0,16384), right=(16384,0,0), up=(0,16384,0), speed=0, turn=24, limit=700, accel=0)
            mission.en.put_entity(p, 0xc388, body)
            p.put_i16(0xc3ee, 2)
            p.put_i16(0xbabe, 7)
        p.lines = []
        def hook(uc, address, _size, _data):
            if address != fp.BASE + 0x8bce: return
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            ss = uc.reg_read(UC_X86_REG_SS)
            x,y,color,ptr,center = struct.unpack('<hhHHH', bytes(uc.mem_read((ss<<4)+sp+2, 10)))
            if x == 0 and y == -80:
                p.lines.append((x,y,color,center,p.read(ptr,128).split(b'\0')[0]))
        p.uc.hook_add(UC_HOOK_CODE, hook)
        rows = subprocess.run([str(ROOT/'target/debug/examples/mission_notice_inject'),str(kind)], text=True, capture_output=True, check=True).stdout.splitlines()
        if len(rows) != 56: raise AssertionError(f'case {kind}: expected 56 frames')
        seen = {}
        for tick,row in enumerate(rows,1):
            p.write(0x3b63, bytes([0x80 if kind == 6 and tick == 1 else 0]))
            p.lines = []
            p.call(0x1dc6)
            expected = [len(p.lines)]
            for x,y,color,center,value in p.lines:
                expected.extend((x,y,color,center,len(value),*value))
                name = value.decode('ascii')
                seen[name] = seen.get(name,0) + 1
            if expected != list(map(int,row.split())):
                raise AssertionError(f'case {kind}, tick {tick}: DOS={expected} Rust={row}')
            fixture.append(f'{kind} {tick}\t' + ' '.join(map(str,expected)) + '\n')
        counts[str(kind)] = seen
        print(f'case {kind}: 56 frames, notices {seen}', flush=True)
    (ROOT/'crates/netwars-client/tests/fixtures/dos-mission-notices-v206.txt').write_text(
        '# injection case tick TAB original notice call, before font rasterization\n' + ''.join(fixture))
    report = {'source_sha256': fp.SHA256, 'cases': counts, 'frames': len(fixture), 'mismatches': 0,
              'scope': 'Four pickups, ram, and simultaneous no-target/ram/pickup in controlled original main-loop slices; VGA and startup excluded.'}
    (ROOT/'out/verification/mission-trace/mission-notice-inject-report.json').write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))
if __name__ == '__main__': main()
