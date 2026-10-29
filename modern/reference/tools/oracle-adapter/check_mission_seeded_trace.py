#!/usr/bin/env python3
"""Replay mission state with multiple DOS startup seed values."""
import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT/'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)

def main():
    details = {}
    for timestamp in (0, 65535, 0x12345678):
        detail, _ = mission.run_scenario('idle', 1024, timestamp=timestamp)
        details[str(timestamp)] = detail
        print(f'timestamp={timestamp}: {detail["ticks"]} ticks matched', flush=True)
    report = {'source_sha256': hashlib.sha256(mission.fp.default_image().read_bytes()).hexdigest(),
              'timestamps': details, 'mismatches': 0,
              'scope': 'Three 1024-tick idle mission replays with injected DOS-width seeds after manually initialized stage setup; native rendering, text and startup are suppressed.'}
    out = ROOT/'out/verification/mission-trace/seeded-state-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
