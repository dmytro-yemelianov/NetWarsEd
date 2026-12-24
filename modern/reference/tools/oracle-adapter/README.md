# DOSBox-X Startup-Capture Stand

Deterministic, input-free harness for launching the reference NetWars DOS binary and retaining a startup capture. It is **not** a gameplay or behavioral oracle: it does not inject, replay, or observe keyboard/mouse input.

## Requirements & Pinned Toolchain

- **DOSBox-X**: `2026.10.01` (Formula bottled stable, macOS Apple Silicon)
  - Verify via `dosbox-x -version`
- **FFmpeg**: `9.0.1` (used for lossless final-frame and sample extraction)
- **Reference Binary**: NetWars v2.06 English (`netwars.exe`), SHA-256:
  `cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967`

## Configuration Discipline

The emulator configuration is pinned in `dosbox-x.conf`:
- `core = normal`
- `cputype = 486`
- `cycles = fixed 10000` (strictly fixed — never `auto` or `max`)
- `machine = svga_s3`
- `output = surface`
- `nosound = true`
- `synchronize time = false`

A floating cycle count or host time synchronization can destroy reproducibility. Fixed cycles constrain one source of cadence variation, but by themselves do not establish tick-level deterministic execution; repeatable retained captures are still required.

## Pre-flight Integrity Check

`run_scenario.sh` enforces cryptographic validation of `netwars.exe` against `references/manifest.yaml` before every run:
```bash
EXPECTED_DIGEST="cca1f5799d49604a0029c2bac2b1ab29571722ddebe897e78e5b0c6d8eeda967"
```
An oracle run against an unverified binary is rejected immediately.

## Startup-capture repeatability check

The only accepted descriptor *shape* is `scenario_kind: startup_capture` with `inputs: []`; the checked-in `scenarios/idle_10s.txt` uses that shape. Any descriptor containing requested input, an unknown field, or another scenario kind fails before DOSBox-X is launched. The retained filename is historical; its descriptor is now explicitly a 12-second startup capture.

Two startup captures may be compared for repeatability of this fixed launch sequence:

```bash
./tools/oracle-adapter/run_scenario.sh scenarios/idle_10s.txt out/run-a
./tools/oracle-adapter/run_scenario.sh scenarios/idle_10s.txt out/run-b
diff -r out/run-a out/run-b
```

Expected result: clean exit with zero diff.

This does **not** establish controls, movement, firing, cooldown, projectile physics, collisions, damage, map dimensionality, or equivalence with a new implementation. Historical outputs and manifests remain historical records; this adapter does not promote them.

## Failure policy

The runner fails closed if the output destination already exists, DOSBox-X exits unsuccessfully, no AVI is produced, FFmpeg cannot extract the final frame, or the final frame is empty. It prints success only after a non-empty AVI-derived final PNG exists. Each invocation uses run-owned staging paths and never deletes global `/tmp` symlinks.

`NETWARS_ORACLE_REFERENCE_EXE` is an optional path used instead of the local archive/reference copy; its SHA-256 is still checked against the pinned target digest. It exists to make isolated harness testing possible and does not bypass provenance validation.

## Isolated machine-code comparisons

Separate Unicorn probes execute selected original routines against the exact
unpacked analysis MZ. They do not launch DOSBox or establish full-game timing:

- [Flight](flight_probe.md): normal controller and arithmetic.
- [Weapons](../../spec/spatial-weapons.md): missiles and model-0 gun contact.
- [Enemies](check_spatial_enemies.md): type-2 AI and hostile projectiles.
- [Type-3 guards](check_spatial_npcs.md): waypoint steering, braking and fire.
- [Body contact/recovery](check_spatial_ramming.md): ram damage, original RNG and
  normal-keyboard forced rotation. The retained numeric fixtures run in ordinary
  Rust CI without reference binaries.
- [Hostile missiles](../../spec/static/hostile-missiles-rea-2026-10-28.md):
  original type-1/4 missile creation and movement; includes the explicit
  derived-image epilogue relocation correction used by the probe.
- [Mission setup and spawning](../../spec/spatial-mission.md): run
  `check_mission_setup.py` and `check_npc_spawn.py` with Unicorn 2.1.4,
  a built `netwars_ir` executable and Rust `probe` example. Both use the
  pinned derived MZ and compare original machine code with Lean and Rust.
- [Timer hook](../../spec/static/timer-rea-2026-10-28.md): `check_timer.py`
  executes the original vector setup and interrupt handler with simulated DOS
  vector services and sound disabled. Build `cargo build -p netwars-client
  --example timer_trace`, then `check_timer_wait.py` compares sampled host
  scheduling with original reset, ISR and wait instructions under controlled
  simulated interrupt times; neither check measures actual wall-clock behavior.
- [Star backdrop](../../spec/static/starfield-rea-2026-10-28.md):
  `check_starfield.py` runs the original projection on the generated stars and
  compares it with Lean and Rust, intercepting DOS pixel drawing before clipping.
- [Mission reticle](../../spec/static/world-scene-rea-2026-10-28.md):
  `check_reticle.py` records original HUD line calls for both lock states;
  Rust tests compare the retained coordinates and colors without VGA emulation.
  `check_radar_blip.py` compares the radar projection with DOS, Lean and Rust;
  build `cargo build -p netwars-client --example mission_radar_trace` then run
  `check_mission_radar.py` to compare radar calls on controlled mission frames.
  `check_hud_velocity.py` compares pre-correction velocity projections with
  Lean and Rust. Build `cargo build -p netwars-client --examples`, then run
  `check_instruments.py` and `check_mission_instruments.py` to compare the
  original and Rust gauge lines in synthetic and consecutive mission states.
  `check_mission_status_text.py` and `check_mission_status_trace.py` compare
  score, missile and power-up text calls, including the final battle frame.
  These checks stub DOS formatting using the observed format strings; they do
  not compare font pixels, optional cloak, or transient warning messages.
  `check_mission_notice_trace.py` and `check_mission_notice_inject.py` separately
  compare transient notices in controlled mission and injected collision/pickup
  frames, including replacement order and expiration before font rendering.
  `check_mission_bitmap_text_trace.py` compares all intercepted bitmap text calls
  across those mission scenarios, including the loss countdown and prompt.
  `check_stage_text.py` compares the intro and interstage text calls for varied
  levels, quotas, surviving objects and scores, with the formatter stubbed.
  `check_classic_font.py` compares the local DOS bitmap font's row masks and
  expanded logical pixels with original `8bce` instructions; it requires the
  verified local image and does not export glyph data into fixtures.
  `check_classic_vector_font.py`, `check_instrument_glyphs.py` and
  `check_intro_vector_text.py` compare vector glyph line calls in isolation,
  in the HUD, and in the stage introduction, using the same local image.
- [PC speaker effects](../../spec/static/timer-rea-2026-10-28.md#pc-speaker-effects):
  build `cargo build -p netwars-spatial --example probe` and
  `cargo build -p netwars-client --examples`, then run `check_speaker_tick.py`,
  `check_speaker_tables.py`, `check_mission_speaker.py`,
  `check_speaker_sequence.py` and `check_mission_speaker_sequence.py` with Unicorn.
- [Death handling](../../spec/spatial-mission.md): `check_death.py` compares
  the dead controller and countdown against the DOS routines with text drawing
  intercepted. `check_death_resolution.py` compares the score-dependent exit,
  input acknowledgement and numeric high-score insertion with Lean and Rust.
  `check_initials_edit.py`, `check_level_select.py`, `check_highscore_names.py`,
  `check_postgame_text.py` and `check_score_file.py` cover postgame editing,
  selection, score/name association, text calls and the 80-byte save payload.
  `check_level_selector_queue.py` compares 128 selector model queues against
  the original, using `cargo build -p netwars-client --example level_selector_queue_trace`.
  `check_title_cycle.py` compares the title/score timer transition with Lean and
  Rust. `check_title_queue.py` compares nine title model queues across 224
  frames, including returns from the selector; build
  `cargo build -p netwars-client --example title_queue_trace`.
- [Distant-object markers](../../spec/static/world-scene-rea-2026-10-28.md):
  `check_distant_marker.py` compares original `8766` clipping and VGA bit masks
  with Lean and Rust; build the `probe` and `distant_marker_probe` examples.
  `cargo run -p netwars-client --features gui --example distant_marker_gpu_smoke`
  checks the five actual GPU pixels at 640×350.
- [Star pixels](../../spec/static/starfield-rea-2026-10-28.md):
  `check_star_pixels.py` compares original `86f4` clipping and complete `46a3`
  starfields, drawn from the generated stars, with Lean and Rust; build `probe` and `star_pixels_probe` first.
  `cargo run -p netwars-client --features gui --example star_pixels_gpu_smoke`
  checks actual 640×350 GPU pixels including both screen edges.
- [Projectile rasterization](../../spec/static/world-scene-rea-2026-10-28.md):
  `check_circle_width.py` compares original `9566` with Lean and Rust;
  `check_projectile_raster.py` compares original filled and ring scanlines with
  the client. Build `probe` and `projectile_spans_probe` before running them.
  `check_mission_projectile_raster.py` checks those routines against the actual
  queues of three controlled mission runs; build `mission_projectile_raster_trace`.
  `cargo run -p netwars-client --features gui --example projectile_raster_gpu_smoke`
  checks representative native-resolution GPU output.
- [Pickups and powered weapons](../../spec/static/pickups-rea-2026-10-28.md):
  `check_pickups.py` and `check_powered.py` compare isolated native routines
  with Lean and Rust; rendering RNG and full-game order remain outside scope.
  `check_rng_seed.py` checks original startup seeding and UTC time conversion;
  `check_mission_seeded_trace.py` replays initialized missions with several seeds.
- [Interstage scoring and resets](../../spec/spatial-mission.md):
  `check_interstage.py` compares native scoring, stage bonus, shield refill and
  slot resets with Lean and Rust, intercepting score text formatting.
- [Initialized model scales](../../spec/spatial-mission.md#runtime-model-scales):
  `check_live_models.py` compares original NPCs, linked objects and gun hit
  bounds after startup model headers are set to 1; earlier model-0 oracles
  do not on their own establish initialized-game behavior.
- [Consecutive mission-loop scenarios](../../spec/spatial-mission.md#consecutive-original-loop-comparison):
  build `cargo build -p netwars-client --example mission_trace`, then run
  `check_mission_trace.py` with Unicorn 2.1.4. It executes native instructions
  across persistent ticks, including a first-stage victory, acknowledgement,
  next-stage setup and 64 further ticks, and a separate loss through death
  countdown and acknowledgement. It suppresses rendering and text,
  manually initializes stage 0 and executes controlled intro frames with
  video and text calls intercepted.
  `check_mission_trace_queue_enabled.py` repeats those state comparisons with
  native model and projectile projection and queue construction enabled.
  `check_mission_trace_polygon_enabled.py` additionally executes original
  queue dispatch and polygon scan conversion while intercepting final VGA writes.

- [DOS model records](../../spec/spatial-mission.md#locally-loaded-dos-models):
  build `cargo build -p netwars-client --example classic_models_probe`, then run
  `check_classic_models.py` with Unicorn against the verified local image. It
  compares decoded vertices and faces, and checks polygon planarity and
  convexity, without writing or distributing the art. `check_face_winding.py`
  compares DOS, Lean and Rust winding on preprojected points;
  `check_depth_queue.py` records native depth-key ordering for Rust tests;
  `check_model_projection.py` compares a synthetic single vertex through DOS,
  Lean and Rust, including normalization, clipping and depth keys. Build
  `cargo build -p netwars-client --example classic_queue_probe`, then
  `check_model_queue.py` compares complete queues of original local models and
  writes a synthetic-only Rust fixture; final VGA pixels remain outside scope.
  Build `polygon_spans_probe`, then run `check_polygon_raster.py` to compare
  synthetic clipped spans with native `0239`; `check_polygon_slope.py` compares
  native `0714` with Lean and generated Rust. Build `mission_queue_trace`, then
  run `check_mission_polygon_raster.py` for queued mission polygons. Run
  `cargo run -p netwars-client --features gui --example polygon_raster_gpu_diagnostic`
  in a graphical session to check a synthetic triangle through the GPU. These
  checks do not compare the full VGA framebuffer.
  `check_line_boundary.py` compares original `1050` with Lean and Rust;
  `check_line_raster.py` compares synthetic model lines and direct HUD reticle
  pixels against `1641`/`8a45` after building `line_pixels_probe`.
  `check_mission_line_raster.py` verifies lines from actual mission queues.
  `cargo run -p netwars-client --features gui --example line_raster_gpu_smoke`
  checks representative pixels in a graphical session.
  `check_mission_hud_raster.py` compares radar and instrument calls and their
  direct line/marker pixels across controlled mission frames. Build
  `classic_vector_font_probe`, then run `check_vector_text_raster.py` to check
  locally loaded glyph/text line calls and native direct rasterization.
  `check_instrument_raster_fixture.py` retains synthetic final instrument pixels
  for Rust tests without embedding original art.
  `check_explosion_startup_count.py` checks native mode-specific object fragment
  counts. `check_mission_entry_trace.py` runs original new-game setup from
  `1b57` before the recorded mission and stage transition.
  `check_timer_entry.py` compares original immediate first update and timer
  wait decisions after varied intro phases; build `timer_entry_trace` first.
  Build `mission_timed_trace`, then run `check_mission_timed_trace.py` to replay
  the complete mission through the host frame clock and weapon-edge queue.
  `check_mission_raider_traces.py` compares selected-stage type-1/4 behavior and
  an all-linked-objects-lost spawn path over consecutive original-loop updates.
  `check_mission_raider_queue.py` checks those scenarios' visible primitive queues
  with the verified local model image.
- [Projectile rendering](../../spec/static/world-scene-rea-2026-10-28.md):
  `check_projectile_projection.py` compares original `118a` entries with Lean
  and Rust. `check_mixed_queue.py` retains synthetic model/projectile queues
  for Rust tests. `check_explosion_projection.py` compares synthetic fragments
  with DOS, Lean and Rust; `check_explosion_queue.py` compares complete
  explosion queues using directions loaded from a verified local DOS image
  after building `cargo build -p netwars-client --example explosion_queue_probe`.
  Build `cargo build -p netwars-client --example mission_queue_trace` and run
  `check_mission_queue.py` to compare the actual Rust render queue against
  enabled DOS queue generation throughout controlled mission frames.
  `check_interstage_model.py` checks the interstage rotation against Lean and
  Rust; build `cargo build -p netwars-client --example interstage_queue_trace`
  and run `check_interstage_queue.py` for complete rotating model queues and
  their placements, using the verified local image.

- [Stage intro orientation](../../spec/spatial-mission.md#stage-intro-orientation):
  `check_stage_intro.py` compares DOS `4c8a` frame rotation against executable
  Lean and generated Rust, with graphics and audio calls intercepted.
  Build `cargo build -p netwars-client --example stage_intro_queue_trace` and
  run `check_intro_queue.py` to compare all four model queues and their screen
  placement while the original intro routine rotates its camera and models.
