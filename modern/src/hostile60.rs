//! High-frequency hostile gun projectile with original contact geometry.
use crate::{motion60::Motion60, time60::Countdown60};
use netwars_spatial::{step_hostile, HostileShot, Shot, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostileShot60 {
    pub shot: Shot,
    motion: Motion60,
    lifetime: Countdown60,
}

impl HostileShot60 {
    pub fn new(shot: Shot) -> Self {
        Self {
            shot,
            motion: Motion60::default(),
            lifetime: Countdown60::from_dos_ticks(24),
        }
    }

    pub fn expired(&self) -> bool {
        self.lifetime.expired()
    }

    pub fn step(&mut self, player: Vec3, shields: &mut i16) -> bool {
        if self.expired() {
            return false;
        }
        let f = self.shot.basis.forward;
        let velocity = Vec3 {
            x: i64::from(f.x) * 4096,
            y: i64::from(f.y) * 4096,
            z: i64::from(f.z) * 4096,
        };
        self.shot.pos = self.motion.step(self.shot.pos, velocity);
        self.lifetime.step();
        // The generated original predicate moves by a full DOS interval first.
        // Offset its input so its contact test lands on this 60 Hz position.
        let before = Vec3 {
            x: self.shot.pos.x.wrapping_sub(velocity.x),
            y: self.shot.pos.y.wrapping_sub(velocity.y),
            z: self.shot.pos.z.wrapping_sub(velocity.z),
        };
        let probe = HostileShot {
            shot: Shot {
                pos: before,
                ..self.shot
            },
            ttl: 1,
        };
        let result = step_hostile(&probe, player, *shields);
        *shields = result.shields;
        if result.hit {
            self.lifetime = Countdown60::default();
        }
        result.hit
    }
}
