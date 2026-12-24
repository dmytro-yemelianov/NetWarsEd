#!/usr/bin/env python3
"""Observe original mode-dependent fragment counts for each mission object."""
import hashlib
import importlib.util
import json
import struct
from pathlib import Path

from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT / 'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x1bb0, 0x1bf4), (0x5d86, 0x60c0), (0x6ba6, 0x6c79), (0x7718, 0x7820)):
    if image[header + start:header + end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')


def hook(_uc, address, _size, _data):
    if address == fp.BASE + 0x1bf4:
        p.returned = True
        p.uc.emu_stop()


p.uc.hook_add(UC_HOOK_CODE, hook)
results = {}
for mode in (0, 1):
    en.init(p)
    for offset, value in ((0x22aa, mode), (0x2ae8, 0), (0xbf88, 0)):
        p.put_i16(offset, value)
    p.call(0x1bb0)
    p.call(0x6ba6)
    p.put_i16(0xc306, 4)
    p.put_i16(0xbabe, 8)
    p.put_i16(0xc2fc, 0)
    p.put_i16(0xc058, 0)
    p.call(0x5d86)
    p.put_i16(0x2b90, 1)
    p.put_i16(0x2b8e, 16)
    p.call(0x5fe9)
    p.call(0x5efb, [0xc388])
    result = {name: p.i16(offset) for name, offset in
              (('global', 0xbabc), ('npc', 0xc3ec), ('linked', 0xcd56),
               ('pickup', 0xc2f0), ('player_missile', 0xcb96), ('hostile_missile', 0xc7b6))}
    expected = {'global': 12 if mode else 38, 'npc': 12 if mode else 38,
                'linked': 12 if mode else 38, 'pickup': 12, 'player_missile': 12, 'hostile_missile': 12}
    if result != expected:
        raise AssertionError(f'mode {mode}: DOS {result}, expected {expected}')
    results[str(mode)] = result
report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'modes': results, 'mismatches': 0,
          'scope': 'Original stage setup 1bb0 through 1bf4, 6ba6, 5d86, 5fe9 and 5efb with supplied video mode and manually initialized state; BIOS, initial CPU detection and rendering excluded.'}
output = ROOT / 'out/verification/mission-trace/explosion-startup-count-report.json'
output.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
