#!/usr/bin/env python3
"""Compare elapsed-time controller rates against the actual DOS executable.

The 60 Hz controller is still a standalone component; this does not exercise
the game loop or establish equivalence of flight trajectories.
"""
from __future__ import annotations

import importlib.util
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / "target/modern/debug/examples/control60_trace"
REPORT = ROOT / "out/verification/modern/control60-dos-report.json"
UNIT = 65536
NUMERATOR = 59659
DENOMINATOR = 196608


def main() -> int:
    path = ROOT / "tools/oracle-adapter/flight_probe.py"
    spec = importlib.util.spec_from_file_location("flight_probe", path)
    assert spec and spec.loader
    oracle = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(oracle)
    dos = oracle.Probe(oracle.default_image())
    trace = subprocess.run([str(TARGET)], check=True, text=True, capture_output=True).stdout
    mismatch = []
    comparisons = 0
    max_error = 0
    original = []
    phase = 0
    for line in trace.splitlines():
        scenario, tick, pitch, yaw = map(int, line.split())
        if tick == 0:
            original = [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0]
            phase = 0
        held = tick < 180
        flags = [int(held and scenario & 1 != 0), int(held and scenario & 1 == 0),
                 int(held and scenario & 2 != 0), int(held and scenario & 2 == 0), 0, 0, 0]
        phase += NUMERATOR
        if phase >= DENOMINATOR:
            phase -= DENOMINATOR
            request = "flight " + " ".join(map(str, original + flags))
            original = list(map(int, oracle.flight_words(oracle.default_image(), request.split(), dos).split()))[:19]
        errors = [abs(pitch - original[15] * UNIT), abs(yaw - original[16] * UNIT)]
        max_error = max(max_error, *errors)
        comparisons += 2
        if max(errors) > 2 * UNIT:
            mismatch.append({"scenario": scenario, "tick": tick, "errors_q16": errors})
    report = {"comparisons": comparisons, "mismatches": len(mismatch),
              "max_error_original_units": max_error / UNIT,
              "tolerance_original_units": 2,
              "scope": "standalone pitch/yaw rate, held then released; flight and gameplay not compared",
              "examples": mismatch[:10]}
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, ensure_ascii=False))
    return int(bool(mismatch))


if __name__ == "__main__":
    raise SystemExit(main())
