#!/usr/bin/env python3
"""Retain native final visible instrument pixels for synthetic HUD states."""
import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('line_raster', ROOT / 'tools/oracle-adapter/check_line_raster.py')
raster = importlib.util.module_from_spec(spec)
spec.loader.exec_module(raster)
source = ROOT / 'crates/netwars-client/tests/fixtures/dos-instruments-v206.txt'
rows = [row for row in source.read_text().splitlines() if row and not row.startswith('#')][:4]
records = []
for row in rows:
    inputs, call_words = row.split('\t')
    words = list(map(int, call_words.split()))
    if len(words) != 1 + 5 * words[0]:
        raise AssertionError('invalid instrument-call fixture')
    pixels = {}
    for i in range(1, len(words), 5):
        x0, y0, x1, y1, color = words[i:i + 5]
        for x, y in raster.native_direct((x0, y0, x1, y1), color):
            if -175 <= y <= 174:
                pixels[x, y] = color
    values = [(x, y, color) for (x, y), color in sorted(pixels.items())]
    records.append(inputs + '\t' + str(len(values)) +
                   ''.join(' ' + ' '.join(map(str, pixel)) for pixel in values))
target = ROOT / 'crates/netwars-client/tests/fixtures/dos-instrument-pixels-v206.txt'
target.write_text('# Synthetic instrument states: final visible pixels from native 8a45\n' + '\n'.join(records) + '\n')
print(f'{len(records)} synthetic instrument states captured from native 8a45')
