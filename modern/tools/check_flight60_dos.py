#!/usr/bin/env python3
"""Check two standalone five-second 60 Hz trajectories against DOS code."""
from __future__ import annotations

import importlib.util
import json
import math
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REPORT = ROOT / "out/verification/modern/flight60-dos-report.json"


def norm(v: list[int]) -> float:
    return math.sqrt(sum(x * x for x in v))


def main() -> int:
    spec = importlib.util.spec_from_file_location("flight_probe", ROOT / "tools/oracle-adapter/flight_probe.py")
    assert spec and spec.loader
    oracle = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(oracle)
    dos = oracle.Probe(oracle.default_image())
    trace = subprocess.run([str(ROOT / "target/modern/debug/examples/flight60_trace")], check=True,
                           capture_output=True, text=True).stdout
    results = []
    for line in trace.splitlines():
        words = list(map(int, line.split()))
        scenario, tick, current = words[0], words[1], words[2:]
        if tick == 0:
            original = [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0]
            phase = 0
        flags = [int(scenario == 1 and 120 <= tick < 160), 0, 0,
                 int(scenario == 1 and 60 <= tick < 120), int(tick < 100), 0, 0]
        phase += 59659
        if phase >= 196608:
            phase -= 196608
            request = "flight " + " ".join(map(str, original + flags))
            original = list(map(int, oracle.flight_words(oracle.default_image(), request.split(), dos).split()))[:19]
        if tick == 299:
            relative_position_error = norm([a - b for a, b in zip(current[:3], original[:3])]) / norm(original[:3])
            forward_a, forward_b = current[6:9], original[6:9]
            cosine = sum(a * b for a, b in zip(forward_a, forward_b)) / (norm(forward_a) * norm(forward_b))
            heading_error_degrees = math.degrees(math.acos(max(-1, min(1, cosine))))
            limit = 0.20 if scenario == 0 else 0.30
            results.append({"scenario": "straight" if scenario == 0 else "turn",
                            "position_error_fraction": relative_position_error,
                            "heading_error_degrees": heading_error_degrees,
                            "position_tolerance": limit,
                            "passed": relative_position_error < limit and heading_error_degrees < 10})
    report = {"scope": "two standalone five-second keyboard free-flight trajectories; no combat, boost or mouse",
              "results": results}
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))
    return int(len(results) != 2 or not all(item["passed"] for item in results))


if __name__ == "__main__":
    raise SystemExit(main())
