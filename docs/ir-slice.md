# Lean IR → Rust: combat and client

This document describes the retained **planar combat prototype**, selected with
`--planar` or by opening an existing recording. The default client now uses the
separate [spatial flight reconstruction](../spec/spatial-flight.md), generated
from `Spatial.lean` into `netwars-spatial`. Its 3D camera and height-aware radar
are connected to actual 3D simulation state. Its combat port is still pending.

The planar client runs `netwars_ir::combat`, generated from the typed Lean
programs in `CombatRules.lean`. Both combat ticks and ship creation have an
independent Lean interpreter. Rust simulation builds require neither Lean nor
Charon/Aeneas: generated source is committed.

This is the proposed `modern-ir` profile. Its X/Y-only state, speed cap, braking
and toroidal arena are modern design choices, not DOS measurements. Compiler
preservation, full Rust refinement and DOS fidelity have not been proved. The
historical assurance ledger is not promoted by these tests. These profiles and
recordings remain regression cases while the 3D game is reconstructed from the
pinned DOS reference.

## Play and reproduce

```sh
cargo run -p netwars-client --features gui -- --planar
cargo run -p netwars-client --example headless_match
./tools/ir/check.sh
```

The arena has a human player and three bots. A/D or Left/Right turn, W or Up
accelerates, S or Down brakes, Space or Enter fires, +/− changes radar zoom, and R starts a fresh
match. The HUD shows shields, every player's score and the winner or draw.
A round ends only when at most one ship remains and all final projectiles have
resolved. Restart clears the match, including projectiles and scores, and drops
the preceding frame's elapsed time. The headless example drives the same client
engine and generated kernel with four AI controllers, capped at 30,000 ticks.

## Match presentation

A fresh interactive launch opens the match menu; `--load` and `--replay` start
at their requested state. Esc opens pause/resume. Up/Down and Enter or mouse
select menu actions; Left/Right adjusts the selected volume row, M toggles mute.
A finished match offers another round; a finished replay offers rewind. Controls
and audio preferences are available without advancing the simulation. Resuming
skips that frame's elapsed time, and menu confirmation cannot become a shot
until Enter/Space are released. Checkpoint load opens pause; its old frame time
is discarded. Quit still saves active recordings, with F9 retry/Esc discard on
save failure.

`effects::capture` locates shots, impacts and explosions immediately after each
successful tick, validating identity generations before projectile slots can be
reused. Live play and replay use the same capture function. The pending queue
retains the latest 256 cues; at most 96 short-lived bursts render at once. Effects
use nearest-image arena coordinates, plus local damage and hit-confirmation
indicators. Muting does not alter visuals or simulation. Reset/rewind/load clear
old bursts and stop their sounds. Pause freezes effect age; finished-round
bursts can finish fading.

The audio shell synthesizes three mono PCM waveforms (shot, impact, explosion)
and loads them through [Macroquad audio](https://docs.rs/macroquad/0.4.16/macroquad/audio/index.html).
No external media is needed. Playback coalesces to one voice of each kind per
visual frame, with distance attenuation and a master volume. The `gui` feature
includes the native audio backend; Linux linking needs ALSA development files
(`libasound2-dev` on Debian/Ubuntu), also installed by CI. Headless simulation and
recording commands do not require graphics/audio system libraries. Tests decode
all synthesized WAVs with an independent decoder and check headroom and decay.

Presentation floats, animation timing and sound are outside the Lean gameplay
state. These changes preserve both rules profiles and replay identities.

## Production path

```text
Combat.lean       typed state, expressions, indexed loops, interpreter
CombatRules.lean  validation, motion, weapons, flight, collision, spawn
CombatRulesV1.lean frozen v1 programs for existing recordings
CombatRust.lean   Rust backend and compiled profile emission
        ↓
crates/netwars-ir/src/combat.rs
profiles/modern-ir.yaml
        ↓
netwars-client    input/controllers → generated core → camera/HUD
```

`CombatWire.lean` exposes interpreter requests for differential testing. The
original one-ship `IR.lean`/`Slice.lean` path remains as a smaller regression
fixture in the crate's root API; the client uses the four-player `combat` API.
The shared sine table and arithmetic primitives serve both paths.

The emitter and its Rust runtime primitives remain a trusted boundary. The
compiler maps typed operations to native Rust primitives; no universal theorem
about that mapping is claimed. The core has no allocation, floating point,
windowing dependency or unsafe code.

## Rules and numeric semantics

- Four persistent player slots, four ship slots, sixty-four projectile slots,
  and a bounded ordered event buffer of 256 entries.
- Q16.16 signed 32-bit coordinates and velocities. Add, subtract and multiply
  saturate. Fixed-point multiplication widens to 64 bits in Rust and floors
  division by 65,536, including negative products.
- Arena v2 is a torus with each coordinate in `[-4096, 4096)` world units.
  Spawning and motion wrap into that interval. Projectiles wrap as well; collision
  displacement uses the nearest image across either edge.
- Ship acceleration is `thrust × 1` raw Q16.16 units/tick² (156.25 world units/s²
  at full thrust), and Euclidean speed is capped at 6 units/tick (600 units/s).
  A ceiling integer square root plus truncation toward zero keeps diagonal speed
  within the same radial limit. Squared norms use unsigned 64-bit Rust arithmetic
  to handle both components at i32::MIN without overflow.
- Coasting preserves velocity. Brake takes priority over thrust, retaining
  `60293/65536` of each velocity component per tick, truncated toward zero so both
  signs stop exactly. Keyboard steering uses 256 BAM/tick (~140.6°/s); the wider
  core input bound remains available to controllers and recorded inputs.
- BAM16 headings wrap. A real 1,024-sample sine table is shared by the Lean
  interpreter and Rust emission; Lean table indexing carries a bounds proof.
- Turn is bounded to `[-2048, 2048]` and thrust to `[0, 1024]`. Every player's
  input, including dead players, is validated before any state mutation. The
  first invalid player in slot order determines the error, with turn preceding
  thrust within that player's input.
- Phases are validation → all ship motion → all weapons → all projectile motion
  and expiration → collision → wrapping 32-bit tick increment.
- Cooldown decrements before fire. The first usable free projectile slot is
  chosen. A new projectile inherits ship velocity, moves immediately and
  decrements its initial TTL of 150 in that same tick. Fire interval is 10.
- Allocation precedes expiration. A full store rejects a shot even when a slot
  becomes free later in that tick.
- Collisions use the existing modern profile's saturating squared-distance
  arithmetic and closed radius of 126 units. Projectile order, then target slot
  order, resolves ties. A projectile applies at most one hit. Each hit removes
  one HP; zero HP is lethal. This is point collision, without swept trajectories.
- New ships start with four HP. A projectile ignores its exact historical owner
  ship, identified by slot and generation. It can hit a later ship life in that
  player's slot. Self-kills award no points.
- Scores belong to persistent players, independent of ship liveness. Final shots
  award points after the shooter's death or respawn. Scores saturate at i32
  limits. `spawn_ship` preserves player scores; a new match clears them.
- Ship and projectile generations are 32-bit and never wrap. Exhausted ship
  slots reject creation; exhausted projectile slots are retired from allocation.
  Handles are scoped to one match/state lineage. A fresh match resets that
  namespace and discards the old handles and projectiles.
- Step and spawn operate transactionally: rejection leaves every field unchanged.
  Event overflow is an explicit error rather than a silent drop.

Ship indices and projectile indices are separate types in Lean. Loop bindings
cannot be mixed or indexed outside their fixed capacities. Projectile ownership
uses `Fin 4` in Lean and a checked `ShipIndex` in Rust, so following an owner into
persistent scores cannot index beyond the player array. Rust's public boundary
validates a requested spawn slot before executing the spawn IR.

The generated YAML describes compiled constants; editing YAML alone does not
change gameplay. Change Lean, then regenerate:

```sh
./tools/ir/generate.sh
./tools/ir/check.sh
```

Generation and formatting finish in a temporary directory before replacing the
source. Check mode rejects drift in either Rust module or the profile metadata.

## Evidence

`tools/ir/check.sh` builds the pinned Lean executable, checks generated artifacts,
runs Rust behavior tests, then explicitly runs both differential tests in debug
and release. Ubuntu and macOS CI execute this command. Plain `cargo test` skips
the two tests needing a Lean executable; CI does not skip them.

Each build profile checks 93,095 requests:

- 79,686 one-ship/trigonometry requests, including all 65,536 headings and 14,150
  complete state/event transitions.
- 13,409 combat/spawn requests, including 10,000 combat ticks across twenty
  matches, dense collisions, arbitrary machine states, invalid inputs in every
  player slot, generation exhaustion, full stores, HP/score limits and tick wrap.
  This includes 1,024 separate retained-v1 transitions; v2 cases include braking
  and arbitrary signed velocity extremes.

Every transition compares all ship/projectile fields, owner identities, player
scores, errors and ordered events. Separate expected-result tests cover target
ordering, single-hit behavior, mutual destruction, historical ownership,
posthumous scoring, inclusive contact, retired identities and atomic rejection.
Client tests compare its entire state to direct generated-core replay, and
exercise edge-aware radar/bot/scene rendering, all-heading radial limits, exact
brake stopping, seam collision contact, a complete AI match, v1 replay compatibility,
damage → score → HUD, sparse slot creation, final-shot resolution,
restart and presentation purity. These are finite empirical checks.

Versioned modern snapshots, replay recording/verification, CLI resume and GUI
playback are implemented in `netwars-recording`; see [recording](recording.md).
Networking and exact DOS mechanics remain outside this milestone.
The older `netwars-core` codecs and
fixture corpus still describe the legacy hand-written kernel, not the new
combat state. Bots use floats to choose inputs; reproducibility is defined for
an identical recorded joint-input trace, not independently recomputed AI on
arbitrary platforms.

## Interpreter transport

`netwars_ir replay` accepts newline-delimited requests on stdin. The original
`step` and `trig` requests remain supported. Current combat transport v2 is:

```text
combat <state> <ship-input × 4>
spawn  <state> <player-slot:0..3> <x:i32> <y:i32> <heading:u16>
state      = <tick:u32> <score:i32 × 4> <ship × 4> <projectile × 64>
ship       = <alive:bool> <generation:u32> <x:i32> <y:i32> <vx:i32> <vy:i32> <heading:u16> <cooldown:u16> <hp:i32>
projectile = <alive:bool> <generation:u32> <x:i32> <y:i32> <vx:i32> <vy:i32> <ttl:u16> <owner-slot:0..3> <owner-generation:u32>
ship-input = <turn:i32> <thrust:i32> <fire:bool> <brake:bool>
```

`combat-v1` accepts the original three-field inputs (without brake), and
`spawn-v1` runs the frozen unbounded spawn rules.

Booleans are `0`/`1`. Responses contain `ok` or `err:<reason>`, the full resulting
state, event count and colon-delimited event records. Failed operations return
the original state and zero events. Malformed tokens, out-of-range machine
values and trailing data are rejected by the transport.

## Legacy Rust → Lean analysis

The earlier extraction path remains available independently:

```sh
./tools/extraction/extract.sh netwars-kernel
(cd lean && lake build RustExtraction)
```

Default `lake build` checks the legacy specification/proofs and the IR libraries
without requiring gitignored extraction output. `RustExtraction` still requires
fresh extraction and retains `NW-I-001: unsupported`. The legacy specification's
trigonometric abstraction is not used by the executable IR reference.
