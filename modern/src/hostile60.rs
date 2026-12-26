//! High-frequency hostile gun projectile with original contact geometry.
use crate::{clock60::ReferencePulse60, motion60::Motion60, time60::Countdown60};
use netwars_spatial::{step_hostile, HostileShot, Shot, Vec3};

/// In original simulation steps.
const LIFETIME: i16 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostileShot60 {
    pub shot: Shot,
    motion: Motion60,
    lifetime: Countdown60,
    /// The shot at the positions where the original game tests for a hit.
    contact: HostileShot,
    contact_clock: ReferencePulse60,
}

impl HostileShot60 {
    pub fn new(shot: Shot) -> Self {
        Self {
            shot,
            motion: Motion60::default(),
            lifetime: Countdown60::from_dos_ticks(LIFETIME.unsigned_abs().into()),
            contact: HostileShot {
                shot,
                ttl: LIFETIME,
            },
            contact_clock: ReferencePulse60::default(),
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
        if !self.contact_clock.step() {
            return false;
        }
        // The original shot jumps 1024 units at a time and its hit box is only 512
        // deep, so about half of the shots on target pass through the ship. Testing
        // at every 60 Hz position would make nearly all of them hit.
        let result = step_hostile(&self.contact, player, *shields);
        self.contact = result.state;
        *shields = result.shields;
        if result.hit {
            self.lifetime = Countdown60::default();
        }
        result.hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use netwars_spatial::Basis;

    #[test]
    fn a_shot_hits_exactly_when_the_original_shot_does() {
        let (mut hits, mut misses) = (0, 0);
        for distance in (300..20_000).step_by(37) {
            for side in [0, 200, 900, 1100] {
                let player = Vec3 {
                    x: side * 65_536,
                    y: 0,
                    z: distance * 65_536,
                };
                let shot = Shot {
                    basis: Basis::default(),
                    ..Shot::default()
                };
                let mut original = HostileShot { shot, ttl: 24 };
                let mut expected = false;
                while original.ttl > 0 {
                    let result = step_hostile(&original, player, 32);
                    expected |= result.hit;
                    original = result.state;
                }
                let mut modern = HostileShot60::new(shot);
                let mut shields = 32;
                let mut hit = false;
                while !modern.expired() {
                    hit |= modern.step(player, &mut shields);
                }
                assert_eq!(hit, expected, "distance {distance} side {side}");
                assert_eq!(shields, 32 - i16::from(expected));
                hits += u32::from(hit);
                misses += u32::from(!hit && side < 1000);
            }
        }
        // The original shot jumps twice the depth of its hit box, so many pass through.
        assert!(hits > 500 && misses > 500, "{hits} hits, {misses} misses");
    }
}
