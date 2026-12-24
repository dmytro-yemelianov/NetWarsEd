# Type-3 waypoint and attack reconstruction

`Enemy.lean` now implements DOS type **3**, exposed as `Guard`/`step_guard` and
included in `step_enemy` alongside type 2. “Guard” and “fighter” are descriptive
API/UI names, not recovered original labels. `SpatialRust.lean` generates Rust;
`EnemyWire.lean` independently interprets the same typed IR.

## Evidence

Reference: unpacked DOS v2.06 MZ SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses use the existing REA/Ghidra linear-byte convention.

| Anchor | Finding | REA evidence |
|---|---|---|
| `0x16341` | Phase branching, braking and odd-counter firing | `ev_62f15da60a501e385b7d24b03104f0378009953af8913d3432e6b6274e006113` |
| `0x175d2` | Waypoint normalization, alignment and turn clamps | `ev_d07836130c4fc41824813c82baf9ba220e1380d9ade9e5be2d266e708a686eee` |
| `DS:31a0` | Type 3 is configuration record index 2 | `ev_c52db037e0e6c8c27a1fd9bc38cb9f724cb8627aa133298121ddee96e7789dc4` |
| `DS:61a0` | Model header exponent 0 | `ev_9b37d41b2965c288e91e1a4bfb3223d0cc5936674e3f51ba02765653c86d98de` |
| `DS:31d0` | Initialized 24-byte point storage is zero | `ev_a737106303e5da591817b44b2ab39a1cb1bc7784b904096165fdfcb88459d44c` |

The [configuration audit](static/enemy-types-config-rea-2026-10-28.md), combined
with the movement/turn consumers, resolves HP **4**, initial/maximum speed
**1100**, turn limit **32**, acceleration **0** and model pointer `61a0`.
Running original initializer `0x15ce6` and spawner `0x15d86` with only the type-3
quota confirms these values; numeric output is retained at
`out/verification/spatial-guards/spawn-defaults.json`. These are internal numeric
values, not per-second units. No reference geometry is copied.

## Rules

- **Phase 0** steers toward the world point at `DS:31d0`, independently of the
  player. The API supplies this as `waypoint`. Displacement, normalization and
  projections preserve the recovered signed widths and wraparound.
- Waypoint steering clears all rates. A point behind the ship sets full pitch
  according to the sign of local up, without adjusting speed. Ahead, right/up
  strictly inside `(-256,256)` need no turn. Otherwise pitch/up and yaw/right
  are shifted by 7, zero becomes one, and rates are sequentially clamped to the
  turn limit. This differs from type-2 approach's strict `(-128,128)` band.
- Normalized waypoint range **below 2** restores maximum speed. Otherwise a
  positive speed subtracts **100**, allowing a negative overshoot. If speed was
  already nonpositive it clamps to zero and enters phase **1**. Reaching exactly
  zero by subtraction therefore stays in phase 0 until the next update.
- That transition does **not** fall through to phase-1 attack in the same update.
  Common rotation/integration still uses the just-computed rates and speed,
  including the negative-speed step.
- **Phase 1** uses player-approach helper `0x1704c`. When aligned, it fires on
  **odd shared update counts** with a free slot in the common eight-shot pool.
  Default acceleration zero keeps a settled guard stationary while turning and
  firing. There is no type-2 evade transition here. Shots capture position/basis
  before motion, without inherited velocity.
- Dead phase `-1` follows common drift/explosion retirement. Other phase values
  receive common motion without an invented decision. Model-0 damage,
  acquisition and body-contact recovery use the existing common paths.

## Preview and limits

The four-type combat preview contains one each of enemy types 1–4. Guards are
magenta when unlocked and labeled `GUARD`; both names and meshes are preview
choices. Their supplied waypoint is the origin. Initialized data supports zero
as a starting value, but all original mission writers of that point have not
been reconstructed. Composition, placement, quota spawning and mission
progression are not claimed as an original level.

Hostile guns share projectile capacity and stable slot order. Slots expiring
later in an update remain occupied during NPC firing. Guns, missiles, 3D flight,
shields, body-contact recovery and reset work with both. Practice remains eight
stationary targets.

Type 1 (`0x16150`, evidence `ev_87df4b17a8b69d523ca1223b677df861925f98e18533e4e5f6f57f9e31ff463b`)
and type 4 (`0x163a7`, evidence `ev_d7a1883af2fb279953401c0ad54a50d4a1968fcd4a6d4b9ba716f3242ed028d8`)
are now implemented with their six-slot linked-object pool and hostile missiles;
see [their reconstruction and limits](spatial-raiders.md). Their original names
and full mission consequences remain unresolved.
Original map/timing, other weapon modes, complete pickup RNG, networking and 3D persistence
also remain outside this slice.

## Checks

The [native oracle](../tools/oracle-adapter/check_spatial_npcs.md) runs original
`0x164fa` with a type-3 NPC/model `61a0`. **569** complete 38-word comparisons
match Rust with zero mismatches: native-state-fed motion, true waypoint alignment
boundaries, signed braking/transition cases, odd/even firing, capacity and corpse
retirement. It resets BSS, disables sound, uses zero observer basis for rendering
isolation and sets `b20e=1` to exclude body damage. No motion/decision/math routine
is replaced. This is isolated routine evidence, not full-game conformance.

Sixty-four numeric observations remain in `dos-guards-v206.txt` for artifact-free
CI. Another **5,186** Lean/Rust requests run in debug and release. Core/client
tests cover common damage/recovery, mixed initialization, spatial steering,
reset and projectile-expiry order. Run `./tools/ir/check.sh` and
`cargo test --workspace --all-features --locked` to reproduce normal checks.
