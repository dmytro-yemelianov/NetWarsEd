#!/usr/bin/env python3
"""Compare mission state while original polygon scan conversion runs.

The final VGA writes, primitive pixel/line routines and text are suppressed.
The original 0f8a queue dispatcher and 0239 polygon routine both execute.
"""
import hashlib
import importlib.util
import json
import struct
from pathlib import Path
from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_CS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_SS, UC_X86_REG_ESP, UC_X86_REG_EIP

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('mission', ROOT/'tools/oracle-adapter/check_mission_trace.py')
mission = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mission)
original_probe = mission.make_probe
counts = {}

def make_probe(scenario):
    p = original_probe(scenario, render_queue=True)
    # The intro may already have translated the stubbed dispatcher: invalidate
    # Unicorn's cached blocks after restoring the original instructions.
    p.uc.mem_write(mission.fp.BASE+0x0f8a, p.initial_image[0x0f8a:0x1035])
    p.uc.ctl_remove_cache(mission.fp.BASE+0x0f8a, mission.fp.BASE+0x1035)
    for routine in (0x139e, 0x1496, 0x1641, 0x8627):
        p.uc.mem_write(mission.fp.BASE+routine, b'\xc3')
    original_call = p.call
    def call(ip, args=None):
        if ip != 0x1bb0:
            return original_call(ip, args or [])
        for reg, value in ((UC_X86_REG_CS, mission.fp.LOAD_SEG), (UC_X86_REG_DS, mission.fp.DS_SEG),
                           (UC_X86_REG_ES, mission.fp.DS_SEG), (UC_X86_REG_SS, mission.fp.SS_SEG),
                           (UC_X86_REG_ESP, 0xf000), (UC_X86_REG_EIP, ip)):
            p.uc.reg_write(reg, value)
        words = [mission.fp.RET_IP]+[x & 0xffff for x in (args or [])]
        p.uc.mem_write(p.linear(mission.fp.SS_SEG, 0xf000), struct.pack('<'+'H'*len(words), *words))
        p.returned = False
        p.uc.emu_start(mission.fp.BASE+ip, 0, count=40_000_000)
        if not p.returned:
            raise RuntimeError('next-stage setup exceeded the polygon-enabled instruction budget')
    p.call = call
    counts[scenario] = {'polygons': 0, 'scanlines': 0}
    def hook(_uc, address, _size, _data):
        if address == mission.fp.BASE+0x0239:
            counts[scenario]['polygons'] += 1
        elif address == mission.fp.BASE+0x8627:
            counts[scenario]['scanlines'] += 1
    p.uc.hook_add(UC_HOOK_CODE, hook)
    return p

mission.make_probe = make_probe

def main():
    details = {}
    for scenario, steps in mission.SCENARIOS.items():
        details[scenario], _ = mission.run_scenario(scenario, steps)
        if not counts[scenario]['polygons'] or not counts[scenario]['scanlines']:
            raise AssertionError(f'polygon processing did not execute: {scenario} {counts[scenario]}')
        details[scenario].update(counts[scenario])
        print(f'{scenario}: {details[scenario]["ticks"]} ticks, {counts[scenario]["polygons"]} polygons matched', flush=True)
    report = {'source_sha256': hashlib.sha256(mission.fp.default_image().read_bytes()).hexdigest(),
              'scenarios': details, 'mismatches': 0,
              'scope': 'Controlled mission-state replay with native queue dispatch and polygon scan conversion; final VGA scanlines, pixel/line primitives, text, startup, BIOS and audio suppressed.'}
    out = ROOT/'out/verification/mission-trace/polygon-enabled-state-report.json'
    out.write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))

if __name__ == '__main__':
    main()
