#!/usr/bin/env python3
"""Compare native 1641/8a45 clipped EGA line pixels with the client."""
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_BP, UC_X86_REG_EIP

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT / 'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
probe = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x1050, 0x118a), (0x1641, 0x1792), (0x85d0, 0x85d5),
                   (0x8a45, 0x8bce), (0x9404, 0x9420), (0xb582, 0xb630)):
    if image[header + start:header + end] != probe.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')


def hook(uc, address, size, _data):
    relative = address - fp.BASE
    if relative in (0x8abb, 0x8ae9, 0x8b44, 0x8b74):
        offset = uc.reg_read(UC_X86_REG_BP) & 0xffff
        mask = (uc.reg_read(UC_X86_REG_AX) >> 8) & 0xff
        row, col = divmod(offset, 80)
        probe.pixels.extend((col * 8 + bit - 320, row - 175)
                            for bit in range(8) if mask & (0x80 >> bit))
        # The original mask/address are already computed; suppress the VGA write.
        uc.reg_write(UC_X86_REG_EIP, relative + size)


probe.uc.hook_add(UC_HOOK_CODE, hook)


def native(line):
    en.init(probe)
    probe.put_i16(0xb1f2, 0x7000)
    probe.pixels = []
    probe.call(0x1641, [*line, 12])
    return probe.pixels.copy()


def native_direct(line, color):
    en.init(probe)
    probe.put_i16(0xb1f2, 0x7000)
    probe.pixels = []
    probe.call(0x8a45, [*line, color])
    return probe.pixels.copy()


def main():
    rng = random.Random(206)
    fixed = [(0, 0, 0, 0), (0, 0, 4, 4), (4, 0, 0, 4),
             (0, 0, 12, 3), (0, 0, -12, 3), (0, 0, 3, 12), (0, 0, -3, 12),
             (-320, -175, 319, 174), (-500, 0, 500, 0), (0, -300, 0, 300),
             (-500, -300, 500, 300), (321, 0, 500, 10), (0, -300, 1, -200),
             (-32768, 0, 32767, 1), (0, -32768, 1, 32767)]
    cases = fixed + [(x1, y1, x0, y0) for x0, y0, x1, y1 in fixed]
    cases += [tuple(rng.randint(-700 if i % 2 == 0 else -400,
                                700 if i % 2 == 0 else 400) for i in range(4))
              for _ in range(1700)]
    expected = [native(line) for line in cases]
    payload = ''.join(' '.join(map(str, line)) + '\n' for line in cases)
    run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe')],
                         input=payload, text=True, capture_output=True, check=True)
    rows = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(rows) != len(cases):
        raise AssertionError('Rust probe omitted results')
    for line, want, row in zip(cases, expected, rows):
        if len(row) != 1 + 2 * row[0]:
            raise AssertionError('invalid Rust line output')
        actual = [tuple(row[i:i + 2]) for i in range(1, len(row), 2)]
        if actual != want:
            index = next((i for i, (a, b) in enumerate(zip(want, actual)) if a != b),
                         min(len(want), len(actual)))
            raise AssertionError(f'{line} pixel {index}: DOS={want[index:index+4]} Rust={actual[index:index+4]}')
    reticle = []
    reticle_pixels = []
    for row in (ROOT / 'crates/netwars-client/tests/fixtures/dos-reticle-v206.txt').read_text().splitlines():
        if row.startswith('#'):
            continue
        locked, x0, y0, x1, y1, color = map(int, row.split())
        line = (x0, y0, x1, y1)
        clipped = native(line)
        direct = native_direct(line, color)
        if clipped != direct:
            raise AssertionError('direct DOS reticle raster differs from clipped line routine')
        reticle.append(line)
        reticle_pixels.append((locked, color, direct))
    payload = ''.join(' '.join(map(str, line)) + '\n' for line in reticle)
    run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe')],
                         input=payload, text=True, capture_output=True, check=True)
    for line, row in zip(reticle, run.stdout.splitlines()):
        values = list(map(int, row.split()))
        actual = [tuple(values[i:i + 2]) for i in range(1, len(values), 2)]
        if actual != native_direct(line, 12):
            raise AssertionError('DOS reticle pixels differ from Rust')
    direct_cases = fixed[:13] + [(x1, y1, x0, y0) for x0, y0, x1, y1 in fixed[:13]]
    direct_cases += [tuple(rng.randint(-700 if i % 2 == 0 else -400,
                                       700 if i % 2 == 0 else 400) for i in range(4))
                     for _ in range(1000)]
    direct_expected = [native_direct(line, 12) for line in direct_cases]
    payload = ''.join(' '.join(map(str, line)) + '\n' for line in direct_cases)
    run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe'), 'direct'],
                         input=payload, text=True, capture_output=True, check=True)
    rows = [list(map(int, row.split())) for row in run.stdout.splitlines()]
    if len(rows) != len(direct_cases):
        raise AssertionError('Rust direct-line probe omitted results')
    for line, want, row in zip(direct_cases, direct_expected, rows):
        if len(row) != 1 + 2 * row[0]:
            raise AssertionError('invalid Rust direct line output')
        actual = [tuple(row[i:i + 2]) for i in range(1, len(row), 2)]
        if actual != want:
            index = next((i for i, (a, b) in enumerate(zip(want, actual)) if a != b),
                         min(len(want), len(actual)))
            raise AssertionError(f'direct {line} pixel {index}: DOS={want[index:index+4]} Rust={actual[index:index+4]}')
    samples = list(zip(cases, expected))[:30] + list(zip(cases, expected))[30::10]
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-line-raster-v206.txt'
    fixture.write_text('# DOS 1641/8a45 synthetic clipped EGA line pixels\n' + ''.join(
        ' '.join(map(str, line)) + '\t' + str(len(pixels)) +
        ''.join(' ' + ' '.join(map(str, pixel)) for pixel in pixels) + '\n'
        for line, pixels in samples))
    retained = ROOT / 'crates/netwars-client/tests/fixtures/dos-reticle-pixels-v206.txt'
    retained.write_text('# Original 8a45 direct reticle pixel writes\n' + ''.join(
        f'{locked} {color} {len(pixels)}' + ''.join(' ' + ' '.join(map(str, pixel)) for pixel in pixels) + '\n'
        for locked, color, pixels in reticle_pixels))
    retained = ROOT / 'crates/netwars-client/tests/fixtures/dos-direct-line-raster-v206.txt'
    retained.write_text('# Original 8a45 direct synthetic line pixels, including outside the viewport\n' + ''.join(
        ' '.join(map(str, line)) + '\t' + str(len(pixels)) +
        ''.join(' ' + ' '.join(map(str, pixel)) for pixel in pixels) + '\n'
        for line, pixels in list(zip(direct_cases, direct_expected))[::10]))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'cases': len(cases),
              'visible_cases': sum(bool(p) for p in expected),
              'pixels': sum(len(p) for p in expected), 'reticle_lines': len(reticle),
              'direct_cases': len(direct_cases), 'direct_pixels': sum(len(p) for p in direct_expected), 'mismatches': 0,
              'scope': 'Original 1641/1050/10ed/8a45 address and mask observations versus Rust logical pixel order, including direct HUD lines; final VGA writes and GPU excluded.'}
    output = ROOT / 'out/verification/mission-trace/line-raster-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
