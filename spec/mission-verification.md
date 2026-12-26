# First-mission verification map

This maps the reconstructed single-player mission to executable evidence. It
does not claim that the whole DOS game, every input sequence, or the original
hardware has been reproduced. The native comparisons use the locally derived
DOS v2.06 MZ with SHA-256
`eca3ef16f425e901534b8b0ace0e2a07631b267d859bb48ddbf436b08e7faea4`;
the original executable and model assets are not distributed here.

| Requirement | Implementation and evidence | Boundary |
| --- | --- | --- |
| Lean IR to Rust | The spatial, enemy, missile, collision and mission rules are typed Lean IR, emitted by `SpatialRust.lean` into `netwars-spatial`; `tools/ir/check.sh` checks generated files and differential tests in debug and release. | The Rust scene and UI orchestrate those generated operations; compiler correctness is tested, not formally proved. |
| Original binary analysis | REA observations and addresses are linked from the [mission](spatial-mission.md), [raider](spatial-raiders.md), [timer](static/timer-rea-2026-10-28.md), [world](static/world-scene-rea-2026-10-28.md), and [line graphics](static/wireframe-rea-2026-10-29.md) reports. | The native harness supplies controlled state and input; it does not reproduce the unmodified DOS process startup. |
| AI types 1 and 4 and linked objects | `check_mission_raider_traces.py` compares 527,417 state fields across 2,048 consecutive updates. The selected stage traverses phases 0–4 for both types, including type 4 destroying and type 1 carrying away an object. | The zero-linked scenario is injected; these scenarios do not cover all possible states. |
| Later stages | `check_later_stages.py` compares the selectable levels 1–3 and 5–7 without input, stages 12, 13, 14 and 16 with four, five, six and eight enemies at once, and an autopilot campaign that wins twenty stages in five runs of four (stage numbers start at 0). | The crowds and the campaign refill shields and missiles before every update. The campaign is compared while recording only, not by the Rust tests, because its autopilot uses floating-point angles. |
| Spawning and 3D flight/world | `check_mission_setup.py` and `check_npc_spawn.py` compare original setup and spawn routines; the consecutive trace checks movement, projectiles, pickups and object state. The [world report](static/world-scene-rea-2026-10-28.md) describes the observed scene submissions. | The bounded inspected scene path did not establish a separate terrain mesh. Original graphics and fonts require a verified local image; fallback assets differ. |
| Victory, loss and transition | `check_mission_trace.py` compares 1,382,647 fields over 4,795 updates: the first stage ends in victory at tick 648, advances to the next stage, and a separate run reaches death, prompt and acknowledgement. `check_mission_entry_trace.py` also starts from the original new-game entry and checks 210,224 fields over 712 updates. | Inputs are recorded or controlled, some DOS services and rendering are intercepted, and the loader correction described in the [hostile missile report](static/hostile-missiles-rea-2026-10-28.md) is applied. |
| Timing and input | `check_timer_wait.py` and `check_timer_entry.py` execute the native timer instructions under supplied schedules. `check_mission_timed_trace.py` replays the completed run through the interactive client's shared input translation, host frame sampling and LMB/RMB weapon edges against DOS state. `spatial_controls` tests cover short clicks, introduction acknowledgement and keyboard/mouse steering. | Interrupt schedules and device states are synthetic. Physical keyboard/mouse delivery, VGA retrace, wall-clock pacing and actual speaker playback are not verified by these checks. |
| Visible frames | Native raster instructions are compared with 640×350 GPU captures, including mission, intro, interstage, title, selector and menu. The [line graphics report](static/wireframe-rea-2026-10-29.md) records 88 sampled line-mode frames and corresponding limits. | DOS formatting and some video services are substituted; sampled logical pixels are not proof of all frames or physical VGA output. |

## Recorded evidence for NW-O-001

`tools/oracle-adapter/record_mission_evidence.py` reruns the mission-state and
frame comparisons and writes
[`oracle-0002.json`](../evidence/manifests/oracle-0002.json), but only if they
all agree. The manifest pins the DOS image, scripts, inputs and retained
observations by SHA-256. The claim passes when none of those files has changed
since the recording and the Rust tests still reproduce the retained ticks.

The recording compares every update; the tests, which also run in CI without the
DOS image, compare only the retained ticks. The 33 frames need a GPU and are not
part of the claim. After changing a pinned file, record again:

```sh
uv run --no-project --with unicorn python -B tools/oracle-adapter/record_mission_evidence.py
```

The oracle scripts need the verified local image and Unicorn; the retained Rust
fixtures and regular workspace tests do not. See the linked reports for exact
scenario setup, original addresses, REA evidence IDs and further limitations.
