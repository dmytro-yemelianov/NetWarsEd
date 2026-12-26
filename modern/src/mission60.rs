//! 60 Hz stage orchestration over the reconstructed mission rules.
use crate::{
    combat60::{Combat60, CombatEvents},
    flight60::Flight60,
    linked60::Linked60,
    pickup60::Pickup60,
    spawn60::Spawn60,
    time60::Countdown60,
};
use netwars_client::spatial::MissionPresentation;
use netwars_spatial::{
    add_score, finish_stage, pickup_notice, reset_stage_linked, reset_stage_notice, resolve_death,
    short_notice, spawn_pickup, Basis, DeathAction, Enemy, Flight, Input, PickupResources, Vec3,
    INITIAL_HIGH_SCORES, LINKED_HOME_POSITIONS,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageStatus60 {
    Playing,
    Cleared,
    PlayerDestroyed,
}

#[derive(Clone, Debug)]
pub struct Mission60 {
    pub combat: Combat60,
    pub spawn: Spawn60,
    pub ticks: u64,
    display_state: Flight,
    pub pickup: Pickup60,
    pub pickup_cycle: i16,
    pub score: i32,
    pub stage: i16,
    pub stage_bonus: i32,
    stage_awarded: bool,
    pub high_score_threshold: i32,
    pub death_countdown: Option<i16>,
    pub death_ready: bool,
    pub game_over: bool,
    pub new_high_score: bool,
    pub notice: Option<&'static str>,
    damage_flash: Countdown60,
    death_ack_pending: bool,
}

impl Mission60 {
    pub fn new(stage: i16) -> Self {
        let mut combat = Combat60::new();
        combat.player.enable_mission_rules();
        let spawn = Spawn60::new(stage, combat.linked_remaining);
        Self {
            combat,
            spawn,
            ticks: 0,
            display_state: Flight::default(),
            pickup: Pickup60::default(),
            pickup_cycle: 0,
            score: 0,
            stage,
            stage_bonus: 0,
            stage_awarded: false,
            high_score_threshold: INITIAL_HIGH_SCORES[0],
            death_countdown: None,
            death_ready: false,
            game_over: false,
            new_high_score: false,
            notice: None,
            damage_flash: Countdown60::default(),
            death_ack_pending: false,
        }
    }

    /// Preliminary status; full transitions and presentation remain.
    pub fn status(&self) -> StageStatus60 {
        if self.game_over || self.death_ready {
            StageStatus60::PlayerDestroyed
        } else if self.combat.shields > 0 && self.spawn.mission.remaining == 0 {
            StageStatus60::Cleared
        } else {
            StageStatus60::Playing
        }
    }

    pub fn acknowledge_death(&mut self) {
        if self.combat.shields <= 0 {
            self.death_ack_pending = true;
        }
    }

    pub fn presentation(&self) -> MissionPresentation {
        let mut explosion_ages = self.combat.explosion_ages();
        explosion_ages.pickup = self.pickup.explosion_age_q16();
        MissionPresentation {
            state: self.combat.player.flight.state,
            display_state: self.display_state,
            targets: self.combat.player.targets,
            enemies: self.combat.display_enemies(),
            linked: self.combat.linked.map(|linked| linked.state),
            missiles: self.combat.player.display_missiles(),
            hostile_missiles: self.combat.display_hostile_missiles(),
            player_shots: self.combat.player.display_shots(),
            hostile_shots: self.combat.display_hostile_shots(),
            pickup: self.pickup.state,
            mission: self.spawn.mission,
            stage: self.stage,
            score: self.score,
            stage_bonus: self.stage_bonus,
            shields: self.combat.shields,
            ammo: self.combat.player.missile_ammo,
            boost: self.combat.boost,
            gun_power: self.combat.player.gun_power,
            linked_remaining: self.combat.linked_remaining,
            collision: self.combat.collision,
            ticks: self.ticks,
            death_countdown: self.death_countdown,
            death_ready: self.death_ready,
            game_over: self.game_over,
            new_high_score: self.new_high_score,
            notice: self.notice,
            damage_flash: !self.damage_flash.expired(),
            explosion_ages,
        }
    }

    /// Begin the next stage after the completion screen has been acknowledged.
    pub fn continue_stage(&mut self) -> bool {
        if self.status() != StageStatus60::Cleared || !self.stage_awarded {
            return false;
        }
        let next_stage = self.stage.wrapping_add(1);
        let restore = next_stage & 3 == 0;
        let mut player_state = self.combat.player.flight.state;
        player_state.pos = Vec3::default();
        player_state.vel = Vec3::default();
        player_state.basis = Basis::default();
        player_state.throttle = 0;
        player_state.fire_gate = 0;
        let Some(flight) = Flight60::from_flight(player_state) else {
            return false;
        };
        let mut next = Combat60::new();
        next.shields = self.combat.shields;
        next.boost = self.combat.boost;
        next.collision = reset_stage_notice(self.combat.collision);
        next.player.enable_mission_rules();
        next.player.flight = flight;
        next.player.missile_ammo = self.combat.player.missile_ammo;
        next.player.gun_power = self.combat.player.gun_power;
        next.linked_remaining = if restore {
            6
        } else {
            self.combat.linked_remaining
        };
        for (index, object) in next.linked.iter_mut().enumerate() {
            *object = Linked60::new(reset_stage_linked(
                &self.combat.linked[index].state,
                LINKED_HOME_POSITIONS[index],
                restore,
            ));
        }
        self.stage = next_stage;
        self.spawn = Spawn60::new(next_stage, next.linked_remaining);
        self.combat = next;
        self.display_state = self.combat.player.flight.view_state();
        self.ticks = 0;
        self.pickup = Pickup60::default();
        self.stage_bonus = 0;
        self.stage_awarded = false;
        self.death_countdown = None;
        self.death_ready = false;
        self.death_ack_pending = false;
        self.notice = None;
        self.damage_flash = Countdown60::default();
        true
    }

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
        if self.game_over || self.status() == StageStatus60::Cleared {
            return CombatEvents::default();
        }
        let before: [bool; 8] = std::array::from_fn(|i| self.combat.actor_state(i).is_some());
        self.damage_flash.step();
        let mut events = self
            .combat
            .step_with_roll(input, missile, mouse, roll_ccw, roll_cw);
        if events.player.missile_launched || events.player.no_target {
            self.combat.collision = short_notice(self.combat.collision);
            self.notice = Some(if events.player.missile_launched {
                "Missile Launched"
            } else {
                "No Target"
            });
        }
        if events.hostile_missiles > 0 {
            self.combat.collision = short_notice(self.combat.collision);
            self.notice = Some("WARNING: MISSILE LAUNCH DETECTED");
        }
        if events.linked_removed > 0 || events.linked_endangered {
            self.combat.collision = short_notice(self.combat.collision);
            self.notice = Some(if events.linked_removed > 0 {
                "POD DESTROYED"
            } else {
                "WARNING: POD IN DANGER"
            });
        }
        if events.ram_hits > 0 {
            self.notice = Some("COLLISION");
        }
        if events.shield_hits > 0 {
            self.damage_flash = Countdown60::from_dos_ticks(6);
        }
        self.score = add_score(self.score, events.score_delta);
        self.ticks = self.ticks.wrapping_add(1);
        for (index, was_active) in before.into_iter().enumerate() {
            if was_active && self.combat.actor_state(index).is_none() {
                self.spawn.mission.remaining = self.spawn.mission.remaining.saturating_sub(1);
            }
        }
        let mut enemies: [Enemy; 8] =
            std::array::from_fn(|i| self.combat.actor_state(i).unwrap_or_default());
        let mut targets = self.combat.player.targets;
        if let Some(index) = self.spawn.step(
            events.reference_tick,
            events.reference_edge,
            &self.combat.player.flight.state,
            &mut enemies,
            &mut targets,
            self.combat.linked_remaining,
        ) {
            let added = self
                .combat
                .add_enemy(index, enemies[index], targets[index].hp);
            debug_assert!(added, "spawned enemy must fit the chosen free slot");
        }
        if events.reference_edge && events.reference_tick & 127 == 0 {
            let result = spawn_pickup(
                &self.pickup.state,
                self.pickup_cycle,
                self.combat.collision.rng,
            );
            self.pickup_cycle = result.cycle;
            self.combat.collision.rng = result.rng;
            if result.spawned {
                self.pickup = Pickup60::new(result.state);
            }
        }
        self.combat.player.hit_pickup(&mut self.pickup);
        let mut resources = PickupResources {
            shields: self.combat.shields,
            ammo: self.combat.player.missile_ammo,
            boost: self.combat.boost,
            gun_power: self.combat.player.gun_power,
        };
        let pickup_kind = self.pickup.state.active;
        events.pickup_collected = self.pickup.step(
            self.combat.player.flight.state.pos,
            self.combat.collision.immunity,
            &mut resources,
        );
        if events.pickup_collected {
            self.combat.collision = pickup_notice(self.combat.collision);
            self.notice = match pickup_kind {
                1 => Some("EXTRA SHIELDS"),
                2 => Some("MISSILES"),
                3 => Some("EXTRA THRUST"),
                4 => Some("EXTRA FIRE POWER"),
                _ => self.notice,
            };
        }
        self.combat.shields = resources.shields;
        self.combat.player.missile_ammo = resources.ammo;
        self.combat.boost = resources.boost;
        self.combat.player.gun_power = resources.gun_power;
        self.display_state = self.combat.player.flight.view_state();
        if !self.stage_awarded && self.combat.shields > 0 && self.spawn.mission.remaining == 0 {
            let completed = finish_stage(
                self.stage,
                self.combat.linked_remaining,
                self.score,
                self.combat.shields,
            );
            self.score = completed.score;
            self.combat.shields = completed.shields;
            self.stage_bonus = completed.bonus;
            self.stage_awarded = true;
            self.combat.player.flight.state.pos = Vec3::default();
            self.combat.player.flight.state.vel = Vec3::default();
            self.combat.player.flight.state.basis = Basis::default();
        }
        if self.combat.shields <= 0 && events.reference_edge {
            let death = resolve_death(
                self.death_countdown.unwrap_or(64),
                self.score,
                self.high_score_threshold,
                self.death_ack_pending,
            );
            self.death_ack_pending = false;
            self.death_countdown = Some(death.countdown);
            self.death_ready = death.action != DeathAction::Countdown;
            if matches!(
                death.action,
                DeathAction::HighScore | DeathAction::Acknowledged
            ) {
                self.combat.shields = death.shields;
                self.game_over = true;
                self.new_high_score = death.action == DeathAction::HighScore;
            }
        } else if self.combat.shields > 0 && self.death_countdown.is_some() {
            self.death_countdown = None;
            self.death_ready = false;
        }
        events
    }
}
