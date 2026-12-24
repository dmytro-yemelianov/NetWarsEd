#!/usr/bin/env python3
"""Execute the original DOS mouse callback and compare its y transformation."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_AX, UC_X86_REG_CX, UC_X86_REG_DX

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fp', ROOT / 'tools/oracle-adapter/flight_probe.py')
fp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fp)
fp.SS_SEG = fp.DS_SEG


def main():
    image = fp.default_image().read_bytes()
    header = struct.unpack_from('<H', image, 8)[0] * 16
    p = fp.Probe(fp.default_image())
    original = image[header + 0x93a9:header + 0x9404]
    loaded = p.initial_image[0x93a9:0x9404]
    # This synthesized MZ omits the callback's DS relocation. Verify the raw
    # immediate before applying the same load-segment adjustment as DOS.
    if original != loaded or p.initial_image[0x93ac:0x93ae] != struct.pack('<H', fp.DS_SEG - fp.LOAD_SEG):
        raise RuntimeError('unexpected relocation in callback')
    p.uc.mem_write(fp.BASE + 0x93ac, struct.pack('<H', fp.DS_SEG))
    p.uc.ctl_remove_cache(fp.BASE + 0x93a9, fp.BASE + 0x9404)

    def hook(uc, address, _size, _data):
        if address == fp.BASE + 0x9402:
            p.returned = True
            uc.emu_stop()
    p.uc.hook_add(UC_HOOK_CODE, hook)
    cases = [(y, reversed_, menu) for y in list(range(351)) + [-32768, -1, 351, 32767]
             for reversed_ in (0, 1) for menu in (0, 1)]
    payload = ''.join(f'mouse_callback_y {y} {reversed_} {menu}\n' for y, reversed_, menu in cases)
    commands = [[str(ROOT / 'target/debug/examples/probe')],
                [str(ROOT / 'lean/.lake/build/bin/netwars_ir'), 'replay']]
    outputs = [subprocess.run(command, input=payload, capture_output=True, text=True, check=True).stdout.splitlines()
               for command in commands]
    if any(len(output) != len(cases) for output in outputs):
        raise AssertionError('probe omitted responses')
    fixture = []
    for i, ((y, reversed_, menu), rust, lean) in enumerate(zip(cases, *outputs)):
        p.put_i16(0x3bd9, reversed_)
        p.put_i16(0x3bcb, menu)
        p.put_i16(0x3328, 1)  # suppress cursor graphics, execute the real callback logic
        p.uc.reg_write(UC_X86_REG_AX, 0)
        p.uc.reg_write(UC_X86_REG_CX, 313)
        p.uc.reg_write(UC_X86_REG_DX, y & 0xffff)
        p.call(0x93a9)
        if p.i16(0x3bcd) != 313:
            raise AssertionError('callback did not preserve x coordinate')
        expected = p.i16(0x3bcf)
        if int(rust) != expected or int(lean) != expected:
            raise AssertionError(f'callback {(y, reversed_, menu)}: DOS {expected}, Rust {rust}, Lean {lean}')
        if i % 31 == 0 or y in (-32768, -1, 351, 32767):
            fixture.append(f'mouse_callback_y {y} {reversed_} {menu}\t{expected}')
    path = ROOT / 'crates/netwars-spatial/tests/fixtures/dos-mouse-callback-v206.txt'
    path.write_text('# DOS mouse callback input TAB y output; no original assets\n' + '\n'.join(fixture) + '\n')
    report = {'source_sha256': hashlib.sha256(image).hexdigest(), 'cases': len(cases),
              'fixture_cases': len(fixture), 'mismatches': 0,
              'scope': 'Original 93a9 callback cursor coordinate transformation, including reverse and menu flag, compared to Lean IR and generated Rust; graphical cursor and button handling suppressed.'}
    out = ROOT / 'out/verification/mouse-pilot/callback-report.json'
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
