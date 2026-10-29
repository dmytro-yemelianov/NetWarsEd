#!/usr/bin/env python3
"""Record DOS's filled-mode depth queue ordering, including equal keys."""
import hashlib
import importlib.util
import json
import random
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
if image[header+0x0edc:header+0x0f8a] != p.initial_image[0x0edc:0x0f8a]:
    raise RuntimeError('unexpected queue-code relocation')


def original_order(depths):
    p.put_i16(0x22aa, 0)
    p.write(0xb238, b'\0' * 4)
    segment = 0x7000
    for i, depth in enumerate(depths):
        off = 0x100 + i * 0x20
        address = (segment << 4) + off
        p.uc.mem_write(address, bytes(32))
        p.uc.mem_write(address + 8, struct.pack('<i', depth))
        p.call(0x0edc, [off, segment])
    off, seg = struct.unpack('<HH', p.read(0xb238, 4))
    order = []
    while off or seg:
        if seg != segment or off < 0x100 or (off-0x100) % 0x20:
            raise AssertionError(f'unexpected queue pointer {seg:04x}:{off:04x}')
        index = (off-0x100) // 0x20
        if index >= len(depths) or index in order:
            raise AssertionError('queue contains invalid or repeated node')
        order.append(index)
        off, seg = struct.unpack('<HH', bytes(p.uc.mem_read((seg << 4) + off, 4)))
    if len(order) != len(depths):
        raise AssertionError('queue lost nodes')
    return order


def main():
    rng = random.Random(0x206)
    vectors = [[1, 1, 1], [20, 10, 30, 20, 30, 10]]
    vectors.extend([[rng.choice((0, 1, 100, 4095, 65535, rng.randrange(65536)))
                     for _ in range(rng.randint(2, 24))] for _ in range(128)])
    records = [(depths, original_order(depths)) for depths in vectors]
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-depth-queue-v206.txt'
    fixture.write_text('# DOS filled-mode depth keys TAB ordered insertion indices\n' +
                       f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                       ''.join(' '.join(map(str, d)) + '\t' + ' '.join(map(str, o)) + '\n'
                               for d, o in records))
    print(json.dumps({'cases': len(records), 'entries': sum(len(d) for d, _ in records),
                      'source_sha256': hashlib.sha256(image).hexdigest(),
                      'scope': 'Original 0edc in filled mode, caller-supplied depth keys and queue nodes; no geometry or VGA.'}))


if __name__ == '__main__':
    main()
