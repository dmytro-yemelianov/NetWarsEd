#!/usr/bin/env python3
"""Compare isolated original 786e linked-object updates against generated Rust."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("linked_probe", ROOT / "tools/oracle-adapter/probe_linked_objects.py")
assert spec and spec.loader
probe_module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe_module)
en = probe_module.enemies
fp = probe_module.fp
BASE = probe_module.BASE
OWNER = 0xC388
RUST = ROOT / "target/debug/examples/probe"


def native(probe, words):
    w = list(map(int, words))
    if len(w) != 50:
        raise ValueError("linked requires 50 words")
    en.init(probe)
    en.put_entity(probe, BASE, w[:22])
    probe.write(BASE + 0x58, struct.pack("<H", 0x86D0))
    probe.put_v64(BASE + 0x1A, w[22:25])
    probe.write(BASE + 0x6E, struct.pack("<H", OWNER))
    en.put_entity(probe, OWNER, w[25:47])
    probe.put_v64(0x22D2, w[47:50])
    probe.call(0x786E)
    return en.get_entity(probe, BASE)


def main():
    probe = fp.Probe(fp.default_image())
    fixture = ROOT / "crates/netwars-spatial/tests/fixtures/dos-linked-phases-v206.txt"
    report = ROOT / "out/verification/spatial-linked-objects/phases-report.json"
    records = []
    mismatches = []
    base = en.seed_entity(active=1, speed=0, turn=128, limit=0, accel=0, scale=0)
    owner = en.seed_entity(active=2, speed=700, turn=24, limit=700, accel=0, scale=1)
    for phase in (-1, 0, 1, 2, 3, 4):
        for owner_phase in (-1, 0):
            for variant in range(40):
                state = base.copy()
                state[20] = phase
                state[21] = (62, 63, 64, 0)[variant % 4] if phase == -1 else 0
                state[0:3] = [((variant * 223 + axis * 701) % 8001 - 4000) * 65536 for axis in range(3)]
                state[12:15] = [variant - 20, 20 - variant, variant % 9]
                state[15] = (0, 50, 200, 700)[variant % 4]
                target = owner.copy()
                target[20] = owner_phase
                target[0:3] = [((variant * 331 + axis * 347) % 10001 - 5000) * 65536 for axis in range(3)]
                target[15] = (0, 200, 700, -50)[variant % 4]
                home = [0, 1000 * 65536, 0]
                for step in range(2):
                    words = state + home + target + [0, 0, 0]
                    request = "linked " + " ".join(map(str, words))
                    actual = native(probe, words)
                    run = subprocess.run([str(RUST)], input=request + "\n", text=True, capture_output=True, check=True)
                    generated = list(map(int, run.stdout.split()))
                    if actual != generated:
                        mismatches.append({"phase": phase, "owner_phase": owner_phase, "variant": variant,
                                           "step": step, "request": request, "dos": actual, "rust": generated})
                    else:
                        records.append((request, actual))
                    state = actual
    result = {"source_sha256": fp.SHA256, "unicorn": "2.1.4", "vectors": len(records) + len(mismatches),
              "mismatches": len(mismatches), "examples": mismatches[:8],
              "scope": "Isolated 786e; one object, one owner, SS=DS, cleared BSS, sound off, zero observer basis. Not full-game evidence."}
    report.parent.mkdir(parents=True, exist_ok=True)
    if not mismatches:
        picked = [records[i] for i in range(0, len(records), max(1, len(records) // 64))][:64]
        fixture.write_text("\n".join(["# Isolated DOS 786e linked-object observations.", f"# source_sha256={fp.SHA256}; vectors={result['vectors']}", "# request TAB exact original response."] +
                           [f"{request}\t{' '.join(map(str, out))}" for request, out in picked]) + "\n")
        result["fixture_sha256"] = hashlib.sha256(fixture.read_bytes()).hexdigest()
    report.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, separators=(",", ":")))
    if mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
