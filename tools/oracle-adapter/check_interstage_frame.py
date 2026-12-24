#!/usr/bin/env python3
"""Compare composed interstage or intro frames with the real Rust GPU renderer.

The original text formatter is replaced with the recovered format strings;
VGA setup and actual hardware output are outside this controlled comparison.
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
out = ROOT / 'out/verification/interstage-frame'
if os.environ.get('NETWARS_WIREFRAME'):
    out = out / 'wire'
out.mkdir(parents=True, exist_ok=True)
SAMPLES = [1, 8, 32]
COUNTS = range(7)


def main():
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    intro = bool(os.environ.get('NETWARS_FRAME_INTRO'))
    directory = out / 'intro' if intro else out
    directory.mkdir(parents=True, exist_ok=True)
    counts = (0, 6) if intro else COUNTS
    routine, end, frame_boundary = (0x4c8a, 0x4fbd, 0x4f8a) if intro else (0x43a2, 0x45c6, 0x4590)
    results = {}
    for count in counts:
        subprocess.run([str(ROOT / 'target/debug/examples/interstage_frame_trace'),
                        str(count), str(directory), *map(str, SAMPLES)], env=env,
                       text=True, capture_output=True, check=True)
        p = frame.make_probe('idle' if intro else 'complete', instruments=True, text=True)
        if os.environ.get('NETWARS_WIREFRAME'):
            frame.mission.configure_wireframe(p)
        if image[header + routine:header + end] != p.initial_image[routine:end]:
            raise RuntimeError('unexpected relocation in stage screen routine')
        if intro:
            if image[header + 0x6b37:header + 0x6ba6] != p.initial_image[0x6b37:0x6ba6]:
                raise RuntimeError('unexpected relocation in vector text routine')
            p.uc.mem_write(fp.BASE + 0x6b37, p.initial_image[0x6b37:0x6b38])
            p.uc.ctl_remove_cache(fp.BASE + 0x6b37, fp.BASE + 0x6ba6)
            p.intro_target = 1000000
            p.put_v64(0x22d2, [0, 0, 0])
            p.put_v16(0x22ba, [0, 0, 16384])
            p.put_v16(0x22c0, [16384, 0, 0])
            p.put_v16(0x22c6, [0, 16384, 0])
        p.put_i16(0xc708, count)
        p.put_i16(0xbf88, 0)
        p.put_i16(0x2af0, 32)
        p.put_i32(0x2af2, 800)
        p.resume_interstage = True
        p.capture = True
        p.framebuffer = bytearray(640 * 350)
        observed = []

        def hook(uc, address, _size, _data):
            if address != fp.BASE + frame_boundary:
                return
            number = len(observed) + 1
            observed.append(bytes(p.framebuffer) if number in SAMPLES else None)
            p.framebuffer = bytearray(640 * 350)
            if number == max(SAMPLES):
                p.write(0x3b63, b'\x80')

        p.uc.hook_add(UC_HOOK_CODE, hook)
        for reg, value in ((UC_X86_REG_CS, fp.LOAD_SEG), (UC_X86_REG_DS, fp.DS_SEG),
                           (UC_X86_REG_ES, fp.DS_SEG), (UC_X86_REG_SS, fp.SS_SEG),
                           (UC_X86_REG_ESP, 0xf000), (UC_X86_REG_EIP, routine)):
            p.uc.reg_write(reg, value)
        p.uc.mem_write(fp.Probe.linear(fp.SS_SEG, 0xf000), struct.pack('<H', fp.RET_IP))
        p.returned = False
        p.uc.emu_start(fp.BASE + routine, 0, count=30_000_000)
        if not p.returned or len(observed) != max(SAMPLES):
            raise AssertionError(f'count={count}: original stage screen did not finish at expected frame')
        for number in SAMPLES:
            gpu = (directory / f'{count}-{number}.rgb').read_bytes()
            expected = b''.join(bytes(frame.PALETTE[index]) for index in observed[number - 1])
            if len(gpu) != len(expected):
                raise AssertionError('invalid GPU frame size')
            mismatches = [(i, expected[i:i+3], gpu[i:i+3])
                          for i in range(0, len(gpu), 3) if expected[i:i+3] != gpu[i:i+3]]
            if mismatches:
                (directory / f'{count}-{number}-native.rgb').write_bytes(expected)
                i, original, actual = mismatches[0]
                pixel = i // 3
                raise AssertionError(f'count={count}, frame={number}: {len(mismatches)} pixels differ; first at ({pixel % 640},{pixel // 640}) DOS={list(original)} Rust={list(actual)}')
        results[str(count)] = {'frames': len(SAMPLES), 'pixels': len(SAMPLES) * 640 * 350,
                               'native_writes_all_frames': p.calls}
        print(f'{count} survivors: {len(SAMPLES)} {"intro" if intro else "interstage"} frames matched', flush=True)
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'samples': SAMPLES,
              'scenarios': results, 'mismatches': 0,
              'intro': intro, 'wireframe': bool(os.environ.get('NETWARS_WIREFRAME')),
              'scope': 'Original stage-screen logical pixels against Rust GPU capture. DOS formatting is substituted, VGA setup and physical hardware, startup, audio and real timing excluded.'}
    (directory / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
