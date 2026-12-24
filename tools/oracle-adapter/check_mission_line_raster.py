#!/usr/bin/env python3
"""Compare native and Rust mission queues and 1641/8a45 line pixels.

Original geometry remains in memory; the report contains only aggregate counts.
"""
import hashlib
import importlib.util
import json
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def module(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / file)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


queue = module('mission_queue', 'check_mission_queue.py')
raster = module('line_raster', 'check_line_raster.py')
mission, fp = queue.mission, queue.fp


def lines(row):
    count, at, result = row[0], 1, []
    for _ in range(count):
        _, _, kind = row[at:at + 3]
        at += 3
        size = 4 if kind <= 1 else kind * 2
        if kind == 2:
            result.append(tuple(row[at:at + size]))
        at += size
    if at != len(row):
        raise AssertionError('invalid mission queue')
    return result


def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    cache, results = {}, {}
    for scenario, steps in (('duel', 256), ('maneuver', 512), ('complete', 2000)):
        probe = mission.make_probe(scenario, render_queue=True)
        run = subprocess.run([str(ROOT / 'target/debug/examples/mission_queue_trace'), str(steps), scenario],
                             env=env, text=True, capture_output=True, check=True)
        rows = [line.split('\t') for line in run.stdout.splitlines()]
        all_lines = []
        for tick, (controls, words) in enumerate(rows, 1):
            mission.set_inputs(probe, [0] * 749 + [int(c) for c in controls])
            probe.call(0x1dc6)
            bounds = [probe.i16(off) for off in (0x22ae, 0x22b0, 0x22b2, 0x22b4, 0x22b6, 0x22b8)]
            if bounds != [-175, 174, -320, 319, 320, 175]:
                raise AssertionError(f'{scenario} tick {tick}: unexpected original viewport')
            expected, actual = queue.native_queue(probe), list(map(int, words.split()))
            if expected != actual:
                raise AssertionError(f'{scenario} tick {tick}: DOS and Rust queues differ')
            all_lines.extend(lines(actual))
        unique = list(dict.fromkeys(line for line in all_lines if line not in cache))
        payload = ''.join(' '.join(map(str, line)) + '\n' for line in unique)
        run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe')],
                             input=payload, text=True, capture_output=True, check=True)
        outputs = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        if len(outputs) != len(unique):
            raise AssertionError('Rust probe omitted line results')
        for line, raw in zip(unique, outputs):
            if len(raw) != 1 + 2 * raw[0]:
                raise AssertionError('invalid Rust line output')
            actual = [tuple(raw[i:i + 2]) for i in range(1, len(raw), 2)]
            expected = raster.native(line)
            if actual != expected:
                raise AssertionError(f'{scenario}: DOS line pixels differ from Rust')
            cache[line] = len(expected)
        results[scenario] = {'frames': len(rows), 'lines': len(all_lines),
                             'pixels': sum(cache[line] for line in all_lines)}
        print(f'{scenario}: {len(rows)} frames, {len(all_lines)} model lines matched', flush=True)
    if results['complete']['frames'] != 648 or not all(v['lines'] for v in results.values()):
        raise AssertionError('controlled victory or model lines not observed')
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios': results, 'unique_line_inputs': len(cache), 'mismatches': 0,
              'scope': 'Actual DOS and Rust mission queues match each frame; native 1641/8a45 EGA addresses and masks compared with Rust per queued line. Manual startup, physical VGA writes and GPU frame replay excluded.'}
    output = ROOT / 'out/verification/mission-trace/mission-line-raster-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
