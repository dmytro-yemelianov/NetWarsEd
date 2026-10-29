//! Tactical 2D HUD and circular radar minimap.

use crate::draw::{Color, Point2D, RenderBuffer, Viewport};
use crate::engine::axis_offset;
use netwars_ir::combat::{Ruleset, State as GameState, MAX_SHIPS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadarZoom {
    Close,  // 0.5x range (close combat)
    Normal, // 1.0x range (default)
    Wide,   // 2.0x range (long distance scan)
}

impl RadarZoom {
    pub fn range_units(&self) -> f32 {
        match self {
            RadarZoom::Close => 2000.0,
            RadarZoom::Normal => 4500.0,
            RadarZoom::Wide => 9000.0,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            RadarZoom::Close => "0.5x",
            RadarZoom::Normal => "1.0x",
            RadarZoom::Wide => "2.0x",
        }
    }
}

pub struct Hud {
    pub zoom: RadarZoom,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            zoom: RadarZoom::Normal,
        }
    }
}

impl Hud {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn zoom_in(&mut self) {
        self.zoom = match self.zoom {
            RadarZoom::Wide => RadarZoom::Normal,
            RadarZoom::Normal => RadarZoom::Close,
            RadarZoom::Close => RadarZoom::Close,
        };
    }

    pub fn zoom_out(&mut self) {
        self.zoom = match self.zoom {
            RadarZoom::Close => RadarZoom::Normal,
            RadarZoom::Normal => RadarZoom::Wide,
            RadarZoom::Wide => RadarZoom::Wide,
        };
    }

    /// Renders the complete HUD overlay into the provided RenderBuffer.
    pub fn render(
        &self,
        state: &GameState,
        player_slot: usize,
        vp: &Viewport,
        buf: &mut RenderBuffer,
    ) {
        self.render_for(Ruleset::ArenaV2, state, player_slot, vp, buf);
    }

    pub fn render_for(
        &self,
        ruleset: Ruleset,
        state: &GameState,
        player_slot: usize,
        vp: &Viewport,
        buf: &mut RenderBuffer,
    ) {
        if player_slot >= MAX_SHIPS {
            return;
        }

        let player = &state.ships[player_slot];
        let vx = player.vel.x as f64 / 65536.0;
        let vy = player.vel.y as f64 / 65536.0;
        buf.add_text(
            format!("SPEED: {:3.0} u/s", vx.hypot(vy) * 100.0),
            Point2D::new(20.0, vp.height - 66.0),
            14.0,
            Color::CYAN,
        );

        // 1. Center targeting reticle
        let center = vp.center();
        let reticle_size = 12.0;
        buf.add_line(
            Point2D::new(center.x - reticle_size, center.y),
            Point2D::new(center.x - 4.0, center.y),
            Color::CYAN,
            1.5,
        );
        buf.add_line(
            Point2D::new(center.x + 4.0, center.y),
            Point2D::new(center.x + reticle_size, center.y),
            Color::CYAN,
            1.5,
        );
        buf.add_line(
            Point2D::new(center.x, center.y - reticle_size),
            Point2D::new(center.x, center.y - 4.0),
            Color::CYAN,
            1.5,
        );
        buf.add_line(
            Point2D::new(center.x, center.y + 4.0),
            Point2D::new(center.x, center.y + reticle_size),
            Color::CYAN,
            1.5,
        );

        // 2. Score & Player info (Top Left)
        buf.add_text(
            format!("SCORE: {:6}", state.scores[player_slot]),
            Point2D::new(20.0, 30.0),
            18.0,
            Color::WHITE,
        );
        buf.add_text(
            format!("PLAYER {}", player_slot + 1),
            Point2D::new(20.0, 52.0),
            14.0,
            Color::CYAN,
        );

        let scoreboard = state
            .scores
            .iter()
            .enumerate()
            .map(|(i, score)| format!("P{}: {}", i + 1, score))
            .collect::<Vec<_>>()
            .join("   ");
        buf.add_text(scoreboard, Point2D::new(20.0, 74.0), 14.0, Color::WHITE);
        if state.ships.iter().filter(|s| s.alive).count() <= 1
            && state.projectiles.iter().all(|p| !p.alive)
        {
            let result = state
                .ships
                .iter()
                .position(|s| s.alive)
                .map_or_else(|| "DRAW".to_string(), |i| format!("PLAYER {} WINS", i + 1));
            buf.add_text(
                result,
                Point2D::new(vp.width * 0.5 - 180.0, 40.0),
                20.0,
                Color::CYAN,
            );
        }

        // 3. Shield / HP Status Bar (Bottom Left)
        let hp_label = if player.alive {
            format!("SHIELDS: {:3}", player.hp.max(0))
        } else {
            "SYSTEM: DESTROYED".to_string()
        };
        let hp_color = if player.hp > 2 {
            Color::GREEN
        } else if player.hp > 0 {
            Color::YELLOW
        } else {
            Color::RED
        };

        buf.add_text(
            hp_label,
            Point2D::new(20.0, vp.height - 40.0),
            16.0,
            hp_color,
        );

        // Weapon ready indicator
        let weapon_ready = player.alive && player.cooldown == 0;
        let weapon_label = if weapon_ready {
            "WEAPON: READY"
        } else {
            "WEAPON: RELOAD"
        };
        buf.add_text(
            weapon_label,
            Point2D::new(20.0, vp.height - 20.0),
            14.0,
            if weapon_ready {
                Color::GREEN
            } else {
                Color::DIM_GRAY
            },
        );

        // 4. Circular Radar Minimap (Bottom Right)
        let radar_radius = 65.0;
        let radar_center = Point2D::new(
            vp.width - radar_radius - 25.0,
            vp.height - radar_radius - 25.0,
        );

        // Outer radar circle
        buf.add_circle(radar_center, radar_radius, Color::GREEN, false);
        // Half-range ring
        buf.add_circle(radar_center, radar_radius * 0.5, Color::DARK_GREEN, false);

        // Center crosshair
        buf.add_line(
            Point2D::new(radar_center.x - 6.0, radar_center.y),
            Point2D::new(radar_center.x + 6.0, radar_center.y),
            Color::DARK_GREEN,
            1.0,
        );
        buf.add_line(
            Point2D::new(radar_center.x, radar_center.y - 6.0),
            Point2D::new(radar_center.x, radar_center.y + 6.0),
            Color::DARK_GREEN,
            1.0,
        );

        // Forward indicator tick (top of radar ring)
        buf.add_line(
            Point2D::new(radar_center.x, radar_center.y - radar_radius - 4.0),
            Point2D::new(radar_center.x, radar_center.y - radar_radius + 4.0),
            Color::GREEN,
            1.5,
        );

        // Zoom level indicator
        buf.add_text(
            format!("RADAR: {}", self.zoom.label()),
            Point2D::new(radar_center.x - 40.0, radar_center.y + radar_radius + 18.0),
            12.0,
            Color::DARK_GREEN,
        );

        if !player.alive {
            return;
        }

        let heading_rad = (player.heading as f32) * (std::f32::consts::PI * 2.0 / 65536.0);
        let max_range = self.zoom.range_units();

        let cos_h = heading_rad.cos();
        let sin_h = heading_rad.sin();

        // Self blip at center
        buf.add_circle(radar_center, 2.5, Color::CYAN, true);

        // Other ships
        for (i, ship) in state.ships.iter().enumerate() {
            if i == player_slot || !ship.alive {
                continue;
            }

            let dx = axis_offset(ruleset, ship.pos.x, player.pos.x);
            let dy = axis_offset(ruleset, ship.pos.y, player.pos.y);

            // Rotate into player forward frame (+forward = top on radar)
            let fwd = dx * cos_h + dy * sin_h;
            let right = -dx * sin_h + dy * cos_h;

            let dist = (fwd * fwd + right * right).sqrt();
            let clamped_dist = dist.min(max_range);
            let scale = (clamped_dist / max_range) * radar_radius;

            let blip_angle = right.atan2(fwd);
            let blip_x = radar_center.x + scale * blip_angle.sin();
            let blip_y = radar_center.y - scale * blip_angle.cos();

            let blip_color = if dist <= max_range {
                Color::RED
            } else {
                Color::rgba(0.7, 0.2, 0.2, 0.6)
            };
            buf.add_circle(Point2D::new(blip_x, blip_y), 3.0, blip_color, true);
        }

        // Projectiles
        for proj in state.projectiles.iter() {
            if !proj.alive {
                continue;
            }

            let dx = axis_offset(ruleset, proj.pos.x, player.pos.x);
            let dy = axis_offset(ruleset, proj.pos.y, player.pos.y);

            let fwd = dx * cos_h + dy * sin_h;
            let right = -dx * sin_h + dy * cos_h;

            let dist = (fwd * fwd + right * right).sqrt();
            if dist > max_range {
                continue;
            }

            let scale = (dist / max_range) * radar_radius;
            let blip_angle = right.atan2(fwd);
            let blip_x = radar_center.x + scale * blip_angle.sin();
            let blip_y = radar_center.y - scale * blip_angle.cos();

            buf.add_circle(Point2D::new(blip_x, blip_y), 1.5, Color::YELLOW, true);
        }
    }
}
