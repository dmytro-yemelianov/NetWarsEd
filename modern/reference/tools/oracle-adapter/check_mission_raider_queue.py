#!/usr/bin/env python3
"""Compare native/Rust rendered queues for the type-4 mission scenarios."""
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


raiders = module('raiders', 'check_mission_raider_traces.py')
queue = module('queue', 'check_mission_queue.py')
mission = raiders.mission
env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(mission.fp.default_image()))
results = {}
for scenario, steps in (('level4', 1024), ('no_linked', 1024)):
    p = raiders.make_probe(scenario, render_queue=True)
    run = subprocess.run([str(ROOT / 'target/debug/examples/mission_queue_trace'), str(steps), scenario],
                         env=env, text=True, capture_output=True, check=True)
    rows = [line.split('\t') for line in run.stdout.splitlines()]
    total = explosions = 0
    for tick, (controls, words) in enumerate(rows, 1):
        mission.set_inputs(p, [0] * 749 + [int(c) for c in controls])
        p.call(0x1dc6)
        expected, actual = queue.native_queue(p), list(map(int, words.split()))
        if expected != actual:
            i = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b),
                     min(len(expected), len(actual)))
            raise AssertionError(f'{scenario} tick {tick}: first queue difference at word {i}')
        total += expected[0]
        at = 1
        for _ in range(expected[0]):
            _, color, kind = expected[at:at + 3]
            at += 3
            if kind == 0 and color in (12, 14):
                explosions += 1
            at += 4 if kind <= 1 else 2 * kind
    if not rows or not total:
        raise AssertionError('empty mission queue trace')
    results[scenario] = {'frames': len(rows), 'entries': total, 'colored_disc_entries': explosions}
    print(f'{scenario}: {len(rows)} frames, {total} queue entries matched', flush=True)
if not results['level4']['colored_disc_entries']:
    raise AssertionError('type-4 scenario did not observe explosion primitives')
report = {'source_sha256': hashlib.sha256(raiders.entry.image).hexdigest(), 'scenarios': results,
          'mismatches': 0,
          'scope': 'DOS and Rust mission model/projectile/explosion queue entries compared per frame in stage-4 and injected zero-linked scenarios, using locally verified geometry. Rendering output, physical VGA, startup and BIOS excluded.'}
output = ROOT / 'out/verification/mission-trace/mission-raider-queue-report.json'
output.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
