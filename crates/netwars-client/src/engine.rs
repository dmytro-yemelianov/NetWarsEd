//! 100 Hz simulation presentation loop and scene renderer.

use crate::bot::BotController;
use crate::camera::Camera;
use crate::draw::{Color, Point3D, RenderBuffer, Viewport};
use crate::hud::Hud;
use crate::mesh::{interceptor, projectile, scout, WireframeMesh};
use netwars_ir::combat::{
    relative_axis, spawn_ship_for, step_for, Event, JointInput, Ruleset, ShipInput,
    State as GameState, StepError, Vec2, MAX_SHIPS,
};
use netwars_recording::replay::{Action, Outcome, Recorder, Replay};
use std::f32::consts::PI;

#[derive(Debug)]
pub enum EngineError {
    Step(StepError),
    Recording(netwars_recording::Error),
    InvalidDeltaTime,
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Step(error) => write!(f, "simulation rejected input: {error:?}"),
            Self::Recording(error) => write!(f, "{error}"),
            Self::InvalidDeltaTime => write!(f, "frame time must be finite and nonnegative"),
        }
    }
}
impl std::error::Error for EngineError {}
impl From<StepError> for EngineError {
    fn from(e: StepError) -> Self {
        Self::Step(e)
    }
}
impl From<netwars_recording::Error> for EngineError {
    fn from(e: netwars_recording::Error) -> Self {
        Self::Recording(e)
    }
}

pub const TICK_DURATION_SECS: f32 = 0.010; // 100 Hz (10 ms per tick)
/// Longest stall simulated in one frame; older whole ticks are dropped.
pub const MAX_CATCH_UP_TICKS: usize = 25;

pub struct GameEngine {
    pub state: GameState,
    ruleset: Ruleset,
    pub player_slot: usize,
    pub bots: [Option<BotController>; MAX_SHIPS],
    pub hud: Hud,
    pub accumulator: f32,
    pub tick_count: u64,
    pub player_mesh: WireframeMesh,
    pub enemy_mesh: WireframeMesh,
    pub projectile_mesh: WireframeMesh,
    pub recent_events: Vec<Event>,
    pub recent_cues: Vec<crate::effects::Cue>,
    recording: Option<Recorder>,
    /// A recording that reached its format limit; the match continues without it.
    full_recording: Option<Replay>,
}

impl GameEngine {
    /// Creates a new game instance with player at player_slot and autonomous bots in bot_slots.
    pub fn new(player_slot: usize, bot_slots: &[usize]) -> Self {
        Self::new_with_rules(Ruleset::ArenaV2, player_slot, bot_slots)
    }

    pub fn new_with_rules(ruleset: Ruleset, player_slot: usize, bot_slots: &[usize]) -> Self {
        assert!(
            player_slot < MAX_SHIPS,
            "player slot must be in 0..MAX_SHIPS"
        );
        let mut state = GameState::default();
        spawn_ship_for(ruleset, &mut state, player_slot, Vec2::default(), 0)
            .expect("fresh player slot");
        let bot_spawns = [
            (2500 * 65536, 1800 * 65536, 32768),
            (-2500 * 65536, 2200 * 65536, 49152),
            (0, -3000 * 65536, 16384),
        ];
        let mut bots: [Option<BotController>; MAX_SHIPS] = [None, None, None, None];
        for &slot in bot_slots {
            if slot < MAX_SHIPS && slot != player_slot && bots[slot].is_none() {
                // Stable per-player placement also makes restart independent
                // of the caller's ordering of sparse bot slots.
                let spawn_idx = (slot + MAX_SHIPS - player_slot - 1) % MAX_SHIPS;
                let (x, y, heading) = bot_spawns[spawn_idx];
                spawn_ship_for(ruleset, &mut state, slot, Vec2 { x, y }, heading)
                    .expect("fresh bot slot");
                bots[slot] = Some(BotController::new(slot));
            }
        }

        Self {
            state,
            ruleset,
            player_slot,
            bots,
            hud: Hud::new(),
            accumulator: 0.0,
            tick_count: 0,
            player_mesh: interceptor(),
            enemy_mesh: scout(),
            projectile_mesh: projectile(),
            recent_events: Vec::new(),
            recent_cues: Vec::new(),
            recording: None,
            full_recording: None,
        }
    }

    /// Records an action, or returns `None` when there is no recording to extend.
    /// Reaching the format limit ends the recording but not the match.
    fn record(&mut self, action: Action) -> Result<Option<Outcome>, EngineError> {
        let Some(recorder) = self.recording.as_mut() else {
            return Ok(None);
        };
        if recorder.state() != &self.state {
            return Err(netwars_recording::Error::RecordingStateMismatch.into());
        }
        match recorder.apply(action) {
            Ok(outcome) => {
                self.state = *recorder.state();
                Ok(Some(outcome))
            }
            Err(netwars_recording::Error::Limit(_)) => {
                self.full_recording = self.stop_recording();
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Advances simulation by wall-clock delta dt seconds, consuming fixed 10ms steps.
    pub fn update(&mut self, dt: f32, player_input: ShipInput) -> Result<usize, EngineError> {
        if !dt.is_finite() || dt < 0.0 || !(self.accumulator + dt).is_finite() {
            return Err(EngineError::InvalidDeltaTime);
        }
        self.accumulator += dt;
        let longest = MAX_CATCH_UP_TICKS as f32 * TICK_DURATION_SECS;
        if self.accumulator > longest {
            self.accumulator = longest + self.accumulator % TICK_DURATION_SECS;
        }
        let mut steps_run = 0;
        self.recent_events.clear();
        self.recent_cues.clear();

        while self.accumulator >= TICK_DURATION_SECS && steps_run < MAX_CATCH_UP_TICKS {
            let mut joint = JointInput::default();

            // Player input
            if self.player_slot < MAX_SHIPS {
                joint.ships[self.player_slot] = player_input;
            }

            // AI Bot inputs
            for i in 0..MAX_SHIPS {
                if let Some(bot) = &self.bots[i] {
                    joint.ships[i] = bot.update_for(self.ruleset, &self.state);
                }
            }

            if let Some(outcome) = self.record(Action::Step(joint))? {
                match outcome {
                    Outcome::Step(events) => {
                        crate::effects::capture(&self.state, &events, &mut self.recent_cues);
                        self.recent_events.extend(events);
                    }
                    Outcome::Rejected(error) => return Err(error.into()),
                    _ => {
                        return Err(
                            netwars_recording::Error::Format("unexpected step outcome").into()
                        )
                    }
                }
            } else {
                let outcome = step_for(self.ruleset, &mut self.state, &joint)?;
                crate::effects::capture(&self.state, outcome.as_slice(), &mut self.recent_cues);
                self.recent_events.extend_from_slice(outcome.as_slice());
            }

            self.accumulator -= TICK_DURATION_SECS;
            self.tick_count += 1;
            steps_run += 1;
        }

        Ok(steps_run)
    }

    /// Final shots resolve before declaring the round over.
    pub fn round_finished(&self) -> bool {
        self.state.ships.iter().filter(|s| s.alive).count() <= 1
            && self.state.projectiles.iter().all(|p| !p.alive)
    }

    /// UI frames pause a completed round and discard elapsed time on restart.
    pub fn frame(
        &mut self,
        dt: f32,
        input: ShipInput,
        restart: bool,
    ) -> Result<usize, EngineError> {
        if restart {
            self.restart()?;
            return Ok(0);
        }
        if self.round_finished() {
            self.recent_events.clear();
            self.recent_cues.clear();
            return Ok(0);
        }
        self.update(dt, input)
    }

    pub fn restart(&mut self) -> Result<(), EngineError> {
        let slots: Vec<_> = self
            .bots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.as_ref().map(|_| i))
            .collect();
        let zoom = self.hud.zoom;
        let mut fresh = Self::new_with_rules(self.ruleset, self.player_slot, &slots);
        fresh.hud.zoom = zoom;
        self.record(Action::Reset(Box::new(fresh.state)))?;
        fresh.recording = self.recording.take();
        fresh.full_recording = self.full_recording.take();
        *self = fresh;
        Ok(())
    }

    pub fn start_recording(&mut self) -> Result<(), EngineError> {
        if self.recording().is_some() {
            return Err(netwars_recording::Error::Format("already recording").into());
        }
        self.recording = Some(Recorder::with_rules(self.ruleset, self.state)?);
        Ok(())
    }

    pub fn recording(&self) -> Option<&Replay> {
        self.recording
            .as_ref()
            .map(Recorder::replay)
            .or(self.full_recording.as_ref())
    }
    /// Whether the recording ended at its format limit while the match went on.
    pub fn recording_full(&self) -> bool {
        self.full_recording.is_some()
    }
    pub fn stop_recording(&mut self) -> Option<Replay> {
        self.recording
            .take()
            .map(Recorder::finish)
            .or_else(|| self.full_recording.take())
    }

    pub fn restore(&mut self, state: GameState) -> Result<(), EngineError> {
        self.restore_checkpoint(netwars_recording::Checkpoint {
            ruleset: self.ruleset,
            state,
        })
    }

    pub fn ruleset(&self) -> Ruleset {
        self.ruleset
    }
    pub fn checkpoint(&self) -> netwars_recording::Checkpoint {
        netwars_recording::Checkpoint {
            ruleset: self.ruleset,
            state: self.state,
        }
    }

    pub fn restore_checkpoint(
        &mut self,
        checkpoint: netwars_recording::Checkpoint,
    ) -> Result<(), EngineError> {
        let netwars_recording::Checkpoint { ruleset, state } = checkpoint;
        netwars_recording::validate_state_for(ruleset, &state)?;
        if self.recording.is_some() && ruleset != self.ruleset {
            return Err(
                netwars_recording::Error::Format("cannot change rules during a recording").into(),
            );
        }
        self.record(Action::Reset(Box::new(state)))?;
        self.state = state;
        self.ruleset = ruleset;
        self.accumulator = 0.0;
        self.tick_count = 0;
        self.recent_events.clear();
        self.recent_cues.clear();
        Ok(())
    }

    /// Renders 3D wireframe ships, projectiles, and tactical 2D HUD into RenderBuffer.
    pub fn render_scene(&self, vp: &Viewport, buf: &mut RenderBuffer) {
        let player = &self.state.ships[self.player_slot];
        let p_x = player.pos.x as f32 / 65536.0;
        let p_y = player.pos.y as f32 / 65536.0;
        let heading_rad = (player.heading as f32) * (2.0 * PI / 65536.0);

        // Chase camera positioned behind player ship
        let cam = Camera::new_chase(p_x, p_y, heading_rad, 260.0, 75.0);

        if self.ruleset == Ruleset::ArenaV2 {
            // A repeating navigation grid makes inertia visible across seams.
            let gx = (p_x / 512.0).floor() * 512.0;
            let gy = (p_y / 512.0).floor() * 512.0;
            for i in -8..=8 {
                let offset = i as f32 * 512.0;
                for (a, b) in [
                    (
                        (gx + offset, gy - 4096.0, -180.0),
                        (gx + offset, gy + 4096.0, -180.0),
                    ),
                    (
                        (gx - 4096.0, gy + offset, -180.0),
                        (gx + 4096.0, gy + offset, -180.0),
                    ),
                ] {
                    if let Some((a, b)) = cam.project_line(
                        Point3D::new(a.0, a.1, a.2),
                        Point3D::new(b.0, b.1, b.2),
                        vp,
                    ) {
                        buf.add_line(a, b, Color::rgba(0.10, 0.20, 0.24, 0.65), 1.0);
                    }
                }
            }
        }

        // 1. Render all live ships
        for (i, ship) in self.state.ships.iter().enumerate() {
            if !ship.alive {
                continue;
            }

            let sx = p_x + axis_offset(self.ruleset, ship.pos.x, player.pos.x);
            let sy = p_y + axis_offset(self.ruleset, ship.pos.y, player.pos.y);
            let sh_rad = (ship.heading as f32) * (2.0 * PI / 65536.0);

            let mesh = if i == self.player_slot {
                &self.player_mesh
            } else {
                &self.enemy_mesh
            };

            let lines = mesh.transform_to_world(sx, sy, 0.0, sh_rad);
            let color = mesh.default_color;

            for (w1, w2) in lines {
                if let Some((s1, s2)) = cam.project_line(w1, w2, vp) {
                    buf.add_line(s1, s2, color, 1.5);
                }
            }
        }

        // 2. Render all active projectiles
        for proj in self.state.projectiles.iter() {
            if !proj.alive {
                continue;
            }

            let px = p_x + axis_offset(self.ruleset, proj.pos.x, player.pos.x);
            let py = p_y + axis_offset(self.ruleset, proj.pos.y, player.pos.y);
            let vx = proj.vel.x as f32 / 65536.0;
            let vy = proj.vel.y as f32 / 65536.0;
            let p_heading_rad = vy.atan2(vx);

            let lines = self
                .projectile_mesh
                .transform_to_world(px, py, 0.0, p_heading_rad);
            for (w1, w2) in lines {
                if let Some((s1, s2)) = cam.project_line(w1, w2, vp) {
                    buf.add_line(s1, s2, Color::YELLOW, 2.0);
                }
            }
        }

        // 3. Render 2D tactical HUD overlay
        self.hud
            .render_for(self.ruleset, &self.state, self.player_slot, vp, buf);
    }
}

pub fn axis_offset(ruleset: Ruleset, to: i32, from: i32) -> f32 {
    match ruleset {
        Ruleset::ArenaV2 => relative_axis(to, from) as f32 / 65536.0,
        Ruleset::LegacyV1 => (i64::from(to) - i64::from(from)) as f32 / 65536.0,
    }
}
