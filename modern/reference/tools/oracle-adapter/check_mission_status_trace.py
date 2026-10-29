#!/usr/bin/env python3
"""Compare HUD text calls in controlled consecutive original mission frames."""
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
def module(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / file)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result
mission = module('mission', 'check_mission_trace.py')
status = module('status', 'check_mission_status_text.py')
status.fp = mission.fp

def main():
    result = {}
    for scenario, steps in (('duel', 256), ('maneuver', 512), ('complete', 2000)):
        p = mission.make_probe(scenario)
        status.p = p
        p.write(0xa338, struct.pack('<H', 0xa33b))
        for off, value in ((0x2aa6, 4), (0x2aaa, 10), (0x2aa8, 12), (0x22aa, 0)):
            p.put_i16(off, value)
        for routine in (0x250f, 0x2537):
            p.uc.mem_write(mission.fp.BASE + routine, p.initial_image[routine:routine+1])
        for routine in (0x8a45, 0x6a2a):
            p.uc.mem_write(mission.fp.BASE + routine, b'\xc3')
        p.uc.hook_add(UC_HOOK_CODE, status.hook)
        p.call(0x45c6, [0, 0])
        run = subprocess.run([str(ROOT / 'target/debug/examples/mission_status_trace'), str(steps), scenario], text=True, capture_output=True, check=True)
        rows = [line.split('\t') for line in run.stdout.splitlines()]
        count = 0
        for tick, (controls, output) in enumerate(rows, 1):
            mission.set_inputs(p, [0] * 749 + [int(c) for c in controls])
            p.lines = []
            p.call(0x1dc6)
            lines = [(x, y, color, center, s) for x, y, color, center, s in p.lines if x == 160 and y in (-160, -144, -128, -112)]
            native = [len(lines)]
            for x, y, color, center, s in lines:
                native.extend((x, y, color, center, len(s), *s))
            actual = list(map(int, output.split()))
            if native != actual:
                raise AssertionError(f'{scenario} tick={tick}: DOS={native}, Rust={actual}')
            count += len(lines)
        result[scenario] = {'ticks': len(rows), 'text_calls': count}
        print(f'{scenario}: {len(rows)} frames, {count} text calls matched', flush=True)
    report = {'source_sha256': mission.fp.SHA256, 'scenarios': result, 'mismatches': 0,
              'scope': 'Controlled original mission main-loop status text calls before font drawing; C formatter stubbed with observed formats; excludes startup, VGA, notices, and cloak.'}
    (ROOT / 'out/verification/mission-trace/mission-status-trace-report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
