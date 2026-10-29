#!/usr/bin/env python3
"""Compare multi-frame original type-4 and linked-object mission paths."""
import hashlib
import importlib.util
import json
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('entry', ROOT / 'tools/oracle-adapter/check_mission_entry_trace.py')
entry = importlib.util.module_from_spec(spec)
spec.loader.exec_module(entry)
mission = entry.mission
original_observed = mission.observed
observations = {}
current = None


def make_probe(scenario, render_queue=False):
    p = entry.new_game_probe('complete', render_queue=render_queue)
    if scenario == 'level4':
        p.put_i16(0xbf88, 4)
        p.intro_seen, p.intro_target = 0, 1
        p.call(0x1b57)
        if p.intro_seen != 1:
            raise AssertionError('original selected-level intro did not complete')
    elif scenario == 'no_linked':
        p.put_i16(0xc708, 0)
        for index in range(6):
            p.put_i16(0xccf2 + index * 0x70, 0)
    else:
        raise ValueError('unexpected scenario')
    return p


def observed(p, row):
    stats = observations[current]
    stats['tick'] += 1
    tick = stats['tick']
    active = [(p.i16(0xc388 + index * 0x70), p.i16(0xc3e2 + index * 0x70))
              for index in range(8)]
    objects = [(p.i16(0xccf2 + index * 0x70), p.i16(0xcd4c + index * 0x70))
               for index in range(6)]
    for kind, phase in active:
        if kind > 0:
            key = f'{kind}:{phase}'
            if not stats['npc_phases'][key]:
                mission.SAMPLE_TICKS.add(tick)
                stats['first_npc_phase'][key] = tick
            stats['npc_phases'][key] += 1
    for index in range(6):
        if p.i16(0xccf2 + index * 0x70) > 0:
            phase = str(p.i16(0xcd4c + index * 0x70))
            if not stats['linked_phases'][phase]:
                mission.SAMPLE_TICKS.add(tick)
            stats['linked_phases'][phase] += 1
    remaining = p.i16(0xc708)
    if remaining != stats['last_linked']:
        mission.SAMPLE_TICKS.add(tick)
        stats['linked_changes'].append([tick, remaining])
        if stats['previous_npcs'] is not None:
            if any(before == (4, 3) and after == (4, 4)
                   for before, after in zip(stats['previous_npcs'], active)) and any(
                       before[1] != -1 and after[1] == -1
                       for before, after in zip(stats['previous_objects'], objects)):
                stats['linked_events'].append([tick, 'type4_destroys'])
            if any(before == (1, 4) and after[0] == 0
                   for before, after in zip(stats['previous_npcs'], active)) and any(
                       before[0] > 0 and after[0] == 0
                       for before, after in zip(stats['previous_objects'], objects)):
                stats['linked_events'].append([tick, 'type1_escapes'])
        stats['last_linked'] = remaining
    stats['previous_npcs'], stats['previous_objects'] = active, objects
    return original_observed(p, row)


def main():
    global current
    mission.make_probe, mission.observed = make_probe, observed
    samples, results = [], {}
    for scenario, steps in (('level4', 1024), ('no_linked', 1024)):
        current = scenario
        observations[scenario] = {'tick': 0, 'npc_phases': Counter(), 'linked_phases': Counter(),
                                  'first_npc_phase': {},
                                  'last_linked': 6 if scenario == 'level4' else 0, 'linked_changes': [],
                                  'previous_npcs': None, 'previous_objects': None, 'linked_events': []}
        result, fixture = mission.run_scenario(scenario, steps)
        stats = observations[scenario]
        if not any(key.startswith('4:') for key in stats['npc_phases']):
            raise AssertionError(f'{scenario}: original type-4 never spawned')
        if scenario == 'no_linked' and not stats['npc_phases']['4:4']:
            raise AssertionError('no-linked original type-4 attack phase not observed')
        if scenario == 'no_linked' and stats['first_npc_phase']['4:4'] != 64:
            raise AssertionError('zero-linked type-4 did not spawn in attack phase at tick 64')
        if scenario == 'level4':
            if not all(stats['npc_phases'][f'{kind}:{phase}'] for kind in (1, 4) for phase in range(5)):
                raise AssertionError('selected-level scenario did not traverse both complete raider state machines')
            if not all(stats['linked_phases'][str(phase)] for phase in (0, 1, 2, -1)) or not stats['linked_changes']:
                raise AssertionError('selected-level scenario omitted linked-object transitions')
            if {event for _, event in stats['linked_events']} != {'type4_destroys', 'type1_escapes'}:
                raise AssertionError('selected-level scenario did not observe both linked-object removal paths')
        results[scenario] = {'trace': result, 'npc_phases': dict(stats['npc_phases']),
                             'first_npc_phase': stats['first_npc_phase'],
                             'linked_phases': dict(stats['linked_phases']),
                             'linked_changes': stats['linked_changes'], 'linked_events': stats['linked_events']}
        samples.extend(fixture)
        print(f'{scenario}: {result["ticks"]} ticks, type/phase counts {dict(stats["npc_phases"])}', flush=True)
    fixture = ROOT / 'crates/netwars-client/tests/fixtures/dos-raider-mission-trace-v206.txt'
    fixture.write_text('# Original mission-loop state: selected stage 4 and injected zero linked objects\n' +
                       '\n'.join(samples) + '\n')
    report = {'source_sha256': hashlib.sha256(entry.image).hexdigest(), 'scenarios': results,
              'mismatches': 0,
              'scope': 'Original new-game entry and consecutive main-loop steps compared with Rust; selected stage 4 and injected zero linked objects, recorded initial setup, rendering, formatting, BIOS and physical input suppressed.'}
    output = ROOT / 'out/verification/mission-trace/mission-raider-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
