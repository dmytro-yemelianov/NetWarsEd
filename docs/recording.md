# Modern IR checkpoints and replays

`netwars-recording` persists the state of `netwars_ir::combat`. It is a standard
Rust shell around the generated, dependency-free simulation. It does not use the
legacy `netwars-core` codec or require Lean at runtime.

These are the retained **planar** profiles. The default 3D flight preview has no
recording format yet. Recording/loading/replay options select the planar client;
`--planar` makes that choice explicit when starting a new match.

## Interactive use

```sh
cargo run -p netwars-client --features gui -- --planar --record out/session.nwr
cargo run -p netwars-client --features gui -- --replay out/session.nwr
cargo run -p netwars-client --features gui -- --load out/checkpoint.nws
```

- F5 saves the current authoritative state. The default is `out/checkpoint.nws`;
  set `--snapshot <path>` to choose another checkpoint file.
- F6 loads that checkpoint in live mode, retaining the current player/controller
  setup. Loading resets the presentation clock so old frame time is not applied
  to the loaded state. Loading opens the pause menu so continuation is explicit.
  The checkpoint retains its v1/v2 ruleset; changing rules
  during an active recording is rejected without changing the session.
- With `--record`, F9 saves the current replay. A completed round and normal exit
  also save it. The requested destination is atomically replaced on each save.
- R starts a new match in live mode. While recording, it appends an explicit
  Reset action, preserving the preceding match in the same recording.
- With `--replay`, R rewinds and F5 can export the currently displayed state.
  Keyboard controls and AI do not generate simulation inputs during playback.
- Esc opens the pause menu and resumes from it. Menu **Quit** or the window
  close control exits. If saving on exit fails, the window remains open with F9 to retry
  and Esc to exit without saving. Force termination does not promise a save.

`--replay` cannot be combined with `--record` or `--load`. A replay file cannot
also be its checkpoint destination. File errors leave the active simulation
unchanged when loading. The viewer validates the entire replay before showing
it, and checks each action again while advancing.

## Headless commands

Create an AI-controlled match, verify it and extract a checkpoint:

```sh
cargo run -p netwars-client --bin netwars-match -- record out/match.nwr --ticks 150
cargo run -p netwars-client --bin netwars-match -- verify out/match.nwr
cargo run -p netwars-client --bin netwars-match -- snapshot out/match.nwr out/mid.nws --at 73
cargo run -p netwars-client --bin netwars-match -- inspect out/mid.nws
cargo run -p netwars-client --bin netwars-match -- record out/resumed.nwr --load out/mid.nws --ticks 77 --snapshot out/final.nws
```

`record` defaults to at most 10,000 ticks and stops when the round finishes.
It uses the same client engine with a fourth AI controller in the human slot.
`--snapshot` additionally saves its final state. `verify --snapshot <path>` can
export a verified replay's final state. Commands print action counts, tick,
player scores, canonical state SHA-256 and rules-profile SHA-256; errors return a
nonzero process status.

`--at N` is the state **after N actions**, with zero meaning the initial state.
Actions include rejected inputs, spawns and resets, so action index and world
tick are not generally equal. The world tick can reset or wrap. The action
ordinal used in divergence errors is one-based; a final-checkpoint discrepancy
is reported after the last action.

## Reproducibility contract

A snapshot includes every ship/projectile field, dead slots, historical owners,
persistent player scores and the world tick. It preserves the simulation, not
rendering state, held keys, fractional frame time or custom bot settings. A
resumed game uses its current controllers. An identical subsequent normalized
joint-input trace produces the identical simulation continuation; recomputing
AI on another platform is a separate question.

A replay contains its initial state and a chronological action stream:

- Step: the four normalized ship inputs; exact ordered events or rejection;
  SHA-256 of the complete resulting state.
- Spawn: player slot, position and heading; returned ship handle or rejection;
  resulting-state digest.
- Reset: a complete replacement state and explicit namespace boundary. GUI
  restart and checkpoint load both use this action.

It also contains a complete final checkpoint. Replaying uses the generated
combat/spawn functions, checks each outcome and state digest, then checks the
final state. Failure reports the first differing action and stops without
advancing the playback cursor or committing that candidate state. Seek is also
transactional. Successful simulation steps consume 10 ms in the viewer;
non-ticking actions are immediate. Idle wall-clock time and pauses are omitted.
The viewer bounds work per visual frame while retaining unconsumed actions/time.
Menus pause live play and replay without accumulating paused wall-clock time.
Sound, effect age, volume and menu selection are presentation state and are not
recorded. Effects and sounds derive from successful tick events in both modes;
rewind, restart, checkpoint replacement and replay Reset discard earlier effects.

The compatibility digest covers generated `lib.rs`, generated `combat.rs` and
`profiles/modern-ir.yaml`, with CRLF normalized to LF and length-prefixed parts.
It is conservative: even a formatting/comment change in those artifacts changes
the identifier. New games use arena v2. The known v1 identity
`14af9053a1473ee984073a71d747b575315aa80c723b0c0475d66154b3782488`
selects the retained `CombatRulesV1.lean` programs for replay and checkpoint
continuation. Its committed 987-step match verifies every event and state digest
and re-encodes byte-for-byte identically. Other unknown identities are rejected.
Here, v1/`LegacyV1` means the preceding **modern prototype** rules, not DOS
NetWars. Earlier handwritten prototype-kernel snapshots use a separate codec
and are not migrated automatically.

## Binary formats and rules versions

Integers are little-endian; booleans are exactly 0 or 1. Both file types start
with an eight-byte magic, `u16` version and 32-byte compatibility digest. A final
32-byte SHA-256 covers every preceding byte, including the header.

| Part | Snapshot | Replay |
|---|---|---|
| Magic | `NWSS` + CR LF SUB LF | `NWRP` + CR LF SUB LF |
| Header size | 42 bytes | 42 bytes |
| Body | One complete state | Initial state, u32 action count, records, final state |
| File checksum | 32 bytes | 32 bytes |

The canonical state is 1,928 bytes: tick (4), scores (4 × 4), ships (4 × 29),
projectiles (64 × 28). A snapshot is exactly **2,002 bytes**. Fields follow the
state order documented in [the combat transport](ir-slice.md#interpreter-transport),
with generation counters, fixed-point values, headings, cooldowns and TTL using
their declared widths. Owner slots occupy one byte.

Snapshots retain format version 1 because the state layout is unchanged; their
profile digest chooses the physics. New replay format version 2 appends a brake
boolean after fire in each of four inputs: a Step action is 41 bytes. Legacy
replay version 1 has no brake bytes (37-byte Step action) and implies brake=false.
Replay format/rules mismatches are rejected, even with a recomputed checksum.

Each replay record holds a tagged action, tagged expected outcome and 32-byte
state digest. Action tags are Step=0, Spawn=1, Reset=2. Outcome tags are Step=0,
Spawn=1, Reset=2, Rejected=3. A successful Step includes a u16 event count and
explicitly tagged events. There are no timestamps or host-specific fields.

Decoding checks exact/trailing lengths, version, profile, checksum, tags,
canonical booleans, slot bounds and structural gameplay invariants. Alive ships
require a generation and positive HP; HP/cooldown/TTL respect compiled limits.
Arena v2 additionally requires live positions within the arena and live ship
speeds within the radial limit. Legacy states retain their earlier unbounded
position/velocity validation. Live projectiles require a nonzero generation, nonzero TTL and a historical owner
not newer than the current ship generation. This validation does not claim to
prove reachability. Replay decoding establishes format/integrity; `verify()` or
playback establishes simulation agreement.

Replays are capped at 64 MiB and 250,000 actions (about 41 minutes of play). When a
live recording reaches a cap, the client saves it and the match continues
unrecorded. Counts are checked against limits
and remaining input before bulk allocation. Saves encode/verify first, write and
sync a sibling temporary file, then rename it over the destination. Normal
failures clean up the temporary file and preserve the previous destination.

## Evidence and API

```sh
cargo test -p netwars-recording
cargo test -p netwars-client --test recording --test recording_cli --test playback
```

Tests cover mid-combat continuation, all persisted fields, stale/historical
owners, rejected actions, resets, tick wrap, seek/rewind, first divergence,
corrupt/truncated/oversized counts and noncanonical encodings, failed-save
preservation, live capture parity and real CLI workflows. Mutation cases
recompute the checksum to exercise parser and semantic checks as well as SHA-256.

CI exports a deterministic 10,000-step modern recording (including resets) and
its final snapshot on Ubuntu and macOS, then compares both files byte-for-byte.
The recording includes every normalized action, ordered outcome and state digest.
This extends the older legacy final-state comparison. The legacy assurance
ledger and the unproved compiler-preservation claim are unchanged.

Ruleset-aware checkpoint entry points are `read_checkpoint`, `save_checkpoint`
and `snapshot::{encode_checkpoint, decode_checkpoint}`, carrying a `Checkpoint`
with explicit ruleset and state. Untagged `read_snapshot`/`save_snapshot` helpers
are v2-only to prevent accidentally loading v1 state under new physics.

Other library entry points are `read_replay`,
`save_replay`, `replay::Recorder` and `replay::Player`. `Recorder` owns its
simulation state and applies actions before recording expectations. The client
rejects out-of-band edits while capture is active. Source-controlled generated
Rust remains the authoritative runtime; the persistence crate adds no gameplay
rule or floating-point simulation calculation.
