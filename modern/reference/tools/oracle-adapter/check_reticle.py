#!/usr/bin/env python3
"""Capture DOS HUD reticle calls from the original code, before VGA drawing."""
import hashlib
import importlib.util
import json
import struct
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
original = image[header + 0x250f:header + 0x25c7]
loaded = bytearray(p.initial_image[0x250f:0x25c7])
# The synthesized MZ relocation table alters the low byte of the absolute
# 2b90 operand. Restore the verified unpacked byte before executing the HUD.
loaded[0x2537 - 0x250f] = original[0x2537 - 0x250f]
if original != loaded:
    raise RuntimeError('unexpected HUD relocation')
p.uc.mem_write(fp.BASE + 0x2537, original[0x2537 - 0x250f:0x2538 - 0x250f])
p.uc.mem_write(fp.BASE + 0x8a45, b'\xc3')
segments = []
expected_calls = 0


def hook(uc, address, _size, _data):
    if address == fp.BASE + 0x8a45:
        sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
        ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
        args = struct.unpack('<5h', bytes(uc.mem_read((ss << 4) + sp + 2, 10)))
        segments.append(args)
        if len(segments) == expected_calls:
            p.returned = True
            uc.emu_stop()


p.uc.hook_add(UC_HOOK_CODE, hook)
records = []
for locked, expected_calls in ((0, 4), (1, 12)):
    segments.clear()
    p.put_i16(0x2b90, locked)
    p.put_i16(0x2aa8, 12)
    p.put_i16(0x2aaa, 10)
    p.call(0x250f)
    assert len(segments) == expected_calls
    records.extend(f'{locked} ' + ' '.join(map(str, row)) for row in segments)
fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-reticle-v206.txt'
fixture.write_text('# locked x1 y1 x2 y2 color; original HUD line calls\n' +
                   f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                   '\n'.join(records) + '\n')
print(json.dumps({'segments': len(records), 'states': 2, 'source_sha256': hashlib.sha256(image).hexdigest(),
                  'scope': 'Original 250f through reticle line calls; VGA line routine intercepted; colors explicitly initialized.'}))
