#!/usr/bin/env python3
"""Compare standalone 60 Hz fighter trajectories to original DOS."""
from __future__ import annotations

import importlib.util
import json
import math
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "out/verification/modern/enemy60-dos-report.json"


def norm(v: list[int]) -> float:
    return math.sqrt(sum(x * x for x in v))


def main() -> int:
    path = ROOT / "tools/oracle-adapter/check_spatial_enemies.py"
    spec = importlib.util.spec_from_file_location("enemy_probe", path)
    assert spec and spec.loader
    oracle = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(oracle)
    dos = oracle.fp.Probe(oracle.fp.default_image())
    trace = subprocess.run([str(ROOT / "target/modern/debug/examples/enemy60_trace")], check=True,
                           capture_output=True, text=True).stdout
    results = []
    for line in trace.splitlines():
        words = list(map(int, line.split()))
        scenario, tick, current = words[0], words[1], words[2:]
        if tick == 0:
            original = [0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0,
                        0, 0, 0, 700, 24, 700, 0, 2, 0, 0]
            observer = [50_000 * 65_536 if scenario == 1 else 0, 0, 100_000 * 65_536]
            phase = original_tick = native_shots = modern_shots = 0
        modern_shots += current[22]
        phase += 59659
        if phase >= 196608:
            phase -= 196608
            original_tick += 1
            output = list(map(int, oracle.fighter(dos, original + observer + [original_tick, 1]).split()))
            original = output[:22]
            native_shots += output[22]
        if tick == 299:
            error = norm([a - b for a, b in zip(current[:3], original[:3])]) / norm(original[:3])
            a, b = current[3:6], original[3:6]
            cosine = sum(x * y for x, y in zip(a, b)) / (norm(a) * norm(b))
            heading = math.degrees(math.acos(max(-1, min(1, cosine))))
            results.append({"scenario": "straight" if scenario == 0 else "off_axis",
                            "position_error_fraction": error, "heading_error_degrees": heading,
                            "original_shots": native_shots, "modern_shots": modern_shots,
                            "passed": error < 0.20 and heading < 15 and abs(native_shots-modern_shots) <= 1})
    report = {"scope": "two isolated five-second fighter trajectories with fixed player; excludes full combat and other AI types",
              "results": results}
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))
    return int(len(results) != 2 or not all(item["passed"] for item in results))


if __name__ == "__main__":
    raise SystemExit(main())
