#!/usr/bin/env python3
"""Compare transient HUD notices in controlled original mission frames."""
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
    results = {}
    for scenario, steps in (('duel', 256), ('maneuver', 512), ('complete', 2000), ('loss', 4000)):
        p = mission.make_probe(scenario)
        p.write(0xa338, struct.pack('<H', 0xa33b))
        p.put_i16(0x2aaa, 10)
        p.lines = []
        def hook(uc, address, _size, _data):
            if address != fp.BASE + 0x8bce:
                return
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            ss = uc.reg_read(UC_X86_REG_SS)
            x,y,color,ptr,centered = struct.unpack('<hhHHH', bytes(uc.mem_read((ss << 4) + sp + 2, 10)))
            if x == 0 and y == -80:
                value = p.read(ptr, 128).split(b'\0')[0]
                p.lines.append((x,y,color,centered,value))
        p.uc.hook_add(UC_HOOK_CODE, hook)
        run = subprocess.run([str(ROOT/'target/debug/examples/mission_notice_trace'),str(steps),scenario], text=True, capture_output=True, check=True)
        rows = [line.split('\t') for line in run.stdout.splitlines()]
        texts = {}
        for tick, (controls, output) in enumerate(rows,1):
            mission.set_inputs(p,[0]*749+[int(c) for c in controls])
            p.lines = []
            p.call(0x1dc6)
            native = [len(p.lines)]
            for x,y,color,centered,s in p.lines:
                native.extend((x,y,color,centered,len(s),*s))
                label = s.decode('ascii')
                texts[label] = texts.get(label,0)+1
            actual = list(map(int, output.split()))
            if native != actual:
                raise AssertionError(f'{scenario} tick={tick}: DOS={native}, Rust={actual}')
        results[scenario] = {'ticks': len(rows), 'notices': texts}
        print(f'{scenario}: {len(rows)} frames, notices {texts}', flush=True)
    report = {'source_sha256': fp.SHA256, 'scenarios': results, 'mismatches': 0,
              'scope': 'Original mission notice text calls and update order before VGA; controlled state and inputs; no startup, timing, or font rendering.'}
    (ROOT/'out/verification/mission-trace/mission-notice-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__ == '__main__':
    main()
