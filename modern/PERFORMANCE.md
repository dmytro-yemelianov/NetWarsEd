# Initial performance measurement

On the development Mac (Apple M5), the release build of `frame_benchmark`
sampled a stationary stage-0 scene after 256 simulation updates, at logical
640×350 with the verified local DOS assets. After 100 warm-up iterations, 2,000
CPU samples produced:

| Work | Median | 95th percentile |
| --- | ---: | ---: |
| Classic scene construction | 35.4 µs | 41.5 µs |
| Modern vertex batching | 7.1 µs | 7.2 µs |

That scene produced 1,580 source commands, 10,434 vertices and a 250,416-byte
upload. The interactive renderer uses one ordered GPU draw for the resulting
batch. Run `cargo run --release --manifest-path modern/Cargo.toml --example
frame_benchmark` to measure another machine or scene.

These numbers measure CPU preparation, not GPU execution, frame latency,
energy use or the old client's performance. The workload is one fixed scene;
the results do not establish a speedup over the classic renderer or predict
performance for every mission, machine or graphics backend. The classic scene
still constructs and projects its geometry on the CPU.

## Frame pacing and review (2026-10-29)

An instrumented release run on the same machine sampled 125 menu frames and
355 mission frames. The measured presentation rates were about 124 and 120 FPS
respectively, with mission CPU scene construction p95 about 0.05 ms and batch
construction p95 about 0.01 ms. Submission p95 was about 8.63 ms; it includes
presentation and synchronization and is **not** a GPU execution-time measure.
This particular run therefore did not reproduce a lower display refresh in
the mission. It did expose only 55 simulation updates during the 355 sampled
mission frames, approximately the original 18.2 Hz: before interpolation,
several displayed frames repeated the same scene state. The compatibility
path retains that timing. The default mission now updates at 60 Hz and renders
interpolated visual positions and orientations between updates.

After the 60 Hz migration, a comparable release smoke run sampled 125 menu
frames at 122.5 FPS and 355 mission frames at 120.0 FPS. The mission performed
178 simulation updates, about 60 Hz over the sampled interval. Its scene and
batch CPU preparation p95 were 0.06 ms and 0.01 ms, respectively; submission
p95 was 8.65 ms and includes presentation synchronization. This is one short
run on the same machine, not a GPU execution-time measurement or a general
performance guarantee.

Reproduce the pacing sample with:

```sh
NETWARS_MODERN_PROFILE=1 cargo run --release --manifest-path modern/Cargo.toml -- --smoke
```

This creates a window and uses synthetic input. The sample is a short idle
first-stage run on one machine; it does not establish performance on all
systems, display modes or combat loads. Captured output at 800×600 and 1200×600
is checked for drawing outside the letterboxed viewport.

The viewport uses a 3:4 logical pixel aspect, inferred from the original
circle rasterizer, whose horizontal radius is about 4/3 of its vertical
radius. A test checks that those original projectile circles appear round;
physical VGA/CRT output itself has not been measured.

A separate CPU-only `frame_benchmark -- --combat` run sampled 1,000 dynamic
stage-4 frames after warm-up, with up to four enemies, eight player bullets,
one hostile missile, and 14,424 batched vertices. On the same machine, p95 was
4.6 µs for simulation, 54.7 µs for scene construction and 9.9 µs for batching.
This does not measure GPU execution or represent every possible combat state.

## Renderer hot-path optimization and decomposition (2026-10-29)

Profiling identified per-frame heap allocations during model projection, face queueing,
and span extraction. The spatial renderer was refactored with zero-allocation stack buffers:
- Projected and smooth vertices use stack-fixed arrays (`[None; 48]`), eliminating per-model `Vec` allocations.
- Visible face vertices are validated on the stack (`[ModelVertex; 6]`), avoiding heap allocations prior to backface culling.
- `QueuedFace.points` uses an inline stack buffer (`SmallPoints` with 6 points), eliminating heap allocations for every face, disc, and projectile.
- `WorldRender` preallocates queue capacity (`Vec::with_capacity(128)`).
- Classic raster span conversion reuses stack point buffers rather than allocating `Vec<(i16, i16)>` per face.
- Conditional HUD rendering avoids empty vector allocations for postgame/notice/death checks during active gameplay.

On the same Apple M5 development machine, the release benchmark results after these changes:

| Scenario | Mode | Scene Median | Scene p95 | Batch Median | Batch p95 |
| --- | --- | ---: | ---: | ---: | ---: |
| Stage 0 (stationary) | Smooth (default) | 14.0 µs | 15.9 µs | 3.1 µs | 3.3 µs |
| Stage 4 (combat) | Smooth (default) | 14.0 µs | 17.2 µs | 3.0 µs | 4.0 µs |
| Stage 0 (stationary) | Classic visual | 31.4 µs | 37.7 µs | 6.9 µs | 7.7 µs |

In the default smooth combat scenario, scene construction p95 decreased from 54.7 µs to 17.2 µs (~68% latency reduction).

Following the performance measurement, `presentation_world.rs` (896 lines) was decomposed into cohesive modules:
- `presentation_world.rs` (324 lines): orchestrator, `WorldRender`, queue submission, and HUD completion.
- `presentation_backdrop.rs` (82 lines): stars, directional DOS starfield, wireframe backdrop, preview lattice.
- `presentation_projectiles.rs` (43 lines): player and hostile shots, practice bullets.
- `presentation_entities.rs` (461 lines): enemies, linked objects, pickups, player and hostile missiles, explosions.

The same short windowed profile in an unoptimized debug build still presented
about 120 FPS on this machine, but mission scene and batch preparation reached
1.44 ms and 1.35 ms p95 respectively, versus 0.05 ms and 0.01 ms in the release
sample. These independent runs are not a controlled speedup measurement; use
`--release` when assessing or playing the game.

The review also removed the unused `futures` umbrella dependency in favor of
its executor, retained speaker-event allocation, cached the model handle, fixed
the elapsed-time clamp, and made occluded windows wait instead of polling.
The full legacy reference is retained as a verification source; its presence
does not imply that every exported legacy module is used by the modern binary.

`cargo audit` reported no vulnerability advisory for the lockfile, but did
report two unmaintained transitive crates: `paste` through the Metal backend
and `ttf-parser` through Wayland client decorations. These are maintenance
warnings, not a finding that the application is vulnerable. Replacing them
depends on upstream graphics/windowing changes; both platforms remain enabled.
