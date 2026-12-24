# Isolated DOS flight probe

`flight_probe.py` is a JSONL executable oracle for selected routines from the retained derived MZ image. It verifies SHA-256 `eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4` before mapping a relocated image into Unicorn. It never launches DOSBox/the game and contains no copied game source or assets.

## Dependency and use

The private environment `out/verification/flight-oracle/venv` pins `unicorn==2.1.4`.

```bash
out/verification/flight-oracle/venv/bin/python tools/oracle-adapter/flight_probe.py --self-test
printf '%s\n' '{"keys":{"up":true,"shift_left":true}}' | out/verification/flight-oracle/venv/bin/python tools/oracle-adapter/flight_probe.py
```

Each JSON stdin line produces a JSON stdout line. The default operation is `controller`. It accepts i16 triples in `basis.forward`, `basis.right`, `basis.up`; i16 `pitch`/`yaw`; i64 triples in `position`/`velocity`; i32 `throttle`; optional i16 `active`, `normal_keyboard`, `tumble`, `boost`; and 1--128 `ticks`. Defaults are orthogonal 16384-scale basis, zero motion, `active=1`, and other flags zero. `keys` accepts boolean `up`, `down`, `left`, `right`, `shift_left`, `shift_right`, `ctrl`, and `fire`; true writes the original high-bit state.

For the kernel comparison wire, `flight <19 state words> <7 flags>` is also accepted. State order is positionXYZ, velocityXYZ, forwardXYZ, rightXYZ, upXYZ, pitch, yaw, throttle, fireGate. Flag order is pitchUp, pitchDown, yawLeft, yawRight, accelerate, decelerate, fire. The response has 26 words: updated 19-state, fired 0/1, then shot positionXYZ/velocityXYZ. Roll is always zero for this wire. Original spawn `0x302a` is executed only with sound disabled at DS:2aca and fresh empty projectile slots; this verifies normal-controller spawn vectors, not whole-game projectile behavior. A malformed CLI record writes an error to stderr and exits nonzero.

`check_flight.py` drives the built Rust example and this independent MZ oracle across all 128 flag combinations, 2,000 continuous state-fed steps, and extremes. It compares all 26 words and stores a report at `out/verification/flight-oracle/check-flight-report.json`.

Controller output carries post-call basis, angles, position, velocity, throttle, and `fire_trace_before_movement`. At original bullet-spawn entry it records that trace and the constrained original spawn routine runs; cloak/missile behavior and whole-game state remain excluded.

`op:"math"` accepts `rotate` (a/b/angle), `dot` (a/b), `cross` (a/b), and `scale` (a/shift). These call original recovered routines at `0x8d92`, `0x8e8a`, `0x8eca`, and `0x9021`; cross therefore comes from binary execution, not an assumed borrow implementation.

The self-test repeats eight isolated vectors exactly: neutral controller, pitch/yaw, throttle, fire trace, rotate, dot, cross, and scale. It checks harness determinism only, not whole-game fidelity. Invalid widths and over-128 tick counts fail closed.
