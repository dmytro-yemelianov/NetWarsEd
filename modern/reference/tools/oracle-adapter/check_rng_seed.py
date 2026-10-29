#!/usr/bin/env python3
"""Compare DOS startup RNG seeding and UTC time conversion with Lean/Rust."""
import calendar
import datetime
import hashlib
import importlib.util
import json
import random
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_DX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('en', ROOT/'tools/oracle-adapter/check_spatial_enemies.py')
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
p = fp.Probe(fp.default_image())
image = fp.default_image().read_bytes()
header = struct.unpack_from('<H', image, 8)[0]*16
for start, end in ((0x18ed, 0x18fc), (0x9d3a, 0x9d4b), (0xa24d, 0xa36e)):
    if image[header+start:header+end] != p.initial_image[start:end]:
        raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')

def hook(uc, address, _size, _data):
    if address == fp.BASE+0x18fc:
        p.returned = True
        uc.emu_stop()
p.uc.hook_add(UC_HOOK_CODE, hook)

def native_seed(timestamp):
    en.init(p)
    p.write(0xd780, struct.pack('<I', timestamp & 0xffffffff))
    p.write(0xaef8, b'\xff\xff\xff\xff')
    # Fixed injected function loads AX:DX from data, avoiding stale translated
    # blocks when testing different timestamps.
    p.uc.mem_write(fp.BASE+0xa1bd, b'\xa1\x80\xd7\x8b\x16\x82\xd7\xc3')
    p.call(0x18ed)
    return struct.unpack('<I', p.read(0xaef8, 4))[0]

def native_time(value):
    en.init(p)
    # a24d receives DOS date (year, day, month), DOS time (minute, hour,
    # hundredths, second). Force UTC/no DST and suppress tzset for this test.
    p.write(0xd780, struct.pack('<HBB', value.year, value.day, value.month))
    p.write(0xd784, bytes((value.minute, value.hour, 0, value.second)))
    p.write(0xafa4, b'\0'*6)
    p.uc.mem_write(fp.BASE+0xad77, b'\xc3')
    p.call(0xa24d, [0xd780, 0xd784])
    return (p.uc.reg_read(UC_X86_REG_AX) & 0xffff) | ((p.uc.reg_read(UC_X86_REG_DX) & 0xffff) << 16)

def main():
    rng = random.Random(206)
    timestamps = [0, 1, -1, 65535, 65536, 65537, 2**31-1, -2**31, 2**63-1, -2**63]
    timestamps += [rng.randint(-2**63, 2**63-1) for _ in range(1500)]
    expected = [native_seed(timestamp) for timestamp in timestamps]
    requests = [f'seed_rng {timestamp}' for timestamp in timestamps]
    payload = '\n'.join(requests)+'\n'
    for name, command in (('Lean', [str(ROOT/'lean/.lake/build/bin/netwars_ir'), 'replay']),
                          ('Rust', [str(ROOT/'target/debug/examples/probe')])):
        run = subprocess.run(command, input=payload, text=True, capture_output=True, check=True)
        actual = list(map(int, run.stdout.splitlines()))
        if actual != expected:
            i = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b), min(len(expected), len(actual)))
            raise AssertionError(f'{name} seed mismatch at {i}: {timestamps[i]}')
    dates = [datetime.datetime(1980, 1, 1), datetime.datetime(2000, 2, 29, 23, 59, 59),
             datetime.datetime(2037, 12, 31, 23, 59, 59)]
    dates += [datetime.datetime(1980, 1, 1)+datetime.timedelta(seconds=rng.randrange(0, 58*365*86400)) for _ in range(300)]
    for value in dates:
        actual = native_time(value)
        expected_time = calendar.timegm(value.timetuple())
        if actual != expected_time:
            raise AssertionError(f'UTC DOS time mismatch: {value} DOS={actual} UTC={expected_time}')
    fixture = ROOT/'crates/netwars-spatial/tests/fixtures/dos-rng-seed-v206.txt'
    fixture.write_text('# DOS 18ed startup seed, injected timestamp low word\n'+
                       ''.join(f'{q}\t{a}\n' for q, a in list(zip(requests, expected))[::8]))
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'seed_cases': len(requests),
              'utc_dates': len(dates), 'mismatches': 0,
              'scope': 'Original 18ed startup seed path with injected timestamp versus Lean/Rust; original a24d time conversion against UTC for 1980..2037 with timezone and DST forced off. DOS environment timezone, BIOS and real startup remain outside scope.'}
    out = ROOT/'out/verification/mission-trace/rng-seed-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
