# Spatial weapons reconstruction

The default 3D client now supports held LMB/Space gun fire and one RMB/Enter
missile request per press. Frame-rate clicks are queued until a simulation
update. Pause/reset discard pending clicks and block held buttons until release.
Mouse mapping is the user's requested modern input choice, not a DOS binding claim.

## Recovered behavior

Target identity and static Evidence are in the
[missile investigation](static/missile-rea-2026-10-28.md). `Missile.lean` expresses
weapon behavior in the same typed IR as flight; `SpatialRust.lean` emits the
allocation-free, float-free Rust core. `MissileWire.lean` independently interprets
missile, launch, contact and bullet requests.

- Four missile slots; launch requires the existing acquisition gate, nonzero
  ammo and a free slot. Failed requests do not consume ammo. The main loop's
  initial missile ammo is 16.
- Launch selects the first eligible target among eight, copies the ship basis,
  and offsets the current position along up by `2^8`. It occurs before player
  position/velocity integration. Missiles do not inherit ship velocity.
- Missile speed begins at 1600, maximum speed 1600, acceleration 100, turn limit
  128. These are signed 16-bit internal values, not per-second units. Each update
  moves position by signed basis component × speed, sign-extended from 32 bits.
- Guidance normalizes target-relative 64-bit displacement using the actual
  middle-word comparisons and shifts, then projects onto missile right/up/forward.
  Behind-target guidance brakes and pitches toward the target; front guidance
  adjusts pitch/yaw and accelerates when aligned. It preserves the recovered
  truncation, wraparound and cross-product borrow behavior.
- The missile retains its target. Losing a dead/inactive target changes it to
  unguided flight; it does not acquire another target. Unguided missiles clear
  pitch/yaw and retire when their previous observer-distance scale is negative.
- A contact is the recovered quantized range condition (`normalized shift > 5`),
  evaluated before missile motion. It removes 16 target HP, clamps lethal damage
  to zero and marks the target destroyed. The missile enters its explosion phase,
  with counter 2 on the hit update; after counter 64 its slot becomes free.
- **There is no recovered missile TTL of 12.** The launch field containing 12 is
  the explosion particle count. This corrects the first provisional launch-only
  interpretation.
- Gun shots use the original eight-slot, 24-update local pool. The normal weapon
  removes one HP per contact; no double-damage pickup is modeled. A hit occupies
  its projectile slot for the recovered eight-update impact phase. Target order
  is stable and a shot hits only the first eligible target in that scan.
- Gun contact is the inspected oriented box in the **bullet** basis: broad
  signed middle-word displacement bounds ±512; local depth ±512 and right/up
  ±96, inclusive. This port currently supports model exponent 0, used by the
  practice targets and the recovered type-2/type-3 enemies. It is a point sample after projectile motion, not a newly
  invented swept or spherical collision rule.

## Preview choices and limits

The optional `--flight-practice` mode's eight stationary ships, placement, 32 starting HP, original
wireframe art and radar layout are preview choices. Acquisition follows the
recovered center-of-view box for model exponent 0. The host uses the standard PC BIOS timer period; actual DOS timing is not yet
measured. See [timer evidence](static/timer-rea-2026-10-28.md). R restores targets and
ammo. Red targets turn yellow when eligible for launch, and the HUD shows lock,
ammo and failed-request status.

The combat preview includes [types 1–4](spatial-raiders.md), hostile guns and
hostile missiles. Practice targets remain stationary. Neither mode
models environment collision. Combat now includes
[body contact and tumble](spatial-collisions.md); weapon input remains
available during it. First-stage [pickups and powered weapons](static/pickups-rea-2026-10-28.md)
are implemented with bounded native checks. The original level/map, full-game RNG, multiplayer and
3D persistence are still outside this preview. Match scoring and original
rendering are not part of the weapon conformance claim. Existing planar
profiles/replays remain separate.

## Independent checks

`check_spatial_weapons.py` executes original `0x166f0`, `0x17312`, `0x10dca`,
`0x167f3`, normalization/math helpers and `0x133db` in Unicorn 2.1.4 against the
exact retained MZ identity. The harness uses `SS=DS=0x2122` because these C routines
pass near pointers to stack-local vectors. A zero observer orientation skips
rendering; no missile motion, homing, range or explosion routine is replaced.
Only the match-score formatter at `0x145c6` returns immediately. Sound is disabled.
These synthetic view/score conditions are explicit isolation boundaries, not a
claim to have run the full DOS game.

The comparison passed 866 missile update vectors and 149 gun-contact vectors
with no mismatches in all compared fields. It includes vertical/behind guidance,
target loss, lethal hits, complete explosion lifetimes, 64-bit edge cases and
contact boundaries. Seventy-nine numeric observations are retained in
`crates/netwars-spatial/tests/fixtures/dos-weapons-v206.txt` for artifact-free CI.
Lean/Rust differential checks additionally cover missile updates, acquisition,
launch gates and bullet contact in debug and release.

```sh
./tools/ir/check.sh
cargo test --workspace --all-features --locked
cargo build -p netwars-spatial --example probe
# Optional, requires exact local reference image + private Unicorn environment:
out/verification/flight-oracle/venv/bin/python tools/oracle-adapter/check_spatial_weapons.py
```
