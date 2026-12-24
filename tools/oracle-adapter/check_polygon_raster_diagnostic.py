#!/usr/bin/env python3
"""Capture native 0239 triangle scanlines; final VGA writes are suppressed."""
import importlib.util
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location(
    "projectile", ROOT / "tools/oracle-adapter/check_projectile_raster.py"
)
projectile = importlib.util.module_from_spec(spec)
spec.loader.exec_module(projectile)

probe = projectile.p
image = projectile.fp.default_image().read_bytes()
header = struct.unpack_from("<H", image, 8)[0] * 16
for start, end in ((0x0239, 0x0671), (0x0714, 0x073E), (0xB582, 0xB630)):
    if image[header + start : header + end] != probe.initial_image[start:end]:
        raise RuntimeError(f"unexpected relocation in {start:04x}..{end:04x}")
projectile.en.init(probe)
probe.put_i16(0xB1F2, 0x7000)
probe.spans, probe.marker_colors, probe.expected_color = [], [], 12

polygon = bytearray(32)
struct.pack_into("<hh", polygon, 4, 3, 12)
for index, (x, y) in enumerate(((0, 0), (4, 0), (0, 4))):
    struct.pack_into("<h", polygon, 12 + 2 * index, x)
    struct.pack_into("<h", polygon, 22 + 2 * index, y)
probe.uc.mem_write(0x70100, bytes(polygon))
probe.call(0x0239, [0x0100, 0x7000])
expected = [(0, 4, 0), (0, 3, 1), (0, 2, 2), (0, 1, 3), (0, 0, 4)]
if probe.spans != expected:
    raise AssertionError(f"unexpected DOS scanlines: {probe.spans}")
for left, right, y in probe.spans:
    print(f"row {y}: {list(range(left, right + 1))}")
