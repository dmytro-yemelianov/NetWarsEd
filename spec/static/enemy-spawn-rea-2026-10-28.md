# DOS v2.06 enemy-slot initialization and periodic spawn

## Scope

This is bounded static evidence from the unpacked DOS MZ image, SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`.
Addresses below are Ghidra's linear-byte coordinates (load segment `0x1000`),
not unique real-mode segment:offset aliases. It documents slot layout and spawn
selection, **not** a Rust/Lean implementation or a behavioral claim about a
named modern enemy.

Primary worker evidence is
`out/verification/rea-20261028/enemy-spawn-worker.json`; its corresponding
snapshot is `enemy-spawn-worker.snapshot.json`.

## Direct observations

| Observation | Evidence |
|---|---|
| `FUN_1000_5ce6` (`0x15ce6`, 160 bytes) initializes 8 records using stride `0x70`; it clears the record's word at base `DAT_2122_c388`, clears selected fields, and seeds three vectors as `(0,0,0x4000)`, `(0x4000,0,0)`, `(0,0x4000,0)`. | `ev_36e91b39266b71e07d5f157776b85218b06886f12fd684fca2740791cf00dde5`, `ev_1c676927b694189d235e4c8216ddf13d45ac7aa2fa3129bb923c843f5f991b58` |
| `FUN_1000_5d86` (`0x15d86`) searches from slot 0 for the first record whose word at `base+0` is zero, bounded by word `DAT_2122_c306`; it then computes the slot base as `0xc388 + 0x70*slot`. | `ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f`, assembly cross-check `ev_d9fd34fa13192df1335b33b8bff91fe3168a157f2e86a63d4e50560ce21a3415` |
| Spawn type is chosen from four cyclic quota entries: inspect `babe[(c2fc+probe)&3]`, take the first positive entry, decrement it, and (in normal `c708 != 0` mode) write `selected_index + 1` to slot `+0`. Therefore code value **2** means selected table/quota index 1. It is not independently labeled “fighter” by this evidence. | `ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f` |
| For selected index `i`, the spawner reads 16-bit table entries at `0x31a8 + 12*i`, `0x31a2 + 12*i`, `0x31a4 + 12*i`, and `0x31a0 + 12*i`, storing them at slot offsets `+0x58`, `+0x60` (also copied to `+0x5c`), `+0x5e`, and `+0x66`. It zeroes `+0x62`, `+0x32`, `+0x6e`, and sets `+0x64` from global `babc`. These are **numeric layout observations only**; field names/model/speed/turn/HP meanings are unresolved here. | `ev_d9fd34fa13192df1335b33b8bff91fe3168a157f2e86a63d4e50560ce21a3415` |
| The main loop calls `FUN_1000_5d86` whenever `bd46 & 0x3f == 0`, i.e. on a 64-count cadence in that loop's counter domain. The counter domain has not been tied to wall-clock time here. | `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62`; caller resolution `ev_e2b745c14dbacfaeeb2f1151332f140cadbdb5db7d7510459c6432fb946066fe` |
| In the inspected normal-mode setup, active-slot bound is `4` if `bf88 < 13`, otherwise `min(bf88-8, 8)`. Setup writes `500` to the first `0x31a2` table position if `bf88 < 8`, else `min(500 + 100*(bf88-7), 1000)`. The evidence does not establish that this first-table scalar is type-2's speed, nor name it speed. | `ev_dcef69a5b12499dba1135cfee59330469b72ebdc82f8bd3b6da302272b379f62` |
| Spawn orientation/position is seeded by a four-state counter `c058 & 3`: one of signed `0x10`/`0xfff0` is passed with either `0x22c0` or `0x22c6` and `0x22ea` through transformation helpers before being copied into the new record. Thus the distribution is a deterministic four-way cycle in the inspected code, but the coordinates and world-space semantic remain unresolved. | `ev_07d0c137ce1bca824b242e12c9d64dcb73f92d2d8959bb37c1a345bae6cc045f`, `ev_d9fd34fa13192df1335b33b8bff91fe3168a157f2e86a63d4e50560ce21a3415` |

## Type-2 result and remaining unknowns

For the requested code value 2, substitute `i=1`: its opaque configuration
words are read at `0x31ac`, `0x31ae`, `0x31b0`, and `0x31b4`, then land at
slot offsets `+0x66`, `+0x60/+0x5c`, `+0x5e`, and `+0x58` respectively. The
static evidence above confirms the indexing and layout, not the values or field
semantics at this initialization point.

Consequently, **initial speed, turn limit, acceleration, maximum speed, HP,
model identity/exponent, and a “fighter” name are unknown from this bounded
inspection**. Assigning the nearby `500..1000` setup scalar to any of those
would be an unsupported inference. Resolving them needs a separately scoped
trace from the per-type table initialization and consumers, plus runtime
observation if semantics are required.

## Follow-up resolution

The bounded investigation above deliberately left table values/consumers opaque.
A subsequent focused inspection read `DS:31ac..31b6`, traced the fields through
type-2 movement, damage and model consumers, and called the original initializer
and spawner in the isolated CPU probe. It resolves HP 2, speed/maximum 700, turn
limit 24, acceleration 0, model pointer `5cfa` and model exponent 0. See the
[type-2 contract and evidence](../spatial-enemies.md). These follow-up findings do
not establish the original enemy's name or full mission/spawn behavior.

## Further mission-loop observations

REA decompilation of the top-level normal-mode setup and `0x164fa` is retained
as `ev_8be5a8a434d2e6500342fe2917aa107903152972bced37b68738a017fd4857fa`
and `ev_b205fbde711d84e0f6d5a8da50d6364c9f83211ac52c46c3b369af5cff20efa7`.
These observations are static and still require execution checks:

- At stage value `bf88`, quotas are `[8, 2*stage, 2*(stage-1),
  2*(stage-3)]`, with the last two zero below stages 2 and 4 respectively;
  each is capped at 8. Their sum initializes `bfb6`. If `c708` is zero,
  all of the summed quota is moved to the fourth entry.
- If `c708` is zero at a later spawn, the spawner still consumes the selected
  quota entry, but initializes type 4 directly in phase 4 using model `6aec`
  and the type-4 table fields. Both spawn cycle counters increment only on
  a successful spawn.
- NPC corpse retirement at `visual_scale > 64` decrements `bfb6`; the normal
  main loop checks `bfb6 == 0` with shields positive before its next update.
  A type-1 carrier's successful escape also decrements it (REA evidence
  `ev_c77e22af477153032c33c798808af18dbb7e9e0c2d18abde3be8c2f5acc79c0f`).
  This is distinct from simply waiting for currently visible slots to empty.
- Stage setup resets all six linked-object active flags when `(bf88 & 3) == 0`,
  otherwise the active flags persist. On stage completion the original code
  adds 8 shields capped at 32 and increments `bf88` after the interstage screen.

The completion routine's assembly `ev_d75a52dd6e73d271783ca067194da0a7853a94390221b9cdd20d5d668eace19b`
also calculates a score bonus of `remaining_linked * (stage + 1) * 1000` before
the shield refill. Score addition `0x145c6` uses two 16-bit words and subtracts
1,000,000 once when the resulting signed 32-bit score is greater than 1,000,000
(REA `ev_6f71e3f60b675f28f32de634de7dda0cd8b97fc40fc7e8c921f6f6f5906c3ec0`).
These rules and slot resets are now implemented in typed IR and compared with
the native routines; see [the mission contract](../spatial-mission.md).

The selector initializes the first stage to zero. The spawner's position
transforms and the stage setup have since been checked against native execution
and implemented in typed IR; see [first-stage mission](../spatial-mission.md).
