# Spatial enemies: type-2 pursuit and type-3 guards

`Enemy.lean` reconstructs the DOS v2.06 object type **2** and its hostile shots
in the executable spatial IR. `SpatialRust.lean` generates Rust; `EnemyWire.lean`
interprets the same IR for differential execution. “Fighter” is a descriptive
API name, not a recovered original enemy label. The implementation is original
code derived from behavior and numeric observations; it uses no reference art.
The same IR also implements [type-3 guards](spatial-guards.md), including their
separate waypoint/braking phase. The detailed type-2 contract follows.

## Reference and anchors

The unpacked analysis MZ has SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses use the REA/Ghidra linear coordinates from the
[reference audit](static/rea-2026-10-28.md). The retained root ledger is
`out/verification/rea-20261028/enemy-native.json` (113 records, including earlier
flight/weapon observations); `enemy-native.snapshot.json` retains analysis.

| Routine/data | Role | REA evidence |
|---|---|---|
| `0x164fa` | Eight NPC slots, type dispatch, movement, destruction | `ev_88a71cdc98a2c47369d62c2c862cc7b38b215d5f03194e9382822af6493cb1e0` |
| `0x162f5` | Type-2 phase decisions | `ev_52deff277e79e4a3eb41decaf9b6bba49d430332a5c84caf4e875c58d5ae4912` |
| `0x1704c` | Approach, alignment and turn decisions | `ev_bb817fbf0810343cfca55d6f64d8bc7eb62e7d29eea7080a01041b327e801789` |
| `0x171ae` | Evasion decisions | `ev_ae0922249a322b71f036ec0e4dbaacf8adbd1284cfd3dd04485210eb8415a8c5` |
| `0x17946` | Hostile shot allocation before NPC motion | `ev_94a5074ca1ede5972037cb4011b2a69535110761c611fc2c60ff0bfacfec5fa4` |
| `0x179c6` | Hostile projectile movement/contact/damage | `ev_84a881629c9b22193fc309f4e1e050b7a5a0abc411ae6015c80c97a225f2d66f` |
| `DS:31ac` | Type-2 configuration words | `ev_d5eee728a270b18ee24a8822b9e2907118251445c11950ddf7e41d523b1029d7` |
| `DS:5cfa` | Type-2 model header, exponent 0 | `ev_e7dfda8e836ada2a4815a86aa5f7a76c311839cc05d8952bac25aae8f959779d` |

The [spawn investigation](static/enemy-spawn-rea-2026-10-28.md) establishes the
table indexing and slot layout. Reading those exact table words and tracing
their consumers resolves type-2 HP **2**, speed/maximum **700**, turn limit **24**,
acceleration **0**, model pointer `5cfa` and model exponent **0**. A separate CPU
probe calls the actual initialization `0x15ce6` and spawner `0x15d86` with only
the type-2 quota available and confirms these initial values. Its retained output
is `out/verification/spatial-enemies/spawn-defaults.json`. Internal speed and turn
values are not per-second units. The normal game starts the player with **32**
shield points (`0x13cd5`); hostile shots remove one point each.

## Reconstructed rules

- State uses the common `0x70`-byte object layout: three signed 64-bit positions,
  signed Q14 orientation vectors and signed 16-bit rates/speed/phase fields.
  Only active type 2 runs this decision program.
- Approach normalizes player-relative displacement using the original
  middle-word and shift helpers, then projects onto forward/right/up. A target
  behind the ship causes braking above speed 200 and a full-limit pitch turn.
  Ahead, strict right/up bounds `(-128,128)` count as aligned: accelerate below
  the limit and permit firing. Otherwise pitch/yaw derive from the signed
  projection shifted by 7, with zero promoted to one and the recovered clamps.
- In phase 0, aligned ships may fire when the shared update counter's low two
  bits are zero and a hostile slot is free. A shot copies the NPC's position and
  basis **before motion**, with no up offset or inherited ship velocity.
- Previous observer-distance scale `>=4` switches approach to phase 1 and runs
  evasion **in that same update**. Evasion turns away from the player; when the
  previous scale is `<2`, it switches back to phase 0 **after** that update's
  evasion decision. The exact forward/up sign boundaries are retained.
- Live objects use the recovered common rotation/integration and then recompute
  observer-distance scale. Dead phase `-1` drifts without rotation and advances
  its explosion counter; age `>64` frees the object. Gun and missile lethal
  transitions seed the recovered explosion ages separately.
- The hostile pool has eight slots of stride `0x44`. A live shot starts at 24,
  decrements, then moves by `forward * 2^12`; collision still runs on the update
  that changes 1 to 0. Signed middle-word broad bounds are ±1024 inclusive.
  In the **shot basis**, right is bounded by ±1024, forward/up by ±256 inclusive.
  This unusual axis asymmetry is present in the original assembly. A contact
  frees the shot and subtracts one nonzero player shield point.
- The host preserves player weapons → NPC updates/acquisition → missile updates
  → hostile-shot updates. Acquisition is cached before missile damage, allowing
  one unguided launch if the last locked target just died, as in the recovered
  launch gate. NPC-fired projectiles move in the same update they are spawned.

## Preview integration and limits

The four-type combat preview places **one ship of each type 1–4** in the existing three-dimensional
practice space, initially facing opposite the player's forward axis. Their number,
positions and visual meshes are preview choices; this is not an original mission
or map. Ships and projectiles move in all three coordinates. Guns and missiles
damage enemies, hostile shots damage the player, and the HUD shows shields.
LMB/Space fires; each RMB/Enter press requests one missile. R restores the
encounter, shields and ammo while retaining radar zoom. `--flight-practice`
keeps the earlier eight stationary 32-HP targets.

The preview stops on zero shields and declares victory after all enemy explosions
and hostile shots and missiles finish. These host policies and overlays are not a recovered
DOS mission end sequence; the original lethal-shot end counter is 64. The
host uses the standard PC BIOS timer period; actual firing cadence can be lower.
See [timer evidence](static/timer-rea-2026-10-28.md).

[Body ramming/tumble](spatial-collisions.md) is now implemented for this model-0
type-2/3 slice and type-1/4 paths: mutual damage, selected directional kick, original RNG, cooldown
and controller recovery. The player can still fire during forced rotation.
The [type-1/4 phase machines and linked objects](spatial-raiders.md) are also
implemented. Full pickup RNG, later-stage progression, original world boundaries/map and 3D persistence/networking remain
outside this slice. Other planar profiles and recording identities are separate.

## Checks

The [isolated CPU oracle](../tools/oracle-adapter/check_spatial_enemies.md) executes
original machine code for `0x164fa` and `0x179c6` in Unicorn 2.1.4. All **741**
vectors (606 NPC and 135 hostile-shot cases) match every compared Rust wire word.
It covers continuous native-state-fed traces, phase boundaries, firing gates,
pool capacity, overflow, destruction ages and hostile contact/TTL boundaries.
The harness sets `SS=DS` for near stack pointers, clears BSS per vector, disables
sound, uses zero observer basis to suppress rendering and sets `DS:b20e=1` to
disable body-ram/tumble. This is isolated routine evidence, not a full DOS run.
The separate [ramming oracle](spatial-collisions.md#checks) now exercises that
previously excluded contact path; the older enemy-only comparison remains bounded
to its original contract.

Forty-eight numeric observations remain in the artifact-free CI fixture
`crates/netwars-spatial/tests/fixtures/dos-enemies-v206.txt`. Lean/Rust differential
execution checks another **5,472** requests in debug and release. Client tests
cover moving/hostile encounters, shot-capacity gates, defeat freeze/restart,
explosion completion, mouse input queues and the cached launch gate.

```sh
./tools/ir/check.sh
cargo test --workspace --all-features --locked
cargo run -p netwars-client --features gui
```
