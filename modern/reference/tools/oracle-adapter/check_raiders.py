#!/usr/bin/env python3
"""Compare DOS type-1/4 NPC decisions and linked-object effects with Rust."""
import hashlib
import importlib.util
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("enemies", ROOT / "tools/oracle-adapter/check_spatial_enemies.py")
assert spec and spec.loader
en = importlib.util.module_from_spec(spec)
spec.loader.exec_module(en)
fp = en.fp
fp.SS_SEG = fp.DS_SEG
NPC, LINKED, MISSILE, BULLET = 0xC388, 0xCCF2, 0xC752, 0xC912
PROBE = ROOT / "target/debug/examples/probe"


def native(probe, w):
    if len(w) != 49:
        raise ValueError("raider expects 49 words")
    en.init(probe)
    en.put_entity(probe, NPC, w[:22])
    probe.write(NPC + 0x58, struct.pack("<H", 0x5854 if w[19] == 1 else 0x6646))
    probe.write(NPC + 0x6E, struct.pack("<H", LINKED))
    en.put_entity(probe, LINKED, w[25:47])
    probe.write(LINKED + 0x58, struct.pack("<H", 0x86D0))
    probe.put_i16(0xC708, 6)
    probe.put_i16(0xBFB6, 1)
    probe.put_v64(0x22D2, w[22:25])
    if not w[47]:
        for i in range(4):
            probe.put_i16(MISSILE + i * 0x70, 1)
    if not w[48]:
        for i in range(8):
            probe.put_i16(BULLET + i * 0x44, 1)
    probe.call(0x64FA)
    after_linked = en.get_entity(probe, LINKED)
    owner_ptr = struct.unpack("<H", probe.read(LINKED + 0x6E, 2))[0]
    claimed = int(w[45] == 0 and after_linked[20] == 1 and owner_ptr == NPC)
    removed = int(probe.i16(0xC708) == 5)
    launched = int(bool(w[47]) and probe.i16(MISSILE) > 0)
    fired = int(bool(w[48]) and probe.i16(BULLET) == 24)
    shot = [0] * 15
    if fired:
        shot = probe.v64(BULLET + 2) + probe.v16(BULLET + 0x32) + probe.v16(BULLET + 0x38) + probe.v16(BULLET + 0x3E)
        probe.call(0x9021, [BULLET + 0x32, 0x22EA, 12])
        shot += probe.v64(0x22EA)
    return en.get_entity(probe, NPC) + after_linked + [claimed, removed, launched, fired] + shot


def main():
    probe = fp.Probe(fp.default_image())
    records, mismatches = [], []

    def check(values, label):
        request = "raider " + " ".join(map(str, values))
        try:
            expected = native(probe, values)
        except Exception as error:
            raise RuntimeError(f"native failure in {label}: {request}") from error
        run = subprocess.run([str(PROBE)], input=request + "\n", text=True, capture_output=True, check=True)
        actual = list(map(int, run.stdout.split()))
        if actual != expected:
            mismatches.append({"label": label, "request": request, "dos": expected, "rust": actual})
        else:
            records.append((request, expected))
        return expected

    for kind in (1, 4):
        for phase in (-1, 0, 1, 2, 3, 4):
            for scale in (-1, 0, 1, 2, 3, 4, 5, 63, 64):
                for target_phase in (-1, 0, 1, 2):
                    for available, bullet_available in ((0, 0), (0, 1), (1, 0), (1, 1)):
                        body = en.seed_entity(pos=(0, 0, 4500 * 65536), active=kind, phase=phase,
                                              speed=700, turn=24 if kind == 1 else 32,
                                              limit=1000 if kind == 1 else 900, accel=0, scale=scale)
                        linked = en.seed_entity(pos=(0, 0, 4500 * 65536), active=1, phase=target_phase,
                                                speed=0, turn=128, limit=0, accel=0, scale=0)
                        check(body + [0, 0, 0] + linked + [available, bullet_available],
                              f"branch-{kind}-{phase}-{scale}-{target_phase}-{available}-{bullet_available}")
    for kind, phase in ((1, 1), (4, 2)):
        for active in (0, 1):
            for target_phase in (-1, 0, 1, 2, 3):
                body = en.seed_entity(active=kind, phase=phase, speed=700, turn=24 if kind == 1 else 32,
                                      limit=1000 if kind == 1 else 900, accel=0, scale=0)
                linked = en.seed_entity(active=active, phase=target_phase, turn=128, speed=0, limit=0, accel=0)
                check(body + [0, 0, 0] + linked + [1, 1], f"eligibility-{kind}-{active}-{target_phase}")
    for kind in (1, 4):
        for phase in (0, 1, 2, 3, 4):
            for direction in ((0, 0, 0), (3000*65536, 0, 0), (0, -3000*65536, 0), (0, 0, 8000*65536)):
                state = en.seed_entity(pos=(0, 0, 4500*65536), active=kind, phase=phase,
                                       speed=700, turn=24 if kind == 1 else 32,
                                       limit=1000 if kind == 1 else 900, accel=0, scale=2)
                linked = en.seed_entity(pos=direction, active=1, phase=0, speed=0, turn=128, limit=0, accel=0, scale=0)
                for step in range(12):
                    out = check(state + [0, 0, 0] + linked + [int(step % 3 != 0), int(step % 4 != 0)],
                                f"trace-{kind}-{phase}-{direction}-{step}")
                    state, linked = out[:22], out[22:44]
    result = {"source_sha256": fp.SHA256, "unicorn": "2.1.4", "vectors": len(records) + len(mismatches),
              "mismatches": len(mismatches), "examples": mismatches[:12],
              "scope": "Original 64fa, one type-1/4 NPC and one linked object; fresh BSS, sound off, zero observer basis, b20e=1; not complete game."}
    out = ROOT / "out/verification/spatial-raiders/oracle-report.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    if not mismatches:
        fixture = ROOT / "crates/netwars-spatial/tests/fixtures/dos-raiders-v206.txt"
        picked = [records[i] for i in range(0, len(records), max(1, len(records) // 96))][:96]
        fixture.write_text("\n".join(["# Isolated DOS type-1/4 64fa observations.",
                                    f"# source_sha256={fp.SHA256}; vectors={result['vectors']}",
                                    "# request TAB exact original response."] +
                                   [f"{line}\t{' '.join(map(str, response))}" for line, response in picked]) + "\n")
        result["fixture_sha256"] = hashlib.sha256(fixture.read_bytes()).hexdigest()
    out.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, separators=(",", ":")))
    if mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
