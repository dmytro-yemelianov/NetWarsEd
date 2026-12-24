#!/usr/bin/env python3
"""Observe original six-object initialization and one idle update in Unicorn.

This is an isolated evidence probe, not a full-game emulator. The retained DOS
artifact and the pinned Unicorn environment are intentionally not distributed.
"""
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location(
    "enemies", ROOT / "tools/oracle-adapter/check_spatial_enemies.py"
)
assert spec and spec.loader
enemies = importlib.util.module_from_spec(spec)
spec.loader.exec_module(enemies)
fp = enemies.fp
fp.SS_SEG = fp.DS_SEG
BASE, STRIDE = 0xCCF2, 0x70


def snapshot(probe):
    rows = []
    for index in range(6):
        base = BASE + STRIDE * index
        rows.append({
            "index": index,
            "entity": enemies.get_entity(probe, base),
            "home": probe.v64(base + 0x1A),
            "model_ptr": int.from_bytes(probe.read(base + 0x58, 2), "little"),
            "linked_ptr": int.from_bytes(probe.read(base + 0x6E, 2), "little"),
        })
    return {"remaining": probe.i16(0xC708), "objects": rows}


def main():
    probe = fp.Probe(fp.default_image())
    enemies.init(probe)
    probe.put_i16(0xBABC, 12)
    probe.call(0x7718)
    probe.call(0x773E)
    initialized = snapshot(probe)
    probe.call(0x786E)
    updated = snapshot(probe)
    assert initialized["remaining"] == updated["remaining"] == 6
    for before, after in zip(initialized["objects"], updated["objects"]):
        assert before["entity"][19:22] == [1, 0, 0]
        assert before["model_ptr"] == 0x86D0
        assert before["home"] == before["entity"][:3]
        assert after["entity"][12:15] == [32, 32, 0]
        assert after["entity"][15] == 0
    report = {
        "source_sha256": fp.SHA256,
        "operations": ["0x17718", "0x1773e", "0x1786e"],
        "scope": "Six-object initialization and one idle update; SS=DS, cleared BSS, sound disabled, zero observer basis, body-ram disabled. Isolated routines, not a full DOS game.",
        "initialized": initialized,
        "after_one_update": updated,
    }
    out = ROOT / "out/verification/spatial-linked-objects/initialization.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(f"Six initialized objects and idle update observed: {out}")


if __name__ == "__main__":
    main()
