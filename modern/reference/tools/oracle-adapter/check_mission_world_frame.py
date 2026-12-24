#!/usr/bin/env python3
"""Compare composed DOS pixels with the actual Rust GPU frame.

The VGA writes are decoded from the original instruction stream into an
in-memory indexed framebuffer. Original model/pixel data stay under out/.
Set NETWARS_FRAME_INSTRUMENTS=1 to include radar and instruments, and
NETWARS_FRAME_TEXT=1 to include original bitmap text. Physical VGA and startup
are outside this comparison.
"""
import hashlib
import importlib.util
import json
import os
import re
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_AX, UC_X86_REG_BX, UC_X86_REG_BP, UC_X86_REG_CX,
                               UC_X86_REG_DI, UC_X86_REG_DX, UC_X86_REG_EIP,
                               UC_X86_REG_ESP, UC_X86_REG_SS)

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT / 'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp = mission.fp
PALETTE = [(0,0,0), (0,0,170), (0,170,0), (0,170,170), (170,0,0), (170,0,170),
           (170,85,0), (170,170,170), (85,85,85), (85,85,255), (85,255,85),
           (85,255,255), (255,85,85), (255,85,255), (255,255,85), (255,255,255)]
SAMPLES = {'duel': [1, 8, 64, 128, 256], 'maneuver': [1, 64, 128, 256, 400, 512],
           'complete': [1, 64, 128, 256, 300, 400, 500, 648],
           'loss': [2225, 2226, 2227, 2289, 2290],
           'mouse': [1, 64, 128, 256, 512],
           'mouse_reverse': [1, 64, 128, 256]}
out = ROOT / 'out/verification/mission-world-frame'
if os.environ.get('NETWARS_WIREFRAME'):
    out = out / 'wire'
out.mkdir(parents=True, exist_ok=True)


def signed(n):
    return (n + 32768) % 65536 - 32768


def make_probe(scenario, instruments=False, text=False):
    p = mission.make_probe(scenario, render_queue=True)
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    for start, end in ((0x0f8a, 0x1035), (0x46a3, 0x4761), (0x8627, 0x8815), (0x8a45, 0x8bce)):
        if image[header + start:header + end] != p.initial_image[start:end]:
            raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
    for start, end in ((0x0f8a, 0x1035), (0x46a3, 0x4761), (0x8766, 0x8815)):
        p.uc.mem_write(fp.BASE + start, p.initial_image[start:end])
        p.uc.ctl_remove_cache(fp.BASE + start, fp.BASE + end)
    if instruments:
        original = image[header + 0x250f:header + 0x2cc6]
        loaded = bytearray(p.initial_image[0x250f:0x2cc6])
        loaded[0x2537 - 0x250f] = original[0x2537 - 0x250f]
        if original != loaded or image[header + 0x2cc6:header + 0x302a] != p.initial_image[0x2cc6:0x302a]:
            raise RuntimeError('unexpected HUD relocation')
        for routine in (0x250f, 0x2cc6):
            p.uc.mem_write(fp.BASE + routine, p.initial_image[routine:routine + 1])
        p.uc.mem_write(fp.BASE + 0x2537, original[0x2537 - 0x250f:0x2538 - 0x250f])
        p.uc.ctl_remove_cache(fp.BASE + 0x250f, fp.BASE + 0x302a)
        for off, value in ((0x2aa6, 4), (0x2aaa, 10), (0x2aa8, 12), (0x22aa, 0)):
            p.put_i16(off, value)
    # The original routine draws the project's generated stars, not its own table.
    stars = [tuple(map(int, row)) for row in re.findall(
        r'\[(-?\d+), (-?\d+), (-?\d+)\]', (ROOT / 'lean/NetWarsIR/StarTable.lean').read_text())]
    if len(stars) != 256:
        raise RuntimeError('unexpected star table size')
    p.write(0x2302, b''.join(struct.pack('<hhh', *star) for star in stars))
    p.capture = False
    p.framebuffer = bytearray(640 * 350)
    p.marker_color = p.line_color = 0
    p.text_color = 0
    p.pixel_address = p.pixel_mask = p.pixel_color = 0
    p.calls = {'spans': 0, 'lines': 0, 'marker_pixels': 0, 'star_pixels': 0,
               'text_rows': 0, 'text_calls': 0, 'centered_text_calls': 0}
    if text:
        if image[header + 0x8bce:header + 0x8c87] != p.initial_image[0x8bce:0x8c87]:
            raise RuntimeError('unexpected relocation in original bitmap text routine')
        p.uc.mem_write(fp.BASE + 0x8bce, p.initial_image[0x8bce:0x8bcf])
        for routine in (0x85d0, 0x9404):
            p.uc.mem_write(fp.BASE + routine, b'\xc3')
        p.uc.ctl_remove_cache(fp.BASE + 0x8bce, fp.BASE + 0x8c87)
        p.write(0xa338, struct.pack('<H', 0xa33b))
        p.put_i16(0xb1f2, 0x7000)

    def skip_call(uc):
        sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
        ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
        target = struct.unpack('<H', bytes(uc.mem_read((ss << 4) + sp, 2)))[0]
        uc.reg_write(UC_X86_REG_ESP, (sp + 2) & 0xffff)
        uc.reg_write(UC_X86_REG_EIP, target)

    def mask_pixels(offset, mask, color):
        if not 0 <= color < 16:
            raise AssertionError(f'invalid EGA color {color}')
        for bit in range(8):
            if mask & (0x80 >> bit):
                index = offset * 8 + bit
                if 0 <= index < len(p.framebuffer):
                    p.framebuffer[index] = color

    def hook(uc, address, size, _data):
        rel = address - fp.BASE
        if text and rel == 0xa150:
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
            dest, fmt, low, high = struct.unpack('<4H', bytes(uc.mem_read((ss << 4) + sp + 2, 8)))
            template = p.read(fmt, 128).split(b'\0')[0]
            if template == b'SCORE: %6ld':
                value = struct.unpack('<i', struct.pack('<HH', low, high))[0]
                formatted = f'SCORE: {value:6}'.encode('ascii')
            elif template == b'MISSILES: %d':
                value = signed(low)
                formatted = f'MISSILES: {value}'.encode('ascii')
            elif template == b'Level %d Completed':
                formatted = template % signed(low)
            elif template == b'Bonus %d x %d':
                formatted = template % (signed(low), signed(high))
            elif template in (b'Level %d', b'Speed Factor    %d', b'Turn Factor     %d',
                              b'Shield Strength %d', b'%d', b'Your score is ranked %d'):
                formatted = template % signed(low)
            elif template == b'%8ld':
                value = struct.unpack('<i', struct.pack('<HH', low, high))[0]
                formatted = f'{value:8}'.encode('ascii')
            else:
                raise AssertionError(f'unexpected formatter input: {template!r}')
            p.write(dest, formatted + b'\0')
            return
        if not p.capture:
            if rel in (0x0f8a, 0x46a3, 0x8766, 0x250f, 0x2cc6, 0x8bce):
                skip_call(uc)
            return
        if rel == 0x8662:
            left = signed(uc.reg_read(UC_X86_REG_DX) & 0xffff)
            right = signed(uc.reg_read(UC_X86_REG_CX) & 0xffff)
            y = p.i16(0xb236) + p.i16(0x22b8)
            color = p.i16(0xb1cc)
            screen_left = left + p.i16(0x22b6)
            screen_right = right + p.i16(0x22b6)
            if not (0 <= y < 350 and 0 <= screen_left <= screen_right < 640 and 0 <= color < 16):
                raise AssertionError('invalid original clipped span')
            start = y * 640 + screen_left
            p.framebuffer[start:start + right - left + 1] = bytes([color]) * (right - left + 1)
            p.calls['spans'] += 1
            p.put_i16(0x3328, 0)
            uc.reg_write(UC_X86_REG_EIP, 0x86f1)
        elif rel == 0x8a45:
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
            p.line_color = struct.unpack('<h', bytes(uc.mem_read((ss << 4) + sp + 10, 2)))[0]
        elif rel in (0x8abb, 0x8ae9, 0x8b44, 0x8b74):
            mask_pixels(uc.reg_read(UC_X86_REG_BP) & 0xffff,
                        (uc.reg_read(UC_X86_REG_AX) >> 8) & 255, p.line_color)
            p.calls['lines'] += 1
            uc.reg_write(UC_X86_REG_EIP, rel + size)
        elif rel == 0x87c6:
            p.marker_color = (uc.reg_read(UC_X86_REG_AX) >> 8) & 255
        elif rel in (0x87d4, 0x87e1, 0x87f7, 0x87fe):
            delta = {0x87d4:80, 0x87e1:81, 0x87f7:0, 0x87fe:160}[rel]
            mask_pixels((uc.reg_read(UC_X86_REG_DI) & 0xffff) + delta,
                        (uc.reg_read(UC_X86_REG_AX) >> 8) & 255, p.marker_color)
            p.calls['marker_pixels'] += 1
        elif rel in (0x87d8, 0x87e5, 0x87fb, 0x8803, 0x8756):
            uc.reg_write(UC_X86_REG_EIP, rel + size)
        elif rel == 0x8748:
            p.pixel_address = uc.reg_read(UC_X86_REG_DI) & 0xffff
            p.pixel_mask = (uc.reg_read(UC_X86_REG_AX) >> 8) & 255
        elif rel == 0x8750:
            p.pixel_color = (uc.reg_read(UC_X86_REG_AX) >> 8) & 255
        elif rel == 0x8753:
            mask_pixels(p.pixel_address, p.pixel_mask, p.pixel_color)
            p.calls['star_pixels'] += 1
        elif text and rel == 0x8bce:
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
            _x, _y, color, _ptr, centered = struct.unpack('<hhhHH', bytes(uc.mem_read((ss << 4) + sp + 2, 10)))
            p.text_color = abs(color)
            p.calls['text_calls'] += 1
            p.calls['centered_text_calls'] += bool(centered)
        elif text and rel == 0x8c66:
            mask_pixels(uc.reg_read(UC_X86_REG_BX) & 0xffff,
                        (uc.reg_read(UC_X86_REG_AX) >> 8) & 255, p.text_color)
            p.calls['text_rows'] += 1
            uc.reg_write(UC_X86_REG_EIP, 0x8c6d)
    p.uc.hook_add(UC_HOOK_CODE, hook)
    if text:
        p.call(0x45c6, [0, 0])
    return p


def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    text = bool(os.environ.get('NETWARS_FRAME_TEXT'))
    instruments = text or bool(os.environ.get('NETWARS_FRAME_INSTRUMENTS'))
    results = {}
    for scenario, samples in SAMPLES.items():
        run = subprocess.run([str(ROOT / 'target/debug/examples/mission_world_frame_trace'),
                              scenario, str(out), *map(str, samples)], env=env,
                             text=True, capture_output=True, check=True)
        controls = run.stdout.splitlines()
        if len(controls) != max(samples) or any(len(row) != 8 for row in controls):
            raise AssertionError(f'{scenario}: invalid GPU control trace')
        p = make_probe(scenario, instruments, text)
        if os.environ.get('NETWARS_WIREFRAME'):
            mission.configure_wireframe(p)
        if scenario in ('mouse', 'mouse_reverse'):
            p.put_i16(0x2ac6, 1)
        checked = 0
        for tick, row in enumerate(controls, 1):
            if scenario in ('mouse', 'mouse_reverse'):
                p.put_i16(0x3bcd, 320 + tick * 7 % 161 - 80)
                raw_y = 175 + tick * 11 % 121 - 60
                p.put_i16(0x3bcf, 350 - raw_y if scenario == 'mouse_reverse' else raw_y)
            p.capture = tick in samples
            if p.capture:
                p.framebuffer = bytearray(640 * 350)
            mission.set_inputs(p, [0] * 749 + [int(c) for c in row])
            p.call(0x1dc6)
            if not p.capture:
                continue
            gpu = (out / f'{scenario}-{tick}.rgb').read_bytes()
            if len(gpu) != 640 * 350 * 3:
                raise AssertionError('invalid GPU frame size')
            expected = b''.join(bytes(PALETTE[index]) for index in p.framebuffer)
            mismatches = [(i, expected[i:i+3], gpu[i:i+3])
                          for i in range(0, len(gpu), 3) if expected[i:i+3] != gpu[i:i+3]]
            if mismatches:
                i, original, client = mismatches[0]
                pixel = i // 3
                raise AssertionError(f'{scenario} tick {tick}: {len(mismatches)} pixels differ; first at ({pixel % 640},{pixel // 640}) DOS={list(original)} Rust={list(client)}')
            checked += 1
        results[scenario] = {'frames': checked, 'pixels': checked * 640 * 350, 'native_writes': p.calls}
        print(f'{scenario}: {checked} composed frames matched (instruments={instruments}, text={text})', flush=True)
    omitted = 'full physical VGA, startup, audio and physical display'
    if not text:
        omitted += ', bitmap text and damage overlays'
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios': results, 'mismatches': 0,
              'instruments': instruments, 'text': text, 'wireframe': bool(os.environ.get('NETWARS_WIREFRAME')),
              'scope': 'Original mission updates and ordered raster instructions composed to indexed pixels versus Rust 640x350 GPU frames. Original inputs replayed; ' + ('DOS formatter substituted for score and missiles; ' if text else '') + omitted + ' excluded.'}
    filename = 'report-text.json' if text else ('report-instruments.json' if instruments else 'report.json')
    (out / filename).write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
