#!/usr/bin/env python3
"""Compare the later stages with DOS: the selectable levels, crowds and a campaign.

The levels run without input. In the crowds the enemies fill every slot. In the
campaign an autopilot fights through twenty stages. The crowds and the campaign get
full shields and missiles before every update on both sides, so that they go on.
"""
import hashlib
import importlib.util
import json
import re
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LEVELS = {f'level{level}': 1024 for level in (1, 2, 3, 5, 6, 7)}
# Stages with four, five, six and eight enemies at once; the player only watches.
CROWDS = {f'crowd{stage}': 1536 for stage in (12, 13, 14, 16)}
# The autopilot steers with floating-point angles, which may differ between systems, so
# the campaign is compared here only and not retained for the Rust tests.
CAMPAIGN = {'campaign0': 3900, 'campaign4': 8300, 'campaign8': 9200, 'campaign12': 9200, 'campaign16': 9200}
FIXTURE = ROOT / 'crates/netwars-client/tests/fixtures/dos-later-stages-trace-v206.txt'
SAMPLE_TICKS = set(range(256, 1537, 256))


def load(filename):
    spec = importlib.util.spec_from_file_location(filename[:-3], ROOT / 'tools/oracle-adapter' / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def run(scenario, steps):
    entry = load('check_mission_entry_trace.py')
    mission = entry.mission
    keyboard = mission.set_inputs

    def make_probe(name, render_queue=False):
        p = entry.new_game_probe('complete', render_queue=render_queue)
        p.put_i16(0xbf88, int(re.sub('[a-z]', '', name)))
        p.intro_seen, p.intro_target = 0, 1
        p.call(0x1b57)
        if p.intro_seen != 1:
            raise AssertionError('original stage introduction did not complete')
        return p

    def set_inputs(p, row):
        if scenario in CROWDS | CAMPAIGN:
            p.put_i16(0x2af0, 32)
            p.put_i16(0x2b8e, 16)
        keyboard(p, row)

    mission.make_probe, mission.set_inputs, mission.SAMPLE_TICKS = make_probe, set_inputs, SAMPLE_TICKS
    return mission.run_scenario(scenario, steps)


def main():
    results, records = {}, []
    steps = LEVELS | CROWDS | CAMPAIGN
    with ProcessPoolExecutor(max_workers=5) as pool:
        # The longest first, so that the short ones fill the gaps.
        jobs = {name: pool.submit(run, name, steps[name]) for name in reversed(steps)}
        for name in steps:
            results[name], fixture = jobs[name].result()
            if name not in CAMPAIGN:
                records += fixture
            print(name, results[name]['ticks'], 'updates agree', flush=True)
    FIXTURE.write_text('# Original mission-loop state in later stages: scenario tick TAB index:value fields\n' +
                       '\n'.join(records) + '\n')
    report = {'source_sha256': hashlib.sha256(load('check_mission_trace.py').fp.default_image().read_bytes()).hexdigest(),
              'scenarios': results, 'mismatches': 0,
              'scope': 'Original new-game entry with a supplied stage, then consecutive main-loop updates compared with Rust. Shields and missiles are refilled in the crowd and campaign scenarios. Rendering, startup, BIOS and physical input excluded.'}
    out = ROOT / 'out/verification/mission-trace/later-stages-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
