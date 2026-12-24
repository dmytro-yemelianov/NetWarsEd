//! Transient presentation derived from events. Never feeds back into simulation.
use crate::{
    camera::Camera,
    draw::{Color, Point2D, Point3D, RenderBuffer, Viewport},
    engine::axis_offset,
};
use netwars_ir::combat::{Event, Ruleset, ShipHandle, State, Vec2};

pub const MAX_CUES: usize = 256;
pub const MAX_BURSTS: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueKind {
    Shot,
    Impact,
    Explosion,
}

impl CueKind {
    pub fn index(self) -> usize {
        match self {
            Self::Shot => 0,
            Self::Impact => 1,
            Self::Explosion => 2,
        }
    }
    pub fn lifetime(self) -> f32 {
        match self {
            Self::Shot => 0.09,
            Self::Impact => 0.28,
            Self::Explosion => 0.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub kind: CueKind,
    pub pos: Vec2,
    pub owner: Option<ShipHandle>,
    pub target: Option<ShipHandle>,
}

/// Capture positions immediately after EACH tick, while projectile generations
/// still match. A later tick in the same visual frame may reuse a dead slot.
pub fn capture(state: &State, events: &[Event], out: &mut Vec<Cue>) {
    for event in events {
        let cue = match *event {
            Event::Spawned { owner, projectile } => {
                let Some(ship) = state
                    .ships
                    .get(owner.slot.get())
                    .filter(|s| s.generation == owner.generation)
                else {
                    continue;
                };
                let Some(_) = state
                    .projectiles
                    .get(usize::from(projectile.slot))
                    .filter(|p| p.generation == projectile.generation)
                else {
                    continue;
                };
                Cue {
                    kind: CueKind::Shot,
                    pos: ship.pos,
                    owner: Some(owner),
                    target: None,
                }
            }
            Event::Hit { projectile, target } => {
                let Some(p) = state
                    .projectiles
                    .get(usize::from(projectile.slot))
                    .filter(|p| p.generation == projectile.generation)
                else {
                    continue;
                };
                Cue {
                    kind: CueKind::Impact,
                    pos: p.pos,
                    owner: Some(p.owner),
                    target: Some(target),
                }
            }
            Event::Destroyed(target) => {
                let Some(ship) = state
                    .ships
                    .get(target.slot.get())
                    .filter(|s| s.generation == target.generation)
                else {
                    continue;
                };
                Cue {
                    kind: CueKind::Explosion,
                    pos: ship.pos,
                    owner: None,
                    target: Some(target),
                }
            }
            _ => continue,
        };
        if out.len() == MAX_CUES {
            out.remove(0);
        }
        out.push(cue);
    }
}

#[derive(Clone, Copy, Debug)]
struct Burst {
    cue: Cue,
    age: f32,
}

#[derive(Default)]
pub struct Effects {
    bursts: Vec<Burst>,
    damage: f32,
    hit: f32,
}

impl Effects {
    pub fn clear(&mut self) {
        self.bursts.clear();
        self.damage = 0.0;
        self.hit = 0.0;
    }
    pub fn len(&self) -> usize {
        self.bursts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bursts.is_empty()
    }

    /// Returns at most one audible voice per sound kind for this frame.
    pub fn frame(
        &mut self,
        dt: f32,
        cues: &[Cue],
        rules: Ruleset,
        state: &State,
        player_slot: usize,
    ) -> [f32; 3] {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 2.0)
        } else {
            0.0
        };
        for burst in &mut self.bursts {
            burst.age += dt;
        }
        self.bursts.retain(|b| b.age < b.cue.kind.lifetime());
        self.damage = (self.damage - dt * 2.5).max(0.0);
        self.hit = (self.hit - dt * 4.0).max(0.0);
        let Some(player) = state.ships.get(player_slot) else {
            return [0.0; 3];
        };
        let mut mix = [0.0f32; 3];
        for &cue in cues {
            if self.bursts.len() == MAX_BURSTS {
                self.bursts.remove(0);
            }
            self.bursts.push(Burst { cue, age: 0.0 });
            let local_target = cue
                .target
                .is_some_and(|h| h.slot.get() == player_slot && h.generation == player.generation);
            let local_owner = cue
                .owner
                .is_some_and(|h| h.slot.get() == player_slot && h.generation == player.generation);
            if cue.kind == CueKind::Impact {
                if local_target {
                    self.damage = 1.0;
                }
                if local_owner && !local_target {
                    self.hit = 1.0;
                }
            }
            let dx = axis_offset(rules, cue.pos.x, player.pos.x);
            let dy = axis_offset(rules, cue.pos.y, player.pos.y);
            let attenuation = (1.0 - dx.hypot(dy) / 2600.0).clamp(0.0, 1.0);
            let gain = match cue.kind {
                CueKind::Shot => 0.32,
                CueKind::Impact => 0.52,
                CueKind::Explosion => 0.7,
            };
            let volume = gain
                * if local_owner || local_target {
                    1.0
                } else {
                    attenuation * attenuation
                };
            mix[cue.kind.index()] = mix[cue.kind.index()].max(volume);
        }
        mix
    }

    pub fn render(
        &self,
        rules: Ruleset,
        state: &State,
        player_slot: usize,
        vp: &Viewport,
        buf: &mut RenderBuffer,
    ) {
        let player = &state.ships[player_slot];
        let px = player.pos.x as f32 / 65536.0;
        let py = player.pos.y as f32 / 65536.0;
        let heading = f32::from(player.heading) * std::f32::consts::TAU / 65536.0;
        let camera = Camera::new_chase(px, py, heading, 260.0, 75.0);
        for burst in &self.bursts {
            let t = burst.age / burst.cue.kind.lifetime();
            let x = px + axis_offset(rules, burst.cue.pos.x, player.pos.x);
            let y = py + axis_offset(rules, burst.cue.pos.y, player.pos.y);
            let (radius, spokes, color) = match burst.cue.kind {
                CueKind::Shot => (18.0 + t * 26.0, 6, Color::rgba(0.5, 1.0, 1.0, 1.0 - t)),
                CueKind::Impact => (12.0 + t * 110.0, 12, Color::rgba(1.0, 0.8, 0.25, 1.0 - t)),
                CueKind::Explosion => (
                    30.0 + t * 280.0,
                    20,
                    Color::rgba(1.0, 0.35 + t * 0.3, 0.15, 1.0 - t),
                ),
            };
            for i in 0..spokes {
                let angle = i as f32 * std::f32::consts::TAU / spokes as f32;
                let z = if i % 2 == 0 { 0.5 } else { -0.4 };
                let point = |r: f32| Point3D::new(x + angle.cos() * r, y + angle.sin() * r, z * r);
                if let Some((a, b)) = camera.project_line(point(radius * 0.35), point(radius), vp) {
                    buf.add_line(a, b, color, 2.0);
                }
            }
        }
        if self.damage > 0.0 {
            let c = Color::rgba(1.0, 0.1, 0.12, self.damage * 0.85);
            for (a, b) in [
                (Point2D::new(3.0, 3.0), Point2D::new(vp.width - 3.0, 3.0)),
                (
                    Point2D::new(3.0, vp.height - 3.0),
                    Point2D::new(vp.width - 3.0, vp.height - 3.0),
                ),
                (Point2D::new(3.0, 3.0), Point2D::new(3.0, vp.height - 3.0)),
                (
                    Point2D::new(vp.width - 3.0, 3.0),
                    Point2D::new(vp.width - 3.0, vp.height - 3.0),
                ),
            ] {
                buf.add_line(a, b, c, 6.0);
            }
        }
        if self.hit > 0.0 {
            let c = vp.center();
            for (dx, dy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                buf.add_line(
                    Point2D::new(c.x + dx * 17.0, c.y + dy * 17.0),
                    Point2D::new(c.x + dx * 25.0, c.y + dy * 25.0),
                    Color::rgba(1.0, 0.85, 0.2, self.hit),
                    2.5,
                );
            }
        }
    }
}
