#!/usr/bin/env python3
"""Compare standalone 60 Hz guided-missile trajectories to original DOS."""
from __future__ import annotations

import importlib.util
import json
import math
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "out/verification/modern/missile60-dos-report.json"


def norm(v: list[int]) -> float:
    return math.sqrt(sum(x * x for x in v))


def main() -> int:
    path = ROOT / "tools/oracle-adapter/missile_probe.py"
    spec = importlib.util.spec_from_file_location("missile_probe", path)
    assert spec and spec.loader
    oracle = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(oracle)
    dos = oracle.fp.Probe(oracle.fp.default_image())
    trace = subprocess.run([str(ROOT / "target/modern/debug/examples/missile60_trace")], check=True,
                           capture_output=True, text=True).stdout
    results = []
    for line in trace.splitlines():
        words = list(map(int, line.split()))
        scenario, tick, current = words[0], words[1], words[2:]
        if tick == 0:
            original = [0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0,
                        0, 0, 0, 1600, 128, 1600, 100, 1, 0, 0]
            target = [50_000 * 65_536 if scenario == 1 else 0, 0, 100_000 * 65_536, 1, 0, 16]
            phase = 0
        phase += 59659
        if phase >= 196608:
            phase -= 196608
            output = list(map(int, oracle.update(dos, original + target + [0, 0, 0]).split()))
            original = output[:22]
            target[5] = output[23]
            target[4] = output[24]
        if tick == 299:
            error = norm([a - b for a, b in zip(current[:3], original[:3])]) / norm(original[:3])
            a, b = current[3:6], original[3:6]
            cosine = sum(x * y for x, y in zip(a, b)) / (norm(a) * norm(b))
            heading = math.degrees(math.acos(max(-1, min(1, cosine))))
            results.append({"scenario": "straight" if scenario == 0 else "off_axis",
                            "position_error_fraction": error, "heading_error_degrees": heading,
                            "passed": error < 0.15 and heading < 10})
    report = {"scope": "two isolated five-second guided missile trajectories; static target, zero roll, no complete combat",
              "results": results}
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))
    return int(len(results) != 2 or not all(item["passed"] for item in results))


if __name__ == "__main__":
    raise SystemExit(main())
