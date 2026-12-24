#!/usr/bin/env python3
"""Compare DOS startup-initialized model exponent 1 with Lean IR and Rust."""
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

def module(name, filename):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / filename)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result

en = module('live_enemies', 'check_spatial_enemies.py')
guards = module('live_guards', 'check_spatial_npcs.py')
raiders = module('live_raiders', 'check_raiders.py')
linked = module('live_linked', 'check_linked_objects.py')
weapons = module('live_weapons', 'check_spatial_weapons.py')
ram = module('live_ram', 'check_spatial_ramming.py')

# Initialization in original 118e6 writes 1 into these model headers.
for e in (en, guards.en, raiders.en, linked.en):
    original = e.init
    def runtime_init(probe, original=original):
        original(probe)
        for address in (0x5854, 0x5cfa, 0x61a0, 0x6646, 0x6aec, 0x86d0):
            probe.put_i16(address, 1)
    e.init = runtime_init

class LiveRamProbe(en.fp.Probe):
    def reset(self):
        super().reset()
        self.put_i16(0x5cfa, 1)

class LiveBulletProbe(weapons.PhysicsProbe):
    def reset(self):
        super().reset()
        self.put_i16(0x822a, 1)

p = en.fp.Probe(en.fp.default_image())
bp = LiveBulletProbe(en.fp.default_image())
rp = LiveRamProbe(en.fp.default_image())
records = []

def observe(kind, words, result):
    line = kind + '_live ' + ' '.join(map(str, words))
    records.append((line, ' '.join(map(str, result))))

unit = 65536
for distance in (0, 1, 64, 127, 128, 255, 256, 511, 512, 1024, 2048, 4095, 4096, 8191, 8192, 16384):
    for phase in (-1, 0, 1, 2, 3, 4):
        for typ in (1, 2, 3, 4):
            body = en.seed_entity(pos=(distance * unit, 0, 4500 * unit), active=typ, phase=phase,
                                  speed=700, turn=24 if typ in (1, 2) else 32,
                                  limit=1000, accel=0, scale=2)
            observer = [0, 0, 0]
            if typ == 2:
                words = body + observer + [1, 1]
                observe('fighter', words, en.fighter(p, words).split())
            elif typ == 3:
                words = body + observer + [1, 1, 0, 0, 0]
                observe('guard', words, guards.guard(p, ['guard'] + list(map(str, words))).split())
            else:
                obj = en.seed_entity(pos=(0, 0, 1000 * unit), active=1, phase=0, speed=0, turn=128, limit=0, accel=0)
                words = body + observer + obj + [1, 1]
                observe('raider', words, raiders.native(p, words))
        obj = en.seed_entity(pos=(distance * unit, 0, 1000 * unit), active=1, phase=phase, speed=0, turn=128, limit=0, accel=0)
        owner = en.seed_entity(pos=(0, 0, 4500 * unit), active=2, phase=0)
        words = obj + [0, 1000 * unit, 0] + owner + [0, 0, 0]
        observe('linked', words, linked.native(p, words))

# Include lethal and nonlethal rams near the model-dependent range boundary.
player = [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0]
for distance in (0, 63, 64, 65, 127, 128, 129, 255, 256, 257, 511, 512):
    for hp in (1, 2):
        for shields in (1, 32):
            body = en.seed_entity(pos=(0, 0, distance * unit), active=2, phase=0, speed=0, turn=24, limit=800, accel=5, scale=0)
            words = body + player + [0, 0, 0, 0, 0, 0, 1] + [0, 0, 4194304] + [hp, shields, 1, 0]
            observe('ram', words, ram.ram_words(rp, ['ram'] + list(map(str, words))).split())

basis = [0, 0, 16384, 16384, 0, 0, 0, 16384, 0]
for axis in range(3):
    for distance in (-513, -512, -193, -192, -191, -97, -96, -95, 0, 95, 96, 97, 191, 192, 193, 512, 513):
        for z in (0, 128, 512):
            target = [0, 0, z * unit]
            target[axis] = distance * unit
            words = [0, 0, 0] + basis + target
            observe('bullet', words, [weapons.bullet(bp, words)])

requests = '\n'.join(a for a, _ in records) + '\n'
mismatches = []
for name, exe in [('rust', ROOT / 'target/debug/examples/probe'), ('lean', ROOT / 'lean/.lake/build/bin/netwars_ir')]:
    result = subprocess.run([str(exe)] + (['replay'] if name == 'lean' else []), input=requests, text=True, capture_output=True, check=True)
    lines = result.stdout.splitlines()
    if len(lines) != len(records):
        raise RuntimeError(f'{name} returned {len(lines)} lines for {len(records)} requests: {result.stderr}')
    for (request, expected), actual in zip(records, lines):
        if actual.strip() != expected:
            mismatches.append(dict(backend=name, request=request, dos=expected, actual=actual))
report = {'source_sha256': en.fp.SHA256, 'vectors': len(records), 'mismatches': len(mismatches),
          'examples': mismatches[:10], 'scope': 'Original isolated routines, model headers initialized to 1 as by 118e6; zero observer basis during native updates; not a full-game trace.'}
print(json.dumps(report, separators=(',', ':')))
if mismatches:
    raise SystemExit(1)
fixture = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-live-models-v206.txt'
selected = records[::max(1, len(records)//128)][:128]
fixture.write_text('\n'.join(['# DOS v2.06 initialized model exponent 1.', f'# source_sha256={en.fp.SHA256}; vectors={len(records)}', '# request TAB exact DOS response.'] + [a+'\t'+b for a,b in selected])+'\n')
out = ROOT / 'out/verification/spatial-linked-objects/live-models-report.json'
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(json.dumps(report, indent=2)+'\n')
