//! Experimental 60 Hz practice combat, independent of the main game loop.
use crate::{
    flight60::Flight60, hostile_missile60::HostileMissile60, linked60::Linked60,
    missile60::Missile60, pickup60::Pickup60, projectile60::Projectile60,
};
use netwars_spatial::{
    apply_gun_hit, apply_powered_gun_hit, consume_gun_charge, fighter_contact_model,
    launch_missile, target_contact, Flight, Input, Missile, Target, INITIAL_MISSILE_AMMO,
    MISSILE_CAPACITY,
};

pub const PLAYER_BULLET_CAPACITY: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PracticeEvents {
    pub fired: bool,
    pub hits: u8,
    pub destroyed: u8,
    pub missile_launched: bool,
    pub missile_hits: u8,
    pub no_target: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuxiliaryHits {
    pub missiles: u8,
    pub linked: u8,
}

#[derive(Clone, Debug)]
pub struct Practice60 {
    pub flight: Flight60,
    pub targets: [Target; 8],
    bullets: [Option<Projectile60>; PLAYER_BULLET_CAPACITY],
    missiles: [Option<Missile60>; MISSILE_CAPACITY],
    pub missile_ammo: i16,
    pub gun_power: i16,
    powered: bool,
    model_exponent: i16,
}

impl Default for Practice60 {
    fn default() -> Self {
        Self {
            flight: Flight60::default(),
            targets: [Target::default(); 8],
            bullets: [None; PLAYER_BULLET_CAPACITY],
            missiles: [None; MISSILE_CAPACITY],
            missile_ammo: INITIAL_MISSILE_AMMO,
            gun_power: 0,
            powered: false,
            model_exponent: 0,
        }
    }
}

impl Practice60 {
    pub fn from_targets(targets: [Target; 8]) -> Self {
        Self {
            targets,
            ..Self::default()
        }
    }

    pub fn enable_powered_gun(&mut self) {
        self.powered = true;
    }

    pub fn enable_mission_rules(&mut self) {
        self.powered = true;
        self.model_exponent = 1;
    }

    pub fn active_bullets(&self) -> usize {
        self.bullets.iter().flatten().count()
    }

    pub fn tracks_target(&self, index: usize) -> bool {
        self.missiles.iter().flatten().any(|missile| {
            missile.state.active > 0
                && missile.state.phase == 0
                && missile.state.target == u8::try_from(index).ok()
        })
    }

    pub fn display_shots(&self) -> [Option<(netwars_spatial::Vec3, i16)>; PLAYER_BULLET_CAPACITY] {
        self.bullets
            .map(|bullet| bullet.map(|bullet| (bullet.shot.pos, 1)))
    }

    pub fn display_missiles(&self) -> [Missile; MISSILE_CAPACITY] {
        self.missiles
            .map(|missile| missile.map_or(Missile::default(), |missile| missile.state))
    }

    pub fn missile_explosion_ages(&self) -> [u32; MISSILE_CAPACITY] {
        self.missiles
            .map(|missile| missile.map_or(0, |missile| missile.explosion_age_q16()))
    }

    /// Resolve surviving player bullets against non-NPC targets in original priority order.
    pub fn hit_auxiliary(
        &mut self,
        missiles: &mut [Option<HostileMissile60>; MISSILE_CAPACITY],
        linked: &mut [Linked60; 6],
    ) -> AuxiliaryHits {
        let mut hits = AuxiliaryHits::default();
        for slot in &mut self.bullets {
            let Some(bullet) = slot else { continue };
            if let Some(missile) = missiles.iter_mut().flatten().find(|missile| {
                missile.state.active > 0
                    && missile.state.phase >= 0
                    && bullet.hits(missile.state.pos, 0)
            }) {
                missile.state.phase = -1;
                missile.state.visual_scale = 0;
                hits.missiles += 1;
                *slot = None;
            } else if let Some(object) = linked.iter_mut().find(|object| {
                object.state.active > 0
                    && object.state.phase >= 0
                    && bullet.hits(object.state.pos, 1)
            }) {
                object.state.phase = -1;
                object.state.visual_scale = 0;
                hits.linked += 1;
                *slot = None;
            }
        }
        hits
    }

    pub fn hit_pickup(&mut self, pickup: &mut Pickup60) -> bool {
        if pickup.state.active <= 0 {
            return false;
        }
        if let Some(slot) = self.bullets.iter_mut().find(|slot| {
            slot.as_ref()
                .is_some_and(|bullet| bullet.hits(pickup.state.pos, 0))
        }) {
            pickup.state.active = -1;
            pickup.state.visual_scale = 0;
            *slot = None;
            true
        } else {
            false
        }
    }

    pub fn step(&mut self, input: Input) -> PracticeEvents {
        self.step_with_missile(input, false)
    }

    /// `missile_request` is a single launch edge, not a held-button state.
    pub fn step_with_missile(&mut self, input: Input, missile_request: bool) -> PracticeEvents {
        self.step_controls(input, missile_request, None)
    }

    pub fn step_controls(
        &mut self,
        input: Input,
        missile_request: bool,
        mouse: Option<(i16, i16)>,
    ) -> PracticeEvents {
        self.step_with_collision(input, missile_request, mouse, None)
    }

    pub fn step_with_collision(
        &mut self,
        input: Input,
        missile_request: bool,
        mouse: Option<(i16, i16)>,
        collision: Option<netwars_spatial::CollisionState>,
    ) -> PracticeEvents {
        self.step_for_player(input, missile_request, mouse, collision, true)
    }

    pub fn step_for_player(
        &mut self,
        input: Input,
        missile_request: bool,
        mouse: Option<(i16, i16)>,
        collision: Option<netwars_spatial::CollisionState>,
        alive: bool,
    ) -> PracticeEvents {
        self.step_for_player_with_boost(input, missile_request, mouse, collision, alive, None)
    }

    pub fn step_for_player_with_boost(
        &mut self,
        input: Input,
        missile_request: bool,
        mouse: Option<(i16, i16)>,
        collision: Option<netwars_spatial::CollisionState>,
        alive: bool,
        boost: Option<&mut i16>,
    ) -> PracticeEvents {
        let mut events = PracticeEvents::default();
        for slot in &mut self.bullets {
            if slot.as_ref().is_some_and(Projectile60::expired) {
                *slot = None;
            }
        }
        let before = self.flight.state;
        let fired = if alive {
            self.flight.step_with_boost(input, mouse, collision, boost)
        } else {
            self.flight
                .step_dead(input, mouse, collision.unwrap_or_default());
            None
        };
        if let Some(shot) = fired {
            if let Some(slot) = self.bullets.iter_mut().find(|slot| slot.is_none()) {
                *slot = Some(Projectile60::new(shot, 24));
                if self.powered {
                    self.gun_power = consume_gun_charge(self.gun_power);
                }
                events.fired = true;
            }
        }
        if alive && missile_request {
            let target = self.targets.iter().position(|target| {
                if target.active <= 0 || target.phase == -1 {
                    return false;
                }
                if self.model_exponent == 0 {
                    target_contact(&before, target.pos).lock
                } else {
                    let enemy = Missile {
                        pos: target.pos,
                        active: target.active,
                        phase: target.phase,
                        visual_scale: crate::rotation60::visual_range(
                            target.pos,
                            before.pos,
                            self.model_exponent,
                        ),
                        ..Missile::default()
                    };
                    fighter_contact_model(&before, &enemy, self.model_exponent).lock
                }
            });
            events.no_target = target.is_none();
            let slot = self.missiles.iter_mut().find(|slot| slot.is_none());
            let launch_frame = Flight {
                basis: self.flight.state.basis,
                ..before
            };
            let outcome = launch_missile(
                &launch_frame,
                &Missile::default(),
                self.missile_ammo,
                target.is_some(),
                slot.is_some(),
                target.map(|i| i as u8),
            );
            self.missile_ammo = outcome.ammo;
            if let (Some(slot), Some(missile)) = (slot, outcome.missile) {
                *slot = Missile60::new(missile);
                events.missile_launched = slot.is_some();
            }
        }
        for slot in &mut self.missiles {
            let Some(missile) = slot else { continue };
            let index = missile
                .state
                .target
                .map(usize::from)
                .filter(|&index| index < self.targets.len());
            let mut no_target = Target::default();
            let target = index.map_or(&mut no_target, |index| &mut self.targets[index]);
            if missile.step(target, self.flight.state.pos) {
                events.missile_hits += 1;
                if target.phase == -1 {
                    events.destroyed += 1;
                }
            }
            if missile.state.active == 0 {
                *slot = None;
            }
        }
        for slot in &mut self.bullets {
            let Some(projectile) = slot else { continue };
            if projectile.step().is_none() {
                *slot = None;
                continue;
            }
            if let Some(target) = self.targets.iter_mut().find(|target| {
                target.active > 0
                    && target.phase >= 0
                    && projectile.hits(target.pos, self.model_exponent)
            }) {
                *target = if self.powered {
                    apply_powered_gun_hit(*target, self.gun_power)
                } else {
                    apply_gun_hit(*target)
                };
                events.hits += 1;
                if target.phase == -1 {
                    events.destroyed += 1;
                }
                *slot = None;
            }
        }
        events
    }
}
