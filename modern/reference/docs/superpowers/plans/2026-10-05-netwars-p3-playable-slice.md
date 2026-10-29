# NetWars P3 Playable Slice Implementation Plan

## Goal
Build the interactive presentation layer in `crates/netwars-client`, delivering a 3D wireframe vector renderer, chase camera, tactical radar HUD, autonomous bots, and a fixed 100 Hz game loop that preserves 100% determinism with the verified headless kernel.

---

### Task 1: Crate Scaffolding & Abstract Draw Primitives
**Files:**
- Modify: `Cargo.toml` (add `crates/netwars-client` to workspace)
- Create: `crates/netwars-client/Cargo.toml`
- Create: `crates/netwars-client/src/lib.rs`
- Create: `crates/netwars-client/src/draw.rs`

**Requirements:**
- Define `Point2D`, `Line2D`, `Color`, `DrawCommand`, and `Viewport`.
- Implement headless command collector that records draw operations without GPU/window dependencies.
- Unit tests verifying color and viewport scaling math.

---

### Task 2: 3D Vector Geometry, Model Meshes & Transforms
**Files:**
- Create: `crates/netwars-client/src/mesh.rs`
- Create: `crates/netwars-client/tests/mesh_tests.rs`

**Requirements:**
- Define 3D wireframe models: Player Interceptor, Enemy Scout, Cruiser, Satellite, and Projectile.
- Implement model-to-world transform using `Bam` heading and `Fx` fixed-point coordinates.
- Verify vertex counts, connectivity, and rotation preservation in unit tests.

---

### Task 3: Perspective Camera & Viewport Projection
**Files:**
- Create: `crates/netwars-client/src/camera.rs`
- Create: `crates/netwars-client/tests/camera_tests.rs`

**Requirements:**
- Implement `Camera` with chase positioning behind and above the target ship.
- World-to-view transform, perspective projection matrix, near-plane clipping ($z > z_{\text{near}}$), and screen viewport mapping.
- Verify depth ordering, FOV scaling, and absence of NaNs/infinities.

---

### Task 4: Tactical 2D HUD & Circular Radar Minimap
**Files:**
- Create: `crates/netwars-client/src/hud.rs`
- Create: `crates/netwars-client/tests/hud_tests.rs`

**Requirements:**
- Render circular radar minimap at viewport bottom-right with relative blips for ships and projectiles.
- Support zoom levels ($1\times, 2\times, 0.5\times$).
- Render shield/HP gauge, score counter, cooldown indicator, and crosshair reticle.
- Unit tests verifying radar blip coordinate clamping and zoom scaling.

---

### Task 5: Autonomous AI Bot Controller
**Files:**
- Create: `crates/netwars-client/src/bot.rs`
- Create: `crates/netwars-client/tests/bot_tests.rs`

**Requirements:**
- Implement `BotController` targeting nearest alive opposing ship.
- Proportional steering toward target vector, clamped to $[-MAX\_TURN, MAX\_TURN]$.
- Thrust adjustment and weapon trigger when angular alignment is within threshold.
- Unit tests verifying valid bounded `ShipInput` generation.

---

### Task 6: 100 Hz Presentation Loop, Conformance Test & Interactive Frontend
**Files:**
- Create: `crates/netwars-client/src/engine.rs`
- Create: `crates/netwars-client/src/input.rs`
- Create: `crates/netwars-client/src/main.rs`
- Create: `crates/netwars-client/tests/client_conformance.rs`

**Requirements:**
- Implement `GameEngine` driving `netwars_kernel::step` at fixed 100 Hz (10 ms per tick).
- Implement input mapper translating keyboard/mouse into `ShipInput`.
- Integration test in `client_conformance.rs` ensuring client-driven state evolution matches `netwars-core` snapshots bit-for-bit.
- Interactive `main.rs` with `macroquad` rendering vector lines at 60 FPS.
