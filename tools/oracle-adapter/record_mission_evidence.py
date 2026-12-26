#!/usr/bin/env python3
"""Run the DOS mission comparisons and record them in evidence/manifests/oracle-0002.json.

Every scenario feeds the same inputs to the original DOS v2.06 instructions and to
the Rust scene, and stops at the first difference. The manifest is written only when
all of them agree. It pins the DOS image, the scripts, the inputs and the retained
observations by SHA-256, so generate_claims.py can reject a stale record.

Needs the verified local DOS image, Unicorn and a GPU:
  uv run --no-project --with unicorn python -B tools/oracle-adapter/record_mission_evidence.py
"""
from __future__ import annotations

import datetime
import hashlib
import importlib.util
import json
import os
import platform
import re
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / 'tools/oracle-adapter'
MANIFEST = ROOT / 'evidence/manifests/oracle-0002.json'
FIXTURES = ROOT / 'crates/netwars-client/tests/fixtures'
MISSION_FIXTURE = FIXTURES / 'dos-mission-trace-v206.txt'
OBSERVATIONS = [MISSION_FIXTURE, FIXTURES / 'dos-raider-mission-trace-v206.txt',
                FIXTURES / 'dos-mouse-mission-trace-v206.txt',
                FIXTURES / 'dos-later-stages-trace-v206.txt']
INPUTS = [FIXTURES / 'dos-first-mission-controls.txt',
          ROOT / 'crates/netwars-client/tests/support/mission_trace.rs']


def load(filename: str):
    spec = importlib.util.spec_from_file_location(filename[:-3], TOOLS / filename)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def harness_files() -> list[Path]:
    """This script and every oracle script it loads, directly or not."""
    found, queue = set(), [Path(__file__).name]
    while queue:
        name = queue.pop()
        if name in found or not (TOOLS / name).is_file():
            continue
        found.add(name)
        queue += re.findall(r'\w+\.py', (TOOLS / name).read_text())
    return [TOOLS / name for name in sorted(found)]


def state_scenario(name: str):
    mission = load('check_mission_trace.py')
    return mission.run_scenario(name, mission.SCENARIOS[name])


def script(filename: str) -> dict:
    run = subprocess.run([sys.executable, '-B', str(TOOLS / filename)], capture_output=True, text=True)
    if run.returncode:
        raise RuntimeError(f'{filename} failed:\n{run.stderr[-3000:]}')
    return json.loads(run.stdout.splitlines()[-1])


def frame_scenario(name: str) -> dict:
    os.environ['NETWARS_FRAME_TEXT'] = '1'
    frames = load('check_mission_world_frame.py')
    frames.SAMPLES = {name: frames.SAMPLES[name]}
    frames.out = frames.out / name
    frames.out.mkdir(parents=True, exist_ok=True)
    frames.main()
    report = json.loads((frames.out / 'report-text.json').read_text())
    return {'ticks': frames.SAMPLES[name], 'pixels': report['scenarios'][name]['pixels']}


def summary(result: dict) -> dict:
    return {key: result[key] for key in ('ticks', 'field_comparisons')}


def main() -> None:
    mission, frames = load('check_mission_trace.py'), load('check_mission_world_frame.py')
    subprocess.run(['cargo', 'build', '--locked', '-p', 'netwars-client', '--features', 'gui',
                    '--example', 'mission_trace', '--example', 'mission_world_frame_trace'],
                   cwd=ROOT, check=True)
    with ProcessPoolExecutor(max_workers=6) as pool:
        states = {name: pool.submit(state_scenario, name) for name in reversed(mission.SCENARIOS)}
        raiders = pool.submit(script, 'check_mission_raider_traces.py')
        mouse = pool.submit(script, 'check_mouse_mission.py')
        later = pool.submit(script, 'check_later_stages.py')
        entry = pool.submit(script, 'check_mission_entry_trace.py')
        pixels = {name: pool.submit(frame_scenario, name) for name in frames.SAMPLES}
        states = {name: states[name].result() for name in mission.SCENARIOS}
        raiders, mouse, entry, later = raiders.result(), mouse.result(), entry.result(), later.result()
        pixels = {name: job.result() for name, job in pixels.items()}

    image = sha256(mission.fp.default_image())
    records = [record for _, fixture in states.values() for record in fixture]
    MISSION_FIXTURE.write_text('# DOS controlled main-loop slice: scenario tick TAB index:value fields\n'
                               f'# source_sha256={image}\n' + '\n'.join(records) + '\n')
    scenarios = {name: summary(detail) for name, (detail, _) in states.items()}
    scenarios |= {name: summary(result['trace']) for name, result in raiders['scenarios'].items()}
    scenarios |= {name: summary(result) for name, result in mouse['scenarios'].items()}
    scenarios |= {name: summary(result) for name, result in later['scenarios'].items()}
    scenarios['new_game_entry'] = summary(entry['result'])

    def pin(paths):
        return {str(path.relative_to(ROOT)): sha256(path) for path in paths}

    manifest = {
        'id': 'oracle-0002',
        'recorded': datetime.date.today().isoformat(),
        'scope': 'Original DOS v2.06 mission-loop instructions run in Unicorn from controlled '
                 'initial state and recorded inputs, compared with the Rust scene after every update. '
                 'Process startup, BIOS, timer interrupts, sound and physical video are not covered.',
        'environment': {'python': platform.python_version(), 'platform': f'{platform.system()} {platform.machine()}',
                        'unicorn': __import__('unicorn').__version__},
        'dos_image_sha256': image,
        'mismatches': 0,
        'state': {'updates': sum(s['ticks'] for s in scenarios.values()),
                  'field_comparisons': sum(s['field_comparisons'] for s in scenarios.values()),
                  'not_replayed_by_tests': [name for name in scenarios if name.startswith('campaign')],
                  'scenarios': scenarios},
        'frames': {'replayed_by_tests': False,
                   'note': 'Compared on the recording machine only; the claim does not rely on them.',
                   'count': sum(len(f['ticks']) for f in pixels.values()), 'scenarios': pixels},
        'files': {'observations': pin(OBSERVATIONS), 'inputs': pin(INPUTS), 'harness': pin(harness_files())},
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + '\n')
    print(f"{manifest['state']['updates']} updates, {manifest['state']['field_comparisons']} fields and "
          f"{manifest['frames']['count']} frames agree; wrote {MANIFEST.relative_to(ROOT)}")


if __name__ == '__main__':
    main()
