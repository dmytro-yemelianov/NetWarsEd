#!/usr/bin/env python3
"""Capture mixed synthetic model/projectile queues from original DOS code."""
import hashlib
import importlib.util
import json
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('queue', ROOT/'tools/oracle-adapter/check_model_queue.py')
assert spec and spec.loader
queue = importlib.util.module_from_spec(spec)
spec.loader.exec_module(queue)
if queue.image[queue.header+0x118a:queue.header+0x139e] != queue.p.initial_image[0x118a:0x139e]:
    raise RuntimeError('unexpected projectile-code relocation')
rng = random.Random(0x206)
basis = [0, 0, 16384, 16384, 0, 0, 0, 16384, 0]
scenes = []
for i in range(128):
    count = 2 + i % 5
    words = [0, 0, 0] + basis + [count]
    for j in range(count):
        kind = 13 if (i+j) % 2 == 0 else 14
        z = rng.choice((1000, 2000, 5000, 10000))
        x = rng.randint(-z//3, z//3)
        y = rng.randint(-z//4, z//4)
        flag = (i % 2) if kind == 13 else rng.choice((-8, -5, -1, 1, 12, 0x101))
        words += [kind, x*65536, y*65536, z*65536] + basis + [flag]
    scenes.append(words)
records = [(scene, queue.native(scene)) for scene in scenes]
fixture = ROOT/'crates/netwars-client/tests/fixtures/dos-synthetic-mixed-queue-v206.txt'
fixture.write_text('# synthetic model/projectile inputs TAB DOS queue\n' +
                   f'# source_sha256={hashlib.sha256(queue.image).hexdigest()}\n' +
                   ''.join(' '.join(map(str, a)) + '\t' + ' '.join(map(str, b)) + '\n' for a, b in records))
print(json.dumps({'scenes': len(records), 'entries': sum(b[0] for _, b in records),
                  'scope': 'Original 082c, 118a and 0edc with synthetic models/projectiles; no VGA rasterization.'}))
