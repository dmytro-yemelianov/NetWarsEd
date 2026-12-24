# Type-2 body contact and recovery

`Collision.lean` extends the executable spatial IR with DOS v2.06 type-2/type-3
model-exponent-0 ram damage and the normal keyboard controller's forced rotation.
`SpatialRust.lean` emits the Rust functions. `CollisionWire.lean` executes the IR
independently for comparisons. Existing normal-only flight wires and planar
recording identities remain separate.

## Evidence

Reference is the retained unpacked MZ SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses are REA/Ghidra linear byte coordinates, not unique segment aliases.

| Anchor | Observation | REA evidence |
|---|---|---|
| `0x1082c` | Normalized contact scale `>6` and zero immunity | `ev_2e34ea3d200aa77db1c893ca375f05e80e81ca4b84dfa7c8d1d46d8ac7f2366a` |
| `0x164fa` | Post-motion contact, player/enemy damage, lethal branches | `ev_d917920bab835b9632a23777f4788d498817a8a500424bb828ceaa7e4d76eca9` |
| `0x13560` | Cooldown, forced rates, kick vector copy | `ev_1da7385d1f4a09a7f7baf98d6070050fe4976756e6965fcfdbbba5e0a8ee4caa` |
| `0x11f3e` | Decay, forced rotation, input and correction gates | `ev_2453a5d63527433c383ac76aa72a941007c00fd9aad558e2b63f3a598b25cd71` |
| `0x19d4b` | 32-bit RNG update and 15-bit result | `ev_46b21e1c353f026e89a0a08a50929922f402f5e384865467a4c6ddc1914913cf` |
| `DS:2b1a` | Four fixed directional kick vectors | `ev_26b334e16444f61fd1b06bec36620cc137c55799ee63b4a57fc95495e11fd99e` |

The [controller investigation](static/tumble-controller-rea-2026-10-28.md)
records the independent counter, selector and assembly findings. Root and worker
ledgers are retained in `out/verification/rea-20261028/` as `ramming-native.*`,
`tumble-controller-worker.*` and `ramming-oracle-worker.json`.

## Reconstructed behavior

- A live supported ship first decides, may fire, rotates and moves. The common
  normalizer then determines its observer-distance scale using wrapping 64-bit
  relative displacement and the original middle-word comparisons. Model 0 body
  contact requires scale **at least 7**, immunity word `b20e == 0` and positive
  player shields. This is a quantized three-axis rule, not a sphere or swept
  collision. Its signed/shift boundaries are deliberately retained.
- Contact subtracts one player shield and one enemy HP. If the enemy becomes
  exactly zero HP, its phase becomes `-1` and explosion age becomes model header
  value 0. If player shields reach zero, they clamp to zero and the original
  routine sets its end counter to 64; it skips the kick/tumble handler entirely.
  Both ships can therefore die on that contact.
- A surviving player gets immunity **8**, control-lock counter **48** and a
  separate presentation-effect counter **48**. Two draws update the original
  32-bit RNG as `state = (22695477 * state + 1) mod 2^32`. The high word masked
  to 15 bits is doubled/divided by 32768; each draw thus chooses pitch or roll
  rate **-48 or +48**. Forced yaw becomes zero. Zero RNG state advances to one.
- Velocity is replaced by a fixed vector selected by the original four-way
  orientation/quadrant selector: `(0,0,+4194304)`, `(0,0,-4194304)`,
  `(0,+4194304,0)` or `(0,-4194304,0)`. This table is not velocity history and
  the kick is not calculated from the contact normal. The preview uses selector
  0, matching its default orientation choice.
- Each update decrements positive immunity and control-lock counters **before**
  controller input. An impact later in that update sets them to their full
  values. The effect counter decrements separately after physics, so a fresh
  impact ends its update with effect age 47 and control lock 48. Slot order is
  stable: a surviving player's first contact sets immunity, blocking later
  contacts in that scan. Hostile bullets do not consult this body-contact gate.
- The normal keyboard controller still ramps pitch/yaw, handles throttle and
  accepts gun/missile input. With **positive** control lock it first moves each
  nonzero forced rate one toward zero, copies the applied rates, then rotates
  pitch → roll → yaw with the recovered arithmetic. With any **nonzero** lock
  it skips velocity correction and integrates the current velocity unchanged.
  Thus negative raw lock values skip forced rotation but still skip correction;
  zero resumes the existing normal controller. At the recovered counter order,
  a newly set lock of 48 yields 47 forced controller updates before recovery.
- Acquisition in the native NPC loop runs after ram damage, using the updated
  scale even if that same contact killed the enemy. The client preserves this
  cached gate, including a possible next-update unguided missile request after
  the last target died. Ships already dead before their update cannot acquire.

## Preview integration and limits

The four-type combat preview uses this contact path. The camera follows the
ship's rotating basis; the HUD says `IMPACT / RECOVERING CONTROL` while lock is
positive. R restores the collision state, shields, ammo and enemies. Held LMB gun
fire and RMB missile requests remain available during recovery. Stationary
practice targets do not ram the player.

The preview chooses initial RNG seed **1** and currently advances this shared
state only for implemented impacts. This does not reproduce every original RNG
consumer or full-game seed initialization. The standard-BIOS-based host clock, impact
indicator, immediate defeat freeze and victory policy remain host choices.
Original sound/HUD restoration fields and the visible `0x18bce` effect are not
reconstructed; only their separate effect countdown is retained. Other model
exponents and other impact triggers, complete pickup RNG, environment collisions,
original map and alternative mouse/joystick control are outside this slice.

## Checks

The [CPU oracle](../tools/oracle-adapter/check_spatial_ramming.md) executes the
actual `0x13560`, `0x11f3e` and single-NPC `0x164fa` machine code in Unicorn 2.1.4.
**1,021** vectors match Rust with zero mismatches across complete 26/33/67-word
wires. They cover explicit RNG seeds including zero, all 128 normalized key
combinations under zero/positive/negative lock, native-state-fed rotation traces,
three-axis contact boundaries and immunity/lethal/inactive branches.

The harness resets BSS, uses `SS=DS` for near stack pointers, disables sound and
sets observer basis zero only during the NPC rendering path, preserving the
unchanged caller basis in its output. No RNG or physics routine is replaced.
This is isolated routine evidence, not a complete game runtime or timing proof.
The post-ram acquisition ordering is based on the inspected original assembly;
the zero-observer NPC oracle does not validate the original rendered acquisition.

Sixty-four raw numeric observations are retained for artifact-free CI. Another
**3,130** Lean/Rust requests compare impact, controller and composite ram execution
in debug and release. Client tests cover slot-order immunity, camera/body motion,
timer recovery, lethal impacts, reset and weapon requests during recovery.

```sh
./tools/ir/check.sh
cargo test --workspace --all-features --locked
# Optional local native reference check:
cargo build -p netwars-spatial --example probe
out/verification/flight-oracle/venv/bin/python \
  tools/oracle-adapter/check_spatial_ramming.py --check
```
