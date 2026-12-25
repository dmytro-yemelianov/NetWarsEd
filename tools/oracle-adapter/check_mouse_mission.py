#!/usr/bin/env python3
"""Compare consecutive controlled mission updates with cursor steering."""
import hashlib
import importlib.util
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT / 'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
fp = mission.fp
FIXTURE = ROOT / 'crates/netwars-client/tests/fixtures/dos-mouse-mission-trace-v206.txt'
SCENARIOS = {'mouse': 512, 'mouse_spin': 256, 'mouse_reverse': 256}
LOSS_TICKS = 400
SAMPLE_TICKS = {1, 2, 3, 50, 74, 75, 76, 100, *range(64, 513, 64)}


def run_scenario(scenario, steps):
    run = subprocess.run([str(mission.PROBE), str(steps), scenario], text=True,
                         capture_output=True, check=True)
    rows = [list(map(int, line.split())) for line in run.stdout.splitlines()]
    if len(rows) != steps or any(len(row) != 758 for row in rows):
        raise AssertionError('unexpected Rust trace dimensions')
    p = mission.make_probe(scenario)
    p.put_i16(0x2ac6, 1)
    p.put_i16(0x22b6, 320)
    p.put_i16(0x22b8, 175)
    checked = 0
    fixture = []
    events = {'npc_ticks': 0, 'bullet_ticks': 0, 'hostile_missile_ticks': 0, 'collision_ticks': 0}
    for tick, row in enumerate(rows, 1):
        if scenario == 'mouse_spin' and tick == 75:
            for off, value in ((0xb20e, 8), (0xc05a, 48), (0x2b82, 48),
                               (0x2b7a, -48), (0x2b7c, 48), (0x2b7e, 11)):
                p.put_i16(off, value)
        p.put_i16(0x3bcd, 320 + tick * 7 % 161 - 80)
        raw_y = 175 + tick * 11 % 121 - 60
        p.put_i16(0x3bcf, 350 - raw_y if scenario == 'mouse_reverse' else raw_y)
        mission.set_inputs(p, row)
        p.call(0x1dc6)
        if p.i16(0x2af0) <= 0 or p.i16(0xbfb6) <= 0:
            raise AssertionError('controlled mouse scenario ended unexpectedly')
        values = mission.observed(p, row)
        values.update({732: 0, 733: p.i16(0xbf88), 734: 0, 735: -1, 736: 0, 737: 0, 738: 0})
        values.update({739 + i: p.i32(0x2bce + i * 4) for i in range(10)})
        errors = [(idx, value, row[idx]) for idx, value in sorted(values.items()) if value != row[idx]]
        if errors:
            raise AssertionError(f'{scenario} tick {tick}: first mismatches {errors[:12]}')
        checked += len(values)
        if tick in SAMPLE_TICKS:
            fixture.append(f'{scenario} {tick}\t' + ' '.join(f'{i}:{value}' for i, value in sorted(values.items())))
        events['npc_ticks'] += int(any(p.i16(0xc388 + i * 0x70) > 0 for i in range(8)))
        events['bullet_ticks'] += int(any(p.i16(0xbd68 + i * 0x44) > 0 for i in range(8)))
        events['hostile_missile_ticks'] += int(any(p.i16(0xc752 + i * 0x70) > 0 for i in range(4)))
        events['collision_ticks'] += int(p.i16(0xc05a) > 0)
    if not events['npc_ticks'] or not events['bullet_ticks']:
        raise AssertionError(f'scenario missed required activity: {events}')
    if scenario == 'mouse_spin' and not events['collision_ticks']:
        raise AssertionError('injected collision lock was not exercised')
    return {'ticks': steps, 'field_comparisons': checked, 'events': events}, fixture


def run_loss():
    """Steer with the mouse through the player's death and its whole countdown."""
    raiders_spec = importlib.util.spec_from_file_location(
        'raiders', ROOT / 'tools/oracle-adapter/check_mission_raider_traces.py')
    raiders = importlib.util.module_from_spec(raiders_spec)
    raiders_spec.loader.exec_module(raiders)
    trace = raiders.mission
    keyboard = trace.set_inputs
    tick = 0

    def make_probe(_scenario, render_queue=False):
        p = raiders.make_probe('no_linked', render_queue)
        p.put_i16(0x2ac6, 1)
        p.put_i16(0x22b6, 320)
        p.put_i16(0x22b8, 175)
        return p

    def set_inputs(p, row):
        nonlocal tick
        tick += 1
        p.put_i16(0x3bcd, 320 + tick * 7 % 161 - 80)
        p.put_i16(0x3bcf, 175 + tick * 11 % 121 - 60)
        keyboard(p, row)

    trace.make_probe, trace.set_inputs = make_probe, set_inputs
    trace.SAMPLE_TICKS = set(range(16, LOSS_TICKS + 1, 16))
    result, fixture = trace.run_scenario('mouse_loss', LOSS_TICKS)
    if not {'death_tick', 'prompt_tick'} <= result.get('death', {}).keys():
        raise AssertionError(f'the player survived or the countdown did not finish: {result}')
    return result, fixture


def main():
    results, records = {}, []
    for scenario, steps in SCENARIOS.items():
        results[scenario], fixture = run_scenario(scenario, steps)
        records += fixture
    results['mouse_loss'], fixture = run_loss()
    records += fixture
    FIXTURE.write_text('# Original mission-loop state with cursor steering: scenario tick TAB index:value fields\n' +
                       '\n'.join(records) + '\n')
    report = {'source_sha256': hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios': results, 'mismatches': 0,
              'scope': 'Consecutive original 1dc6 mission updates with supplied mouse positions and key flags versus Rust mission scene; one scenario injects collision spin at tick 75, and one starts without linked objects and runs through the death countdown. Original rendering, mouse driver, startup, BIOS and real input excluded.'}
    out = ROOT / 'out/verification/mouse-pilot/mission-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
