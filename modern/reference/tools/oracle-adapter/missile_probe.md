# Isolated DOS missile oracle

The private Unicorn 2.1.4 environment is shared with the flight probe.
`missile_probe.py` verifies the exact MZ identity through `flight_probe.Probe`.
It supports JSONL launch observations and the numeric missile update wire.

JSON input initializes `ship.position` (i64x3), `ship.forward/right/up` (i16x3),
`gate`, `ammo`, `occupied` (0..4), and up to eight `{active,status,kind}` candidate
records. Original near routine `0x5fe9` then allocates/copies/selects a target.
Output retains raw slot values. Field +64 = 12 is explosion particle count,
not a TTL; see the [REA evidence](../../spec/static/missile-rea-2026-10-28.md).

```sh
printf '%s\n' '{"gate":1,"ammo":2,"candidates":[{"active":1,"status":0,"kind":2}]}' | out/verification/flight-oracle/venv/bin/python tools/oracle-adapter/missile_probe.py
```

The `missile` request has 31 signed numeric words:

- Position XYZ; forward XYZ, right XYZ, up XYZ; pitch, roll, yaw; speed, turn
  limit, speed limit, acceleration; active, phase, view scale (22 words).
- Target position XYZ, active, phase, HP (6 words).
- Observer position XYZ (3 words).

The response has the updated 22 missile words, hit flag, target HP and target
phase (25 words). It calls original `0x66f0` including guidance `0x7312`, motion
`0x0dca`, distance preparation `0x082c`, and explosion `0x67f3`.

`SS=DS=0x2122` is required because these C routines pass stack locals as near
pointers to helpers that dereference DS. The common flight probe is unchanged.
Zero observer orientation bypasses graphics while preserving range/physics;
sound is disabled and model exponent is 0. This is synthetic isolation context,
not execution of the full game or a timing measurement.

Use `check_spatial_weapons.py` for the full bounded comparison. It additionally
returns immediately from `0x45c6` (match-score formatting, outside the numerical
weapon contract), checks native update/contact output against generated Rust,
and writes provenance hashes plus counts to
`out/verification/spatial-weapons/oracle-report.json`. Original `0x33db` supplies
the independent gun-contact observations. `--fixture <path>` exports selected
numeric requests/results only when every comparison succeeds.

```sh
cargo build -p netwars-spatial --example probe
out/verification/flight-oracle/venv/bin/python tools/oracle-adapter/check_spatial_weapons.py
```

No reference executable, code bytes or assets are copied into the repository.
Original rendering, match scoring, DOS IRQ/clock and whole-game equivalence are
outside this comparison. The [behavioral contract](../../spec/spatial-weapons.md)
records the reconstruction, retained observations and remaining scope.
