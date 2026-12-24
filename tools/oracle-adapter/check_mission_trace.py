#!/usr/bin/env python3
"""Compare controlled, consecutive DOS main-loop updates with the Rust scene.

The native side executes instructions 1dc6..1eba on retained state. Rendering
and text-only calls are suppressed, and model drawing inside 082c is disabled
by changing its second stack argument; its projection and collision still run.
This is a controlled main-loop slice, not a full DOS launch or a VGA replay.
"""
from __future__ import annotations

import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]


def module(name: str, filename: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / filename)
    assert spec and spec.loader
    out = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(out)
    return out


en = module('trace_enemies', 'check_spatial_enemies.py')
fp = en.fp
fp.SS_SEG = fp.DS_SEG
hostile = module('trace_hostile_missiles', 'check_hostile_missiles.py')
PROBE = ROOT / 'target/debug/examples/mission_trace'
FIXTURE = ROOT / 'crates/netwars-client/tests/fixtures/dos-mission-trace-v206.txt'
REPORT = ROOT / 'out/verification/mission-trace/report.json'
SCENARIOS = {'idle': 1024, 'maneuver': 512, 'duel': 256, 'complete': 2000, 'loss': 4000}
SAMPLE_TICKS = {1, 2, 3, 8, 9, 48, 50, 63, 64, 127, 128, 139, 250, 256, 500, 512, 645, 646, 647, 648, 710, 711, 1024}


def make_probe(scenario: str, render_queue: bool = False):
    p = fp.Probe(fp.default_image())
    en.init(p)
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    for start, end in ((0x1bb0, 0x1d4d), (0x1dc6, 0x1eba), (0x64fa, 0x6653), (0x66f0, 0x67f3), (0x786e, 0x79c6), (0x43a2, 0x45c6), (0x4c8a, 0x4fbd)):
        if image[header + start:header + end] != p.initial_image[start:end]:
            raise RuntimeError(f'unexpected relocation in {start:04x}..{end:04x}')
    # Restore exactly the original POP BP corrupted by the derived MZ relocation.
    hostile.restore_epilogue(p)
    for off in (0x5854, 0x5cfa, 0x61a0, 0x6646, 0x6aec, 0x86d0, 0x45bc, 0x4a62, 0x4f08, 0x53ae):
        p.put_i16(off, 1)
    p.put_i16(0x9968, 2)
    for off, value in ((0x2ae8, 0), (0x2ae6, 0), (0x2aca, 0), (0x2af0, 32),
                       (0x2b8e, 16), (0xbabc, 38), (0xbf88, 0), (0x31a2, 500),
                       (0xc306, 4), (0xbfb6, 8), (0xb20e, 0)):
        p.put_i16(off, value)
    for i, value in enumerate((8, 0, 0, 0)):
        p.put_i16(0xbabe + i * 2, value)
    p.write(0xaef8, struct.pack('<I', 1))
    for routine in (0x3c08, 0x7718, 0x773e, 0x5ce6, 0x6ba6):
        p.call(routine)
    if scenario == 'duel':
        entity = en.seed_entity(pos=(0, 0, 4500 * 65536), active=2, phase=0,
                                speed=700, turn=24, limit=700, accel=0, scale=0)
        en.put_entity(p, 0xc388, entity)
        p.put_i16(0xc388 + 0x64, 38)
        p.put_i16(0xc3ee, 2)
        p.put_i16(0xbabe, 7)
    # Suppress visual output; these functions do not define simulated state.
    for routine in (0x46a3, 0x0f8a, 0x8bce, 0x2cc6, 0x250f, 0xa150, 0x8815, 0x8876, 0x6b37, 0x9673):
        p.uc.mem_write(fp.BASE + routine, b'\xc3')
    for routine in (0x92ff, 0xad0d):
        p.uc.mem_write(fp.BASE + routine, b'\xc3')
    if render_queue:
        # Keep real model/projectile/explosion projection, suppress only the
        # immediate distant-point rasterizer, and provision the DOS queue.
        p.uc.mem_write(fp.BASE + 0x8766, b'\xc3')
        p.put_i16(0xb200, 0x100)
        p.put_i16(0xb202, 0x7000)
    p.uc.mem_write(fp.BASE + 0x8d13, b'\x31\xc0\xc3')
    p.mission_exit = False
    p.death_before = None
    p.has_died = False
    p.high_score_earned = False

    def hook(uc, address, _size, _data):
        if address == fp.BASE + 0x47ad:
            p.death_before = p.i16(0x325a)
        if address == fp.BASE + 0x1ed1:
            p.mission_exit = True
            p.returned = True
            uc.emu_stop()
        if address == fp.BASE + 0x4f8a:
            p.intro_seen += 1
            if p.intro_seen == p.intro_target:
                p.write(0x3b63, b'\x80')
        if address == fp.BASE + 0x082c and not render_queue:
            ss = uc.reg_read(UC_X86_REG_SS)
            sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
            uc.mem_write((ss << 4) + sp + 4, b'\x01\x00')
        if address in (fp.BASE + 0x1eba, fp.BASE + 0x1d4d, fp.BASE + 0x5522) or (
                address == fp.BASE + 0x4590 and not getattr(p, 'resume_interstage', False)):
            p.returned = True
            uc.emu_stop()
    p.uc.hook_add(UC_HOOK_CODE, hook)
    p.intro_seen = 0
    p.intro_target = 1
    if scenario in ('complete', 'loss'):
        p.call(0x4c8a)
        if p.intro_seen != 1:
            raise RuntimeError('first-stage intro frame count differed')
    return p


def set_inputs(p, row):
    # Replay the exact player inputs chosen by the Rust controller before this tick.
    for off, pressed in zip((0x3b8f, 0x3b97, 0x3b92, 0x3b94, 0x3b71, 0x3b64, 0x3b80, 0x3b63), row[749:757]):
        if pressed not in (0, 1):
            raise ValueError("non-boolean control")
        p.write(off, bytes([0x80 if pressed else 0]))


def configure_wireframe(p):
    """Apply the original single-player line-mode setup to an initialized probe."""
    p.put_i16(0x22aa, 1)
    p.put_i16(0xbabc, 12)
    for base, count in ((0xc388, 8), (0xccf2, 6)):
        for i in range(count):
            p.put_i16(base + i * 0x70 + 0x64, 12)


def pointer_index(p, off: int, base: int, count: int) -> int:
    pointer = struct.unpack('<H', p.read(off, 2))[0]
    if pointer == 0:
        return -1
    if pointer < base or (pointer - base) % 0x70 or (pointer - base) // 0x70 >= count:
        raise RuntimeError(f'unexpected DOS pointer {pointer:04x} at {off:04x}')
    return (pointer - base) // 0x70


def observed(p, row):
    values = {}
    def put(index, data):
        for i, value in enumerate(data):
            values[index + i] = value

    put(0, p.v64(0x22d2) + p.v64(0x2b02) + p.v16(0x22ba) + p.v16(0x22c0) +
        p.v16(0x22c6) + [p.i16(0x22ce), p.i16(0x22d0), p.i32(0x2aec), p.i16(0x2b88)])
    groups = (('npc', 0xc388, 8, 19), ('linked', 0xccf2, 6, 195),
              ('hostile_missile', 0xc752, 4, 327), ('missile', 0xcb32, 4, 415),
              ('pickup', 0xc28c, 1, 503))
    for name, base, count, index in groups:
        for i in range(count):
            address = base + i * 0x70
            obj = en.get_entity(p, address)
            at = index + i * 22
            put(at + 19, [obj[19]])
            if obj[19] or row[at + 19]:
                put(at, obj)
            if name == 'npc' and obj[19] in (1, 4) and ((obj[19] == 1 and obj[20] in (2, 3, 4)) or (obj[19] == 4 and obj[20] == 3)):
                put(714 + i, [pointer_index(p, address + 0x6e, 0xccf2, 6)])
            if name == 'linked' and obj[19] and obj[20] in (1, 2):
                put(722 + i, [pointer_index(p, address + 0x6e, 0xc388, 8)])
            if name == 'missile' and obj[19] and obj[20] == 0:
                put(728 + i, [pointer_index(p, address + 0x6e, 0xc388, 8)])
    for i in range(8):
        base = 0xc912 + i * 0x44
        ttl = p.i16(base)
        put(525 + i * 4, [ttl])
        if ttl or row[525 + i * 4]:
            put(525 + i * 4, [ttl] + p.v64(base + 2))
        if p.i16(0xc388 + i * 0x70):
            put(557 + i, [p.i16(0xc388 + i * 0x70 + 0x66)])
    offsets = (0x2af0, 0x2b8e, 0x2b8c, 0x2b8a, 0xc708, 0xbfb6, 0x2b80,
               0xb20e, 0xc05a, 0x2b82, 0x2b7a, 0x2b7c, 0x2b7e)
    put(565, [p.i16(off) for off in offsets] + [struct.unpack('<I', p.read(0xaef8, 4))[0], p.i32(0x2af2)])
    for i in range(8):
        base = 0xbd68 + i * 0x44
        ttl = p.i16(base)
        put(580 + i * 16, [ttl])
        if ttl or row[580 + i * 16]:
            put(580 + i * 16, [ttl] + p.v64(base + 2) + p.v64(base + 0x1a) +
                p.v16(base + 0x32) + p.v16(base + 0x38) + p.v16(base + 0x3e))
    put(708, [p.i16(0xbabe + i * 2) for i in range(4)] + [p.i16(0xc2fc), p.i16(0xc058)])
    return values


def run_scenario(scenario, steps, timestamp=None):
    p = make_probe(scenario)
    command = [str(PROBE), str(steps), scenario]
    if timestamp is not None:
        # Initial seed injection occurs after the harness setup/intro, not as a
        # claim about unobserved startup or title-screen RNG consumers.
        p.write(0xaef8, struct.pack('<I', timestamp & 0xffff))
        command.append(str(timestamp))
    run = subprocess.run(command, capture_output=True, text=True, check=True)
    rows = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if (scenario not in ('complete', 'loss') and len(rows) != steps) or not rows or any(len(row) != 758 for row in rows):
        raise RuntimeError(f'{scenario}: unexpected Rust trace dimensions')
    transitions = [i for i, row in enumerate(rows) if row[757] == 1]
    if scenario == 'complete' and (len(transitions) != 1 or transitions[0] == 0 or
                                   rows[transitions[0] - 1][734] != 1 or
                                   len(rows) - transitions[0] - 1 != 64):
        raise RuntimeError('autopilot did not finish, acknowledge, and advance 64 ticks')
    fixture = []
    events = {'npc_ticks': 0, 'enemy_missile_ticks': 0, 'player_bullet_ticks': 0,
              'player_missile_ticks': 0, 'pickup_ticks': 0, 'max_score': 0}
    checked = 0
    completion = None
    death = {}
    for tick, row in enumerate(rows, 1):
        bonus = 0
        p.death_before = None
        p.mission_exit = False
        if row[757] == 1:
            # Resume the real interstage check with a fresh key, then execute
            # actual next-stage setup, including nine original intro frames.
            p.write(0x3b63, b'\x80')
            p.returned = False
            p.resume_interstage = True
            p.uc.emu_start(fp.BASE + 0x4590, 0, count=1_000_000)
            p.resume_interstage = False
            if not p.returned:
                raise RuntimeError('original interstage acknowledgement did not return')
            p.intro_seen = 0
            p.intro_target = 9
            p.call(0x1bb0)
            if p.intro_seen != 9:
                raise RuntimeError('next-stage intro frame count differed')
            won = False
        else:
            set_inputs(p, row)
            p.call(0x1dc6)
            if p.death_before is not None:
                p.has_died = True
                death.setdefault('death_tick', tick)
                if p.death_before <= 0:
                    death.setdefault('prompt_tick', tick)
            if p.mission_exit:
                death['exit_tick'] = tick
                p.high_score_earned = p.i32(0x2af2) > p.i32(0x2bce)
                p.call(0x5419)
            elif p.i16(0x2af0) > 0:
                p.has_died = False
            won = not p.mission_exit and p.i16(0xbfb6) == 0 and p.i16(0x2af0) > 0
            if won:
                if scenario == 'complete' and any(p.i16(0xbabe + 2*i) != 0 for i in range(4)):
                    raise AssertionError('victory occurred before the original spawn quotas were exhausted')
                previous_score = p.i32(0x2af2)
                # Execute original bonus/refill, player reset and one interstage
                # frame, stopping at its keyboard acknowledgement check.
                p.call(0x43a2)
                bonus = p.i32(0x2af2) - previous_score
                completion = {'tick': tick, 'score_before_bonus': previous_score,
                              'bonus': bonus, 'score': p.i32(0x2af2),
                              'shields': p.i16(0x2af0), 'linked_remaining': p.i16(0xc708)}
        values = observed(p, row)
        values.update({732: bonus, 733: p.i16(0xbf88), 734: int(won),
                       735: p.i16(0x325a) if p.has_died else -1,
                       736: int(p.mission_exit), 737: int(p.high_score_earned),
                       738: int(p.death_before is not None and p.death_before <= 0 and not p.mission_exit)})
        values.update({739 + i: p.i32(0x2bce + i * 4) for i in range(10)})
        checked += len(values)
        errors = [(idx, value, row[idx]) for idx, value in sorted(values.items()) if value != row[idx]]
        if errors:
            raise AssertionError(json.dumps({'scenario': scenario, 'tick': tick, 'mismatches': errors[:20], 'stage': p.i16(0xbf88), 'linked': [p.i16(0xccf2+i*0x70) for i in range(6)], 'linked_remaining': p.i16(0xc708)}))
        events['npc_ticks'] += int(any(p.i16(0xc388 + i * 0x70) > 0 for i in range(8)))
        events['enemy_missile_ticks'] += int(any(p.i16(0xc752 + i * 0x70) > 0 for i in range(4)))
        events['player_bullet_ticks'] += int(any(p.i16(0xbd68 + i * 0x44) != 0 for i in range(8)))
        events['player_missile_ticks'] += int(any(p.i16(0xcb32 + i * 0x70) > 0 for i in range(4)))
        events['pickup_ticks'] += int(p.i16(0xc28c) != 0)
        events['max_score'] = max(events['max_score'], p.i32(0x2af2))
        if tick in SAMPLE_TICKS or won or row[757] == 1 or (scenario == 'complete' and
                p.i16(0xbf88) == 1 and p.i16(0xbd46) in (1, 63, 64)) or (scenario == 'loss' and
                (p.death_before in (64, 2, 1, 0) or p.mission_exit)):
            fixture.append(f'{scenario} {tick}\t' + ' '.join(f'{i}:{value}' for i, value in sorted(values.items())))
    if scenario == 'idle' and not all(events[k] for k in ('npc_ticks', 'enemy_missile_ticks', 'pickup_ticks')):
        raise AssertionError(f'idle scenario did not cover required events: {events}')
    if scenario == 'maneuver' and not events['player_bullet_ticks']:
        raise AssertionError(f'maneuver did not fire: {events}')
    if scenario == 'duel' and not (events['player_missile_ticks'] and events['player_bullet_ticks'] and events['max_score'] == 150):
        raise AssertionError(f'duel did not cover its kill and weapons: {events}')
    if scenario == 'complete' and not (completion and completion['bonus'] > 0 and
        events['player_bullet_ticks'] and events['player_missile_ticks'] and
        p.i16(0xbf88) == 1 and p.i16(0xbfb6) == 10 and p.i16(0xbabe) == 7):
        raise AssertionError(f'complete scenario did not reach a rewarded victory and stage 2: {events}')
    if scenario == 'loss' and not (p.mission_exit and death.get('exit_tick') and death.get('prompt_tick') and not p.high_score_earned):
        raise AssertionError(f'loss scenario did not reach acknowledged game over: {death}')
    detail = {'ticks': len(rows) - len(transitions), 'transitions': len(transitions), 'field_comparisons': checked, 'events': events}
    if completion is not None:
        detail['completion'] = completion
    if death:
        detail['death'] = death
    return detail, fixture


def main():
    if not PROBE.is_file():
        raise RuntimeError('build with cargo build -p netwars-client --example mission_trace')
    details, fixture = {}, []
    for scenario, steps in SCENARIOS.items():
        detail, records = run_scenario(scenario, steps)
        details[scenario] = detail
        fixture.extend(records)
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios': details, 'mismatches': 0,
              'scope': 'Native main-loop slices, manual stage-0 initialization, renderer/text suppressed, recorded controller inputs; duel injects one enemy; complete runs intro, victory, interstage and 64 next-stage ticks; loss runs intro, death countdown, acknowledgement and score insertion; no startup/BIOS/VGA replay.'}
    FIXTURE.parent.mkdir(parents=True, exist_ok=True)
    FIXTURE.write_text('# DOS controlled main-loop slice: scenario tick TAB index:value fields\n' +
                       f'# source_sha256={report["source_sha256"]}\n' + '\n'.join(fixture) + '\n')
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report, separators=(',', ':')))


if __name__ == '__main__':
    main()
