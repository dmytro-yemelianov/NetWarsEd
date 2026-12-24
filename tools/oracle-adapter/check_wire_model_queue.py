#!/usr/bin/env python3
"""Compare DOS wireframe model queues, including deduplicated shared edges."""
import hashlib
import importlib.util
import json
import os
import random
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('filled', ROOT / 'tools/oracle-adapter/check_model_queue.py')
filled = importlib.util.module_from_spec(spec)
spec.loader.exec_module(filled)


def main():
    rng = random.Random(0x8d43)
    bases = [[0, 0, 16384, 16384, 0, 0, 0, 16384, 0],
             [16384, 0, 0, 0, 0, -16384, 0, 16384, 0],
             [0, 0, 16384, -16384, 0, 0, 0, -16384, 0],
             [11585, 0, 11585, 11585, 0, -11585, 0, 16384, 0]]
    scenarios = []
    for kind in range(len(filled.OFFSETS) + 1):
        for z in (1500, 4000, 12000, 32000):
            for basis in bases:
                x = rng.randint(-z // 3, z // 3)
                y = rng.randint(-z // 4, z // 4)
                exponent = int(kind < 6 or kind == len(filled.OFFSETS))
                scenarios.append([0, 0, 0] + bases[0] + [1, kind, x*65536, y*65536, z*65536] + basis + [exponent])
    synthetic_start = len(scenarios)
    for i in range(160):
        count = 1 + i % 4
        words = [0, 0, 0] + bases[0] + [count]
        for j in range(count):
            z = (511, 1500, 4000, 12000, 32000)[(i+j) % 5]
            x, y = rng.randint(-z//3, z//3), rng.randint(-z//4, z//4)
            words += [len(filled.OFFSETS), x*65536, y*65536, z*65536] + rng.choice(bases) + [i % 2]
        scenarios.append(words)
    expected = [filled.native(words, wireframe=True) for words in scenarios]
    payload = ''.join(' '.join(map(str, row)) + '\n' for row in scenarios)
    env = dict(os.environ, NETWARS_WIREFRAME='1')
    run = subprocess.run([str(ROOT / 'target/debug/examples/classic_queue_probe'), str(filled.fp.default_image())],
                         input=payload, text=True, capture_output=True, check=True, env=env)
    actual = [list(map(int, row.split())) for row in run.stdout.splitlines()]
    if len(actual) != len(expected):
        raise AssertionError('Rust omitted queue responses')
    for i, (left, right) in enumerate(zip(expected, actual)):
        if left != right:
            first = next((j for j, (a, b) in enumerate(zip(left, right)) if a != b), min(len(left), len(right)))
            raise AssertionError(f'case {i}: word {first}, DOS={left[first:first+14]}, Rust={right[first:first+14]}, input={scenarios[i]}')
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-synthetic-wire-queue-v206.txt'
    fixture.write_text('# synthetic scenes TAB original 082c/0edc wireframe queue\n' +
                       ''.join(' '.join(map(str, request)) + '\t' + ' '.join(map(str, response)) + '\n'
                               for request, response in zip(scenarios[synthetic_start:], expected[synthetic_start:])))
    report = {'source_sha256': hashlib.sha256(filled.image).hexdigest(), 'scenarios': len(scenarios),
              'synthetic_scenarios': len(scenarios) - synthetic_start,
              'entries': sum(row[0] for row in expected), 'mismatches': 0,
              'scope': 'Original 082c and 0edc wireframe model queues vs Rust, with local original and synthetic models; point raster and VGA excluded.'}
    out = ROOT / 'out/verification/classic-models/wire-queue-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
