# NetWarsEd

An unofficial reconstruction of the DOS space combat game NetWars, in Rust and
Lean 4. It comes as two clients that share the same rules: **modern** (60 Hz,
smooth graphics) and **classic** (the original timing and look).

| Title | Mission | Flight training |
| --- | --- | --- |
| ![Modern client: the title screen with the ships and pickups](docs/images/modern-title.png) | ![Modern client: a mission with the radar and gauges](docs/images/modern-mission.png) | ![Modern client: flight training with a locked target](docs/images/modern-practice.png) |

The screenshots show the modern client without the original game's files, as
you get it here: this project's own ships (a crab, a shark, a giant rubber duck), font and sounds replace them.

## Download

Packages for macOS (Apple silicon and Intel) and Linux x86-64 are on the
[releases page](https://github.com/dmytro-yemelianov/NetWarsEd/releases) once a
version is published. The macOS apps are not notarized: open the app once, then
choose "Open Anyway" in System Settings > Privacy & Security.

To build from source instead, install Rust and run:

```sh
cargo run --release --manifest-path modern/Cargo.toml          # modern
cargo run --release -p netwars-client --features gui           # classic
```

To play the modern client on an iPad or iPhone with touch controls, build it with Xcode: see
[modern/ios/README.md](modern/ios/README.md).

Pushing a tag such as `v0.1.0` builds the packages and prepares a draft release;
`tools/release/package.sh 0.1.0` builds one locally.

## The reconstruction

The default client now runs a **3D flight reconstruction** generated from
executable Lean 4 IR into Rust. It has three 64-bit position/velocity components,
a full orientation basis, vertical flight, inversion, reverse thrust, 3D shots,
a first-person mission camera and height-aware radar. The default mode starts the first DOS
stage using its recovered enemy quota and spawn cycle; an alternative combat
preview contains one of each of the four reconstructed enemy types.
The keyboard controller follows findings
from the [REA analysis of DOS v2.06](spec/static/rea-2026-10-28.md).

```sh
cargo run -p netwars-client --features gui
# or -- --flight-demo for a scripted flight
# or -- --flight-preview for the four-type combat preview
```

If a verified local DOS v2.06 unpacked image is available, the mission uses
its original enemy, linked-object, missile and pickup geometry with filled
faces. The repository does not ship these assets. Place the raw module at
`out/unpacked-v206.bin` (the provided `tools/oracle-adapter/dump_unpacked.sh`
can create it from the pinned local original), or point `NETWARS_CLASSIC_ASSETS`
to that module or the verified derived analysis MZ. Without it, this project's
own models are used. See the [model extraction and rendering limits](spec/spatial-mission.md#locally-loaded-dos-models).

At the title or high-score screen, press Enter or click LMB, select a starting
level with Up/Down, then press Enter or click LMB. At the sector introduction,
press Enter or click LMB to begin. The player orientation rotates while the
introduction is displayed, as in the DOS routine.

Arrows pitch/yaw (Up lowers the nose, Down raises it), Shift accelerates,
Ctrl decelerates into reverse. In mission mode, F3 cycles between arrow-key,
normal mouse and reversed mouse steering: move the cursor away from the center to
turn, and move it back to stop turning. Hold **LMB or Space** to fire; click **RMB or Enter**
to launch a missile at a locked target. +/− changes radar range,
Esc/F2 pauses, M mutes, R resets, F1 toggles help and Q quits. With the verified
local DOS image, mission effects use its PC-speaker frequency tables; otherwise
the client plays synthesized fallback effects.
The title menu also selects keyboard or mouse steering, sound, and the original
line or polygon graphics mode.
The interactive mission seeds its random state from the host clock using the
original low-word seed rule; test scenes can supply a deterministic timestamp.
Distinct missile clicks received between simulation updates are queued for
subsequent updates; pausing or transitioning screens clears pending clicks.

This is an **incomplete reconstruction**, not the completed original game. The recovered DOS
enemies use an eight-slot hostile gun pool and a four-slot hostile missile pool. The
player starts with 32 shields; losing them starts the mission's death countdown
(or immediately ends the four-type preview). After the countdown, press Enter or
click LMB to acknowledge defeat; a qualifying high score ends the game
automatically and asks for up to three initials. The title and high-score
screens alternate after defeat; Enter or LMB opens the level selector.
The client saves scores in its own data directory using the original 80-byte
score/name layout; `NETWARSED_SCORE_FILE` can select another file. The default
path is separate from the original game's `HISCORES.DAT`. Clearing
the enemies and remaining hostile projectiles wins the four-type preview. The
first-stage mode uses the recovered remaining-enemy counter, score and stage bonus;
Enter or a fresh left click proceeds after victory, while R restarts the selected
mode. The intro and interstage screens use recovered model placement and text
calls. With a verified local DOS image, bitmap and vector text use the original
glyph data; without it, the client uses a host font. The mission
radar uses the recovered grid and contact projection.
Body collisions with these enemies damage both ships, knock the player away and briefly
apply decaying pitch/roll before normal control returns. Mouse-mode steering and
its additive collision spin are described in the [mouse controller evidence](spec/static/mouse-pilot-rea-2026-10-29.md).
The inspected original
mission frame contains a 3D scene of linked objects, ships, projectiles, pickups
and stars; a separate terrain mesh has not been found in that bounded code path.
Other modes, possible environment collisions and complete DOS timing remain
unverified. See the [world-scene evidence](spec/static/world-scene-rea-2026-10-28.md).
The host uses the standard PC BIOS tick period
(about 18.2 Hz); see the [timer evidence](spec/static/timer-rea-2026-10-28.md).
See the [exact contract and limits](spec/spatial-flight.md), including the isolated
original-routine CPU oracle and Lean/Rust differential checks. The
[GPU smoke test](spec/spatial-mission.md#evidence-and-checks) renders a controlled
victory and defeat through the same scene renderer as the interactive client.
The [weapons specification](spec/spatial-weapons.md) describes lock, 16 starting
missiles and damage; the [enemy specification](spec/spatial-enemies.md) records
the recovered AI, hostile fire, native comparisons and remaining limits.
[Type-3 guards](spec/spatial-guards.md) use the recovered waypoint, braking and
firing state machine; “fighter” and “guard” are descriptive UI names.
[Type-1 and type-4 NPCs, linked objects and hostile missiles](spec/spatial-raiders.md)
record their recovered phase transitions and evidence limits.
[First-stage setup and spawning](spec/spatial-mission.md) documents the default
mission mode, including a controlled first-stage victory and transition compared
with the DOS machine code, and the remaining differences.
[Mission verification map](spec/mission-verification.md) connects each part of
the reconstructed cycle to its implementation, native checks and limitations.
[Interactive session checks](spec/interactive-session.md) document the shared
GUI input and screen transitions and what their controlled tests cover.
The first-stage backdrop uses the recovered [DOS star projection](spec/static/starfield-rea-2026-10-28.md)
with generated star directions, so its star positions differ from the original;
[pickups and powered weapons](spec/static/pickups-rea-2026-10-28.md) use the recovered rules.
[Body collisions and recovery](spec/spatial-collisions.md) record the contact
rule, original RNG and precise timer/controller order. Guns and missiles remain
usable during the forced rotation.

For eight stationary training targets at different heights:

```sh
cargo run -p netwars-client --features gui -- --flight-practice
```

The earlier four-player planar combat prototype remains available:

```sh
cargo run -p netwars-client --features gui -- --planar
```

A/D or Left/Right turn, W or Up accelerates, S or Down brakes, Space or Enter fires, +/− changes
radar zoom, and R starts a fresh match. Choose **Start Match** in the opening
menu. Esc pauses/resumes, M mutes, and the menu supports keyboard and mouse. The HUD shows shields, player scores and
the result after the final shots resolve. Three bots control the other ships.

```sh
cargo run -p netwars-client --example headless_match
./tools/ir/check.sh       # generation drift + Lean/Rust comparisons in debug/release
cargo test --workspace  # Rust tests; no Lean installation required
```

The v2 arena wraps at its edges (8,192 × 8,192 world units). Ships coast with
inertia, accelerate up to 600 units/s and brake independently of heading. The
radar, bots and collisions use the shortest distance across each edge.
Previous modern-ir v1 recordings retain their original physics.

The planar generated core supports four ships, sixty-four projectiles, deterministic
collision ordering, damage, historical ownership and persistent player scores.
See [the IR documentation](docs/ir-slice.md) for architecture, semantics and exact
evidence limits. Compiler correctness and DOS fidelity have not been proved.

Rust 1.88.0 and Lean 4.31.0 are pinned. Install Elan for Lean commands. Generated
Rust is committed, so playing requires only Rust. To change the 3D flight rules, edit
`lean/NetWarsIR/Spatial.lean`; spatial weapons and enemies are in
`Missile.lean`, `Enemy.lean` and `Collision.lean`. To change planar combat rules, edit
`lean/NetWarsIR/CombatRules.lean` and run `./tools/ir/generate.sh`.

Record or replay a **planar** interactive session (3D recording is not implemented):

```sh
cargo run -p netwars-client --features gui -- --planar --record out/session.nwr
cargo run -p netwars-client --features gui -- --replay out/session.nwr
cargo run -p netwars-client --bin netwars-match -- verify out/session.nwr
```

F5 saves a checkpoint, F6 loads it in live mode, and F9 saves an active recording.
Recordings also save at round completion and normal exit. See
[checkpoints and replays](docs/recording.md) for headless recording, resume, format
versioning, compatibility checks and evidence limits.

Planar shots, hits and ship destruction have event-driven vector effects and
synthesized sound. The menu includes volume, controls, pause/resume and replay rewind. On
Linux, install `libasound2-dev` (Debian/Ubuntu) for GUI audio linking; headless
commands keep their dependency-free simulation path.

The earlier hand-written prototype kernel remains a regression implementation.
Its Charon/Aeneas extraction tools are optional, and its old replay/snapshot
format is separate from the new combat state. Networking is not yet implemented. The [original plan](NetWars_Lean4_Rust_Plan_v0.1_UA.md) and historical
handover describe earlier milestones; the IR documentation describes this path.

## License

The code in this repository is available under the [MIT License](LICENSE). The
license does not cover NetWars itself: the original game, its name and its data
belong to their owners and are not distributed here. The reconstruction is based
on disassembly and decompilation of the DOS executable; see
[reference rights](references/rights.md) for what was taken from it.
