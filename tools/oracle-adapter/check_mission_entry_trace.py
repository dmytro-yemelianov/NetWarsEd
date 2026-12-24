#!/usr/bin/env python3
"""Replay a complete mission after executing the original new-game entry path."""
import hashlib
import importlib.util
import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT / 'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
base_probe = mission.make_probe
image = mission.fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16


def new_game_probe(scenario, render_queue=False):
    if scenario != 'complete':
        raise ValueError('this entry harness is for the recorded completion')
    p = base_probe('idle', render_queue=render_queue)
    for start, end in ((0x1b57, 0x1d4d), (0x3c08, 0x3e64), (0x7718, 0x7820)):
        if image[header + start:header + end] != p.initial_image[start:end]:
            raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
    # Deliberately dirty fields that the new-game path is responsible for.
    for offset, value in ((0x2af0, 3), (0x2b8e, 0), (0x2b8a, 200), (0x2b8c, 300),
                          (0x2b82, 9), (0xc708, 0), (0xc388, 2), (0xc752, 1),
                          (0xcb32, 1), (0xc28c, 1), (0xbfb6, 99), (0xbf88, 0)):
        p.put_i16(offset, value)
    p.put_i32(0x2af2, 12345)
    p.put_v64(0x22d2, [1234, -5678, 91011])
    p.put_v64(0x2b02, [1234, 5678, -91011])
    # Mouse reset is a hardware interrupt; formatting and rendering remain
    # suppressed by the shared harness. Enter is injected after one intro frame.
    p.uc.mem_write(mission.fp.BASE + 0x9351, b'\xc3')
    p.intro_seen, p.intro_target = 0, 1
    p.call(0x1b57)
    if p.intro_seen != 1 or p.i16(0xbabc) != 38:
        raise AssertionError('unexpected original new-game setup')
    return p


def main():
    mission.make_probe = new_game_probe
    result, _ = mission.run_scenario('complete', 2000)
    if result.get('completion', {}).get('tick') != 648 or result['ticks'] != 712:
        raise AssertionError('recorded mission did not finish and advance')
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'result': result,
              'mismatches': 0,
              'scope': 'Original new-game entry 1b57 through stage setup and one intro frame, followed by recorded mission and next-stage transition; dirty fields verify resets. Selected level and prior menu state supplied; mouse reset, rendering, formatting, timer interrupts, BIOS and original process startup suppressed.'}
    output = ROOT / 'out/verification/mission-trace/mission-entry-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
