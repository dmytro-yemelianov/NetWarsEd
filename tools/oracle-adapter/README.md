# DOSBox-X Oracle Stand

Deterministic emulator harness for executing reference NetWars DOS binaries and capturing canonical ground truth.

## Requirements & Pinned Toolchain

- **DOSBox-X**: `2026.10.01` (Formula bottled stable, macOS Apple Silicon)
  - Verify via `dosbox-x -version`
- **FFmpeg**: `9.0.1` (used for lossless final-frame and sample extraction)
- **Reference Binary**: NetWars v2.06 English (`netwars.exe`), SHA-256:
  `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`

## Configuration Discipline

The emulator configuration is pinned in `dosbox-x.conf`:
- `core = normal`
- `cputype = 486`
- `cycles = fixed 10000` (strictly fixed — never `auto` or `max`)
- `machine = svga_s3`
- `output = surface`
- `nosound = true`
- `synchronize time = false`

A floating cycle count or host time synchronization destroys reproducibility; fixed cycles ensure tick-level deterministic instruction execution.

## Pre-flight Integrity Check

`run_scenario.sh` enforces cryptographic validation of `netwars.exe` against `references/manifest.yaml` before every run:
```bash
EXPECTED_DIGEST="cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
```
An oracle run against an unverified binary is rejected immediately.

## Determinism Gate

Per project specification (P0 Gate), any oracle harness must prove bit-for-bit repeatability across independent runs of the same scenario before any output is used for conformance claims:

```bash
./tools/oracle-adapter/run_scenario.sh scenarios/idle_10s.txt out/run-a
./tools/oracle-adapter/run_scenario.sh scenarios/idle_10s.txt out/run-b
diff -r out/run-a out/run-b
```

Expected result: clean exit with zero diff.
