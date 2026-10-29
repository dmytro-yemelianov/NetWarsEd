# 60 Hz migration status

The default modern mission runs its simulation at 60 updates per second and
interpolates rendering between updates. The `--legacy18` path retains the
original approximately 18.2 Hz simulation for comparison. The separate
`--practice60` mode offers a fixed-target practice scene.

On the development Mac, a real-time release smoke run of this preview
presented 480 frames at about 120 FPS and performed 239 simulation updates;
scene and batching CPU p95 were 0.04 ms and 0.03 ms respectively. This is a
short fixed-target run on one machine, not a full-mission performance result.

One 60 Hz step is exactly `59659/196608` of a DOS BIOS timer interval.
`lean/Time60.lean` defines the arithmetic, rate and countdown reference models
and generates the corresponding Rust implementation. The independent Lean
replay test checks signed integration, keyboard rates and countdowns against
the generated Rust. `clock60` schedules 60 updates per second without float
drift. `motion60` retains fractional position updates. `control60` adapts
the pitch, yaw and throttle ramps. `projectile60` moves a projectile and exposes
the existing collision predicate at each high-frequency step.
`Rotation60.lean` compiles the original typed rotation rules into a separate
primitive; `orientation60` integrates fractional angular changes and
periodically re-orthonormalises the basis to prevent accumulated drift.
`flight60` experimentally combines these parts with the original generated
velocity correction, keyboard-controlled free flight and gun launches. The
gun cadence retains fractional timing, so holding fire does not accumulate a
rounding error over many shots. These components are used by the mission and
practice preview.
`practice60` combines them into a small fixed-target combat model, including
the eight-shot and four-missile limits, guided missiles, hit detection and
target damage. It does not yet provide the complete practice mode.
`enemy60`, `raider60`, `linked60`, `hostile60`, `spawn60` and `combat60`
provide the enemy types, linked objects, time-scaled hostile shots, missiles,
ramming, shields and spawn scheduling in the 60 Hz mission.

The pitch/yaw rate ramp was also compared at corresponding wall times to the
original DOS executable, using four held-and-released directional scenarios:
2,400 axis comparisons, maximum difference 1.959 original rate units, with a
two-unit tolerance. This does not validate orientations, trajectories,
weapon cadence, or a complete mission. The 60 Hz collision check can detect
some targets between original discrete projectile positions, so combat can
legitimately differ from the DOS simulation.

Two five-second standalone free-flight trajectories were compared against the
DOS executable: final position errors were 1.18% for straight flight and
2.43% for a turn; the final heading error for the turn was 0.90 degrees. This
is a limited sample, not a full-flight or gameplay equivalence result.
Two isolated five-second missile trajectories differed in final position by
0.04% and 0.61%; the off-axis heading differed by 0.24 degrees. They use a
static target and do not validate the complete combat loop.
Two isolated fighter trajectories differed in final position by 0.04% and
0.46%, and both produced the same shot count as DOS over five seconds. This
does not establish equivalence for other enemy types or complete combat.

An adaptive test pilot completes the first 60 Hz stage and proceeds to the
second; an unattended player reaches defeat and the postgame screen. These
are behavioral tests, not proof of complete DOS equivalence. In particular,
the original recorded input sequence does not complete the same stage in the
60 Hz model: small trajectory changes can alter targeting. Catch-up is capped
at eight simulation steps per frame; additional overdue steps are dropped.
The frozen classic source remains untouched.

Validation commands:

```sh
CARGO_TARGET_DIR=target/modern cargo run --release --manifest-path modern/Cargo.toml -- --practice60
CARGO_TARGET_DIR=target/modern ./modern/tools/check-time60.sh
CARGO_TARGET_DIR=target/modern cargo test --locked --manifest-path modern/Cargo.toml --test time60
CARGO_TARGET_DIR=target/modern cargo build --locked --manifest-path modern/Cargo.toml --example control60_trace
uv run --with unicorn python modern/tools/check_control60_dos.py
CARGO_TARGET_DIR=target/modern cargo build --locked --manifest-path modern/Cargo.toml --example flight60_trace
uv run --with unicorn python modern/tools/check_flight60_dos.py
CARGO_TARGET_DIR=target/modern cargo build --locked --manifest-path modern/Cargo.toml --example missile60_trace
uv run --with unicorn python modern/tools/check_missile60_dos.py
CARGO_TARGET_DIR=target/modern cargo build --locked --manifest-path modern/Cargo.toml --example enemy60_trace
uv run --with unicorn python modern/tools/check_enemy60_dos.py
```
