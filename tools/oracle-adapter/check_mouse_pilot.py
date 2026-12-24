#!/usr/bin/env python3
"""Compare the DOS mouse-controlled pilot with Lean IR and generated Rust."""
import hashlib
import importlib.util
import json
import random
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('ram', ROOT / 'tools/oracle-adapter/check_spatial_ramming.py')
ram = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ram)
fp = ram.fp


def native(p, words, dead):
    w = list(map(int, words))
    cursor_offset = 26 if dead else 27
    flag_offset = cursor_offset + 2
    flags = w[flag_offset:flag_offset + 7]
    item = {'position': w[0:3], 'player_velocity': w[3:6],
            'basis': {'forward': w[6:9], 'right': w[9:12], 'up': w[12:15]},
            'pitch': w[15], 'yaw': w[16], 'throttle': w[17], 'fire_gate': w[18],
            'keys': dict(zip(('up', 'down', 'left', 'right', 'shift_left', 'ctrl', 'fire'), map(bool, flags))),
            'rng_seed': w[25], 'active': 0 if dead else 1}
    ram.initialise(p, item)
    for off, value in zip((ram.TUMBLE_EFFECT, ram.TUMBLE_TIMER, ram.IMPACT_TIMER,
                           ram.SPIN_PITCH, ram.SPIN_ROLL, ram.SPIN_YAW), w[19:25]):
        p.put_i16(off, value)
    p.put_i16(0x2ac6, 1)
    p.put_i16(0x22b6, 320)
    p.put_i16(0x22b8, 175)
    p.put_i16(0x3bcd, w[cursor_offset])
    p.put_i16(0x3bcf, w[cursor_offset + 1])
    if not dead:
        p.put_i16(0x2b8c, w[26])
    p.call(fp.CONTROLLER)
    fired = int(p.i16(fp.PROJECTILE_BASE) == 24)
    shot = p.v64(fp.PROJECTILE_BASE + 2) + p.v64(fp.PROJECTILE_BASE + 0x1a) if fired else [0] * 6
    boost = [] if dead else [p.i16(0x2b8c)]
    return ram.flight(p) + ram.collision(p) + boost + [fired] + shot


def main():
    p = fp.Probe(fp.default_image())
    rng = random.Random(206)
    base = [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0]
    points = [(x, y) for x in (0, 311, 312, 315, 316, 319, 320, 321, 323, 324, 327, 328, 639)
              for y in (0, 166, 167, 170, 171, 174, 175, 176, 178, 179, 182, 183, 349)]
    points += [(rng.randrange(640), rng.randrange(350)) for _ in range(300)]
    cases = []
    for dead in (False, True):
        for i, (x, y) in enumerate(points):
            collision = [i % 9, (-1, 0, 1, 48)[i % 4], i % 17,
                         (-48, -1, 0, 1, 48)[i % 5], (48, 1, 0, -1, -48)[i % 5],
                         (-11, 0, 11)[i % 3], 1]
            flags = [(i >> bit) & 1 for bit in range(7)]
            state = base + collision
            mode = 'mouse_dead_pilot' if dead else 'mouse_powered_pilot'
            words = state + ([] if dead else [(-1, 0, 1, 1024)[i % 4]]) + [x, y] + flags
            cases.append((mode, words, dead))
    payload = ''.join(mode + ' ' + ' '.join(map(str, words)) + '\n' for mode, words, _ in cases)
    commands = [[str(ROOT / 'target/debug/examples/probe')],
                [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']]
    outputs = [subprocess.run(command, input=payload, text=True, capture_output=True, check=True).stdout.splitlines()
               for command in commands]
    if any(len(rows) != len(cases) for rows in outputs):
        raise AssertionError('probe omitted responses')
    fixtures = []
    for i, ((mode, words, dead), rust, lean) in enumerate(zip(cases, *outputs)):
        original = native(p, words, dead)
        for implementation, raw in (('Rust', rust), ('Lean', lean)):
            actual = list(map(int, raw.split()))
            if actual != original:
                first = next((j for j, (a, b) in enumerate(zip(original, actual)) if a != b), min(len(original), len(actual)))
                raise AssertionError(f'{implementation} case {i} {mode} cursor={words[26 if dead else 27:][:2]} word {first}: DOS={original[first:first+5]} {implementation}={actual[first:first+5]}')
        if i % 19 == 0:
            fixtures.append(mode + ' ' + ' '.join(map(str, words)) + '\t' + ' '.join(map(str, original)))
    fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-mouse-pilot-v206.txt'
    fixture.write_text('# DOS 1f3e mouse pilot input TAB output; no original assets\n' + '\n'.join(fixtures) + '\n')
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'cases': len(cases), 'fixture_cases': len(fixtures), 'mismatches': 0,
              'scope': 'Original 1f3e mouse-mode pilot vs Lean IR and Rust, including living/dead state, collision spin, keyboard action flags and cursor boundaries; isolated controlled calls, not full DOS input or rendering.'}
    out = ROOT / 'out/verification/mouse-pilot/report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
