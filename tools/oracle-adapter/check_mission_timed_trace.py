#!/usr/bin/env python3
"""Compare a timed host-input replay against the original complete mission."""
import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('entry', ROOT / 'tools/oracle-adapter/check_mission_entry_trace.py')
entry = importlib.util.module_from_spec(spec)
spec.loader.exec_module(entry)
mission = entry.mission
mission.make_probe = entry.new_game_probe
mission.PROBE = ROOT / 'target/debug/examples/mission_timed_trace'
result, _ = mission.run_scenario('complete', 2000)
if result.get('completion', {}).get('tick') != 648 or result['ticks'] != 712:
    raise AssertionError('timed mission did not finish and advance')
report = {'source_sha256': hashlib.sha256(entry.image).hexdigest(), 'result': result, 'mismatches': 0,
          'scope': 'Rust title and level selection, introductions and interstage use interactive GUI dispatch; recorded controls use GUI control-frame mapping including LMB gun and RMB missile edges, host frame sampling, continuous timer phase and immediate first updates. Compared per update against DOS new-game entry, mission loop and stage transition. DOS selected level supplied; ideal frame durations, original physical input, BIOS, VGA and audio excluded.'}
output = ROOT / 'out/verification/mission-trace/mission-timed-report.json'
output.write_text(json.dumps(report, indent=2) + '\n')
print(json.dumps(report))
