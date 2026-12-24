# Spatial flight reconstruction v0

This is an executable reconstruction of the **normal keyboard flight controller**,
not a completed NetWars port. The Lean interpreter and Rust backend consume the
same typed IR (`Spatial.lean`). The default client uses this generated core.
The previous planar combat/replay system stays separate and unchanged.

## Evidence and contract

Reference: DOS NetWars v2.06, original EXE SHA-256
`cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`.
Analysis image and coordinate convention are recorded in the
[REA audit](static/rea-2026-10-28.md). The implementation is original code written
from the following behavioral/numeric specification; no GL code or assets are used.

- A flight state contains three signed 64-bit position components, three signed
  64-bit velocity components, and three signed 16-bit orientation vectors. Start
  forward is `(0,0,16384)`, right `(16384,0,0)`, up `(0,16384,0)`.
- Held Up/Down and Left/Right control pitch/yaw rates. Each rate ramps by 2 per
  update toward ±24, relaxes by 2 when released, and resets its sign before
  reversing. Down/Right win simultaneous opposing input. Up is negative pitch
  (nose down), matching the inspected flight controls. There is no user roll key.
- Pitch changes forward toward up, then rebuilds up. Yaw changes forward toward
  right, then rebuilds right. The 2048-entry Q2.14 trigonometric table is generated
  mathematically; [all sine/cosine values match the reference](static/spatial-table-reconstruction.md).
- Rotation products retain bits 14..29; correction is the signed 16-bit value
  `(sum(component²) >> 15) - 8192`. Positive components subtract this correction,
  negative ones add it, zero stays zero.
- The cross product subtracts product low/high words **without propagating low
  borrow**. This is deliberate fidelity to the observed `SUB AX; SUB DX`
  sequence, rather than an ordinary mathematically exact cross product.
- Shift increments signed 32-bit throttle by 8 below 144; Ctrl decrements it by
  8 above -112. When both are held, acceleration executes first.
- Velocity word 1 (bits 16..31 interpreted signed) is projected onto the three
  orientation vectors before any velocity correction. Lateral/up projections
  are corrected toward zero; forward projection toward throttle's low word.
  For nonzero error `e`, exponent magnitude is `1 + count(abs(e)>2,4,8,16)`.
  Add the corresponding basis times `2^magnitude`, in the error direction.
  Sign reversal wraps at 16 bits, the shift at 32 bits, then sign-extends to 64.
- Position integrates velocity with three independent wrapping 64-bit additions.
  There is no prototype speed cap, coordinate saturation, flat plane or torus.
- Held fire: gate 0 requests a shot and becomes 2; otherwise it decrements.
  Released normalized fire resets the gate. A shot captures the rotated basis,
  position plus up scaled by `2^8`, and velocity plus forward scaled by `2^12`,
  **before** velocity correction and player position integration.

Static anchors: controller `0x11f3e` / evidence
`ev_a273f547d9b25ad0686a2a889f86059730b2297c296e4e2382b64f95f7a6865a`;
rotation assembly `0x18d92` /
`ev_bac744832497a7b600e7b26508950715e707890cf2112823ae283021fed9c536`;
dot assembly `0x18e8a` /
`ev_ef6060c32b1b62e752fd899b6dac2dcabffc11f991bea401eb5183d0fe45e5d7`;
cross assembly `0x18eca` /
`ev_e25309cab1dec3bf4bbc5b7cef4a3ce41880d9f644524af50c03aaebfc93cd26`;
scale assembly `0x19021` /
`ev_12d95ea3350036e85ad2887ff0a43c1fbec8b45abdbf315dceade9b784a7ebc2`.
These are static observations, not whole-game runtime traces.

## Preview and unresolved scope

The host uses the standard PC BIOS tick period, approximately **18.2 updates/s**
at most, and displays raw coordinates divided by 65536. The [timer evidence](static/timer-rea-2026-10-28.md)
and physical world units have not been validated against a full running DOS game. The preview landmarks are a generated lattice at
multiple heights, not a recovered DOS map. They have no collision.

The host displays eight local projectile slots with a 24-update counter (numeric
facts observed in the DOS routines). Movement uses the generated 64-bit integrator.
[Spatial weapons](spatial-weapons.md) now add missile guidance/damage and normal
gun contact/damage. [Spatial enemies](spatial-enemies.md) add the DOS type-2
pursuit/evasion state machine, hostile shots and player shield damage. The four-type
preview has one of each type, including [type-3 guards](spatial-guards.md)
and [types 1/4](spatial-raiders.md), plus six linked objects;
`--flight-practice` keeps eight stationary training targets. Mission spawning, full multi-mode projectile
behavior, cloak and environment collisions remain to be ported. First-stage
[pickups and boost](static/pickups-rea-2026-10-28.md) are implemented with bounded checks.
[Model-0 body collisions](spatial-collisions.md) now add mutual ram damage,
directional knockback, cooldown and forced decaying pitch/roll in normal keyboard
mode. The separate normal-only flight entry point and its existing wire stay
available; the client uses the extended `step_pilot` entry point.
The GUI radar displays genuine ship-local height stems but its layout/zoom are
presentation choices, not a pixel reconstruction of the original radar.

Input represents normalized held keys. The DOS IRQ table's press/release latch,
mouse mode and between-update transitions are outside this input contract. The
isolated CPU oracle sets the same normalized key bytes. It executes the original
controller and bullet-spawn routines with sound disabled and fresh empty local
projectile slots for each vector. All 19 state words, the fire flag and six shot
position/velocity words matched Rust in 2,135 checked vectors (128 flag combinations,
2,000 continuous state-fed updates and seven additional extreme states). This is
an isolated routine comparison, not execution of the complete game. Another 25
selected numeric observations, including 64-bit position overflow, are retained
in `crates/netwars-spatial/tests/fixtures/dos-flight-v206.txt` and checked without
requiring the original artifact. Lean/Rust differential execution additionally
checks 14,176 complete states and shots in debug and release. No complete-game
equivalence or compiler-correctness proof is claimed. There is no 3D persistence/network format yet; old recording options
continue to use the planar viewer, with their existing checks and identity.

## Reproduction

```sh
./tools/ir/generate.sh --check
cargo test -p netwars-spatial
cargo test -p netwars-spatial --test differential -- --ignored --nocapture
cargo run -p netwars-client --features gui -- --flight
cargo run -p netwars-client --features gui -- --flight-demo
```

The optional [isolated CPU probe](../tools/oracle-adapter/flight_probe.md) requires
the exact local reference artifact and a private pinned Unicorn environment.
Normal builds, generation and Lean/Rust comparisons need no reference binaries.
