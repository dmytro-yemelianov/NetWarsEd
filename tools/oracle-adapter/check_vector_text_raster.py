#!/usr/bin/env python3
"""Compare local DOS vector glyph/text calls and their 8a45 pixel writes."""
import importlib.util
import json
import os
import random
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def module(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / file)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


font = module('font', 'check_classic_vector_font.py')
raster = module('line_raster', 'check_line_raster.py')
rng = random.Random(206)
rows = [['glyph', x, y, 4, scale, bytes([c])]
        for x, y in ((-314, 46), (300, 150))
        for scale in (-1, 0, 1) for c in b'0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ']
alphabet = b'0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ- _'
rows += [['text', rng.randint(-200, 200), rng.randint(-140, 140), rng.randint(1, 15),
          rng.randint(-1, 2), bytes(rng.choice(alphabet) for _ in range(rng.randint(1, 8)))]
         for _ in range(80)]
expected = [font.native(row) for row in rows]
payload = ''.join(f'{kind} {x} {y} {color} {scale} {value.hex()}\n'
                  for kind, x, y, color, scale, value in rows)
env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(font.fp.default_image()))
run = subprocess.run([str(ROOT / 'target/debug/examples/classic_vector_font_probe')],
                     input=payload, text=True, capture_output=True, check=True, env=env)
actual = [list(map(int, row.split())) for row in run.stdout.splitlines()]
if actual != expected:
    raise AssertionError('DOS and Rust vector glyph calls differ')
lines = []
for row in actual:
    if len(row) != 1 + 5 * row[0]:
        raise AssertionError('invalid glyph line trace')
    lines.extend(tuple(row[i:i + 4]) for i in range(1, len(row), 5))
unique = list(dict.fromkeys(lines))
payload = ''.join(' '.join(map(str, line)) + '\n' for line in unique)
run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe'), 'direct'],
                     input=payload, text=True, capture_output=True, check=True)
outputs = [list(map(int, row.split())) for row in run.stdout.splitlines()]
if len(outputs) != len(unique):
    raise AssertionError('Rust direct-line probe omitted results')
sizes = {}
for line, raw in zip(unique, outputs):
    pixels = [tuple(raw[i:i + 2]) for i in range(1, len(raw), 2)]
    if len(raw) != 1 + raw[0] * 2 or pixels != raster.native_direct(line, 12):
        raise AssertionError('DOS and Rust glyph raster differ')
    sizes[line] = len(pixels)
report = {'source_sha256': font.fp.SHA256, 'vectors': len(rows), 'line_calls': len(lines),
          'pixel_writes': sum(sizes[line] for line in lines), 'unique_lines': len(unique),
          'mismatches': 0,
          'scope': 'Original 6a2a/6b37 vector glyph and text calls compared with Rust using local verified glyphs; every unique line compared with native 8a45 addresses and masks; no original glyph data exported or physical VGA comparison.'}
(ROOT / 'out/verification/mission-trace/vector-text-raster-report.json').write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
