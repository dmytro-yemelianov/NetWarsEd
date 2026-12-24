#!/usr/bin/env python3
"""Isolated original DOS launch and missile-update numeric oracle.

JSONL observes 0x15fe9 launch; the missile wire executes 0x166f0 updates.
It does not launch the complete DOS game.
"""
from __future__ import annotations
import argparse, importlib.util, json, sys, struct
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("flight_probe", HERE / "flight_probe.py")
assert spec and spec.loader
fp = importlib.util.module_from_spec(spec); spec.loader.exec_module(fp)
# 0x7312 passes BP stack locals as near pointers to helpers which dereference
# DS. The original small-model path requires SS == DS for this isolated call.
fp.SS_SEG = fp.DS_SEG

LAUNCH = 0x5FE9
UPDATE = 0x66F0
SLOT, STRIDE, TARGET = 0xCB32, 0x70, 0xC388
GATE, AMMO = 0x2B90, 0x2B8E
POS, FORWARD, RIGHT, UP = 0x22D2, 0x22BA, 0x22C0, 0x22C6


def i16(value, name): return fp.integer(value, 16, name)
def vec16(value, name): return fp.vec(value, 16, name)
def vec64(value, name): return fp.vec(value, 64, name)

def slot_state(p, index):
    base = SLOT + index * STRIDE
    return {"index": index, "active": p.i16(base), "position": p.v64(base + 2),
      "forward": p.v16(base + 0x40), "right": p.v16(base + 0x46), "up": p.v16(base + 0x4c),
      "field_58": p.i16(base + 0x58), "field_5a": p.i16(base + 0x5a),
      "field_5c": p.i16(base + 0x5c), "field_5e": p.i16(base + 0x5e),
      "field_60": p.i16(base + 0x60), "field_62": p.i16(base + 0x62),
      "field_64": p.i16(base + 0x64), "target_ptr": p.i16(base + 0x6e)}

def run(p, item):
    p.reset()
    ship = item.get("ship", {})
    if not isinstance(ship, dict): raise fp.ProbeError("ship must be an object")
    p.put_v64(POS, ship.get("position", [0,0,0]))
    p.put_v16(FORWARD, ship.get("forward", [0,0,16384]))
    p.put_v16(RIGHT, ship.get("right", [16384,0,0]))
    p.put_v16(UP, ship.get("up", [0,16384,0]))
    p.put_i16(GATE, item.get("gate", 1)); p.put_i16(AMMO, item.get("ammo", 16))
    occupied = item.get("occupied", 0)
    if not isinstance(occupied, int) or not 0 <= occupied <= 4: raise fp.ProbeError("occupied must be 0..4")
    p.write(SLOT, b"\0" * (4 * STRIDE))
    for n in range(occupied): p.put_i16(SLOT + n * STRIDE, 1)
    candidates = item.get("candidates", [])
    if not isinstance(candidates, list) or len(candidates) > 8: raise fp.ProbeError("candidates must contain at most eight objects")
    for n, candidate in enumerate(candidates):
        if not isinstance(candidate, dict): raise fp.ProbeError("candidate must be object")
        base = TARGET + n * STRIDE
        p.put_i16(base, candidate.get("active", 1)); p.put_i16(base + 0x5a, candidate.get("status", 0)); p.put_i16(base + 0x6c, candidate.get("kind", 2))
    before = p.i16(AMMO); p.call(LAUNCH)
    slots = [slot_state(p, n) for n in range(4)]
    return {"target_sha256": fp.SHA256, "routine": "0x15fe9", "ammo_before": before,
      "ammo_after": p.i16(AMMO), "launched": any(s["active"] == 1 and n >= occupied for n,s in enumerate(slots)), "slots": slots}

def update(p, values):
    if len(values) != 31: raise fp.ProbeError("missile wire requires 31 numbers")
    m, t, observer = values[:22], values[22:28], values[28:]
    p.reset(); p.put_i16(0x2aca, 0)
    # Observer position is real; zero basis takes the original non-render branch.
    p.put_v64(POS, observer); p.put_v16(FORWARD,[0,0,0]); p.put_v16(RIGHT,[0,0,0]); p.put_v16(UP,[0,0,0])
    p.write(SLOT, b"\0" * STRIDE); p.put_i16(SLOT, m[19]); p.put_v64(SLOT+2,m[0:3])
    p.put_v16(SLOT+0x40,m[3:6]); p.put_v16(SLOT+0x46,m[6:9]); p.put_v16(SLOT+0x4c,m[9:12])
    for off, val in zip((0x52,0x54,0x56,0x5c,0x5e,0x60,0x62,0x00,0x5a,0x32),m[12:]): p.put_i16(SLOT+off,val)
    p.write(SLOT+0x58,struct.pack("<H",0x822a)); p.put_i16(SLOT+0x64,12); p.write(SLOT+0x6e,struct.pack("<H",TARGET))
    p.put_i16(TARGET,t[3]); p.put_v64(TARGET+2,t[:3]); p.put_i16(TARGET+0x5a,t[4]); p.put_i16(TARGET+0x66,t[5]); p.write(TARGET+0x58,struct.pack("<H",0x822a))
    hp_before=p.i16(TARGET+0x66); p.call(UPDATE)
    out=[*p.v64(SLOT+2),*p.v16(SLOT+0x40),*p.v16(SLOT+0x46),*p.v16(SLOT+0x4c),p.i16(SLOT+0x52),p.i16(SLOT+0x54),p.i16(SLOT+0x56),p.i16(SLOT+0x5c),p.i16(SLOT+0x5e),p.i16(SLOT+0x60),p.i16(SLOT+0x62),p.i16(SLOT),p.i16(SLOT+0x5a),p.i16(SLOT+0x32),int(p.i16(TARGET+0x66)!=hp_before),p.i16(TARGET+0x66),p.i16(TARGET+0x5a)]
    return " ".join(map(str,out))

def main():
    parser = argparse.ArgumentParser(); parser.add_argument("--image", type=Path, default=fp.default_image()); args = parser.parse_args()
    p = fp.Probe(args.image)
    for no, line in enumerate(sys.stdin, 1):
        if not line.strip(): continue
        try:
            if line.startswith("missile "): print(update(p,[int(x) for x in line.split()[1:]]))
            else: print(json.dumps(run(p, json.loads(line)), separators=(",",":"), sort_keys=True))
        except Exception as error:
            print(f"missile probe error at line {no}: {error}", file=sys.stderr); return 1
    return 0
if __name__ == "__main__": raise SystemExit(main())
