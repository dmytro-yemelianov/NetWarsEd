#!/usr/bin/env python3
"""Compare frame-sampled timer waits with the actual DOS wait/reset and ISR.

Time advances in sixteenths of the standard BIOS period. Interrupts are
injected at exact period boundaries; DOS instructions execute at host frame
boundaries. This is a controlled schedule, not real-time PC or VGA emulation.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
PROBE = ROOT / 'target/debug/examples/timer_trace'
REPORT = ROOT / 'out/verification/spatial-raiders/timer-wait-oracle.json'
FIXTURE = ROOT / 'crates/netwars-client/tests/fixtures/dos-timer-wait-v206.txt'


def main():
    p = fp.Probe(fp.default_image())
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    for start, end in ((0x1d9c, 0x1da2), (0x1ec7, 0x1ed1), (0x941e, 0x9448)):
        if image[header + start:header + end] != p.initial_image[start:end]:
            raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
    p.uc.mem_write(fp.BASE + 0x9166, struct.pack('<H', fp.DS_SEG))
    p.put_i16(0x2aca, 0)
    p.wait_visits = 0
    p.wait_released = False

    def stop(uc, address, _size, _data):
        if address == fp.BASE + 0x1ec7:
            p.wait_visits += 1
            if p.wait_visits < 2:
                return
        elif address == fp.BASE + 0x1ece:
            p.wait_released = True
        elif address not in (fp.BASE + 0x1da2, fp.BASE + 0x9443):
            return
        p.returned = True
        uc.emu_stop()

    p.uc.hook_add(UC_HOOK_CODE, stop)

    def wait():
        p.wait_visits = 0
        p.wait_released = False
        p.call(0x1ec7)
        return int(p.wait_released)

    # Verify signed comparison, including the ISR's signed overflow boundary.
    boundary = []
    for counter in (-32768, -1, 0, 1, 2, 32767):
        p.put_i16(0x3bc9, counter)
        got = wait()
        assert got == int(counter >= 1), (counter, got)
        boundary.append([counter, got])
    p.put_i16(0x3bc9, 32767)
    p.call(0x941e)
    assert p.i16(0x3bc9) == -32768 and wait() == 0

    rng = random.Random(0x206)
    scenarios = [
        [1] * 35,
        [8, 8, 4, 20, 1, 31, 160, 6, 4, 6, 16, 16],
        [168, 6, 3, 1, 1, 17, 33, 65],
    ]
    scenarios.extend([[rng.choice((0, 1, 2, 3, 5, 7, 9, 11, 19, 33, 80))
                       for _ in range(96)] for _ in range(96)])
    native = []
    for units in scenarios:
        time_units = 0
        p.call(0x1d9c)
        assert p.i16(0x3bc9) == 0
        row = []
        for delta in units:
            pulses = (time_units + delta) // 16 - time_units // 16
            time_units += delta
            for _ in range(pulses):
                p.call(0x941e)
            result = wait()
            row.append(result)
            if result:
                p.call(0x1d9c)
                assert p.i16(0x3bc9) == 0
        native.append(row)
    request = ''.join(' '.join(map(str, row)) + '\n' for row in scenarios)
    run = subprocess.run([str(PROBE)], input=request, capture_output=True, text=True, check=True)
    rust = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(rust) != len(native):
        raise AssertionError('unexpected trace count')
    for index, (expected, actual) in enumerate(zip(native, rust)):
        if expected != actual:
            frame = next(i for i, (a, b) in enumerate(zip(expected, actual)) if a != b)
            raise AssertionError(f'scenario {index}, frame {frame}, durations={scenarios[index][:frame+1]}, DOS={expected[frame]}, Rust={actual[frame]}')
    FIXTURE.write_text('# units of 1/16 BIOS period TAB DOS wait results\n' +
                       f'# source_sha256={hashlib.sha256(image).hexdigest()}\n' +
                       ''.join(' '.join(map(str, ins)) + '\t' + ' '.join(map(str, out)) + '\n'
                               for ins, out in zip(scenarios, native)))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(),
              'scenarios': len(scenarios), 'frames': sum(map(len, scenarios)),
              'counter_boundaries': boundary, 'signed_overflow_blocks': True, 'mismatches': 0,
              'scope': 'Original counter reset 1d9c, wait 1ec7, timer ISR 941e (sound disabled); ideal simulated BIOS interrupts, host-frame sampling, no VGA/retrace or wall-clock emulation. Initial immediate DOS update is excluded.'}
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
