# First DOS mission: reconstructed start and spawning

Run `cargo run -p netwars-client --features gui` (or add `-- --flight-mission`)
for the first-stage reconstruction. The original stage selector initializes `bf88` to
0 (REA `ev_23a2b28471c62a5aa06759ec6e5ce9f456e7ec8e80b36b7861927b1617d91d4c`).
At that stage DOS initializes six linked objects, four available NPC slots,
eight type-1 enemies in the quota, and 32 player shields. It starts with no
spawned enemies. The first spawn occurs after the update counter reaches 64;
the spawner runs before the NPC update, so that NPC moves in the same tick.
The spawner scans for the first free slot, selects the first positive quota in
cyclic order, and decrements it. When no linked objects remain, it still consumes
the chosen quota but spawns type 4 in its attack phase.

The four spawn positions are player position plus or minus the player's right
or up axis multiplied by 2^16, cycling in that order. The original retains the
NPC slot's basis and angular rates on reuse, and wraps 64-bit position arithmetic.
Stage setup and the selected slot's spawn decision are typed IR in `Enemy.lean`,
generated into `netwars-spatial`; the host selects the first free slot in the
stage limit and preserves native update order. An NPC corpse leaving its slot or
a type-1 carrier escaping decrements the remaining count. The original loop
tests that count at the top of the next update; this mode displays sector clear
when it reaches zero while shields remain positive. The interstage screen gives
the recovered bonus and shield refill, and Enter or a fresh left click proceeds
to the next stage; R restarts the session. The interstage display shows one
rotating linked-object model for each survivor, with recovered placement and
orientation. Text uses locally loaded DOS glyphs when available; controlled
logical-pixel comparisons of these screens are described below.

The game awards 100, 150, 200 or 400 points for gun/missile kills of enemy
types 1–4 and 25 points for shooting a hostile missile. Ramming a ship or a
carrier's escape does not use those player-kill awards. On completion, the
bonus is `remaining_objects * (stage + 1) * 1000`; shields gain 8 up to 32.
Original score addition uses signed 32-bit arithmetic and subtracts 1,000,000
once only when the result is greater than 1,000,000. The next stage restores
all six objects every fourth stage; otherwise surviving objects persist, but
are initialized at their home positions. The original resets NPC slots and
missile active flags while keeping local and hostile gun projectiles, ammunition,
power counters, pickup cycle and RNG state. The host models these retained and
reset fields. The GUI shows the four enemy records and spinning models on the
stage-intro screen, and applies the original model and player orientation
updates once per displayed frame before the player acknowledges it. When a
verified local image is unavailable, it uses host-rendered glyphs.

## Evidence and checks

`check_mission_setup.py` executes the original instructions `0x11bf4..0x11ce3`
in Unicorn and stops before the stage-introduction screen. Across **252** stage
and linked-count inputs, DOS, executable Lean IR and generated Rust match.
`check_npc_spawn.py` executes original `0x15d86`: **2,048** varied single-slot
cases match DOS, Lean and Rust, including cyclic quotas, full/empty slot bounds,
retained basis/rates, signed axes and wrapping positions. The derived MZ loader
does not modify bytes in either tested code interval. The fixture tests retain
252 stage and 96 spawn observations without requiring the DOS binary. Client
tests cover the 64th tick, immediate NPC update and both removal paths. These
are isolated native and host integration checks; the controlled consecutive
mission-loop trace below provides a wider, separately bounded check.

The host uses the standard PC BIOS timer period (about 18.2 Hz), based on the
[recovered timer hook](static/timer-rea-2026-10-28.md); full-game wall-clock
behavior has not been measured. The GUI applies the original intro's per-frame
player rotation while waiting for acknowledgement, but its frame cadence is a
host approximation. Composed logical frames have been compared as described
below; physical VGA output, exact PC-speaker output and whole-game RNG remain
unverified. Score-name
entry and the isolated score-file layout are implemented as described below.
Mission sound uses locally loaded
original PIT sequences with an approximate square-wave renderer; without the
original image it uses synthesized fallback effects. The mission radar uses the recovered
grid and contact projection and original logical marker pixels; object meshes are loaded from a verified local
image when available, as described below.
The mission backdrop uses the original [star projection](static/starfield-rea-2026-10-28.md) with generated star directions;
the separate [world-scene analysis](static/world-scene-rea-2026-10-28.md)
documents which 3D geometry the normal game-loop path submits for drawing.
The first mission now includes [pickup spawning, collection and weapon/boost effects](static/pickups-rea-2026-10-28.md),
with remaining shared-RNG and full-game limitations documented there.

The normal-color mission HUD places the score at center-relative `(160, -160)`;
while shields remain positive it also shows remaining missiles and active gun
and thrust enhancements at vertical offsets -144, -128 and -112. REA observations
`ev_10b6f23ed739a8f1611b970574db1d5b4a73a18c377324678c57f8895b5082d5`
and `ev_a31469cbf74e68cd6de541be0ecb8f046bbecf5cbf5588de36852bb9be34c706`
cover the original HUD and text renderer. `check_mission_status_text.py`
compared 704 synthetic states (2,369 text calls), and
`check_mission_status_trace.py` compared 2,832 status calls in 1,416 controlled
mission frames including a 648-frame victory. The checks intercept calls before
font rendering and replace DOS formatting with the observed format strings;
the optional cloak indicator and complete VGA output are not verified.
The last battle frame retains the score and ammunition from before interstage
awards. F1 toggles the host help overlay, initially hidden in mission mode.

Transient notices share `bfaa` (message pointer) and `2b82` (remaining frames).
The main loop displays the current notice only with positive shields, then
decrements its timer; collisions, missile events, linked-object events and
pickups may replace it before drawing. REA observations
`ev_206968bc1b0b4d988fc59f50e11a6cf4e789c42f9a43f9a901ecd53352d84447`,
`ev_1da7385d1f4a09a7f7baf98d6070050fe4976756e6965fcfdbbba5e0a8ee4caa`,
`ev_6ce73545bbd6d8eeeafc51d3d478000264f89e1f351ec30c7a4005f1e28986f8`
and `ev_13a8242985852e1f12362798425b708dc8330ee28d382e3f200003f1948164db`
cover the pointer references and collision, player-missile and pickup writers.
`check_mission_notice_trace.py` matches notices over 3,706 controlled frames;
`check_mission_notice_inject.py` matches 336 more frames for all four pickups,
a collision, and concurrent launch, collision and pickup input. The latter
confirms that collision immunity prevents the same-frame pickup. Original
text calls are checked before font rasterization; GPU scaling and actual
display timing remain approximations.

The introduction uses the original enemy names, quotas, speed, turn and shield
values, and the interstage screen shows the completed level, surviving-object
bonus factors and post-bonus score. REA `ev_a837edc24b04a6b75f96b688103263bf8d252c6f494aa71520d7d56529f06629`,
`ev_d75a52dd6e73d271783ca067194da0a7853a94390221b9cdd20d5d668eace19b` and
`ev_a2eefc00a396def2f4d22fb419a97ee06d509dd6ee9703a098923dc53fe03c6f`
show both stage routines and the vector quantity renderer. The
`check_stage_text.py` oracle matches 3,280 text calls across 215 controlled
inputs, including both vector passes for each introduction quantity. Calls are
intercepted before rendering and the DOS formatter is stubbed from the observed
formats; rasterization, timing and whole-screen VGA output remain unverified.

For the death path, REA `ev_93b728c5edb2ec1830df0eee4f3a873c17da2989a955bc95aff22e2bdabb4410`
shows that keyboard attitude updates and rotation continue after shields reach
zero, whereas throttle, firing, velocity correction and position integration
are gated by nonzero shields. `0x14761` decrements the positive death counter
and clears acknowledgement inputs; once it is nonpositive, score and input
determine the exit. Other simulation routines continue during the countdown and
while awaiting acknowledgement. After the countdown, a score strictly greater
than the lowest entry in the high-score table exits automatically; otherwise a
fresh Enter or left mouse click acknowledges the prompt. The original defaults
to ten scores from 1,000 through 10,000 in ascending order, and inserts ties
after existing equal entries (REA `ev_a9bac6b84489ea4615586bab704fc7ff5f538b07fc7f26be7c644b7bc52d30fe`,
`ev_15170429ec83188585abd1fe1d921bc55f7ef43bea96278d48756f198a8ef6dc`).
Lean IR and Rust implement the countdown, exit decision, score insertion,
initials editing and level-selector keyboard transitions. The client shows an
initials prompt for a qualifying score, then the title/high-score carousel and
level selector. The GUI also starts at this carousel, initially on the title.
Committing the initials copies them into the table and resets the finished
game's score, as in the original. It saves its own score file using the original
40-byte score and 40-byte name layout; the default path is separate from the
original game's `HISCORES.DAT`. On macOS the
default is `~/Library/Application Support/NetWarsEd/scores.dat`; on Linux it
uses `XDG_DATA_HOME` or `~/.local/share`, and on Windows it uses `APPDATA`.
`NETWARSED_SCORE_FILE` overrides the path. Malformed or externally changed
files are not overwritten. Input currently supports printable ASCII initials;
the original's extended DOS character set remains unimplemented. The title and
score screens include the single-player menu and its line and polygon graphics modes.
The title and selector use locally loaded
original models when available, and rotate both the models and the observer.
The title and score screens alternate after the signed timer counter exceeds
200; the host approximates the BIOS timer phase with elapsed frame time.
The separate four-type preview
retains its immediate defeat freeze.

The original `4761` draws centered `Game Over` each dead frame and adds
`Press ENTER to restart` only when the countdown has expired and the score does
not immediately qualify for the high-score path (REA
`ev_e75ea52f6b8fa9ba2cf0e1f2c0067a4eebc62525be3e29e8c692f71d0fd3b65e`).
The Rust scene preserves the pre-reset death frame even when acknowledgement or
a high score restores shields. `check_mission_bitmap_text_trace.py` compares
all intercepted `8bce` bitmap text calls across 3,706 controlled mission frames,
including the loss countdown and first restart-prompt frame: 8,469 calls match.
This comparison stubs the DOS formatter and does not cover vector glyphs, VGA,
the post-exit menu or optional cloak mode. Prototypical labels over mission
enemies and pickups are absent; preview-mode labels remain available.

`check_death.py` compared **522** DOS, Lean and Rust results with zero
mismatches: 512 state-fed dead-controller steps and ten countdown boundaries.
The original text-drawing routine is intercepted and the score/acknowledgement
branches are deliberately excluded from that check. `check_death_resolution.py`
separately compared **602** original DOS, Lean and Rust cases for countdown,
acknowledgement, strict score thresholds and score insertion, with no mismatches.
It intercepts text, input initialization and name entry. Retained fixtures and scene integration
tests cover the countdown, rotation, disabled actions, continued spawning and
continued updates after the prompt.

The `8bce` text renderer reads 256 eight-row glyphs from `DS:3332` in the
verified local image and uses the high bit for the leftmost pixel. Underscore
overlays the previous character cell; centered text is aligned in whole byte
columns. REA `ev_fe7e64e212f27d3b4fe8865ff62d49487464931536d585b14468ea01a218b80d`
records the instruction sequence. The GUI uses these locally loaded glyphs for
normal mission bitmap text, scaled from the 640×350 logical screen; it uses
the host font if no verified image is present. `check_classic_font.py` compares
1,052 inputs, 58,240 row masks and 112,096 expanded logical pixels against the
original CPU instructions with zero mismatches. This excludes negative-color
inversion, VGA hardware, clipping, vector glyphs, scaling artifacts and actual
window screenshots; no original glyph data is included in test fixtures.

`cargo run -p netwars-client --features gui --example mission_gpu_smoke --
out/verification/gpu-smoke` renders the same command buffer as the interactive
client into a 640×350 GPU framebuffer, using the verified local image. A
controlled 648-tick victory, interstage, next introduction, maneuver and
2,290-tick defeat plus postgame screens produced fourteen frames on macOS. The check compares
several bitmap-label regions pixel-for-pixel with the locally loaded glyphs and
asserts the presence of model, radar and instrument regions. The PNG output is
the application's own framebuffer, not a desktop screenshot. Inputs are fed by
the recorded controller. The same run loads mission tone buffers through the
audio backend and exercises its clock while muted; it does not verify OS
keyboard/mouse delivery, audible playback, wall-clock timing or pixel equality
of the complete VGA frame.

Postgame evidence: `check_initials_edit.py` compares 1,552 keyboard/length
cases across original `52e8`, Lean IR and Rust, and checks the original's
initials copy and score reset on commit. `check_level_select.py` compares
556 keyboard transitions through original `4110`, Lean and Rust.
`check_highscore_names.py` compares score/name shifts in 410 tables, including
ties; `check_postgame_text.py` compares 1,870 text calls in 82 inputs.
`check_title_cycle.py` compares 1,618 original `55b7` timer transitions with
Lean and Rust, including signed wrap boundaries. `check_title_queue.py` compares
2,016 title model queues across 224 frames of original `4fbd` with the client,
including returns from the selector after 1, 7 and 32 frames. These compare
geometry and call placement before VGA rasterization,
not real-time interrupt phase, audio or the enclosing top menu bar (REA
`ev_c7538ba7cb952eda28087da559a922a3dc5e4681afe45f1d7fff5249871802e7`).
`check_level_selector_queue.py` compares 128 consecutive selector frames and
1,227 projected model faces against original `4110`, with text, rasterization
and audio suppressed. Both rotations use the existing Lean-generated routines;
the model itself is loaded only from a verified local image.
`check_postgame_frame.py` extends this to composed logical pixels against the
actual Rust GPU renderer: three title frames, three selector animation frames,
eight frames stepping through all levels, one score table, and three initials
screens with different ranks and text. All **18 frames and 4,032,000 pixels**
matched. The check executes original `4fbd`, `4110`, `5203` and `52e8`, while
substituting observed DOS formatting and supplying controlled input. It
excludes the enclosing postgame menu bar, unmodified startup, physical VGA,
audio, real input delivery and timing. This comparison exposed a one-pixel
offset in the GPU-drawn selector and initials lines; they now use the original
logical line rasterizer. The title and selector routines were re-examined in
REA evidence `ev_657c277a79e0dfc9dcc1dc40771412e062a62401dd205ae036600e9ebd06ee22`
and `ev_75ec3b17c78709cbac76d127aa5a38fe7551a50cd8336ca62e1be7a90d74bf9c`.
`check_classic_menu.py` compares **2,512** consecutive key and pointer events
through original `582a` with the Rust single-player menu, including submenu
selection and settings; all **52,752** state fields matched and the complete
asset-free event trace is retained as a regression fixture. The game, control,
sound and line/polygon choices are connected in the GUI. `check_classic_menu_frame.py` also compares the title with the
closed menu and each of its nine highlighted submenu items: **10 frames and
2,240,000 pixels** match. Original `4fbd` and `582a` execute; the help prompt is
invoked separately, and full DOS startup, actual input delivery and VGA are
outside this comparison. The client retains its convenience click on the title
body to start selection; the original outer loop handles that input differently.
The separate [line-graphics evidence](static/wireframe-rea-2026-10-29.md)
documents original edge selection, draw ordering, HUD and full-frame checks.
`check_score_file.py` compares 200 synthetic 80-byte save payloads from original
`55e4` with the client format. REA observations
`ev_a8d81c867f347189d93d64e419ac0b460472fd2a8e96f337f44f25ee195c1717`,
`ev_8f93196339c1e6e7a9811107ef8e409bf8226223cafbbd2c3d4ee7f3ae6612b1`,
`ev_87ce10a7de910829766645177a79a465d319574bafda80a98e482e1d2dcf5f0a`,
`ev_7d78f7e1063bb25b5b41b745b5ddef2da914a97badcc6624658a7998a93eb07d`, and
`ev_c1b234b6162ccaf95b33591e0179da12ab3adaa524a54221796026ec648bfc24`
cover these original routines. Graphics, file services and input were stubbed in
the respective isolated probes; the actual OS keyboard and file dialogs were
not part of those comparisons.

The original `6a2a` renderer selects local vector glyph polylines for digits and
uppercase letters, shifts their coordinates and submits adjacent points as
lines; `6b37` centers strings and advances even for unsupported glyphs (REA
`ev_455a9a5a618f1a9670caf5988362874b2d3c3b97e47204c0dfc362acbb650446`,
`ev_a2eefc00a396def2f4d22fb419a97ee06d509dd6ee9703a098923dc53fe03c6f`).
The intro quantities and HUD's V and S glyphs now use that data from the same
verified local image. `check_classic_vector_font.py` matches 22,190 original
line calls across 1,126 inputs, `check_instrument_glyphs.py` matches 2,200
calls across 200 HUD states, and `check_intro_vector_text.py` matches 5,136
calls across 100 quota combinations. These intercept line calls before VGA;
the separate [vector raster checks](static/world-scene-rea-2026-10-28.md)
cover logical line pixels, while whole-screen VGA output remains unverified.

`check_interstage.py` compared **1,677** DOS, Lean and Rust cases for score
addition, gun/missile kill awards, intercepted missile awards, stage bonus and
shield refill, and enemy/object slot resets. The original score text formatter
is intercepted; the native stage-to-stage path is additionally exercised in the controlled
consecutive trace described below, with video and text rendering suppressed.
Retained fixtures and scene tests cover the score and transition, resource
persistence, and every-fourth-stage object restoration.

### Stage-intro orientation

The original intro procedure `4c8a` rotates the player right/up basis by -16
angle units and recomputes up from forward and right once per displayed frame;
it checks the acknowledgement only after that update (REA
`ev_63165382d8142acba5469ee72d95f4a726f0609c5f3b69283ae3a439e7b26364`,
`ev_a837edc24b04a6b75f96b688103263bf8d252c6f494aa71520d7d56529f06629`).
`check_stage_intro.py` executed 512 state-fed frames through the original
procedure, including input acknowledgement, and DOS, Lean and Rust matched.
The GUI applies the same IR operation while showing the four enemy records.
Original code synchronizes display using VGA retrace (`ev_51d93d6cbfed39e37bae3b7f2594eff3301bb3166f0973edf70d5ea260eb29ef`);
the GUI uses its current display-frame cadence, so wall-clock timing is not
claimed to match. Headless callers may apply `stage_intro_frame` explicitly.
The same routine also spins a separate presentation model and places four
projected models at screen centers y=79, 143, 207 and 271. When no linked
objects remain it selects the alternate type-4 model. `check_intro_queue.py`
compares **256** consecutive frames from the native routine and actual Rust
intro renderer, including both zero and six remaining linked objects; all
1,024 individual model queues match before VGA rasterization. Text, startup,
sound and original wall-clock cadence are outside that check.

### Runtime model scales

The original startup routine `0x118e6` writes model exponent 1 into the NPC
model headers at `5854`, `5cfa`, `61a0`, `6646`, `6aec` and the linked-object
model at `86d0` (REA `ev_3756b3c5acbaf0fa230609f0c2af634d7d779b7415826c7eac1cb5901bed1d55`).
Their pristine file values are 0. Earlier isolated NPC and linked-object
oracles used those pristine values, so they establish only model-0 behavior,
not the initialized game. Enemy and linked-object range calculations and gun
collision in the client now use exponent 1; pickups, practice targets and
missiles retain their respective model-0 paths. On lethal missile or ram
contact the native code copies the enemy model exponent into its explosion
scale (REA `ev_6bd87660c0af79a1fea8d9d7136834c2fbd9702e3ccbe351f955ff0404d95713`,
`ev_d917920bab835b9632a23777f4788d498817a8a500424bb828ceaa7e4d76eca9`).

`check_live_models.py` initializes these model headers as startup does, then
compares 681 isolated original NPC, linked-object, ram, and gun-boundary observations
against executable Lean and generated Rust; all match. The oracle suppresses
rendering and does not validate the complete initialized game loop, rendered
model geometry, or every acquisition and collision path.

### Consecutive original-loop comparison

`check_mission_trace.py` executes the actual main-loop instructions
`0x11dc6..0x11eba` repeatedly with persistent DOS memory, rather than calling
one freshly reset routine at a time. It compares player flight, live NPC and
linked-object states and ownership, active missiles and projectiles, hit
points, shields and resources, score, spawn quotas, shared RNG and countdowns
with the Rust mission scene after every update. The five controlled scenarios
made **1,382,647 field comparisons across 4,795 simulation ticks and one
interstage transition**, with no differences:

- 1,024 ticks from the reconstructed first-stage setup with idle controls;
- 512 ticks of acceleration, turning, pitch, gunfire and missile requests;
- 256 ticks with an injected type-2 enemy, including lock, missile launch,
  gun hits, its destruction and the 150-point award;
- a complete first-stage run from the reconstructed normal initial state,
  using a recorded control sequence generated by a deterministic controller.
  The saved input sequence is replayed unchanged, avoiding cross-platform
  differences in the controller's floating-point steering. At tick 648 the
  eight-enemy quota was exhausted and the remaining counter reached zero with
  the player alive. DOS and Rust both awarded a 4,000-point bonus for four
  remaining linked objects, raising the score from 800 to 4,800 and shields to
  32. The harness then acknowledged the actual DOS interstage routine, executed
  the original stage-2 setup and intro, and compared 64 further ticks including
  its first spawn;
- an idle first-stage run through lethal damage at tick 2,226, the death
  countdown, prompt at tick 2,290 and acknowledgement at tick 2,291, including
  the original high-score routine with a nonqualifying score of zero.

The native setup is manually initialized to the same reconstructed stage-0
state and RNG seed, rather than reached through the full DOS startup and intro.
It executes the original loop and game routines but suppresses renderer and
text-only functions, and disables drawing within `082c` while retaining its
projection and collision logic. It supplies a key at the original interstage
acknowledgement and executes one intro frame before the first sector and nine
before the second through the original `4c8a` routine, with video and text
calls intercepted. It restores the original `POP BP` byte at
`0x166ee` after the derived-image relocation error described in
[hostile missiles](static/hostile-missiles-rea-2026-10-28.md). The complete run
verifies controlled victory and loss paths and one transition; it does not prove
unmodified startup, VGA, audio, real-time BIOS timing, or all possible missions
and inputs. `check_mission_trace_queue_enabled.py` reruns the same five scenarios
with native model, projectile and explosion projection and queue construction
enabled: all 1,382,647 field comparisons still match, including the shared RNG.
`check_mission_trace_polygon_enabled.py` goes further, executing native queue
dispatch and scan conversion for 14,794 polygons and 389,850 scanline calls
across the same scenarios; the compared state still matches. The final VGA
scanline writes, point/line drawing and text are stubbed, so not all rendering
effects are covered. The Rust test `dos_mission_trace` retains sampled native
observations and runs without Unicorn or the original executable.

`check_mission_entry_trace.py` separately starts at original `1b57`, before the
new-game resources and ship are initialized. It deliberately dirties shields,
ammo, weapons, score, objects, position and velocity, then executes original
`3cd5`, linked-object setup, stage setup and one intro frame before replaying
the full controlled victory and transition. All **210,224** observed fields
match Rust over **712** ticks. The level and preceding menu state are supplied;
mouse reset, formatting, rendering, timer interrupts, BIOS and original process
startup are suppressed. REA `ev_4968862f628cf1e0425097631b164333b643c50a274b1565ba12f407c36b2076`
shows the new-game flight and shield reset.

`check_mission_timed_trace.py` replays the same complete input sequence through
the interactive client's shared control-frame translation, frame clock and
weapon-edge queue, including LMB gun and RMB missile requests, using varied synthetic frame
durations, a nonzero initial timer phase and immediate updates after both
intros. It compares **210,224** fields with the original new-game entry,
mission loop and stage transition across **712** updates, with no differences.
The frame schedule and control states are supplied by the harness: it does not
test delivery of real OS keyboard/mouse events or actual BIOS/VGA timing.

This trace exposed shared display countdown `2b82` updates missing from the
client. The original sets it to 16 for a hostile missile launch, player missile
launch or no-lock request, type-1 attachment and escape, and type-4 destruction of a linked object (REA
`ev_1059457a67f85c47dea296d80852a077e521ea4b9fd661e503202f296ee77456`,
`ev_533f4003c39a35afbbf6fc28b3bc2bdcf3e0562fc4043fc8595709ff179ba0dd`,
`ev_87df4b17a8b69d523ca1223b677df861925f98e18533e4e5f6f57f9e31ff463b`,
`ev_d7a1883af2fb279953401c0ad54a50d4a1968fcd4a6d4b9ba716f3242ed028d8`).
Pickup collection sets it to 32 (`ev_d78e1906f79607427afb904b37604d715654b5684333e457e7a93be4c2f02286`).
The main loop decrements it only when the player is alive; the Lean-generated
notice operations and Rust scene now reflect that order.

The original next-stage setup instruction `0x11d11` also clears the shared
notice timer before play resumes (REA `ev_3756b3c5acbaf0fa230609f0c2af634d7d779b7415826c7eac1cb5901bed1d55`).
This reset is now represented in Lean IR and used by the Rust scene.


### Locally loaded DOS models

The `082c` renderer reads the model vertex count at model offset `+2`, face
count at `+4`, 16-bit right/up/forward vertices from `+6`, and fixed 14-byte
face records from `+0x126` (REA `ev_639fe578ac8356f0d23b28a5a0dd119c4e13c7e4b305763e3d2874f1e84c6ae7`).
The orientation matrix uses entity right/up/forward basis vectors (REA
`ev_62b52e42de5095e220f5b0d8e9c405ee20ce9850804afa9d2eb14abec90f71cd`).
Source model pointers are recovered from spawn, hostile/player missile launch,
pickup and linked-object routines. `check_classic_models.py` compared Rust's
loader against the local v2.06 image: 13 records, 205 vertices, and 233 faces
matched. No original executable, vertices or faces are distributed in this repo.

When the derived MZ exists at
`out/verification/rea-20261028/classic-v206-unpacked-analysis.exe`, or the raw
module at `out/unpacked-v206.bin`, the client verifies its SHA-256 and loads
those models at startup. `NETWARS_CLASSIC_ASSETS` can point to either verified
file; `tools/oracle-adapter/dump_unpacked.sh` creates the raw module from the
pinned original. Without a valid local image, the existing preview meshes are
used. The renderer uses the original model exponent and integer projection.
Controlled queue and composed logical-pixel comparisons are described above
and in the [line-graphics evidence](static/wireframe-rea-2026-10-29.md);
physical VGA output and all possible scenes remain unverified. The
mission camera follows the original player-relative projection as described in
[world scene](static/world-scene-rea-2026-10-28.md). The model extraction does not prove
whether additional map geometry exists. Synthetic preview landmarks are no
longer drawn on the mission radar.
