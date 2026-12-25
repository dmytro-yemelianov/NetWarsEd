# NetWars Modern

An independent desktop version of the reconstructed single-player game. Its
simulation and screen rules come from the shared `../crates/netwars-client` and
`../crates/netwars-spatial`, which the classic client also uses. The new shell
uses winit for desktop input, wgpu for batched GPU presentation, and cpal for
real-time sound. The simulation still runs the recovered Lean-generated Rust
rules and the scene retains the classic 3D projection and presentation; this
is not a new PBR renderer or a claim that the whole original game is complete.

From the repository root:

```sh
cargo run --release --manifest-path modern/Cargo.toml
```

The default visual mode draws model faces, projectiles, explosion fragments and
stars as smooth geometry, with 4× MSAA when the adapter supports it. Models use
fractional visual projection; the reticle and instrument lines use smooth GPU
geometry. Bitmap text and some other HUD elements still use the original raster.
The nebulae and galaxy behind them are a modern addition: a shader draws them along
the same view rays as the stars, so the whole sky turns together.
Visibility and ordering continue to follow the classic rules. For the
original pixel rasterization with the same 60 Hz simulation, run:

```sh
cargo run --release --manifest-path modern/Cargo.toml -- --classic-visual
```

Host defaults such as the window size, MSAA sample count and catch-up limit
are named in `src/properties.rs` and are compile-time values. The logical
viewport and pixel aspect describe the recovered projection and must stay in
sync with the classic renderer. Simulation constants generated from Lean
remain in their Lean source rather than being changed in generated Rust.

The executable enables only the `spatial-only` feature of
`netwars-client`. The old planar `netwars-ir`, recording layer and
`netwars-kernel` remain available to the classic client and its tests but are not runtime
dependencies of `netwars-modern`.

An experimental fixed-target preview uses real 60 Hz simulation updates:

```sh
cargo run --release --manifest-path modern/Cargo.toml -- --practice60
```

This preview supports keyboard and F3 mouse flight, LMB firing and RMB missiles. It is not
the complete mission; [migration status](TICK60.md) lists what remains.

The controls match the classic client with modern desktop additions: select a level
with Up/Down and Enter, acknowledge the introduction with Enter or LMB, steer with
arrow keys or A/D and F3 mouse modes, accelerate with Shift or W, decelerate with
Ctrl or S, hold LMB/Space to fire, and press RMB/Enter to launch a missile at a target lock.
In practice mode, Alt or Comma requests salvo spread fire. F11 or Alt+Enter toggles
borderless fullscreen. `[` and `]` step master volume down and up (10% increments), M mutes/unmutes.
Escape or F2 pauses, R restarts/resets, F1 toggles help, F4 opens the ship viewer,
and Cmd/Super+Q quits during flight (plain Q rolls the ship; on the title screen it quits). On Linux, the cpal backend needs
the ALSA development headers; a compatible wgpu backend and window system are needed on each platform.

The original assets are not distributed. When the verified DOS image exists at
the enclosing repository's `out/verification/rea-20261028/classic-v206-unpacked-analysis.exe`
or `out/unpacked-v206.bin`, it is loaded locally. Set `NETWARS_CLASSIC_ASSETS`
to another verified image if desired. Without it, this project's own models, a fallback font and
sound tables are used. Modern high scores are stored in `modern-scores.dat`
beside the classic score file; `NETWARS_MODERN_SCORE_FILE` overrides the path.

The renderer preserves command order, merges adjacent bitmap-font pixels into
horizontal spans, retains the CPU vertex allocation and grows the GPU buffer
only when necessary. It submits the prepared geometry with one draw call per
frame. This avoids per-primitive submission in this implementation; it is
not, by itself, proof that the old renderer made one GPU draw per primitive.
The scene construction and projection are still from the classic core.
[Initial CPU measurements](PERFORMANCE.md) include their scope and limitations.

The logical 640×350 view uses 3:4 pixel proportions, following the original
renderer’s circle geometry. The world continues beyond it on every side, so the picture
fills the window at any usual shape, and the instruments move to the edges. The size of
objects depends only on the view, not on the extra width. Menus stay in the middle and
ignore clicks beside them. `--legacy18` and `--classic-visual` keep the original 4:3
picture with bars. The default mission runs its simulation at 60 Hz and interpolates
presentation between updates. Original action periods are converted into real
time. Continuous trajectories and collision opportunities can differ from DOS;
see [migration status](TICK60.md) for verification and limitations. The older
18.2 Hz compatibility path is available with `--legacy18` for comparison.

```sh
cargo test --manifest-path modern/Cargo.toml
cargo clippy --manifest-path modern/Cargo.toml --all-targets -- -D warnings
NETWARS_MODERN_CAPTURE=out/verification/modern-gpu \
  cargo run --manifest-path modern/Cargo.toml -- --smoke --audio-smoke
cargo run --release --manifest-path modern/Cargo.toml --example frame_benchmark
```

The smoke run opens a window, sends synthetic events through the real session,
renders 100 frames, reads back three 640×350 and two letterboxed frames, and initializes the audio
device muted. Captures require `NETWARS_MODERN_CAPTURE`; without that variable
the smoke test does not read pixels back. It does not test OS input delivery or
audible sound. `frame_benchmark` reports CPU time for one controlled scene and
buffer preparation, not GPU time or an old-versus-new comparison.

With the local original and Unicorn available, run the full first-stage native
comparison from the repository root:

```sh
CARGO_TARGET_DIR=target/modern cargo build --manifest-path modern/Cargo.toml --example mission_trace
uv run --with unicorn python modern/tools/check_dos_mission.py
```

The run executes original DOS instructions and compares the modern session's
648 updates through victory and 2,291 updates through defeat. Original startup, OS input, physical video and
audio, and actual BIOS timing are not covered. The frozen snapshot and its
manifest are in `../frozen/classic-20261029/`.
