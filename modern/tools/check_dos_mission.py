#!/usr/bin/env python3
"""Compare the modern legacy-timing path against original DOS."""
import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('entry', ROOT / 'tools/oracle-adapter/check_mission_entry_trace.py')
entry = importlib.util.module_from_spec(spec)
spec.loader.exec_module(entry)
mission = entry.mission


def make_probe(scenario, render_queue=False):
    if scenario not in ('modern_complete', 'modern_loss'):
        raise ValueError('expected modern first-stage scenario')
    return entry.new_game_probe('complete', render_queue=render_queue)


def main():
    mission.make_probe = make_probe
    mission.PROBE = ROOT / 'target/modern/debug/examples/mission_trace'
    victory, _ = mission.run_scenario('modern_complete', 648)
    if victory['ticks'] != 648 or victory.get('completion', {}).get('tick') != 648:
        raise AssertionError(f'victory was not reached: {victory}')
    loss, _ = mission.run_scenario('modern_loss', 2291)
    if loss['ticks'] != 2291 or loss.get('death') != {'death_tick': 2226, 'prompt_tick': 2290, 'exit_tick': 2291}:
        raise AssertionError(f'loss sequence differed: {loss}')
    report = {'source_sha256': hashlib.sha256(entry.image).hexdigest(), 'scenarios': {'victory': victory, 'loss': loss},
              'mismatches': 0,
              'scope': 'Modern legacy-18 timing path from title through first-stage victory and defeat compared per update with original DOS new-game entry and mission loop; original menu startup, physical input, graphics hardware, audio and actual BIOS timing excluded.'}
    out = ROOT / 'out/verification/modern/mission-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
