//! Scene presentation and renderer orchestration.
use super::*;

impl FlightScene {
    pub(super) fn camera_for(&self, state: &Flight) -> Camera {
        let f = direction(state.basis.forward);
        let u = direction(state.basis.up);
        if self.mode == EncounterMode::Mission {
            return Camera::classic(f, u);
        }
        Camera::new(
            Point3D::new(
                -450.0 * f.x + 180.0 * u.x,
                -450.0 * f.y + 180.0 * u.y,
                -450.0 * f.z + 180.0 * u.z,
            ),
            Point3D::new(150.0 * f.x, 150.0 * f.y, 150.0 * f.z),
            u,
            60.0f32.to_radians(),
            5.0,
            50000.0,
        )
    }

    pub fn render(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        if self.mode == EncounterMode::Mission && self.intermission_awarded {
            self.render_interstage(vp, buffer, None);
            return;
        }
        self.render_inner(vp, buffer, None, false, false, None);
    }

    /// The previous presented state can be retained without copying the game or assets.
    pub fn visual_frame(&self) -> VisualFrame {
        VisualFrame {
            ticks: self.ticks,
            stage: self.stage,
            state: self.presentation.display_state,
            enemies: self.presentation.enemy_display,
            linked: self.presentation.linked_display,
            missiles: self.presentation.missile_display,
            hostile_missiles: self.presentation.hostile_missile_display,
            pickup: self.presentation.pickup_display,
            player_shots: self.presentation.player_shot_display,
            hostile_shots: self.presentation.hostile_shot_display,
            explosion_ages: self.presentation.explosion_ages,
        }
    }

    /// Progress through the current original simulation interval.
    pub fn visual_fraction(&self) -> f64 {
        (self.accumulator / DISPLAY_STEP).clamp(0.0, 1.0)
    }

    /// Render between ticks without changing any simulation or collision state.
    pub fn render_interpolated(
        &self,
        previous: VisualFrame,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
    ) {
        self.render_interpolated_at(previous, self.visual_fraction(), vp, buffer);
    }

    /// Render using a caller-provided simulation phase, including 60 Hz worlds.
    pub fn render_interpolated_at(
        &self,
        previous: VisualFrame,
        fraction: f64,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
    ) {
        if self.mode != EncounterMode::Mission || self.intermission_awarded {
            self.render(vp, buffer);
            return;
        }
        let visual = VisualFrame::between(previous, self.visual_frame(), fraction.clamp(0.0, 1.0));
        self.render_inner(vp, buffer, None, false, false, Some(&visual));
    }

    /// Draw the final battle frame before switching to the interstage display.
    pub fn render_completed_mission_frame(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_inner(vp, buffer, None, false, false, None);
    }

    /// Trace exactly the queue used by mission rendering, before rasterization.
    #[doc(hidden)]
    pub fn trace_mission_queue(&self) -> Vec<ClassicQueueFace> {
        let mut trace = Vec::new();
        self.render_inner(
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
            false,
            false,
            None,
        );
        trace
    }

    /// Render mission world primitives without the HUD for native composition checks.
    #[doc(hidden)]
    pub fn render_mission_world(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        assert_eq!(self.mode, EncounterMode::Mission);
        self.render_inner(vp, buffer, None, true, false, None);
    }

    /// Render mission world and instruments without bitmap text for native checks.
    #[doc(hidden)]
    pub fn render_mission_world_and_instruments(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        assert_eq!(self.mode, EncounterMode::Mission);
        self.render_inner(vp, buffer, None, false, true, None);
    }
}
