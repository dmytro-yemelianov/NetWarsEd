#!/usr/bin/env python3
"""Compare actual mission queues and their DOS projectile scanlines per frame."""
import hashlib
import importlib.util
import json
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
def module(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT/'tools/oracle-adapter'/file)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod
queue_check = module('mission_queue','check_mission_queue.py')
raster = module('raster','check_projectile_raster.py')
mission, fp = queue_check.mission, queue_check.fp

def decode_queue(row):
    count, at, projectiles = row[0], 1, []
    for _ in range(count):
        _depth,color,kind = row[at:at+3]
        at += 3
        if kind <= 1:
            x,y,outer,inner = row[at:at+4]
            at += 4
            projectiles.append((kind,color,x,y,outer,inner))
        else:
            at += kind*2
    if at != len(row): raise AssertionError('invalid mission queue')
    return projectiles

def decode_raster(row):
    count, at, entries = row[0], 1, []
    for _ in range(count):
        kind,color,x,y,outer,inner,size = row[at:at+7]
        at += 7
        spans = [tuple(row[i:i+3]) for i in range(at,at+3*size,3)]
        at += 3*size
        entries.append(((kind,color,x,y,outer,inner),raster.normalized(spans)))
    if at != len(row): raise AssertionError('invalid projectile raster trace')
    return entries

def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    cache, results, fixture = {}, {}, []
    sample_ticks = {1,2,8,64,128,256,300,400,500,600,645,646,647,648}
    for scenario,steps in (('duel',256),('maneuver',512),('complete',2000)):
        native = mission.make_probe(scenario, render_queue=True)
        run = subprocess.run([str(ROOT/'target/debug/examples/mission_projectile_raster_trace'),str(steps),scenario],
                             env=env,text=True,capture_output=True,check=True)
        rows = [line.split('\t') for line in run.stdout.splitlines()]
        totals = {'frames':len(rows),'primitives':0,'visible':0,'scanlines':0,'shots':0,'rings':0}
        first_ring = None
        for tick,(controls,queue_words,raster_words) in enumerate(rows,1):
            mission.set_inputs(native,[0]*749+[int(c) for c in controls])
            native.call(0x1dc6)
            bounds = [native.i16(off) for off in (0x22ae,0x22b0,0x22b2,0x22b4,0x22b6,0x22b8)]
            if bounds != [-175,174,-320,319,320,175]:
                raise AssertionError(f'{scenario} tick {tick}: unexpected original viewport {bounds}')
            expected_queue = queue_check.native_queue(native)
            actual_queue = list(map(int,queue_words.split()))
            if expected_queue != actual_queue:
                raise AssertionError(f'{scenario} tick {tick}: DOS and Rust queues differ')
            expected_projectiles = decode_queue(expected_queue)
            actual_projectiles = decode_raster(list(map(int,raster_words.split())))
            if first_ring is None and any(record[0] == 1 for record,_ in actual_projectiles):
                first_ring = tick
            if expected_projectiles != [record for record,_ in actual_projectiles]:
                raise AssertionError(f'{scenario} tick {tick}: raster is not in queue order')
            for (kind,color,x,y,outer,inner),actual in actual_projectiles:
                key = (kind,color,x,y,outer,inner)
                if key not in cache:
                    cache[key] = raster.native((kind,x,y,outer,inner),color=color)
                if cache[key] != actual:
                    raise AssertionError(f'{scenario} tick {tick}, {key}: DOS={cache[key][:12]} Rust={actual[:12]}')
                totals['primitives'] += 1
                totals['visible'] += bool(actual)
                totals['scanlines'] += len(actual)
                totals['shots' if kind == 0 else 'rings'] += 1
            if tick in sample_ticks or tick == first_ring:
                # Explosion directions are loaded only from a local original.
                # Keep impact rings and white gun shots so this fixture also
                # runs when those optional original assets are unavailable.
                retained_projectiles = [(record,spans) for record,spans in actual_projectiles
                                        if record[0] == 1 or record[1] == 15]
                words = [len(retained_projectiles)]
                for record,_ in retained_projectiles:
                    kind,color,x,y,outer,inner = record
                    spans = cache[record]
                    words.extend([kind,color,x,y,outer,inner,len(spans)])
                    words.extend(n for span in spans for n in span)
                fixture.append(f'{scenario} {tick}\t'+' '.join(map(str,words)))
        if not rows or not totals['primitives']:
            raise AssertionError(f'no projectile observations in {scenario}')
        results[scenario] = totals
        print(f'{scenario}: {totals["frames"]} frames, {totals["primitives"]} projectile primitives matched',flush=True)
    if results['complete']['frames'] != 648 or not any(v['rings'] for v in results.values()):
        raise AssertionError('controlled victory or impact rings were not observed')
    report = {'source_sha256':hashlib.sha256(fp.default_image().read_bytes()).hexdigest(),
              'scenarios':results,'unique_primitive_inputs':len(cache),'mismatches':0,
              'scope':'Actual original main-loop primitive queues compared with Rust for every frame; each projectile is rasterized by original 139e/1496 with hardware writes intercepted and compared to client scanlines. Manually initialized stage, controlled inputs, no startup, physical VGA or GPU replay.'}
    out = ROOT/'out/verification/mission-trace/mission-projectile-raster-report.json'
    out.write_text(json.dumps(report,indent=2)+'\n')
    retained = ROOT/'crates/netwars-client/tests/fixtures/dos-mission-projectile-raster-v206.txt'
    retained.write_text('# Controlled DOS mission gun shots and impact rings; no original asset geometry\n'+'\n'.join(fixture)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
