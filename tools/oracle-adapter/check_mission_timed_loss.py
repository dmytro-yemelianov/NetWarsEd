#!/usr/bin/env python3
"""Replay GUI input and defeat acknowledgement against the original DOS loop."""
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
    if scenario != 'loss':
        raise ValueError('this harness replays the loss scenario')
    return entry.new_game_probe('complete', render_queue=render_queue)


def main():
    mission.make_probe = make_probe
    mission.PROBE = ROOT / 'target/debug/examples/mission_timed_trace'
    result, _ = mission.run_scenario('loss', 4000)
    expected = {'death_tick': 2226, 'prompt_tick': 2290, 'exit_tick': 2291}
    if result.get('death') != expected or result['ticks'] != 2291:
        raise AssertionError(f'unexpected death sequence: {result}')
    report = {'source_sha256': hashlib.sha256(entry.image).hexdigest(), 'result': result,
              'mismatches': 0,
              'scope': 'GUI title and selector dispatch, intro and timed idle mission through defeat acknowledgement versus original new-game entry, mission loop and postgame routine. DOS menu, physical input, BIOS, VGA and audio excluded; frame schedules supplied.'}
    output = ROOT / 'out/verification/mission-trace/mission-timed-loss-report.json'
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
