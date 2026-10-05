# NetWars P3: Playable Slice Design Specification

## 1. Executive Summary & Goals

Following the successful completion of the P0 (Reference Pack) and P1 (Verification Spike & Headless Combat Slice) milestones, the objective of **Phase P3 (Playable Slice)** is to construct a minimal, interactive client that allows a human player to steer a ship, engage with autonomous AI bots, observe tactical feedback via a 2D radar HUD, and verify that real-time execution preserves 100% semantic determinism with the verified headless kernel.

Per the master plan ([`NetWars_Lean4_Rust_Plan_v0.1_UA.md`](NetWars_Lean4_Rust_Plan_v0.1_UA.md), Section 8 & 11), the acceptance criterion for P3 is:
> *«У гру можна грати людині; headless і rendered запуск дають однаковий semantic result на тому самому trace. Core залишається повністю незалежним від renderer.»*

## 2. Architectural Invariants

1. **Kernel Purity (`netwars-kernel`):**
   - The kernel remains `#![no_std]`, zero heap allocation, no floating-point arithmetic, and completely decoupled from windowing, presentation, or audio libraries.
2. **Presentation Decoupling:**
   - The client crate (`netwars-client`) contains a pure presentation engine (`mesh`, `camera`, `hud`, `bot`, `engine`) that translates `GameState` into abstract `DrawCommand` lists without requiring an active display server or GPU.
   - Headless tests and CI can run 100% of the client rendering logic and verification suite in sub-second headless execution without creating OS windows or grabbing focus.
3. **Determinism Preservation:**
   - The presentation engine drives the simulation through a fixed 100 Hz delta-time accumulator (10 ms per tick).
   - Replaying a sequence of player and bot inputs through the client yields a state snapshot byte-identical to `netwars-core` canonical replay.
4. **Cleanroom Visual Fidelity:**
   - Emulates the classic 1993 NetWars 3D wireframe vector aesthetic (procedural lines, glowing vector vertices, circular radar) using cleanroom procedural geometry without copying proprietary bitmaps or third-party assets.

## 3. Crate Architecture (`crates/netwars-client`)

```
crates/netwars-client/
├── Cargo.toml
├── src/
│   ├── lib.rs              # Library exports, core loop, headless runner
│   ├── draw.rs             # Abstract drawing primitives (Point2D, Line2D, Color, DrawCommand)
│   ├── mesh.rs             # 3D wireframe ship/projectile meshes & vector transforms
│   ├── camera.rs           # Chase camera tracking position/heading, perspective projection
│   ├── hud.rs              # Tactical 2D HUD (radar minimap, health, score, reticle)
│   ├── bot.rs              # Autonomous AI bot controller (proportional steering & fire)
│   ├── input.rs            # Keyboard/mouse abstraction -> ShipInput mapping
│   ├── engine.rs           # 100 Hz simulation accumulator driving netwars_kernel::step
│   └── main.rs             # Interactive GUI frontend (macroquad backend)
└── tests/
    ├── mesh_tests.rs       # 3D transform & bounding volume tests
    ├── camera_tests.rs     # Perspective projection & clipping tests
    ├── bot_tests.rs        # AI decision-making & input bounds validation
    └── client_conformance.rs # Replay determinism & state snapshot equivalence
```

## 4. Subsystems Detail

### 4.1. 3D Wireframe Vector Meshes (`mesh.rs`)
Original NetWars models are vector line loops in 3D local coordinates:
- **Player Ship (Interceptor):** Sleek arrowhead / delta wing with dorsal fin and rear engine nozzle.
- **Enemy Ships:** Angular vector polyhedra distinguishing hostile targets.
- **Projectiles:** Directed 3D line segments aligned along velocity vector.
- **Satellites / Pickups:** Wireframe octahedron (diamond) rotating in space.

Transformations from model space to world space utilize:
- Yaw rotation via kernel's binary angles (`Bam`).
- Position translation via kernel's Q16.16 fixed-point (`Fx`).

### 4.2. Chase Camera & Perspective Projection (`camera.rs`)
- **Camera Offset:** Positioned behind and slightly above the player ship along the ship's backward heading vector.
- **Field of View:** $60^\circ$ horizontal FOV, near clipping plane $z_{\text{near}} = 1.0$, far plane $z_{\text{far}} = 5000.0$.
- **Projection Matrix:** Projects 3D world coordinates $(x, y, z)$ into normalized device coordinates (NDC) $[-1, 1]$, then maps to viewport screen pixels $[(0, 0), (W, H)]$.
- **Depth Clipping:** Near-plane clipping prevents division by zero or inverted geometry behind the camera.

### 4.3. Tactical 2D HUD & Radar Display (`hud.rs`)
- **Radar Minimap:** Circular tactical radar positioned at bottom-right of viewport:
  - Center: Player ship (oriented upwards).
  - Blips: Hostile ships (red), projectiles (yellow), neutral objects (cyan).
  - Zoom Modes: Normal ($1\times$), Wide ($2\times$), Close ($0.5\times$), toggled via `+` and `-` keys as identified in static analysis.
- **Gauges & Status:**
  - Shield / Hull integrity bar ($HP$).
  - Score counter (`SCORE: %6d`).
  - Cooldown readiness indicator.
  - Central targeting reticle with lead indicator.

### 4.4. Autonomous AI Bot (`bot.rs`)
Answers `UNK-BOT-001` at `status: proposed`:
- **Target Acquisition:** Identifies nearest alive opposing ship using distance squared (`dist_sq`).
- **Steering:** Calculates angular error $\Delta\theta = \text{atan2}(y_{\text{target}} - y_{\text{bot}}, x_{\text{target}} - x_{\text{bot}}) - \text{heading}_{\text{bot}}$. Applies proportional steering (`turn = clamp(\Delta\theta * K_p, -MAX_TURN, MAX_TURN)`).
- **Thrust:** Applies positive thrust if target is further than desired engagement radius.
- **Weapons Fire:** Fires when angular alignment $|\Delta\theta| \le \theta_{\text{threshold}}$ and cooldown is zero.

### 4.5. 100 Hz Simulation Loop (`engine.rs`)
- Accumulates elapsed wall-clock time $\Delta t$.
- Consumes fixed $10\text{ ms}$ steps (`100 Hz` tick rate):
  ```rust
  while self.accumulator >= TICK_DURATION {
      let outcome = netwars_kernel::step(&mut self.state, &joint_input)?;
      self.dispatch_events(&outcome);
      self.accumulator -= TICK_DURATION;
      self.tick += 1;
  }
  ```
- Collects and buffers events (`Event::Hit`, `Event::ShipDestroyed`, etc.) for visual/audio effects.

## 5. Verification & Acceptance Criteria

1. **Unit & Mathematical Integrity:**
   - 100% passing tests across all new modules in `netwars-client`.
   - Projections never produce NaNs, infinities, or panics on any valid `GameState`.
2. **Replay Invariant:**
   - Running a multi-ship dogfight through the client engine produces an identical state snapshot hash to running the identical inputs through `netwars-conformance`.
3. **CI / Headless Compatibility:**
   - Entire workspace tests (`cargo test --workspace`) run completely headless without opening windows or requiring display hardware.
4. **Interactive Playability:**
   - `cargo run -p netwars-client` launches a responsive, 60 FPS vector wireframe game with fluid controls and tactical HUD.
