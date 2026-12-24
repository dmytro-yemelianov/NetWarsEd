#!/usr/bin/env python3
"""Compare DOS postgame routine pixels with actual Rust GPU frames.

The outer postgame menu bar and startup are deliberately outside this check.
"""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES,
                               UC_X86_REG_SS, UC_X86_REG_ESP, UC_X86_REG_EIP)

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('frame', ROOT / 'tools/oracle-adapter/check_mission_world_frame.py')
frame = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frame)
fp = frame.fp
out = ROOT / 'out/verification/postgame-frame'
if os.environ.get('NETWARS_WIREFRAME'):
    out = out / 'wire'
out.mkdir(parents=True, exist_ok=True)
SAMPLES = [1, 8, 32]


def make_probe(mode):
    p = frame.make_probe('idle', instruments=True, text=True)
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    for start, end in ((0x4fbd, 0x5203), (0x4110, 0x43a2), (0x5203, 0x52e8),
                       (0x52e8, 0x5419), (0x6b37, 0x6ba6)):
        if image[header + start:header + end] != p.initial_image[start:end]:
            raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
    p.uc.mem_write(fp.BASE + 0x6b37, p.initial_image[0x6b37:0x6b38])
    p.uc.ctl_remove_cache(fp.BASE + 0x6b37, fp.BASE + 0x6ba6)
    p.put_i16(0x45bc, 1)
    p.put_i16(0xbfce, 0xc00)
    p.put_v16(0xbffa, [0, 0, 16384])
    p.put_v16(0xc000, [16384, 0, 0])
    p.put_v16(0xc006, [0, 16384, 0])
    p.put_i16(0x3bd5, 0)
    if os.environ.get('NETWARS_WIREFRAME'):
        frame.mission.configure_wireframe(p)
    p.capture = True
    if mode == 'title':
        p.call(0x3c08)
    return p


def native(mode, samples):
    p = make_probe(mode)
    observed = []
    if mode == 'title':
        for number in range(1, max(samples) + 1):
            p.framebuffer = bytearray(640 * 350)
            p.call(0x4fbd)
            if number in samples:
                observed.append(bytes(p.framebuffer))
    elif mode.startswith('selector'):
        p.framebuffer = bytearray(640 * 350)
        frame_count = 0
        if mode == 'selector-levels':
            p.put_i16(0xd780, 0)
            p.uc.mem_write(fp.BASE + 0x8d13, b'\xa1\x80\xd7\xc3')
            p.uc.ctl_remove_cache(fp.BASE + 0x8d13, fp.BASE + 0x8d17)

        def hook(uc, address, _size, _data):
            nonlocal frame_count
            if address != fp.BASE + 0x437a:
                return
            frame_count += 1
            if frame_count in samples:
                observed.append(bytes(p.framebuffer))
            p.framebuffer = bytearray(640 * 350)
            if mode == 'selector-levels':
                p.put_i16(0xd780, 0x5000)
            if frame_count == max(samples):
                uc.emu_stop()

        p.uc.hook_add(UC_HOOK_CODE, hook)
        for reg, value in ((UC_X86_REG_CS, fp.LOAD_SEG), (UC_X86_REG_DS, fp.DS_SEG),
                           (UC_X86_REG_ES, fp.DS_SEG), (UC_X86_REG_SS, fp.SS_SEG),
                           (UC_X86_REG_ESP, 0xf000), (UC_X86_REG_EIP, 0x4110)):
            p.uc.reg_write(reg, value)
        p.uc.mem_write(fp.Probe.linear(fp.SS_SEG, 0xf000), struct.pack('<H', fp.RET_IP))
        p.uc.emu_start(fp.BASE + 0x4110, 0, count=30_000_000)
        if frame_count != max(samples):
            raise AssertionError(f'selector stopped at frame {frame_count}')
    elif mode == 'scores':
        for i in range(10):
            p.put_i32(0x2bce + i * 4, (i + 1) * 1000)
            p.write(0xc02a + i * 4, bytes([65 + i]) * 3 + b'\0')
        p.framebuffer = bytearray(640 * 350)
        p.call(0x5203)
        observed.append(bytes(p.framebuffer))
    elif mode.startswith('initials-'):
        _, slot, initials = mode.split('-')
        initials = b'' if initials == 'empty' else initials.encode('ascii')
        p.put_i16(0xbfb8, int(slot))
        p.put_i16(0x2bf6, len(initials))
        p.write(0xc308, initials + b'\0')
        p.framebuffer = bytearray(640 * 350)
        p.call(0x52e8)
        observed.append(bytes(p.framebuffer))
    return p, observed


def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    results = {}
    for mode in ('title', 'selector', 'selector-levels', 'scores', 'initials-0-empty', 'initials-3-AB', 'initials-9-ABC'):
        samples = list(range(1, 9)) if mode == 'selector-levels' else (SAMPLES if mode in ('title', 'selector') else [1])
        subprocess.run([str(ROOT / 'target/debug/examples/postgame_frame_trace'),
                        mode, str(out), *map(str, samples)], env=env,
                       text=True, capture_output=True, check=True)
        p, observed = native(mode, samples)
        if len(observed) != len(samples):
            raise AssertionError(f'{mode}: incomplete native frames')
        for number, pixels in zip(samples, observed):
            expected = b''.join(bytes(frame.PALETTE[index]) for index in pixels)
            gpu = (out / f'{mode}-{number}.rgb').read_bytes()
            if len(gpu) != len(expected):
                raise AssertionError('invalid GPU frame size')
            mismatches = [(i, expected[i:i+3], gpu[i:i+3])
                          for i in range(0, len(gpu), 3) if expected[i:i+3] != gpu[i:i+3]]
            if mismatches:
                (out / f'{mode}-{number}-native.rgb').write_bytes(expected)
                i, original, actual = mismatches[0]
                pixel = i // 3
                raise AssertionError(f'{mode}, frame={number}: {len(mismatches)} pixels differ; first at ({pixel % 640},{pixel // 640}) DOS={list(original)} Rust={list(actual)}')
        results[mode] = {'samples': samples, 'frames': len(samples), 'pixels': len(samples) * 640 * 350,
                         'native_writes_all_frames': p.calls}
        print(f'{mode}: {len(samples)} frames matched', flush=True)
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'samples': SAMPLES, 'scenarios': results, 'mismatches': 0, 'wireframe': bool(os.environ.get('NETWARS_WIREFRAME')),
              'scope': 'Original 4fbd title, 4110 selector, 5203 scores and 52e8 initials routine logical pixels against Rust GPU captures. Outer postgame menu, DOS startup, VGA hardware, audio, input delivery and real timing excluded; DOS formatting is substituted.'}
    (out / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
