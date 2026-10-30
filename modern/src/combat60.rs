//! 60 Hz combat integration over the reconstructed mission rules.
use crate::{
    clock60::ReferencePulse60,
    enemy60::Enemy60,
    hostile60::HostileShot60,
    hostile_missile60::HostileMissile60,
    linked60::Linked60,
    practice60::{Practice60, PracticeEvents},
    raider60::Raider60,
};
use netwars_spatial::{
    begin_collision_tick, end_collision_tick, initial_linked_objects, launch_hostile_missile,
    resolve_ram_model, score_enemy_kill, step_dead_pilot, CollisionState, Enemy, Input, Missile,
    Target, Vec3, HOSTILE_CAPACITY, IMPACT_VELOCITIES, INITIAL_SHIELDS, LINKED_HOME_POSITIONS,
    MISSILE_CAPACITY,
};

#[derive(Clone, Copy, Debug)]
enum Actor60 {
    Fighter(Enemy60),
    Raider(Raider60),
}

impl Actor60 {
    fn explosion_age_q16(&self) -> u32 {
        match self {
            Self::Fighter(actor) => actor.explosion_age_q16(),
            Self::Raider(actor) => actor.explosion_age_q16(),
        }
    }
    fn state(&self) -> Enemy {
        match self {
            Self::Fighter(actor) => actor.state,
            Self::Raider(actor) => actor.state,
        }
    }
    fn state_mut(&mut self) -> &mut Enemy {
        match self {
            Self::Fighter(actor) => &mut actor.state,
            Self::Raider(actor) => &mut actor.state,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CombatEvents {
    pub player: PracticeEvents,
    pub hostile_shots: u8,
    pub shield_hits: u8,
    pub ram_hits: u8,
    pub hostile_missiles: u8,
    pub reference_tick: u16,
    pub reference_edge: bool,
    pub score_delta: i32,
    pub linked_hits: u8,
    pub linked_removed: u8,
    pub linked_endangered: bool,
    pub pickup_collected: bool,
}

#[derive(Clone, Debug)]
pub struct Combat60 {
    pub player: Practice60,
    pub shields: i16,
    pub boost: i16,
    pub collision: CollisionState,
    actors: [Option<Actor60>; 8],
    hostile_shots: [Option<HostileShot60>; HOSTILE_CAPACITY],
    hostile_missiles: [Option<HostileMissile60>; MISSILE_CAPACITY],
    pub linked: [Linked60; 6],
    pub linked_remaining: i16,
    reference_clock: ReferencePulse60,
}

impl Default for Combat60 {
    fn default() -> Self {
        Self {
            player: Practice60::default(),
            shields: INITIAL_SHIELDS,
            boost: 0,
            collision: CollisionState::default(),
            actors: [None; 8],
            hostile_shots: [None; HOSTILE_CAPACITY],
            hostile_missiles: [None; MISSILE_CAPACITY],
            linked: initial_linked_objects().map(Linked60::new),
            linked_remaining: 6,
            reference_clock: ReferencePulse60::default(),
        }
    }
}

impl Combat60 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn actor_state(&self, slot: usize) -> Option<Enemy> {
        self.actors
            .get(slot)
            .and_then(|actor| actor.as_ref().map(Actor60::state))
    }

    pub fn display_enemies(&self) -> [Enemy; 8] {
        std::array::from_fn(|slot| self.actor_state(slot).unwrap_or_default())
    }

    pub fn display_hostile_missiles(&self) -> [Missile; MISSILE_CAPACITY] {
        self.hostile_missiles
            .map(|missile| missile.map_or(Missile::default(), |missile| missile.state))
    }

    pub fn display_hostile_shots(&self) -> [Option<(Vec3, i16)>; HOSTILE_CAPACITY] {
        self.hostile_shots
            .map(|shot| shot.map(|shot| (shot.shot.pos, 1)))
    }

    pub fn explosion_ages(&self) -> netwars_client::spatial::ExplosionAges {
        netwars_client::spatial::ExplosionAges {
            enemies: self
                .actors
                .map(|actor| actor.map_or(0, |actor| actor.explosion_age_q16())),
            linked: self.linked.map(|object| object.explosion_age_q16()),
            missiles: self.player.missile_explosion_ages(),
            hostile_missiles: self
                .hostile_missiles
                .map(|missile| missile.map_or(0, |missile| missile.explosion_age_q16())),
            pickup: 0,
        }
    }

    pub fn add_enemy(&mut self, slot: usize, enemy: Enemy, hp: i16) -> bool {
        if slot >= self.actors.len() || self.actors[slot].is_some() || hp <= 0 {
            return false;
        }
        let actor = if matches!(enemy.active, 2 | 3) {
            Enemy60::new(enemy).map(Actor60::Fighter)
        } else {
            Raider60::new(enemy).map(Actor60::Raider)
        };
        let Some(actor) = actor else {
            return false;
        };
        self.actors[slot] = Some(actor);
        self.player.targets[slot] = Target {
            pos: enemy.pos,
            active: enemy.active,
            phase: enemy.phase,
            hp,
        };
        true
    }

    /// Death handling, pickups and mission progression remain incomplete.
    pub fn step(&mut self, input: Input, missile: bool, mouse: Option<(i16, i16)>) -> CombatEvents {
        self.step_with_roll(input, missile, mouse, false, false)
    }

    pub fn step_with_roll(
        &mut self,
        input: Input,
        missile: bool,
        mouse: Option<(i16, i16)>,
        roll_ccw: bool,
        roll_cw: bool,
    ) -> CombatEvents {
        let edge = self.reference_clock.step();
        let tick = self.reference_clock.tick();
        if edge {
            self.collision = begin_collision_tick(self.collision);
            if self.collision.control_lock > 0 {
                self.collision =
                    step_dead_pilot(&self.player.flight.state, self.collision, input).collision;
            }
        }
        let old_targets = self.player.targets;
        let mut events = CombatEvents {
            player: self.player.step_for_player_with_roll(
                input,
                missile,
                mouse,
                Some(self.collision),
                self.shields > 0,
                Some(&mut self.boost),
                roll_ccw,
                roll_cw,
            ),
            reference_tick: tick,
            reference_edge: edge,
            ..CombatEvents::default()
        };
        if self.shields > 0 {
            for (before, after) in old_targets.iter().zip(self.player.targets.iter()) {
                if before.active > 0 && before.phase != -1 && after.phase == -1 {
                    events.score_delta = score_enemy_kill(events.score_delta, before.active);
                }
            }
        }
        for (index, slot) in self.actors.iter_mut().enumerate() {
            let Some(actor) = slot else { continue };
            let target = &mut self.player.targets[index];
            if target.phase == -1 && actor.state().phase != -1 {
                actor.state_mut().phase = -1;
                actor.state_mut().visual_scale = 1;
            }
            let free = self.hostile_shots.iter_mut().find(|shot| shot.is_none());
            let observer = self.player.flight.state.pos;
            let shot = match actor {
                Actor60::Fighter(actor) => {
                    actor.step(observer, tick, edge, free.is_some(), Vec3::default(), 1)
                }
                Actor60::Raider(actor) => {
                    let old = actor.state;
                    let claiming = (old.active == 1 && old.phase == 1 && old.visual_scale < 2)
                        || (old.active == 4 && old.phase == 2);
                    let linked_index = if claiming {
                        self.linked
                            .iter()
                            .position(|object| object.state.active > 0 && object.state.phase == 0)
                    } else {
                        old.target
                            .map(usize::from)
                            .filter(|&i| i < self.linked.len())
                    };
                    let linked = linked_index.map(|i| self.linked[i].state);
                    let free_missile = self
                        .hostile_missiles
                        .iter_mut()
                        .find(|missile| missile.is_none());
                    let result = actor.step(
                        observer,
                        linked,
                        free_missile.is_some(),
                        free.is_some(),
                        edge,
                        1,
                    );
                    if let Some(result) = result {
                        if let (Some(i), Some(mut object)) = (linked_index, result.linked) {
                            if result.claimed {
                                actor.state.target = Some(i as u8);
                                object.target = Some(index as u8);
                            }
                            self.linked[i].state = object;
                        }
                        if result.removed {
                            self.linked_remaining = self.linked_remaining.saturating_sub(1);
                            events.linked_removed += 1;
                        }
                        if old.active == 1 && old.phase == 2 && actor.state.phase == 3 {
                            events.linked_endangered = true;
                        }
                        if result.missile_requested {
                            if let Some(free_missile) = free_missile {
                                if let Some(missile) =
                                    launch_hostile_missile(&Missile::default(), &old, true)
                                {
                                    *free_missile = HostileMissile60::new(missile);
                                    if free_missile.is_some() {
                                        events.hostile_missiles += 1;
                                    }
                                }
                            }
                        }
                        result.shot
                    } else {
                        None
                    }
                }
            };
            if let Some(shot) = shot {
                if let Some(free) = free {
                    *free = Some(HostileShot60::new(shot));
                    events.hostile_shots += 1;
                }
            }
            let state = actor.state();
            let contact = resolve_ram_model(
                state,
                target.hp,
                &self.player.flight.state,
                self.collision,
                self.shields,
                IMPACT_VELOCITIES[0],
                1,
            );
            if contact.hit {
                events.shield_hits += 1;
                events.ram_hits += 1;
                self.shields = contact.shields;
                self.collision = contact.collision;
                self.player.flight.apply_impact(contact.state);
                *actor.state_mut() = contact.enemy;
                target.hp = contact.enemy_hp;
            }
            let state = actor.state();
            target.pos = state.pos;
            target.active = state.active;
            target.phase = state.phase;
            if state.active == 0 {
                *slot = None;
            }
        }
        for (index, object) in self.linked.iter_mut().enumerate() {
            let owner = object
                .state
                .target
                .and_then(|i| self.actors.get(usize::from(i)))
                .and_then(|actor| actor.as_ref().map(Actor60::state));
            object.step(
                LINKED_HOME_POSITIONS[index],
                owner.as_ref(),
                self.player.flight.state.pos,
                1,
            );
        }
        for slot in &mut self.hostile_missiles {
            let Some(missile) = slot else { continue };
            if missile.step(self.player.flight.state.pos, &mut self.shields) {
                events.shield_hits += 1;
            }
            if missile.state.active == 0 {
                *slot = None;
            }
        }
        for slot in &mut self.hostile_shots {
            let Some(shot) = slot else { continue };
            if shot.step(self.player.flight.state.pos, &mut self.shields) {
                events.shield_hits += 1;
            }
            if shot.expired() {
                *slot = None;
            }
        }
        let hits = self
            .player
            .hit_auxiliary(&mut self.hostile_missiles, &mut self.linked);
        self.linked_remaining = self.linked_remaining.saturating_sub(i16::from(hits.linked));
        events.linked_hits = hits.linked;
        events.score_delta =
            netwars_spatial::add_score(events.score_delta, i32::from(hits.missiles) * 25);
        if edge && self.shields > 0 {
            self.collision = end_collision_tick(self.collision);
        }
        events
    }
}
