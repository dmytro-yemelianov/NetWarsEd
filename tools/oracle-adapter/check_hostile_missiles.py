#!/usr/bin/env python3
"""Compare original 5efb/6653 hostile missiles with generated Rust."""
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
POOL, SOURCE = 0xC752, 0xC388
PROBE = ROOT / "target/debug/examples/probe"


def restore_epilogue(probe):
    # The derived MZ retains a relocation entry at linear 166ed. Applying it to
    # the unpacked code changes the following POP BP byte 5d to 6d (INSW),
    # breaking this routine's stack. Restore the exact unrelocated MZ byte;
    # REA/Ghidra also identifies it as POP BP. No gameplay instruction is stubbed.
    data = fp.default_image().read_bytes()
    header = struct.unpack_from("<H", data, 8)[0] * 16
    original = data[header + 0x66EE]
    if original != 0x5D or bytes(probe.uc.mem_read(0x166EE, 1)) != b"\x6d":
        raise fp.ProbeError("unexpected 6653 relocation or source code bytes")
    probe.uc.mem_write(0x166EE, bytes([original]))


def missile(probe, w):
    en.init(probe)
    restore_epilogue(probe)
    en.put_entity(probe, POOL, w[:22])
    probe.write(POOL + 0x58, struct.pack("<H", 0x3C70 if w[19] == 1 else 0x4116))
    probe.put_v64(0x22D2, w[22:25])
    probe.put_i16(0x2AF0, w[25])
    probe.call(0x6653)
    hp = probe.i16(0x2AF0)
    return en.get_entity(probe, POOL) + [hp, int(hp != w[25])]


def launch(probe, w):
    en.init(probe)
    en.put_entity(probe, SOURCE, w[22:44])
    en.put_entity(probe, POOL, w[:22])
    if not w[44]:
        for i in range(4):
            probe.put_i16(POOL + i * 0x70, 1)
    probe.call(0x5EFB, [SOURCE])
    launched = int(w[44] != 0)
    return [launched] + (en.get_entity(probe, POOL) if launched else [0] * 22)


def main():
    probe = fp.Probe(fp.default_image())
    records, mismatches = [], []

    def check(kind, values):
        request = kind + " " + " ".join(map(str, values))
        try:
            expected = missile(probe, values) if kind == "hostile_missile" else launch(probe, values)
        except Exception as error:
            raise RuntimeError(f"native failure for {request}") from error
        run = subprocess.run([str(PROBE)], input=request + "\n", text=True, capture_output=True, check=True)
        actual = list(map(int, run.stdout.split()))
        if actual != expected:
            mismatches.append({"request": request, "dos": expected, "rust": actual})
        else:
            records.append((request, expected))
        return expected

    for kind in (1, 2):
        for phase in (-1, 0, 1, 2):
            for player in ((0, 0, 0), (4500 * 65536, 0, 0), (0, 4500 * 65536, 0), (0, 0, -4500 * 65536)):
                for seed in range(12):
                    state = en.seed_entity(pos=(0, 0, 4500 * 65536), active=kind, phase=phase,
                                           speed=1600, turn=8 if kind == 1 else 32,
                                           limit=1600, accel=0 if kind == 1 else 50,
                                           scale=(62, 63, 64, 0)[seed % 4])
                    for step in range(8):
                        out = check("hostile_missile", state + list(player) + [1 if seed % 3 == 0 else 32])
                        state = out[:22]
    for source_kind in (1, 4):
        for i in range(32):
            slot = en.seed_entity(active=0, pitch=i - 16, roll=16 - i, yaw=i % 7)
            source = en.seed_entity(active=source_kind, pos=(i * 65536, -i * 65536, i * 12345))
            for available in (0, 1):
                check("hostile_launch", slot + source + [available])

    report = {"source_sha256": fp.SHA256, "unicorn": "2.1.4", "vectors": len(records) + len(mismatches),
              "mismatches": len(mismatches), "examples": mismatches[:8],
              "scope": "Isolated 5efb/6653, SS=DS, cleared BSS, sound off, zero observer basis; original POP BP at 166ee restored after invalid derived-MZ relocation; not full-game conformance."}
    out = ROOT / "out/verification/spatial-linked-objects/hostile-missiles-report.json"
    if not mismatches:
        fixture = ROOT / "crates/netwars-spatial/tests/fixtures/dos-hostile-missiles-v206.txt"
        picked = [records[i] for i in range(0, len(records), max(1, len(records) // 64))][:64]
        fixture.write_text("\n".join(["# Isolated DOS 5efb/6653 hostile-missile observations.",
                                    f"# source_sha256={fp.SHA256}; vectors={report['vectors']}",
                                    "# request TAB exact DOS response."] +
                                   [f"{line}\t{' '.join(map(str, result))}" for line, result in picked]) + "\n")
        report["fixture_sha256"] = hashlib.sha256(fixture.read_bytes()).hexdigest()
    out.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, separators=(",", ":")))
    if mismatches:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
