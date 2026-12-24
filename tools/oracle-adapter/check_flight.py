#!/usr/bin/env python3
"""Independent DOS-MZ-vs-Rust controller and shot-vector comparison."""
from __future__ import annotations
import argparse
import importlib.util
import itertools
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROBE = ROOT / "tools/oracle-adapter/flight_probe.py"
RUST = ROOT / "target/debug/examples/probe"
REPORT = ROOT / "out/verification/flight-oracle/check-flight-report.json"


def load_oracle():
    spec = importlib.util.spec_from_file_location("flight_probe", PROBE)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
    return module


def initial() -> list[int]:
    # pos, vel, forward, right, up, pitch, yaw, throttle, fireGate
    return [0, 0, 0, 0, 0, 0, 0, 0, 16384, 16384, 0, 0, 0, 16384, 0, 0, 0, 0, 0]


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--steps", type=int, default=2000)
    args = parser.parse_args()
    if not RUST.is_file():
        raise SystemExit(f"missing Rust probe: {RUST}; run cargo build -p netwars-spatial --example probe")
    oracle = load_oracle(); mz = oracle.Probe(oracle.default_image())
    total = mismatches = 0; examples = []

    def compare(state: list[int], flags: list[int], label: str) -> list[int]:
        nonlocal total, mismatches
        line = "flight " + " ".join(map(str, state + flags))
        expected = [int(x) for x in oracle.flight_words(oracle.default_image(), line.split(), mz).split()]
        # The current Rust example deliberately buffers stdout, so invoke it per
        # vector; process exit flushes the line without modifying the target.
        run = subprocess.run([str(RUST)], input=line + "\n", text=True, capture_output=True)
        if run.returncode != 0: raise RuntimeError(f"Rust probe failed for {label}: {run.stderr.strip()}")
        actual = [int(x) for x in run.stdout.split()]
        total += 1
        if len(expected) != 26 or len(actual) != 26:
            raise RuntimeError(f"bad wire response for {label}: expected {len(expected)}, actual {len(actual)}")
        if expected != actual:
            mismatches += 1
            if len(examples) < 20: examples.append({"label": label, "input": state + flags, "dos": expected, "rust": actual})
        return expected[:19]

    try:
        for flags in itertools.product((0, 1), repeat=7): compare(initial(), list(flags), "flags")
        state = initial(); seed = 0xC0FFEE
        for step in range(args.steps):
            seed = (seed * 1103515245 + 12345) & 0x7fffffff
            flags = [(seed >> bit) & 1 for bit in range(7)]
            state = compare(state, flags, f"continuous-{step}")
        extremes = [32767, -32768, 16384, -16384, 0, 1, -1]
        for value in extremes:
            state = initial(); state[0:6] = [value] * 6; state[6:15] = [value] * 9; state[15:19] = [value, value, value, value]
            compare(state, [1, 1, 1, 1, 1, 1, 1], f"extreme-{value}")
    finally:
        pass
    report = {"vectors": total, "mismatches_all_26_words": mismatches, "shot_words_compared": True,
              "note": "Original spawn 0x302a runs only with sound path disabled (DS:2aca=0) and fresh empty slots; scope remains normal controller vectors.", "examples": examples}
    REPORT.parent.mkdir(parents=True, exist_ok=True); REPORT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, separators=(",", ":")))
    return 1 if mismatches else 0


if __name__ == "__main__": raise SystemExit(main())
