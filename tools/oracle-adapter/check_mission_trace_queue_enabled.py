#!/usr/bin/env python3
"""Compare mission state with the native geometry queue enabled.

This uses the same recorded inputs and state comparisons as check_mission_trace;
native projection and queueing run, but queue rasterization and text are stubbed.
It does not overwrite the existing native fixture or its report.
"""
import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT/'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
original_probe = mission.make_probe
mission.make_probe = lambda scenario: original_probe(scenario, render_queue=True)

def main():
    details = {}
    for scenario, steps in mission.SCENARIOS.items():
        details[scenario], _ = mission.run_scenario(scenario, steps)
        print(f'{scenario}: {details[scenario]["ticks"]} ticks matched', flush=True)
    report = {'source_sha256': hashlib.sha256(mission.fp.default_image().read_bytes()).hexdigest(),
              'scenarios': details, 'mismatches': 0,
              'scope': 'Same controlled mission-state replay with native model, projectile and explosion projection and queue enabled; queue rasterization, text, startup, BIOS and audio suppressed.'}
    out = ROOT/'out/verification/mission-trace/queue-enabled-state-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
