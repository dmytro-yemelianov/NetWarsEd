#!/usr/bin/env python3
"""Compare HUD/radar primitives and direct raster calls over real mission frames."""
import hashlib
import importlib.util
import json
import os
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_ESP, UC_X86_REG_SS

ROOT = Path(__file__).resolve().parents[2]


def module(name, file):
    spec = importlib.util.spec_from_file_location(name, ROOT / 'tools/oracle-adapter' / file)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


queue = module('mission_queue', 'check_mission_queue.py')
line_raster = module('line_raster', 'check_line_raster.py')
marker_raster = module('marker_raster', 'check_distant_marker.py')
mission, fp = queue.mission, queue.fp


def decode(words, width):
    if len(words) != 1 + words[0] * width:
        raise AssertionError('invalid HUD trace')
    return [tuple(words[i:i + width]) for i in range(1, len(words), width)]


def main():
    env = dict(os.environ, NETWARS_CLASSIC_ASSETS=str(fp.default_image()))
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    lines, markers, results = {}, {}, {}
    for scenario, steps in (('duel', 256), ('maneuver', 512), ('complete', 2000)):
        p = mission.make_probe(scenario, render_queue=True)
        original = image[header + 0x250f:header + 0x2cc6]
        loaded = bytearray(p.initial_image[0x250f:0x2cc6])
        loaded[0x2537 - 0x250f] = original[0x2537 - 0x250f]
        if original != loaded or image[header + 0x2cc6:header + 0x302a] != p.initial_image[0x2cc6:0x302a]:
            raise RuntimeError('unexpected HUD relocation')
        for routine in (0x250f, 0x2cc6):
            p.uc.mem_write(fp.BASE + routine, p.initial_image[routine:routine + 1])
        p.uc.mem_write(fp.BASE + 0x2537, original[0x2537 - 0x250f:0x2538 - 0x250f])
        for routine in (0x8a45, 0x6a2a):
            p.uc.mem_write(fp.BASE + routine, b'\xc3')
        for off, value in ((0x2aa6, 4), (0x2aaa, 10), (0x2aa8, 12), (0x22aa, 0)):
            p.put_i16(off, value)
        p.radar, p.instruments, p.radar_events, p.instrument_events = False, False, [], []

        def hook(uc, address, _size, _data):
            if address == fp.BASE + 0x2cc6:
                p.radar = True
            elif address == fp.BASE + 0x250f:
                p.radar = False
            elif address == fp.BASE + 0x2793:
                p.instruments = True
            elif address in (fp.BASE + 0x8a45, fp.BASE + 0x8766):
                sp = uc.reg_read(UC_X86_REG_ESP) & 0xffff
                ss = uc.reg_read(UC_X86_REG_SS) & 0xffff
                count = 5 if address == fp.BASE + 0x8a45 else 3
                args = struct.unpack('<' + 'h' * count, bytes(uc.mem_read((ss << 4) + sp + 2, count * 2)))
                if p.radar:
                    p.radar_events.append((0, *args) if count == 5 else (1, args[0], args[1], 0, 0, args[2]))
                elif p.instruments and count == 5:
                    p.instrument_events.append(args)
        p.uc.hook_add(UC_HOOK_CODE, hook)
        def trace(example):
            run = subprocess.run([str(ROOT / 'target/debug/examples' / example), str(steps), scenario],
                                 env=env, text=True, capture_output=True, check=True)
            return [row.split('\t') for row in run.stdout.splitlines()]
        radar_rows = trace('mission_radar_trace')
        instrument_rows = trace('mission_instrument_trace')
        if len(radar_rows) != len(instrument_rows):
            raise AssertionError('HUD trace lengths differ')
        observed_lines, observed_markers = [], []
        for tick, (radar_row, instrument_row) in enumerate(zip(radar_rows, instrument_rows), 1):
            controls, zoom, radar = radar_row
            instrument_controls, instrument = instrument_row
            if controls != instrument_controls:
                raise AssertionError('HUD control traces differ')
            mission.set_inputs(p, [0] * 749 + [int(c) for c in controls])
            p.put_i16(0x2acc, int(zoom))
            p.radar, p.instruments, p.radar_events, p.instrument_events = False, False, [], []
            p.call(0x1dc6)
            expected_radar = decode(list(map(int, radar.split())), 6)
            expected_instruments = decode(list(map(int, instrument.split())), 5)
            if p.radar_events != expected_radar or p.instrument_events != expected_instruments:
                raise AssertionError(f'{scenario} tick {tick}: DOS and Rust HUD calls differ')
            for kind, x1, y1, x2, y2, _color in expected_radar:
                if kind == 0:
                    observed_lines.append((x1, y1, x2, y2))
                else:
                    observed_markers.append((x1, y1))
            observed_lines.extend(line[:4] for line in expected_instruments)
        unique = list(dict.fromkeys(line for line in observed_lines if line not in lines))
        payload = ''.join(' '.join(map(str, line)) + '\n' for line in unique)
        run = subprocess.run([str(ROOT / 'target/debug/examples/line_pixels_probe'), 'direct'],
                             input=payload, text=True, capture_output=True, check=True)
        outputs = [list(map(int, row.split())) for row in run.stdout.splitlines()]
        if len(outputs) != len(unique):
            raise AssertionError('Rust direct-line probe omitted results')
        for line, raw in zip(unique, outputs):
            actual = [tuple(raw[i:i + 2]) for i in range(1, len(raw), 2)]
            if len(raw) != 1 + 2 * raw[0] or actual != line_raster.native_direct(line, 12):
                raise AssertionError(f'{scenario}: direct DOS HUD pixels differ from Rust')
            lines[line] = len(actual)
        unique_markers = list(dict.fromkeys(point for point in observed_markers if point not in markers))
        payload = ''.join(f'{x} {y}\n' for x, y in unique_markers)
        run = subprocess.run([str(ROOT / 'target/debug/examples/distant_marker_probe')],
                             input=payload, text=True, capture_output=True, check=True)
        outputs = [list(map(int, row.split())) for row in run.stdout.splitlines()]
        if len(outputs) != len(unique_markers):
            raise AssertionError('Rust marker probe omitted results')
        for point, raw in zip(unique_markers, outputs):
            expected = marker_raster.native(*point)
            actual = [tuple(raw[i:i + 2]) for i in range(1, len(raw), 2)]
            if len(raw) != 1 + 2 * raw[0] or actual != expected:
                raise AssertionError(f'{scenario}: DOS radar marker differs from Rust')
            markers[point] = len(actual)
        results[scenario] = {'frames': len(radar_rows), 'lines': len(observed_lines),
                             'line_pixels': sum(lines[line] for line in observed_lines),
                             'markers': len(observed_markers),
                             'marker_pixels': sum(markers[point] for point in observed_markers)}
        print(f'{scenario}: {len(radar_rows)} frames, {len(observed_lines)} HUD lines and {len(observed_markers)} markers matched', flush=True)
    if results['complete']['frames'] != 648:
        raise AssertionError('controlled victory not observed')
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'scenarios': results,
              'unique_lines': len(lines), 'unique_markers': len(markers), 'mismatches': 0,
              'scope': 'Controlled DOS and Rust radar/instrument calls compared each frame, native direct 8a45 line pixels and 8766 marker masks compared on each unique input. Glyphs, text, startup, physical VGA and full GPU frames excluded.'}
    output = ROOT / 'out/verification/mission-trace/mission-hud-raster-report.json'
    output.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
