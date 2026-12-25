//! Mission status, instruments, and radar presentation.
use super::*;

impl FlightScene {
    pub(super) fn mission_radar(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.mission_radar_inner(vp, buffer, None, None);
    }

    #[doc(hidden)]
    pub fn trace_mission_status(&self) -> Vec<(i16, i16, String)> {
        if self.ticks > 0 {
            mission_status_texts(
                self.presentation.display_score,
                self.presentation.display_missile_ammo,
                self.presentation.display_gun_power,
                self.presentation.display_boost,
                self.presentation.display_shields,
            )
        } else {
            mission_status_texts(
                self.score,
                self.missile_ammo,
                self.gun_power,
                self.boost,
                self.shields,
            )
        }
    }

    #[doc(hidden)]
    pub fn trace_mission_notice(&self) -> Option<&'static str> {
        self.presentation.display_notice
    }

    #[doc(hidden)]
    pub fn trace_mission_death_texts(&self) -> Vec<ClassicTextCall> {
        let mut calls = Vec::new();
        if self.presentation.display_death {
            calls.push(classic_text(0, 0, 1, false, "Game Over".to_owned()));
        }
        if self.presentation.display_restart_prompt {
            calls.push(classic_text(
                0,
                32,
                1,
                false,
                "Press ENTER to restart".to_owned(),
            ));
        }
        calls
    }

    #[doc(hidden)]
    pub fn trace_mission_radar(&self) -> Vec<[i16; 6]> {
        let mut trace = Vec::new();
        if self.shields > 0 {
            self.mission_radar_inner(
                &Viewport::new(640.0, 350.0),
                &mut RenderBuffer::new(),
                Some(&mut trace),
                None,
            );
        }
        trace
    }

    #[doc(hidden)]
    pub fn trace_mission_instruments(&self) -> Vec<[i16; 5]> {
        if self.shields <= 0 {
            return Vec::new();
        }
        let active = self.ticks > 0;
        mission_instrument_lines(
            if active {
                self.presentation.display_state.throttle
            } else {
                self.state.throttle
            },
            if active {
                self.presentation.display_shields
            } else {
                self.shields
            },
            self.presentation.display_velocity,
            if active {
                self.presentation.display_gun_power
            } else {
                self.gun_power
            },
            if active {
                self.presentation.display_boost
            } else {
                self.boost
            },
        )
    }

    pub(super) fn mission_radar_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<[i16; 6]>>,
        visual: Option<&VisualFrame>,
    ) {
        let cx = 232i16;
        let cy = 110i16;
        let modern = self.render.smooth_geometry && trace.is_none();
        if modern {
            draw_modern_map(vp, buffer);
        }
        let grid = [
            (-80, 32, 80, 32),
            (-50, -28, 50, -28),
            (-80, 32, -50, -28),
            (80, 32, 50, -28),
            (0, 32, 0, -28),
            (-64, 0, 64, 0),
            (-40, 32, -25, -28),
            (40, 32, 25, -28),
            (-72, 16, 72, 16),
            (-57, -15, 57, -15),
        ];
        for (x1, y1, x2, y2) in grid.into_iter().filter(|_| !modern) {
            radar_line(
                vp,
                buffer,
                &mut trace,
                cx + x1,
                cy + y1,
                cx + x2,
                cy + y2,
                4,
            );
        }
        let observer = if self.ticks > 0 {
            visual.map_or(&self.presentation.display_state, |v| &v.state)
        } else {
            &self.state
        };
        let mut draw = |body: &Enemy, model_exponent: i16, color: u8| {
            let view = netwars_spatial::model_view(observer, body.pos, body.basis, model_exponent);
            if let Some(blip) = netwars_spatial::radar_blip(
                view.center,
                view.scale.wrapping_sub(model_exponent),
                self.radar_level,
            ) {
                if modern {
                    draw_map_contact(vp, buffer, blip.x, blip.base_y, blip.y, color);
                    return;
                }
                radar_line(
                    vp,
                    buffer,
                    &mut trace,
                    blip.x,
                    blip.base_y,
                    blip.x,
                    blip.y,
                    color,
                );
                if let Some(trace) = trace.as_deref_mut() {
                    trace.push([1, blip.x, blip.y, 0, 0, i16::from(color)]);
                }
                draw_classic_marker(blip.x, blip.y, ega_color(color), vp, buffer);
            }
        };
        for (i, current) in self.enemies.iter().enumerate() {
            if current.active > 0 && current.phase >= 0 {
                draw(
                    if self.ticks > 0 {
                        visual.map_or(&self.presentation.enemy_display[i], |v| &v.enemies[i])
                    } else {
                        current
                    },
                    1,
                    10,
                );
            }
        }
        for (i, current) in self.hostile_missiles.iter().enumerate() {
            if current.active > 0 && current.phase >= 0 {
                draw(
                    if self.ticks > 0 {
                        visual.map_or(&self.presentation.hostile_missile_display[i], |v| {
                            &v.hostile_missiles[i]
                        })
                    } else {
                        current
                    },
                    0,
                    14,
                );
            }
        }
        for (i, current) in self.linked_objects.iter().enumerate() {
            if current.active > 0 && current.phase >= 0 {
                draw(
                    if self.ticks > 0 {
                        visual.map_or(&self.presentation.linked_display[i], |v| &v.linked[i])
                    } else {
                        current
                    },
                    1,
                    13,
                );
            }
        }
        if self.pickup.active > 0 {
            draw(
                if self.ticks > 0 {
                    visual.map_or(&self.presentation.pickup_display, |v| &v.pickup)
                } else {
                    &self.pickup
                },
                0,
                15,
            );
        }
    }

    pub(super) fn radar(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        let center = Point2D::new(vp.width - 125.0, vp.height - 105.0);
        buffer.add_circle(center, 85.0, Color::DARK_GREEN, false);
        buffer.add_line(
            Point2D::new(center.x - 85.0, center.y),
            Point2D::new(center.x + 85.0, center.y),
            Color::DARK_GREEN,
            1.0,
        );
        if self.mode != EncounterMode::Mission {
            for pos in landmarks(self.state.pos) {
                let r = radar_contact(self.state.pos, self.state.basis, pos);
                let distance = (r.x * r.x + r.y * r.y + r.z * r.z).sqrt();
                if distance > self.radar_range {
                    continue;
                }
                let scale = 75.0 / self.radar_range;
                let base = Point2D::new(center.x + r.x * scale, center.y - r.z * scale * 0.5);
                let raised = Point2D::new(base.x, base.y - r.y * scale);
                buffer.add_line(base, raised, Color::GREEN, 1.0);
                buffer.add_circle(raised, 2.5, Color::CYAN, true);
            }
        }
        for target in self
            .targets
            .iter()
            .filter(|t| t.active > 0 && t.phase != -1)
        {
            let p = radar_contact(self.state.pos, self.state.basis, target.pos);
            let scale = 75.0 / self.radar_range;
            if p.x * p.x + p.y * p.y + p.z * p.z > self.radar_range * self.radar_range {
                continue;
            }
            let base = Point2D::new(center.x + p.x * scale, center.y - p.z * scale * 0.5);
            let raised = Point2D::new(base.x, base.y - p.y * scale);
            buffer.add_line(base, raised, Color::RED, 1.5);
            buffer.add_circle(raised, 3.5, Color::RED, true);
        }
        for object in self
            .linked_objects
            .iter()
            .filter(|o| o.active > 0 && o.phase != -1)
        {
            let p = radar_contact(self.state.pos, self.state.basis, object.pos);
            let scale = 75.0 / self.radar_range;
            if p.x * p.x + p.y * p.y + p.z * p.z > self.radar_range * self.radar_range {
                continue;
            }
            let base = Point2D::new(center.x + p.x * scale, center.y - p.z * scale * 0.5);
            let raised = Point2D::new(base.x, base.y - p.y * scale);
            buffer.add_line(base, raised, Color::WHITE, 1.0);
            buffer.add_circle(raised, 3.0, Color::WHITE, false);
        }
        if self.mode == EncounterMode::Mission && self.pickup.active > 0 {
            let p = radar_contact(self.state.pos, self.state.basis, self.pickup.pos);
            if p.x * p.x + p.y * p.y + p.z * p.z <= self.radar_range * self.radar_range {
                let scale = 75.0 / self.radar_range;
                let base = Point2D::new(center.x + p.x * scale, center.y - p.z * scale * 0.5);
                let raised = Point2D::new(base.x, base.y - p.y * scale);
                buffer.add_line(base, raised, Color::YELLOW, 1.0);
                buffer.add_circle(raised, 3.0, Color::YELLOW, false);
            }
        }
        buffer.add_circle(center, 3.0, Color::WHITE, true);
        buffer.add_text(
            format!("3D RADAR / {:.0}", self.radar_range),
            Point2D::new(center.x - 82.0, center.y + 99.0),
            self.label_size(),
            Color::GREEN,
        );
    }
}
