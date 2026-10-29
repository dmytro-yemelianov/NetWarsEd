#!/usr/bin/env python3
"""Compare first immediate update and ongoing BIOS phase with DOS instructions."""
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
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0] * 16
for start, end in ((0x1d9c, 0x1dc6), (0x1ec7, 0x1ed1), (0x941e, 0x9448)):
    if image[header + start:header + end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
p.uc.mem_write(fp.BASE + 0x8815, b'\xc3')
p.uc.mem_write(fp.BASE + 0x9166, struct.pack('<H', fp.DS_SEG))
p.put_i16(0x2aca, 0)
p.write(0x3b83, b'\0')
p.visits = 0
p.released = False
p.first_update = False


def stop(uc, address, _size, _data):
    if address == fp.BASE + 0x1ec7:
        p.visits += 1
        if p.visits < 2:
            return
    elif address == fp.BASE + 0x1ece:
        p.released = True
    elif address == fp.BASE + 0x1dc6:
        p.first_update = True
    elif address != fp.BASE + 0x9443:
        return
    p.returned = True
    uc.emu_stop()


p.uc.hook_add(UC_HOOK_CODE, stop)


def native(units):
    elapsed = units[0]
    p.put_i16(0x3bc9, 0)
    for _ in range(elapsed // 16):
        p.call(0x941e)
    p.first_update = False
    p.call(0x1d9c)
    if not p.first_update or p.i16(0x3bc9) != 0:
        raise AssertionError('original loop failed to enter first update immediately')
    output = [1]
    for delta in units[1:]:
        pulses = (elapsed + delta) // 16 - elapsed // 16
        elapsed += delta
        for _ in range(pulses):
            p.call(0x941e)
        p.visits, p.released = 0, False
        p.call(0x1ec7)
        output.append(int(p.released))
        if p.released:
            p.first_update = False
            p.call(0x1d9c)
            if not p.first_update or p.i16(0x3bc9) != 0:
                raise AssertionError('original next-frame counter reset differed')
    return output


def main():
    rng = random.Random(206)
    cases = [[phase] + [1] * 35 for phase in range(16)]
    cases += [[rng.randint(0, 255)] + [rng.choice((0, 1, 2, 3, 5, 7, 11, 16, 19, 33, 80))
                                        for _ in range(96)] for _ in range(96)]
    expected = [native(row) for row in cases]
    payload = ''.join(' '.join(map(str, row)) + '\n' for row in cases)
    run = subprocess.run([str(ROOT / 'target/debug/examples/timer_entry_trace')],
                         input=payload, text=True, capture_output=True, check=True)
    actual = [list(map(int, row.split())) for row in run.stdout.splitlines()]
    if actual != expected:
        case = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b), min(len(actual), len(expected)))
        raise AssertionError(f'entry timing mismatch at case {case}: DOS={expected[case]} Rust={actual[case]}')
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-timer-entry-v206.txt'
    fixture.write_text('# intro time and frame durations in sixteenths of a BIOS period TAB immediate/update decisions\n' +
                       ''.join(' '.join(map(str, row)) + '\t' + ' '.join(map(str, result)) + '\n'
                               for row, result in zip(cases, expected)))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'scenarios': len(cases),
              'decisions': sum(len(row) for row in expected), 'mismatches': 0,
              'scope': 'Original 1d9c immediate update entry, 1ec7 wait and 941e interrupt; supplied idealized phase/times, video flip stubbed, audio disabled; no wall-clock BIOS or GUI event delivery.'}
    output = ROOT / 'out/verification/mission-trace/timer-entry-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
