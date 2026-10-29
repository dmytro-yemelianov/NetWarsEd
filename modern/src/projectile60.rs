//! 60 Hz projectile mechanics used by the practice preview.
use crate::{motion60::Motion60, time60::Countdown60};
use netwars_spatial::{bullet_hit_model, Shot, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projectile60 {
    pub shot: Shot,
    motion: Motion60,
    lifetime: Countdown60,
}

impl Projectile60 {
    pub fn new(shot: Shot, lifetime_dos_ticks: u32) -> Self {
        Self {
            shot,
            motion: Motion60::default(),
            lifetime: Countdown60::from_dos_ticks(lifetime_dos_ticks),
        }
    }

    /// Move once and return the position to test for hits, including on the
    /// last update. An expired projectile never moves again.
    pub fn step(&mut self) -> Option<Vec3> {
        if self.lifetime.expired() {
            return None;
        }
        self.shot.pos = self.motion.step(self.shot.pos, self.shot.vel);
        self.lifetime.step();
        Some(self.shot.pos)
    }

    /// Use the original model collision predicate at the current 60 Hz position.
    pub fn hits(&self, target: Vec3, model_exponent: i16) -> bool {
        bullet_hit_model(&self.shot, target, model_exponent)
    }

    pub fn expired(&self) -> bool {
        self.lifetime.expired()
    }
}
