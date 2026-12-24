//! Presentation of the reconstructed keyboard flight kernel.
//! Practice landmarks and display cadence are host choices, not recovered DOS rules.
use crate::{
    camera::Camera,
    classic_menu::{ClassicMenu, ITEMS, LABELS, MENU_X, POPUP_WIDTH},
    classic_models::{local_models, ClassicModel, ClassicModels, ModelKind},
    draw::{Color, Point2D, Point3D, RenderBuffer, Viewport},
    mesh::{interceptor, WireframeMesh},
    postgame::{PostGame, PostGameScreen},
};
use netwars_spatial::{
    add_score, apply_gun_hit, apply_powered_gun_hit, begin_collision_tick, bullet_hit,
    bullet_hit_model, consume_gun_charge, end_collision_tick, fighter_at, fighter_contact_model,
    finish_stage, guard_at, hud_velocity, initial_linked_objects, insert_high_score,
    integrate_position, launch_hostile_missile, launch_missile, pickup_notice, project_star,
    reset_stage_enemy, reset_stage_linked, reset_stage_notice, resolve_death, resolve_ram_model,
    score_enemy_kill, setup_mission, short_notice, spawn_pickup, step_dead_pilot, step_enemy_model,
    step_hostile, step_hostile_missile, step_interstage_model, step_linked_object_model,
    step_missile, step_mouse_dead_pilot, step_mouse_powered_pilot, step_pickup, step_pilot,
    step_powered_pilot, step_raider_model, step_spawn, step_stage_intro, target_contact,
    type_four_at, type_one_at, Axis3, Basis, CollisionState, Enemy, Flight, HostileShot, Input,
    Missile, MissionSetup, PickupResources, Shot, Target, Vec3, FIGHTER_HP, GUARD_HP,
    HOSTILE_CAPACITY, HOSTILE_LIFETIME, IMPACT_VELOCITIES, INITIAL_MISSILE_AMMO, INITIAL_SHIELDS,
    LINKED_HOME_POSITIONS, MISSILE_CAPACITY, STAR_DIRECTIONS, TYPE_FOUR_HP, TYPE_ONE_HP,
};
use netwars_spatial::{DeathAction, INITIAL_HIGH_SCORES};

// Standard PC BIOS INT 1Ch period. Modified PITs and slow DOS rendering can
// change the actual cadence; see spec/static/timer-rea-2026-10-28.md.
pub const DISPLAY_STEP: f64 = 65536.0 / 1_193_180.0;
pub const LOCAL_PROJECTILES: usize = 8;

fn timer_remainder(elapsed: f64) -> f64 {
    let remainder = elapsed % DISPLAY_STEP;
    let slop = DISPLAY_STEP * 1e-12;
    if remainder <= slop || DISPLAY_STEP - remainder <= slop {
        0.0
    } else {
        remainder
    }
}

/// Continuous host approximation of the BIOS interrupt phase, including menus.
#[derive(Default)]
pub struct BiosPhase {
    phase: f64,
}

impl BiosPhase {
    pub fn advance(&mut self, dt: f64) -> Result<(), &'static str> {
        if !dt.is_finite() || dt < 0.0 || !(self.phase + dt).is_finite() {
            return Err("frame time must be finite and nonnegative");
        }
        self.phase = timer_remainder(self.phase + dt);
        Ok(())
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncounterMode {
    Combat,
    Mission,
    Practice,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BattleStatus {
    Playing,
    Victory,
    Defeat,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PilotInput {
    pub flight: Input,
    pub missile: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MissileStatus {
    #[default]
    Ready,
    Launched,
    NoLock,
    Empty,
    Full,
}

/// Calls to the original single-channel PC speaker effect selector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakerCue {
    Explosion,
    Damage,
    Pickup,
    Alert,
    Shot,
}

/// Frame-rate input edges survive until the next fixed simulation update.
/// Guns repeat while held; missile requests are one per press.
#[derive(Default)]
pub struct WeaponControls {
    fire_held: bool,
    fire_pending: bool,
    missile_pending: u32,
    fire_blocked: bool,
    missile_blocked: bool,
}

impl WeaponControls {
    pub fn sample(
        &mut self,
        fire_held: bool,
        fire_pressed: bool,
        missile_held: bool,
        missile_pressed: bool,
    ) {
        if !fire_held {
            self.fire_blocked = false;
        }
        if !missile_held {
            self.missile_blocked = false;
        }
        self.fire_held = fire_held && !self.fire_blocked;
        self.fire_pending |= fire_pressed && !self.fire_blocked;
        if missile_pressed && !self.missile_blocked {
            self.missile_pending = self.missile_pending.saturating_add(1);
        }
    }

    pub fn next_tick(&mut self) -> (bool, bool) {
        let result = (
            self.fire_held || self.fire_pending,
            self.missile_pending > 0,
        );
        self.fire_pending = false;
        self.missile_pending = self.missile_pending.saturating_sub(1);
        result
    }

    /// Pause/reset discard queued clicks and require release before firing again.
    pub fn suspend(&mut self) {
        *self = Self {
            fire_blocked: true,
            missile_blocked: true,
            ..Self::default()
        };
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bullet {
    pub shot: Shot,
    pub remaining: u8,
    pub impact_remaining: u8,
}

pub struct FlightScene {
    pub state: Flight,
    pub bullets: [Bullet; LOCAL_PROJECTILES],
    pub missiles: [Missile; MISSILE_CAPACITY],
    pub targets: [Target; 8],
    pub enemies: [Enemy; 8],
    pub linked_objects: [Enemy; 6],
    pub linked_remaining: i16,
    pub hostile_missiles: [Missile; MISSILE_CAPACITY],
    pub mission: Option<MissionSetup>,
    pub stage: i16,
    pub score: i32,
    pub stage_bonus: i32,
    intermission_awarded: bool,
    pub death_countdown: Option<i16>,
    death_ready: bool,
    death_ack_pending: bool,
    pub game_over: bool,
    pub new_high_score: bool,
    pub high_scores: [i32; 10],
    pub high_score_names: [[u8; 4]; 10],
    pub high_score_slot: Option<usize>,
    pub pickup: Enemy,
    pub pickup_cycle: i16,
    pub boost: i16,
    pub gun_power: i16,
    pub guard_waypoint: Vec3,
    pub hostile_shots: [HostileShot; HOSTILE_CAPACITY],
    player_shot_display: [Option<(Vec3, i16)>; LOCAL_PROJECTILES],
    hostile_shot_display: [Option<(Vec3, i16)>; HOSTILE_CAPACITY],
    enemy_display: [Enemy; 8],
    linked_display: [Enemy; 6],
    missile_display: [Missile; MISSILE_CAPACITY],
    hostile_missile_display: [Missile; MISSILE_CAPACITY],
    pickup_display: Enemy,
    display_state: Flight,
    display_velocity: Axis3,
    display_shields: i16,
    display_boost: i16,
    display_gun_power: i16,
    display_score: i32,
    display_missile_ammo: i16,
    notice: Option<&'static str>,
    display_notice: Option<&'static str>,
    display_death: bool,
    display_restart_prompt: bool,
    speaker_events: Vec<SpeakerCue>,
    interstage_basis: Basis,
    intro_basis: Basis,
    pub shields: i16,
    pub collision: CollisionState,
    pub missile_ammo: i16,
    pub missile_status: MissileStatus,
    pub ticks: u64,
    pub radar_range: f32,
    pub radar_level: i16,
    accumulator: f64,
    mesh: WireframeMesh,
    classic_models: Option<std::sync::Arc<ClassicModels>>,
    target_locks: [bool; 8],
    launch_enabled: bool,
    mode: EncounterMode,
    wireframe: bool,
    mouse_aim: Option<(i16, i16)>,
    damage_flash: u8,
}
impl Default for FlightScene {
    fn default() -> Self {
        Self::new(EncounterMode::Combat)
    }
}
impl FlightScene {
    pub fn practice() -> Self {
        Self::new(EncounterMode::Practice)
    }

    pub fn mission() -> Self {
        Self::new(EncounterMode::Mission)
    }

    /// Create a mission using the DOS startup seed rule for the supplied time.
    pub fn mission_with_timestamp(seconds: i64) -> Self {
        let mut scene = Self::mission();
        scene.collision.rng = netwars_spatial::seed_rng(seconds);
        scene
    }

    pub fn new(mode: EncounterMode) -> Self {
        let mut targets = practice_targets();
        let mut enemies = [Enemy::default(); 8];
        if mode == EncounterMode::Mission {
            targets = [Target::default(); 8];
        }
        if mode == EncounterMode::Combat {
            // A preview encounter, not a recovered mission or spawn sequence.
            for (i, target) in targets.iter_mut().enumerate() {
                if i < 4 {
                    let facing = Basis {
                        forward: Axis3 {
                            x: 0,
                            y: 0,
                            z: -16384,
                        },
                        right: Axis3 {
                            x: -16384,
                            y: 0,
                            z: 0,
                        },
                        up: Axis3 {
                            x: 0,
                            y: 16384,
                            z: 0,
                        },
                    };
                    enemies[i] = match i {
                        0 => type_one_at(target.pos, facing, 500),
                        1 => fighter_at(target.pos, facing),
                        2 => guard_at(target.pos, facing),
                        _ => type_four_at(target.pos, facing),
                    };
                    target.active = enemies[i].active;
                    target.hp = match i {
                        0 => TYPE_ONE_HP,
                        1 => FIGHTER_HP,
                        2 => GUARD_HP,
                        _ => TYPE_FOUR_HP,
                    };
                } else {
                    *target = Target::default();
                }
            }
        }
        Self {
            state: Flight::default(),
            bullets: [Bullet::default(); LOCAL_PROJECTILES],
            missiles: [Missile::default(); MISSILE_CAPACITY],
            targets,
            enemies,
            linked_objects: if mode != EncounterMode::Practice {
                initial_linked_objects()
            } else {
                [Enemy::default(); 6]
            },
            linked_remaining: if mode != EncounterMode::Practice {
                6
            } else {
                0
            },
            hostile_missiles: [Missile::default(); MISSILE_CAPACITY],
            mission: if mode == EncounterMode::Mission {
                Some(setup_mission(0, 6))
            } else {
                None
            },
            death_countdown: None,
            death_ready: false,
            death_ack_pending: false,
            game_over: false,
            new_high_score: false,
            high_scores: INITIAL_HIGH_SCORES,
            high_score_names: [[0; 4]; 10],
            high_score_slot: None,
            stage: 0,
            score: 0,
            stage_bonus: 0,
            intermission_awarded: false,
            pickup: Enemy::default(),
            pickup_cycle: 0,
            boost: 0,
            gun_power: 0,
            guard_waypoint: Vec3::default(),
            hostile_shots: [HostileShot::default(); HOSTILE_CAPACITY],
            player_shot_display: [None; LOCAL_PROJECTILES],
            hostile_shot_display: [None; HOSTILE_CAPACITY],
            enemy_display: [Enemy::default(); 8],
            linked_display: [Enemy::default(); 6],
            missile_display: [Missile::default(); MISSILE_CAPACITY],
            hostile_missile_display: [Missile::default(); MISSILE_CAPACITY],
            pickup_display: Enemy::default(),
            display_state: Flight::default(),
            display_velocity: Axis3::default(),
            display_shields: INITIAL_SHIELDS,
            display_boost: 0,
            display_gun_power: 0,
            display_score: 0,
            display_missile_ammo: INITIAL_MISSILE_AMMO,
            notice: None,
            display_notice: None,
            display_death: false,
            display_restart_prompt: false,
            speaker_events: Vec::new(),
            interstage_basis: Basis::default(),
            intro_basis: Basis::default(),
            shields: INITIAL_SHIELDS,
            collision: CollisionState::default(),
            missile_ammo: INITIAL_MISSILE_AMMO,
            missile_status: MissileStatus::Ready,
            ticks: 0,
            radar_range: 6000.0,
            radar_level: -1,
            accumulator: 0.0,
            mesh: interceptor(),
            classic_models: local_models(),
            target_locks: [false; 8],
            launch_enabled: false,
            mode,
            wireframe: false,
            mouse_aim: None,
            damage_flash: 0,
        }
    }

    pub fn mode(&self) -> EncounterMode {
        self.mode
    }

    pub fn set_wireframe(&mut self, wireframe: bool) {
        self.wireframe = wireframe;
    }

    pub fn wireframe(&self) -> bool {
        self.wireframe
    }

    /// Select cursor steering at a DOS logical screen coordinate, or keyboard steering.
    pub fn set_mouse_aim(&mut self, position: Option<(i16, i16)>) {
        self.mouse_aim = position.map(|(x, y)| (x.clamp(0, 639), y.clamp(0, 350)));
    }

    /// Advance one original stage-intro orientation frame without advancing play.
    pub fn stage_intro_frame(&mut self) {
        if self.mode == EncounterMode::Mission {
            self.state = step_stage_intro(&self.state);
            self.intro_basis = step_interstage_model(self.intro_basis);
        }
    }

    pub fn battle_status(&self) -> BattleStatus {
        if self.mode == EncounterMode::Practice {
            return BattleStatus::Playing;
        }
        if self.mode == EncounterMode::Mission && self.game_over {
            return BattleStatus::Defeat;
        }
        if self.shields <= 0 && (self.mode != EncounterMode::Mission || self.death_ready) {
            BattleStatus::Defeat
        } else if self.shields <= 0 {
            BattleStatus::Playing
        } else if self.mission.is_some_and(|m| m.remaining == 0)
            || (self.mode == EncounterMode::Combat
                && self.enemies.iter().all(|e| e.active == 0)
                && self.hostile_shots.iter().all(|s| s.ttl == 0)
                && self.hostile_missiles.iter().all(|m| m.active == 0))
        {
            BattleStatus::Victory
        } else {
            BattleStatus::Playing
        }
    }

    /// A DOS mission continues updating while the game-over prompt is visible.
    pub fn is_simulating(&self) -> bool {
        !self.game_over
            && (self.battle_status() == BattleStatus::Playing
                || (self.mode == EncounterMode::Mission
                    && self.battle_status() == BattleStatus::Defeat))
    }

    pub fn restart(&mut self) {
        let zoom = self.radar_range;
        let radar_level = self.radar_level;
        let scores = self.high_scores;
        let names = self.high_score_names;
        let rng = self.collision.rng;
        let mouse_aim = self.mouse_aim;
        let wireframe = self.wireframe;
        *self = Self::new(self.mode);
        self.radar_range = zoom;
        self.radar_level = radar_level;
        self.high_scores = scores;
        self.high_score_names = names;
        self.mouse_aim = mouse_aim;
        self.wireframe = wireframe;
        if self.mode == EncounterMode::Mission {
            self.collision.rng = rng;
        }
    }

    /// Start a new single-player game at an original level-selector entry.
    pub fn restart_at_level(&mut self, level: i16) {
        self.restart();
        if self.mode == EncounterMode::Mission {
            self.stage = level.clamp(0, 7);
            self.mission = Some(setup_mission(self.stage, self.linked_remaining));
        }
    }

    /// Complete the pending initials entry and reset the finished game's score.
    pub fn commit_high_score(&mut self, slot: usize, name: [u8; 4]) -> bool {
        if !self.game_over || self.high_score_slot != Some(slot) {
            return false;
        }
        self.high_score_names[slot] = name;
        self.score = 0;
        true
    }

    /// Queue one acknowledgement for the next simulated death update.
    pub fn acknowledge_death(&mut self) {
        if self.mode == EncounterMode::Mission && self.shields <= 0 && !self.game_over {
            self.death_ack_pending = true;
        }
    }

    fn begin_intermission(&mut self) {
        if self.mode != EncounterMode::Mission || self.intermission_awarded || self.shields <= 0 {
            return;
        }
        let result = finish_stage(self.stage, self.linked_remaining, self.score, self.shields);
        self.score = result.score;
        self.shields = result.shields;
        self.stage_bonus = result.bonus;
        self.intermission_awarded = true;
        self.interstage_basis = Basis::default();
        // Original 43a2 calls 3c08 before displaying the interstage screen.
        self.state.pos = Vec3::default();
        self.state.vel = Vec3::default();
        self.state.basis = Basis::default();
    }

    /// Acknowledge the mission-clear screen and initialize the next stage.
    pub fn continue_mission(&mut self) -> bool {
        if self.mode != EncounterMode::Mission || self.battle_status() != BattleStatus::Victory {
            return false;
        }
        self.begin_intermission();
        self.stage = self.stage.wrapping_add(1);
        let restore = self.stage & 3 == 0;
        if restore {
            self.linked_remaining = 6;
        }
        for (i, object) in self.linked_objects.iter_mut().enumerate() {
            *object = reset_stage_linked(object, LINKED_HOME_POSITIONS[i], restore);
        }
        self.mission = Some(setup_mission(self.stage, self.linked_remaining));
        for (enemy, target) in self.enemies.iter_mut().zip(&mut self.targets) {
            *enemy = reset_stage_enemy(enemy);
            target.pos = enemy.pos;
            target.active = enemy.active;
            target.phase = enemy.phase;
        }
        for missile in self
            .hostile_missiles
            .iter_mut()
            .chain(self.missiles.iter_mut())
        {
            missile.active = 0;
        }
        self.pickup.active = 0;
        self.pickup.basis = Basis::default();
        self.player_shot_display = [None; LOCAL_PROJECTILES];
        self.hostile_shot_display = [None; HOSTILE_CAPACITY];
        // Original stage setup 1d11 clears the shared notice timer.
        self.collision = reset_stage_notice(self.collision);
        self.notice = None;
        self.display_notice = None;
        self.display_death = false;
        self.display_restart_prompt = false;
        self.state.throttle = 0;
        self.ticks = 0;
        self.accumulator = 0.0;
        self.target_locks = [false; 8];
        self.launch_enabled = false;
        self.stage_bonus = 0;
        self.intermission_awarded = false;
        self.intro_basis = Basis::default();
        true
    }
    pub fn tick(&mut self, input: Input) {
        self.tick_with_controls(PilotInput {
            flight: input,
            missile: false,
        });
    }

    pub fn tick_with_controls(&mut self, input: PilotInput) {
        if !self.is_simulating() {
            return;
        }
        self.speaker_events.clear();
        self.damage_flash = self.damage_flash.saturating_sub(1);
        self.collision = begin_collision_tick(self.collision);
        let before = self.state;
        let result = if self.mode == EncounterMode::Mission
            && self.shields <= 0
            && self.mouse_aim.is_some()
        {
            let (x, y) = self.mouse_aim.expect("mouse aim checked");
            step_mouse_dead_pilot(&before, self.collision, input.flight, x, y)
        } else if self.mode == EncounterMode::Mission && self.shields <= 0 {
            step_dead_pilot(&before, self.collision, input.flight)
        } else if self.mode == EncounterMode::Mission && self.mouse_aim.is_some() {
            let (x, y) = self.mouse_aim.expect("mouse aim checked");
            let out =
                step_mouse_powered_pilot(&before, self.collision, input.flight, self.boost, x, y);
            self.boost = out.boost;
            out.output
        } else if self.mode == EncounterMode::Mission {
            let out = step_powered_pilot(&before, self.collision, input.flight, self.boost);
            self.boost = out.boost;
            out.output
        } else {
            step_pilot(&before, self.collision, input.flight)
        };
        self.state = result.state;
        if self.mode == EncounterMode::Mission && self.shields > 0 {
            self.display_velocity = hud_velocity(result.state.basis, before.vel);
        }
        self.collision = result.collision;
        if input.missile && self.shields > 0 {
            let target = self
                .target_locks
                .iter()
                .enumerate()
                .position(|(i, locked)| {
                    *locked && self.targets[i].active > 0 && self.targets[i].phase != -1
                });
            let slot = self.missiles.iter().position(|m| m.active == 0);
            // Original launch precedes flight position/velocity integration.
            let launch_frame = Flight {
                basis: self.state.basis,
                ..before
            };
            let previous = slot.map_or(Missile::default(), |i| self.missiles[i]);
            let outcome = launch_missile(
                &launch_frame,
                &previous,
                self.missile_ammo,
                self.launch_enabled,
                slot.is_some(),
                target.map(|i| i as u8),
            );
            self.missile_ammo = outcome.ammo;
            if self.mode == EncounterMode::Mission
                && (!self.launch_enabled || outcome.missile.is_some())
            {
                self.collision = short_notice(self.collision);
                self.notice = Some(if self.launch_enabled {
                    "Missile Launched"
                } else {
                    "No Target"
                });
            }
            self.missile_status = if let (Some(i), Some(missile)) = (slot, outcome.missile) {
                self.missiles[i] = missile;
                MissileStatus::Launched
            } else if !self.launch_enabled {
                MissileStatus::NoLock
            } else if self.missile_ammo == 0 {
                MissileStatus::Empty
            } else {
                MissileStatus::Full
            };
        }
        if let Some(shot) = result.shot {
            if let Some(slot) = self
                .bullets
                .iter_mut()
                .find(|p| p.remaining == 0 && p.impact_remaining == 0)
            {
                *slot = Bullet {
                    shot,
                    remaining: 24,
                    impact_remaining: 0,
                };
                if self.mode == EncounterMode::Mission {
                    self.gun_power = consume_gun_charge(self.gun_power);
                    if self.shields != 0 {
                        self.speaker_events.push(SpeakerCue::Shot);
                    }
                }
            }
        }
        for (i, bullet) in self.bullets.iter_mut().enumerate() {
            self.player_shot_display[i] = None;
            if bullet.impact_remaining > 0 {
                bullet.impact_remaining -= 1;
                if bullet.impact_remaining > 0 {
                    self.player_shot_display[i] =
                        Some((bullet.shot.pos, -i16::from(bullet.impact_remaining)));
                }
            } else if bullet.remaining > 0 {
                bullet.remaining -= 1;
                bullet.shot.pos = integrate_position(bullet.shot.pos, bullet.shot.vel);
                self.player_shot_display[i] = Some((bullet.shot.pos, i16::from(bullet.remaining)));
                let hit_npc = if let Some(target) = self.targets.iter_mut().find(|t| {
                    t.active > 0
                        && t.phase >= 0
                        && bullet_hit_model(
                            &bullet.shot,
                            t.pos,
                            i16::from(self.mode != EncounterMode::Practice),
                        )
                }) {
                    *target = if self.mode == EncounterMode::Mission {
                        apply_powered_gun_hit(*target, self.gun_power)
                    } else {
                        apply_gun_hit(*target)
                    };
                    if self.mode == EncounterMode::Mission && target.phase == -1 {
                        self.score = score_enemy_kill(self.score, target.active);
                        if self.shields != 0 {
                            self.speaker_events.push(SpeakerCue::Explosion);
                        }
                    }
                    true
                } else {
                    false
                };
                let hit_missile =
                    if !hit_npc && self.mode != EncounterMode::Practice {
                        if let Some(m) = self.hostile_missiles.iter_mut().find(|m| {
                            m.active > 0 && m.phase >= 0 && bullet_hit(&bullet.shot, m.pos)
                        }) {
                            m.phase = -1;
                            m.visual_scale = 0;
                            if self.mode == EncounterMode::Mission {
                                self.score = add_score(self.score, 25);
                            }
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                let hit_linked = if !hit_npc && !hit_missile && self.mode != EncounterMode::Practice
                {
                    if let Some(object) = self.linked_objects.iter_mut().find(|o| {
                        o.active > 0 && o.phase >= 0 && bullet_hit_model(&bullet.shot, o.pos, 1)
                    }) {
                        object.phase = -1;
                        object.visual_scale = 0;
                        self.linked_remaining = self.linked_remaining.wrapping_sub(1);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                let hit_pickup = !hit_npc
                    && !hit_missile
                    && !hit_linked
                    && self.mode == EncounterMode::Mission
                    && self.pickup.active > 0
                    && bullet_hit(&bullet.shot, self.pickup.pos);
                if hit_pickup {
                    self.pickup.active = -1;
                    self.pickup.visual_scale = 0;
                }
                if hit_npc || hit_missile || hit_linked || hit_pickup {
                    if self.mode == EncounterMode::Mission
                        && self.shields != 0
                        && (hit_missile || hit_linked || hit_pickup)
                    {
                        self.speaker_events.push(SpeakerCue::Explosion);
                    }
                    bullet.remaining = 0;
                    bullet.impact_remaining = 8;
                }
            }
        }
        // DOS increments its counter before calling the spawner, then updates NPCs.
        if let Some(mission) = &mut self.mission {
            if self.ticks.wrapping_add(1) & 63 == 0 {
                if let Some(i) = self
                    .enemies
                    .iter()
                    .take(mission.slot_limit.max(0) as usize)
                    .position(|e| e.active == 0)
                {
                    let out = step_spawn(
                        mission.spawn,
                        &self.enemies[i],
                        self.targets[i].hp,
                        &self.state,
                        true,
                        self.linked_remaining,
                        mission.type_one_speed,
                    );
                    mission.spawn = out.spawn;
                    self.enemies[i] = out.enemy;
                    if out.spawned {
                        self.targets[i] = Target {
                            pos: out.enemy.pos,
                            active: out.enemy.active,
                            phase: out.enemy.phase,
                            hp: out.hp,
                        };
                    }
                }
            }
        }
        if self.mode != EncounterMode::Practice {
            for i in 0..self.enemies.len() {
                if self.targets[i].phase == -1 && self.enemies[i].phase != -1 {
                    self.enemies[i].phase = -1;
                    self.enemies[i].visual_scale = 1; // Normal-gun lethal transition.
                }
                let free = self.hostile_shots.iter().position(|s| s.ttl == 0);
                let was_live = self.enemies[i].active > 0 && self.enemies[i].phase != -1;
                let old = self.enemies[i];
                let (body, shot) = if old.active == 1 || old.active == 4 {
                    let claiming = (old.active == 1 && old.phase == 1 && old.visual_scale < 2)
                        || (old.active == 4 && old.phase == 2);
                    let linked_index = if claiming {
                        self.linked_objects
                            .iter()
                            .position(|o| o.active > 0 && o.phase == 0)
                    } else {
                        old.target
                            .map(usize::from)
                            .filter(|&j| j < self.linked_objects.len())
                    };
                    let linked = linked_index.map(|j| self.linked_objects[j]);
                    let missile_slot = self.hostile_missiles.iter().position(|m| m.active == 0);
                    if let Some(out) = step_raider_model(
                        &old,
                        self.state.pos,
                        linked,
                        missile_slot.is_some(),
                        free.is_some(),
                        1,
                    ) {
                        let mut body = out.state;
                        if let (Some(j), Some(mut object)) = (linked_index, out.linked) {
                            if out.claimed {
                                body.target = Some(j as u8);
                                object.target = Some(i as u8);
                            }
                            self.linked_objects[j] = object;
                        }
                        if out.removed {
                            self.linked_remaining = self.linked_remaining.wrapping_sub(1);
                        }
                        if self.mode == EncounterMode::Mission && self.shields != 0 {
                            if old.active == 1 && old.phase == 2 && body.phase == 3 {
                                self.speaker_events.push(SpeakerCue::Alert);
                            }
                            if old.active == 4 && old.phase == 3 && body.phase == 4 {
                                self.speaker_events.push(SpeakerCue::Explosion);
                            }
                        }
                        if self.mode == EncounterMode::Mission
                            && (out.removed
                                || (old.active == 1 && old.phase == 2 && body.phase == 3))
                        {
                            self.collision = short_notice(self.collision);
                            self.notice = Some(if out.removed {
                                "POD DESTROYED"
                            } else {
                                "WARNING: POD IN DANGER"
                            });
                        }
                        if let Some(slot) = missile_slot.filter(|_| out.missile_requested) {
                            if let Some(m) =
                                launch_hostile_missile(&self.hostile_missiles[slot], &old, true)
                            {
                                self.hostile_missiles[slot] = m;
                                if self.mode == EncounterMode::Mission {
                                    self.collision = short_notice(self.collision);
                                    self.notice = Some("WARNING: MISSILE LAUNCH DETECTED");
                                    if self.shields != 0 {
                                        self.speaker_events.push(SpeakerCue::Alert);
                                    }
                                }
                            }
                        }
                        (body, out.shot)
                    } else {
                        (old, None)
                    }
                } else {
                    let out = step_enemy_model(
                        &old,
                        self.state.pos,
                        self.ticks.wrapping_add(1) as u16,
                        free.is_some(),
                        self.guard_waypoint,
                        1,
                    );
                    (out.state, out.shot)
                };
                self.enemy_display[i] = body;
                let contact = resolve_ram_model(
                    body,
                    self.targets[i].hp,
                    &self.state,
                    self.collision,
                    self.shields,
                    IMPACT_VELOCITIES[0],
                    1,
                );
                self.state = contact.state;
                self.collision = contact.collision;
                self.shields = contact.shields;
                self.enemies[i] = contact.enemy;
                if old.active > 0 && contact.enemy.active == 0 {
                    if let Some(mission) = &mut self.mission {
                        mission.remaining = mission.remaining.wrapping_sub(1);
                    }
                }
                self.targets[i].hp = contact.enemy_hp;
                self.targets[i].pos = contact.enemy.pos;
                self.targets[i].active = contact.enemy.active;
                self.targets[i].phase = contact.enemy.phase;
                if contact.hit {
                    if self.mode == EncounterMode::Mission {
                        self.speaker_events.push(SpeakerCue::Damage);
                        self.notice = Some("COLLISION");
                    }
                    self.damage_flash = 6;
                }
                self.target_locks[i] =
                    was_live && fighter_contact_model(&self.state, &contact.enemy, 1).lock;
                if let (Some(slot), Some(shot)) = (free, shot) {
                    self.hostile_shots[slot] = HostileShot {
                        shot,
                        ttl: HOSTILE_LIFETIME,
                    };
                }
            }
        }
        // Acquisition precedes missile damage in the original main loop. Its
        // cached gate can allow one unguided launch after a target just died.
        if self.mode == EncounterMode::Practice {
            for (i, target) in self.targets.iter().enumerate() {
                self.target_locks[i] = target.active > 0
                    && target.phase != -1
                    && target_contact(&self.state, target.pos).lock;
            }
        }
        self.launch_enabled = self.target_locks.iter().any(|v| *v);
        // Native order: NPCs, hostile missiles, player missiles, linked objects, bullets.
        for (i, missile) in self.hostile_missiles.iter_mut().enumerate() {
            let old = *missile;
            let out = step_hostile_missile(missile, self.state.pos, self.shields);
            let mut display = out.state;
            if old.active > 0 && old.phase != -1 {
                // 6653 submits the live model before contact or retirement.
                display.active = old.active;
                display.phase = old.phase;
            }
            self.hostile_missile_display[i] = display;
            *missile = out.state;
            self.shields = out.shields;
            if out.hit {
                if self.mode == EncounterMode::Mission {
                    self.speaker_events.push(SpeakerCue::Damage);
                }
                self.damage_flash = 6;
            }
        }
        for (slot, missile) in self.missiles.iter_mut().enumerate() {
            let old = *missile;
            let index = missile
                .target
                .map(usize::from)
                .filter(|i| *i < self.targets.len());
            let target = index.map_or(Target::default(), |i| self.targets[i]);
            let outcome = step_missile(missile, target, self.state.pos);
            let mut display = outcome.state;
            if old.active > 0 && old.phase != -1 && display.active == 0 && !outcome.hit {
                display.active = old.active;
            }
            self.missile_display[slot] = display;
            *missile = outcome.state;
            if let Some(i) = index {
                if outcome.hit {
                    if self.mode == EncounterMode::Mission && self.shields != 0 {
                        self.speaker_events.push(SpeakerCue::Explosion);
                    }
                    if self.mode == EncounterMode::Mission && outcome.target_phase == -1 {
                        self.score = score_enemy_kill(self.score, target.active);
                    }
                    self.targets[i].hp = outcome.target_hp;
                    self.targets[i].phase = outcome.target_phase;
                    if self.mode != EncounterMode::Practice && outcome.target_phase == -1 {
                        self.enemies[i].phase = -1;
                        self.enemies[i].visual_scale = 1; // DOS copies the target model exponent on missile kill.
                    }
                }
            }
        }
        if self.mode != EncounterMode::Practice {
            for (i, object) in self.linked_objects.iter_mut().enumerate() {
                let previous = *object;
                let owner = object.target.and_then(|j| self.enemies.get(usize::from(j)));
                if let Some(next) = step_linked_object_model(
                    object,
                    LINKED_HOME_POSITIONS[i],
                    owner,
                    self.state.pos,
                    1,
                ) {
                    *object = next;
                }
                self.linked_display[i] = *object;
                if previous.active > 0 && previous.phase == -1 && object.active == 0 {
                    // 786e queues age 64, then retires the linked object.
                    self.linked_display[i].active = previous.active;
                }
            }
        }
        for (i, bullet) in self.hostile_shots.iter_mut().enumerate() {
            let before_ttl = bullet.ttl;
            let outcome = step_hostile(bullet, self.state.pos, self.shields);
            self.hostile_shot_display[i] = if before_ttl > 0 {
                Some((outcome.state.shot.pos, before_ttl - 1))
            } else {
                None
            };
            *bullet = outcome.state;
            self.shields = outcome.shields;
            if outcome.hit {
                if self.mode == EncounterMode::Mission {
                    self.speaker_events.push(SpeakerCue::Damage);
                }
                self.damage_flash = 6;
            }
        }
        if self.mode == EncounterMode::Mission {
            if self.ticks.wrapping_add(1) & 127 == 0 {
                let out = spawn_pickup(&self.pickup, self.pickup_cycle, self.collision.rng);
                self.pickup = out.state;
                self.pickup_cycle = out.cycle;
                self.collision.rng = out.rng;
            }
            let resources = PickupResources {
                shields: self.shields,
                ammo: self.missile_ammo,
                boost: self.boost,
                gun_power: self.gun_power,
            };
            let previous = self.pickup;
            let out = step_pickup(
                &self.pickup,
                self.state.pos,
                self.collision.immunity,
                true,
                resources,
            );
            self.pickup = out.state;
            self.pickup_display = out.state;
            if previous.active > 0 && out.state.active == 0 {
                self.pickup_display.active = previous.active;
            }
            if out.collected {
                self.collision = pickup_notice(self.collision);
                self.notice = match previous.active {
                    1 => Some("EXTRA SHIELDS"),
                    2 => Some("MISSILES"),
                    3 => Some("EXTRA THRUST"),
                    4 => Some("EXTRA FIRE POWER"),
                    _ => self.notice,
                };
                if out.resources.shields != 0 {
                    self.speaker_events.push(SpeakerCue::Pickup);
                }
            }
            self.shields = out.resources.shields;
            self.missile_ammo = out.resources.ammo;
            self.boost = out.resources.boost;
            self.gun_power = out.resources.gun_power;
            if self.shields > 0 && self.death_countdown.is_some() {
                self.death_countdown = None;
                self.death_ready = false;
            }
        }
        if self.mode == EncounterMode::Mission {
            // The DOS loop draws the notice before decrementing 2b82.
            self.display_notice = if self.shields > 0 && self.collision.effect_ticks > 0 {
                self.notice
            } else {
                None
            };
        }
        if self.mode != EncounterMode::Mission || self.shields > 0 {
            self.collision = end_collision_tick(self.collision);
        }
        let hud_shields = self.shields;
        self.display_death = self.mode == EncounterMode::Mission && self.shields <= 0;
        self.display_restart_prompt = false;
        if self.display_death {
            let death = resolve_death(
                self.death_countdown.unwrap_or(64),
                self.score,
                self.high_scores[0],
                self.death_ack_pending,
            );
            self.death_ack_pending = false;
            self.death_countdown = Some(death.countdown);
            self.death_ready = death.action != DeathAction::Countdown;
            self.display_restart_prompt = matches!(
                death.action,
                DeathAction::Waiting | DeathAction::Acknowledged
            );
            if matches!(
                death.action,
                DeathAction::HighScore | DeathAction::Acknowledged
            ) {
                self.shields = death.shields;
                self.game_over = true;
                self.new_high_score = death.action == DeathAction::HighScore;
                if self.new_high_score {
                    let slot = self
                        .high_scores
                        .iter()
                        .skip(1)
                        .position(|&old| self.score < old)
                        .unwrap_or(9);
                    if slot > 0 {
                        self.high_score_names.copy_within(1..slot + 1, 0);
                    }
                    self.high_score_names[slot] = [0; 4];
                    self.high_score_slot = Some(slot);
                    self.high_scores = insert_high_score(self.high_scores, self.score).scores;
                }
            }
        }
        self.ticks = self.ticks.wrapping_add(1);
        // 1e5d consumes the scene queue before 43a2 resets the player for
        // intermission. Keep the viewer used by this just-completed frame.
        self.display_state = self.state;
        self.display_shields = hud_shields;
        self.display_boost = self.boost;
        self.display_gun_power = self.gun_power;
        self.display_score = self.score;
        self.display_missile_ammo = self.missile_ammo;
        if self.mission.is_some_and(|m| m.remaining == 0) && self.shields > 0 {
            self.begin_intermission();
        }
    }

    /// A delayed host frame never replays a backlog of BIOS timer interrupts.
    /// Rejected dt changes no state.
    pub fn frame(&mut self, dt: f64, input: Input) -> Result<usize, &'static str> {
        self.frame_with_input(dt, |_| input)
    }

    pub fn frame_with_input(
        &mut self,
        dt: f64,
        mut input: impl FnMut(u64) -> Input,
    ) -> Result<usize, &'static str> {
        self.frame_with_controls(dt, |tick| PilotInput {
            flight: input(tick),
            missile: false,
        })
    }

    pub fn frame_with_controls(
        &mut self,
        dt: f64,
        mut input: impl FnMut(u64) -> PilotInput,
    ) -> Result<usize, &'static str> {
        if !dt.is_finite() || dt < 0.0 || !(self.accumulator + dt).is_finite() {
            return Err("frame time must be finite and nonnegative");
        }
        if !self.is_simulating() {
            return Ok(0);
        }
        self.accumulator += dt;
        // Round floating-point noise at interrupt boundaries, including when
        // accumulated frame durations land just below an integral period.
        let boundary_slop = DISPLAY_STEP * 1e-12;
        if self.accumulator < DISPLAY_STEP - boundary_slop {
            return Ok(0);
        }
        self.accumulator = timer_remainder(self.accumulator);
        self.tick_with_controls(input(self.ticks));
        if !self.is_simulating() {
            self.accumulator = 0.0;
        }
        Ok(1)
    }

    /// Resume waiting against the continuously running BIOS timer phase.
    pub fn sync_timer_phase(&mut self, phase: f64) -> Result<(), &'static str> {
        if !phase.is_finite() || !(0.0..DISPLAY_STEP).contains(&phase) {
            return Err("timer phase must be within one BIOS period");
        }
        self.accumulator = phase;
        Ok(())
    }

    /// The DOS main loop executes its first update before waiting for an interrupt.
    pub fn start_after_intro(&mut self, phase: f64, input: PilotInput) -> Result<(), &'static str> {
        self.sync_timer_phase(phase)?;
        self.tick_with_controls(input);
        if !self.is_simulating() {
            self.accumulator = 0.0;
        }
        Ok(())
    }

    pub fn camera(&self) -> Camera {
        self.camera_for(&self.state)
    }

    /// Sound selectors from the latest simulation update, in original order.
    pub fn take_speaker_events(&mut self) -> Vec<SpeakerCue> {
        std::mem::take(&mut self.speaker_events)
    }

    /// Change the DOS radar zoom one step, within the controller's bounds.
    pub fn zoom_radar(&mut self, inward: bool) {
        if self.mode == EncounterMode::Mission {
            self.radar_level = self
                .radar_level
                .saturating_add(if inward { 1 } else { -1 })
                .clamp(-6, 2);
        } else if inward {
            self.radar_range = (self.radar_range / 2.0).max(750.0);
        } else {
            self.radar_range = (self.radar_range * 2.0).min(48000.0);
        }
    }

    /// Advance the original interstage display object's orientation once.
    pub fn interstage_frame(&mut self) {
        if self.mode == EncounterMode::Mission && self.intermission_awarded {
            self.interstage_basis = step_interstage_model(self.interstage_basis);
        }
    }

    fn camera_for(&self, state: &Flight) -> Camera {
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
        self.render_inner(vp, buffer, None, false, false);
    }

    /// Draw the final battle frame before switching to the interstage display.
    pub fn render_completed_mission_frame(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_inner(vp, buffer, None, false, false);
    }

    pub fn render_postgame(&self, postgame: &PostGame, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_postgame_inner(postgame, vp, buffer, None);
    }

    /// Draw the original single-player title menu over a rendered title or score screen.
    pub fn render_classic_menu(
        &self,
        menu: &ClassicMenu,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
    ) {
        let bar: Vec<_> = (-175..-166).map(|y| (-320, 319, y)).collect();
        draw_classic_spans(&bar, ega_color(4), vp, buffer);
        let text = |x, y, color, value: &str| {
            let mut call = classic_text(x, y, 0, false, value.to_owned());
            call.color = color;
            call
        };
        for (i, label) in LABELS.iter().enumerate() {
            draw_classic_text_calls(
                vp,
                buffer,
                self.classic_models.as_deref(),
                vec![text(MENU_X[i] - 320, -175, 15, label)],
            );
        }
        if menu.open {
            let group = menu.group;
            for (i, label) in ITEMS[group].iter().enumerate() {
                let y = -164 + i as i16 * 12;
                let selected = i == menu.item;
                let color = if selected { 15 } else { 4 };
                let spans: Vec<_> = (y - 1..y + 10)
                    .map(|row| {
                        (
                            MENU_X[group] - 336,
                            MENU_X[group] - 320 + POPUP_WIDTH[group],
                            row,
                        )
                    })
                    .collect();
                draw_classic_spans(&spans, ega_color(color), vp, buffer);
                let foreground = if selected { 0 } else { 15 };
                let marker = if menu.selected[group][i] {
                    "\u{10} "
                } else {
                    "  "
                };
                draw_classic_text_calls(
                    vp,
                    buffer,
                    self.classic_models.as_deref(),
                    vec![
                        text(MENU_X[group] - 328, y, foreground, marker),
                        text(MENU_X[group] - 312, y, foreground, label),
                    ],
                );
            }
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.classic_models.as_deref(),
            vec![text(168, -175, 15, "Press F1 for help")],
        );
    }

    #[doc(hidden)]
    pub fn trace_level_selector_queue(&self, postgame: &PostGame) -> Vec<ClassicQueueFace> {
        let mut trace = Vec::new();
        self.render_postgame_inner(
            postgame,
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace.into_iter().next().unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn trace_title_queues(&self, postgame: &PostGame) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_postgame_inner(
            postgame,
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    fn render_postgame_inner(
        &self,
        postgame: &PostGame,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        if matches!(
            postgame.screen,
            PostGameScreen::Title | PostGameScreen::SelectLevel
        ) {
            let fallback = fallback_classic_model();
            let models: Vec<(ModelKind, i16, i16, i16)> =
                if postgame.screen == PostGameScreen::Title {
                    vec![
                        (ModelKind::Linked, 0, -111, 1),
                        (ModelKind::TypeOne, -192, -19, 1),
                        (ModelKind::TypeTwo, -64, -19, 1),
                        (ModelKind::TypeThree, 64, -19, 1),
                        (ModelKind::TypeFour, 192, -19, 1),
                        (ModelKind::Shield, -192, 85, 0),
                        (ModelKind::Ammo, -64, 85, 0),
                        (ModelKind::Boost, 64, 85, 0),
                        (ModelKind::Gun, 192, 85, 0),
                    ]
                } else {
                    vec![(ModelKind::LevelSelector, 0, 0, 1)]
                };
            for (kind, x, y, scale) in models {
                let model = self
                    .classic_models
                    .as_ref()
                    .map_or(&fallback, |models| models.model(kind));
                let z = if postgame.screen == PostGameScreen::Title {
                    3072
                } else {
                    1024
                };
                let mut faces = Vec::new();
                queue_classic_model_mode(
                    &postgame.selector_observer,
                    vp,
                    (buffer, &mut faces, 0),
                    (
                        Vec3 {
                            x: 0,
                            y: 0,
                            z: z * 65536,
                        },
                        postgame.selector_model_basis,
                    ),
                    model,
                    scale,
                    self.wireframe,
                );
                for face in &mut faces {
                    for point in &mut face.points {
                        point.x += f32::from(x) * vp.width / 640.0;
                        point.y += f32::from(y) * vp.height / 350.0;
                    }
                }
                if let Some(trace) = trace.as_deref_mut() {
                    sort_queued_faces_mode(&mut faces, self.wireframe);
                    trace.push(faces.iter().map(trace_queue_face).collect());
                }
                draw_queued_faces_mode(buffer, &mut faces, vp, self.wireframe);
            }
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.classic_models.as_deref(),
            postgame_text_calls(postgame, &self.high_scores, &self.high_score_names),
        );
        let lines: Vec<[i16; 4]> = match postgame.screen {
            PostGameScreen::Initials => vec![[-32, 9, 32, 9]],
            PostGameScreen::SelectLevel => {
                let y = -110 + postgame.level * 32;
                vec![
                    [-96, y - 16, -96, y + 16],
                    [96, y - 16, 96, y + 16],
                    [-96, y - 16, 96, y - 16],
                    [-96, y + 16, 96, y + 16],
                ]
            }
            PostGameScreen::Title | PostGameScreen::Scores => Vec::new(),
        };
        for [x1, y1, x2, y2] in lines {
            draw_direct_classic_line(x1, y1, x2, y2, ega_color(10), vp, buffer);
        }
    }

    /// Draw the four enemy records shown by the original stage introduction.
    pub fn render_stage_intro(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.render_stage_intro_inner(vp, buffer, None);
    }

    #[doc(hidden)]
    pub fn trace_stage_intro_queues(&self) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_stage_intro_inner(
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    fn render_stage_intro_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        let fallback = fallback_classic_model();
        let types = [
            ModelKind::TypeOne,
            ModelKind::TypeTwo,
            ModelKind::TypeThree,
            if self.linked_remaining == 0 {
                ModelKind::TypeFourAttack
            } else {
                ModelKind::TypeFour
            },
        ];
        let quotas = self.mission.map_or([0; 4], |mission| mission.spawn.quotas);
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 3072 * 65536,
        };
        for (i, kind) in types.iter().enumerate() {
            let model = self
                .classic_models
                .as_ref()
                .map_or(&fallback, |models| models.model(*kind));
            let mut faces = Vec::new();
            queue_classic_model_mode(
                &self.state,
                vp,
                (buffer, &mut faces, 0),
                (pos, self.intro_basis),
                model,
                1,
                self.wireframe,
            );
            let offset = (i as f32 * 64.0 - 96.0) * vp.height / 350.0;
            for face in &mut faces {
                for point in &mut face.points {
                    point.y += offset;
                }
            }
            if let Some(trace) = trace.as_deref_mut() {
                sort_queued_faces_mode(&mut faces, self.wireframe);
                trace.push(faces.iter().map(trace_queue_face).collect());
            }
            draw_queued_faces_mode(buffer, &mut faces, vp, self.wireframe);
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.classic_models.as_deref(),
            stage_intro_texts(
                self.stage,
                quotas,
                self.mission.map_or(500, |m| m.type_one_speed),
            ),
        );
    }

    #[doc(hidden)]
    pub fn trace_interstage_queues(&self) -> Vec<Vec<ClassicQueueFace>> {
        let mut trace = Vec::new();
        self.render_interstage(
            &Viewport::new(640.0, 350.0),
            &mut RenderBuffer::new(),
            Some(&mut trace),
        );
        trace
    }

    fn render_interstage(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<Vec<ClassicQueueFace>>>,
    ) {
        let fallback = fallback_classic_model();
        let model = self
            .classic_models
            .as_ref()
            .map_or(&fallback, |models| models.model(ModelKind::Linked));
        let observer = Flight::default();
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 3000 * 65536,
        };
        for i in 0..self.linked_remaining.clamp(0, 6) {
            let mut faces = Vec::new();
            queue_classic_model_mode(
                &observer,
                vp,
                (buffer, &mut faces, 0),
                (pos, self.interstage_basis),
                model,
                1,
                self.wireframe,
            );
            let offset = (f32::from(i) * 48.0 - 128.0) * vp.width / 640.0;
            for face in &mut faces {
                for point in &mut face.points {
                    point.x += offset;
                }
            }
            if let Some(trace) = trace.as_deref_mut() {
                sort_queued_faces_mode(&mut faces, self.wireframe);
                trace.push(faces.iter().map(trace_queue_face).collect());
            }
            draw_queued_faces_mode(buffer, &mut faces, vp, self.wireframe);
        }
        draw_classic_text_calls(
            vp,
            buffer,
            self.classic_models.as_deref(),
            interstage_texts(self.stage, self.linked_remaining, self.score),
        );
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
        );
        trace
    }

    /// Render mission world primitives without the HUD for native composition checks.
    #[doc(hidden)]
    pub fn render_mission_world(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        assert_eq!(self.mode, EncounterMode::Mission);
        self.render_inner(vp, buffer, None, true, false);
    }

    /// Render mission world and instruments without bitmap text for native checks.
    #[doc(hidden)]
    pub fn render_mission_world_and_instruments(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        assert_eq!(self.mode, EncounterMode::Mission);
        self.render_inner(vp, buffer, None, false, true);
    }

    fn render_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        trace: Option<&mut Vec<ClassicQueueFace>>,
        world_only: bool,
        omit_text: bool,
    ) {
        let mission_frame = self.mode == EncounterMode::Mission && self.ticks > 0;
        let view_state = if mission_frame {
            &self.display_state
        } else {
            &self.state
        };
        let camera = self.camera_for(view_state);
        let mut faces = Vec::new();
        let visible_enemies = if mission_frame {
            &self.enemy_display
        } else {
            &self.enemies
        };
        let visible_linked = if mission_frame {
            &self.linked_display
        } else {
            &self.linked_objects
        };
        let visible_missiles = if mission_frame {
            &self.missile_display
        } else {
            &self.missiles
        };
        let visible_hostile_missiles = if mission_frame {
            &self.hostile_missile_display
        } else {
            &self.hostile_missiles
        };
        let pickup = if mission_frame {
            &self.pickup_display
        } else {
            &self.pickup
        };
        if self.mode != EncounterMode::Mission {
            for &(a, b) in &self.mesh.edges {
                let p = transform(self.mesh.vertices[a], view_state.basis);
                let q = transform(self.mesh.vertices[b], view_state.basis);
                line(&camera, vp, buffer, p, q, Color::CYAN);
            }
        }
        if self.mode == EncounterMode::Mission {
            // DOS backdrop is directional: translation does not cause parallax.
            let star_count = if self.wireframe {
                64
            } else {
                STAR_DIRECTIONS.len()
            };
            for (i, star) in STAR_DIRECTIONS.iter().copied().take(star_count).enumerate() {
                if let Some((x, y)) = project_star(view_state.basis, star) {
                    draw_classic_star(x, y, i as i16, vp, buffer);
                }
            }
        } else {
            // Practice landmarks are a preview lattice, not DOS geometry.
            for landmark in landmarks(view_state.pos) {
                let center = relative_point(landmark, view_state.pos);
                for axis in 0..3 {
                    let mut a = center;
                    let mut b = center;
                    match axis {
                        0 => {
                            a.x -= 120.0;
                            b.x += 120.0;
                        }
                        1 => {
                            a.y -= 120.0;
                            b.y += 120.0;
                        }
                        _ => {
                            a.z -= 120.0;
                            b.z += 120.0;
                        }
                    }
                    line(&camera, vp, buffer, a, b, Color::DARK_GREEN);
                }
                let size = 80.0;
                for axis in 0..3 {
                    for sign_a in [-1.0, 1.0] {
                        for sign_b in [-1.0, 1.0] {
                            let mut a = [center.x, center.y, center.z];
                            let mut b = a;
                            a[axis] -= size;
                            b[axis] += size;
                            a[(axis + 1) % 3] += sign_a * size;
                            b[(axis + 1) % 3] += sign_a * size;
                            a[(axis + 2) % 3] += sign_b * size;
                            b[(axis + 2) % 3] += sign_b * size;
                            line(
                                &camera,
                                vp,
                                buffer,
                                Point3D::new(a[0], a[1], a[2]),
                                Point3D::new(b[0], b[1], b[2]),
                                Color::DARK_GREEN,
                            );
                        }
                    }
                }
            }
        }
        if self.mode == EncounterMode::Mission {
            for (i, shot) in self.player_shot_display.iter().enumerate() {
                if let Some(&(pos, ttl)) = shot.as_ref() {
                    queue_projectile(view_state, pos, ttl, vp, &mut faces, i as u8);
                }
            }
            for (i, shot) in self.hostile_shot_display.iter().enumerate() {
                if let Some(&(pos, ttl)) = shot.as_ref() {
                    queue_projectile(view_state, pos, ttl, vp, &mut faces, 80 + i as u8);
                }
            }
        } else {
            for bullet in self.bullets.iter().filter(|b| b.remaining > 0) {
                let p = relative_point(bullet.shot.pos, view_state.pos);
                let f = direction(bullet.shot.basis.forward);
                let q = Point3D::new(p.x - 65.0 * f.x, p.y - 65.0 * f.y, p.z - 65.0 * f.z);
                line(&camera, vp, buffer, p, q, Color::YELLOW);
            }
            for bullet in self.hostile_shots.iter().filter(|b| b.ttl > 0) {
                let p = relative_point(bullet.shot.pos, view_state.pos);
                let f = direction(bullet.shot.basis.forward);
                let q = Point3D::new(p.x - 100.0 * f.x, p.y - 100.0 * f.y, p.z - 100.0 * f.z);
                line(&camera, vp, buffer, p, q, Color::rgb(1.0, 0.45, 0.05));
            }
        }
        for (i, enemy) in visible_enemies
            .iter()
            .enumerate()
            .filter(|(_, e)| e.active > 0 && e.phase == -1)
        {
            if let (EncounterMode::Mission, Some(models)) = (self.mode, &self.classic_models) {
                queue_explosion(
                    view_state,
                    enemy.pos,
                    enemy.visual_scale,
                    if self.wireframe {
                        &models.explosion_directions()[..12]
                    } else {
                        models.explosion_directions()
                    },
                    vp,
                    &mut faces,
                    16 + i as u8,
                );
            } else {
                let center = relative_point(enemy.pos, view_state.pos);
                burst(
                    &camera,
                    vp,
                    buffer,
                    center,
                    f32::from(enemy.visual_scale) * 8.0,
                );
            }
        }
        for (i, target) in self.targets.iter().enumerate().filter(|(i, t)| {
            if self.mode == EncounterMode::Mission {
                visible_enemies[*i].active > 0 && visible_enemies[*i].phase != -1
            } else {
                t.active > 0 && t.phase != -1
            }
        }) {
            let model_pos = if self.mode == EncounterMode::Mission {
                visible_enemies[i].pos
            } else {
                target.pos
            };
            let model_type = if self.mode == EncounterMode::Mission {
                visible_enemies[i].active
            } else {
                target.active
            };
            let center = relative_point(model_pos, view_state.pos);
            let basis = if self.mode != EncounterMode::Practice {
                visible_enemies[i].basis
            } else {
                Basis::default()
            };
            let model_kind = match model_type {
                1 => ModelKind::TypeOne,
                2 => ModelKind::TypeTwo,
                3 => ModelKind::TypeThree,
                4 if visible_enemies[i].phase == 4 => ModelKind::TypeFourAttack,
                4 => ModelKind::TypeFour,
                _ => ModelKind::TypeTwo,
            };
            if self.mode != EncounterMode::Practice {
                if let Some(models) = &self.classic_models {
                    if self.mode == EncounterMode::Mission {
                        queue_classic_model_mode(
                            view_state,
                            vp,
                            (buffer, &mut faces, 16 + i as u8),
                            (model_pos, basis),
                            models.model(model_kind),
                            1,
                            self.wireframe,
                        );
                    } else {
                        draw_classic_model(
                            &camera,
                            vp,
                            buffer,
                            center,
                            basis,
                            models.model(model_kind),
                            2.0,
                        );
                    }
                } else {
                    draw_preview_enemy(
                        &camera,
                        vp,
                        buffer,
                        center,
                        basis,
                        &self.mesh,
                        (self.target_locks[i], target.active),
                    );
                }
            } else {
                draw_preview_enemy(
                    &camera,
                    vp,
                    buffer,
                    center,
                    basis,
                    &self.mesh,
                    (self.target_locks[i], target.active),
                );
            }
            let c = camera.world_to_camera(center);
            if self.mode != EncounterMode::Mission && c.z > camera.near_z && c.z < camera.far_z {
                let screen = camera.camera_to_screen(c, vp);
                buffer.add_text(
                    format!(
                        "{}{} / {}",
                        if self.mode != EncounterMode::Practice {
                            match target.active {
                                1 => "CARRIER ",
                                3 => "GUARD ",
                                4 => "RAIDER ",
                                _ => "FIGHTER ",
                            }
                        } else {
                            "T"
                        },
                        i + 1,
                        target.hp
                    ),
                    Point2D::new(screen.x + 10.0, screen.y - 12.0),
                    14.0,
                    Color::RED,
                );
            }
        }
        for (i, object) in visible_linked
            .iter()
            .enumerate()
            .filter(|(_, o)| o.active > 0 && o.phase == -1)
        {
            if let (EncounterMode::Mission, Some(models)) = (self.mode, &self.classic_models) {
                queue_explosion(
                    view_state,
                    object.pos,
                    object.visual_scale,
                    if self.wireframe {
                        &models.explosion_directions()[..12]
                    } else {
                        models.explosion_directions()
                    },
                    vp,
                    &mut faces,
                    64 + i as u8,
                );
            } else {
                burst(
                    &camera,
                    vp,
                    buffer,
                    relative_point(object.pos, view_state.pos),
                    f32::from(object.visual_scale) * 8.0,
                );
            }
        }
        for (i, object) in visible_linked
            .iter()
            .enumerate()
            .filter(|(_, o)| o.active > 0 && o.phase != -1)
        {
            let center = relative_point(object.pos, view_state.pos);
            if let Some(models) = &self.classic_models {
                if self.mode == EncounterMode::Mission {
                    queue_classic_model_mode(
                        view_state,
                        vp,
                        (buffer, &mut faces, 64 + i as u8),
                        (object.pos, object.basis),
                        models.model(ModelKind::Linked),
                        1,
                        self.wireframe,
                    );
                } else {
                    draw_classic_model(
                        &camera,
                        vp,
                        buffer,
                        center,
                        object.basis,
                        models.model(ModelKind::Linked),
                        2.0,
                    );
                }
            } else {
                let vertices = [
                    Point3D::new(100.0, 0.0, 0.0),
                    Point3D::new(-100.0, 0.0, 0.0),
                    Point3D::new(0.0, 100.0, 0.0),
                    Point3D::new(0.0, -100.0, 0.0),
                    Point3D::new(0.0, 0.0, 100.0),
                    Point3D::new(0.0, 0.0, -100.0),
                ];
                for &(a, b) in &[
                    (0, 2),
                    (0, 3),
                    (0, 4),
                    (0, 5),
                    (1, 2),
                    (1, 3),
                    (1, 4),
                    (1, 5),
                    (2, 4),
                    (2, 5),
                    (3, 4),
                    (3, 5),
                ] {
                    line(
                        &camera,
                        vp,
                        buffer,
                        translate(center, transform(vertices[a], object.basis)),
                        translate(center, transform(vertices[b], object.basis)),
                        Color::WHITE,
                    );
                }
            }
        }
        if self.mode == EncounterMode::Mission && pickup.active != 0 {
            let center = relative_point(pickup.pos, view_state.pos);
            if pickup.active < 0 {
                if let Some(models) = &self.classic_models {
                    queue_explosion(
                        view_state,
                        pickup.pos,
                        pickup.visual_scale,
                        &models.explosion_directions()[..12],
                        vp,
                        &mut faces,
                        96,
                    );
                } else {
                    burst(
                        &camera,
                        vp,
                        buffer,
                        center,
                        f32::from(pickup.visual_scale) * 8.0,
                    );
                }
            } else if let Some(models) = &self.classic_models {
                let kind = match pickup.active {
                    1 => ModelKind::Shield,
                    2 => ModelKind::Ammo,
                    3 => ModelKind::Boost,
                    _ => ModelKind::Gun,
                };
                queue_classic_model_mode(
                    view_state,
                    vp,
                    (buffer, &mut faces, 96),
                    (pickup.pos, pickup.basis),
                    models.model(kind),
                    0,
                    self.wireframe,
                );
            } else {
                let points = [
                    Point3D::new(120.0, 0.0, 0.0),
                    Point3D::new(-120.0, 0.0, 0.0),
                    Point3D::new(0.0, 120.0, 0.0),
                    Point3D::new(0.0, -120.0, 0.0),
                    Point3D::new(0.0, 0.0, 120.0),
                    Point3D::new(0.0, 0.0, -120.0),
                ];
                for &(a, b) in &[
                    (0, 2),
                    (0, 3),
                    (0, 4),
                    (0, 5),
                    (1, 2),
                    (1, 3),
                    (1, 4),
                    (1, 5),
                    (2, 4),
                    (2, 5),
                    (3, 4),
                    (3, 5),
                ] {
                    line(
                        &camera,
                        vp,
                        buffer,
                        translate(center, transform(points[a], pickup.basis)),
                        translate(center, transform(points[b], pickup.basis)),
                        Color::YELLOW,
                    );
                }
            }
        }
        for (i, missile, hostile) in visible_missiles
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m, false))
            .chain(
                visible_hostile_missiles
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (i, m, true)),
            )
            .filter(|(_, m, _)| m.active > 0)
        {
            let center = relative_point(missile.pos, view_state.pos);
            if missile.phase == -1 {
                if let (EncounterMode::Mission, Some(models)) = (self.mode, &self.classic_models) {
                    queue_explosion(
                        view_state,
                        missile.pos,
                        missile.visual_scale,
                        &models.explosion_directions()[..12],
                        vp,
                        &mut faces,
                        if hostile { 32 + i as u8 } else { 48 + i as u8 },
                    );
                } else {
                    let size = f32::from(missile.visual_scale) * 8.0;
                    burst(&camera, vp, buffer, center, size);
                }
            } else if let Some(models) = &self.classic_models {
                let kind = if !hostile {
                    ModelKind::PlayerMissile
                } else if missile.active == 1 {
                    ModelKind::HostileMissileOne
                } else {
                    ModelKind::HostileMissileTwo
                };
                if self.mode == EncounterMode::Mission {
                    queue_classic_model_mode(
                        view_state,
                        vp,
                        (
                            buffer,
                            &mut faces,
                            if hostile { 32 + i as u8 } else { 48 + i as u8 },
                        ),
                        (missile.pos, missile.basis),
                        models.model(kind),
                        0,
                        self.wireframe,
                    );
                } else {
                    draw_classic_model(
                        &camera,
                        vp,
                        buffer,
                        center,
                        missile.basis,
                        models.model(kind),
                        1.0,
                    );
                }
            } else {
                let nose = translate(
                    center,
                    transform(Point3D::new(70.0, 0.0, 0.0), missile.basis),
                );
                for wing in [
                    Point3D::new(-45.0, 20.0, 0.0),
                    Point3D::new(-45.0, -20.0, 0.0),
                    Point3D::new(-45.0, 0.0, 20.0),
                ] {
                    let tail = translate(center, transform(wing, missile.basis));
                    line(
                        &camera,
                        vp,
                        buffer,
                        nose,
                        tail,
                        if hostile {
                            Color::rgb(1.0, 0.5, 0.0)
                        } else {
                            Color::RED
                        },
                    );
                }
            }
        }
        if self.mode == EncounterMode::Mission {
            if let Some(trace) = trace {
                sort_queued_faces_mode(&mut faces, self.wireframe);
                trace.extend(faces.iter().map(trace_queue_face));
            }
            draw_queued_faces_mode(buffer, &mut faces, vp, self.wireframe);
            if world_only {
                return;
            }
            if if mission_frame {
                self.display_shields > 0
            } else {
                self.shields > 0
            } {
                self.mission_radar(vp, buffer);
                draw_mission_reticle(vp, buffer, self.launch_enabled);
                if let Some((x, y)) = self.mouse_aim {
                    draw_mission_mouse_indicator(vp, buffer, x, y);
                }
                draw_mission_instruments(
                    vp,
                    buffer,
                    self.classic_models.as_deref(),
                    view_state.throttle,
                    if mission_frame {
                        self.display_shields
                    } else {
                        self.shields
                    },
                    (self.display_velocity, self.wireframe),
                    (
                        if mission_frame {
                            self.display_gun_power
                        } else {
                            self.gun_power
                        },
                        if mission_frame {
                            self.display_boost
                        } else {
                            self.boost
                        },
                    ),
                );
            }
            if omit_text {
                return;
            }
            draw_classic_text_calls(
                vp,
                buffer,
                self.classic_models.as_deref(),
                self.trace_mission_status()
                    .into_iter()
                    .map(|(x, y, text)| classic_text(x, y, 0, false, text))
                    .collect(),
            );
            draw_classic_text_calls(
                vp,
                buffer,
                self.classic_models.as_deref(),
                self.trace_mission_death_texts(),
            );
            if let Some(message) = self.display_notice {
                let mut notice = classic_text(0, -80, 1, false, message.to_owned());
                notice.color = 10;
                draw_classic_text_calls(vp, buffer, self.classic_models.as_deref(), vec![notice]);
            }
            return;
        } else {
            self.radar(vp, buffer);
        }
        let p = view_state.pos;
        buffer.add_text(
            if self.mode == EncounterMode::Mission {
                format!("NETWARS / MISSION {}", i32::from(self.stage) + 1)
            } else if self.mode == EncounterMode::Combat {
                "NETWARS / 3D COMBAT".to_owned()
            } else {
                "NETWARS / FLIGHT TRAINING".to_owned()
            },
            Point2D::new(20.0, 28.0),
            24.0,
            Color::CYAN,
        );
        buffer.add_text(
            format!(
                "X {:+.0}   Y {:+.0}   Z {:+.0}   THROTTLE {:+}",
                units(p.x),
                units(p.y),
                units(p.z),
                view_state.throttle
            ),
            Point2D::new(20.0, 52.0),
            17.0,
            Color::GREEN,
        );
        buffer.add_text(
            format!(
                "MISSILES {}   {}   TARGETS {}/{}   OBJECTS {}",
                self.missile_ammo,
                if self.missile_ammo == 0 {
                    "EMPTY"
                } else if self.missiles.iter().all(|m| m.active != 0) {
                    "BUSY"
                } else if self.launch_enabled {
                    "LOCK"
                } else {
                    "NO LOCK"
                },
                self.targets
                    .iter()
                    .filter(|t| t.phase != -1 && t.active > 0)
                    .count(),
                if self.mode != EncounterMode::Practice {
                    4
                } else {
                    8
                },
                self.linked_remaining,
            ),
            Point2D::new(20.0, 75.0),
            15.0,
            Color::DIM_GRAY,
        );
        if self.mode != EncounterMode::Practice {
            if self.collision.control_lock > 0 {
                buffer.add_text(
                    "IMPACT / RECOVERING CONTROL",
                    Point2D::new(vp.width - 330.0, 52.0),
                    16.0,
                    Color::YELLOW,
                );
            }
            buffer.add_text(
                format!("SHIELDS {}/{}", self.shields, INITIAL_SHIELDS),
                Point2D::new(vp.width - 190.0, 28.0),
                18.0,
                if self.shields < 8 {
                    Color::RED
                } else {
                    Color::CYAN
                },
            );
            if self.damage_flash > 0 {
                let corners = [
                    Point2D::new(2.0, 2.0),
                    Point2D::new(vp.width - 2.0, 2.0),
                    Point2D::new(vp.width - 2.0, vp.height - 2.0),
                    Point2D::new(2.0, vp.height - 2.0),
                ];
                for i in 0..4 {
                    buffer.add_line(corners[i], corners[(i + 1) % 4], Color::RED, 3.0);
                }
            }
        }
        // Weapons follow the ship basis; the chase camera has a different eye.
        // Project the firing axis at the acquired target's depth to avoid a
        // decorative screen-center crosshair that points away from the shot.
        let depth = self
            .targets
            .iter()
            .enumerate()
            .find(|(i, t)| self.target_locks[*i] && t.active > 0 && t.phase != -1)
            .map_or(4500.0, |(_, t)| {
                radar_contact(view_state.pos, view_state.basis, t.pos).z
            });
        let forward = direction(view_state.basis.forward);
        let aim = camera.world_to_camera(Point3D::new(
            forward.x * depth,
            forward.y * depth,
            forward.z * depth,
        ));
        let c = if aim.z > camera.near_z {
            camera.camera_to_screen(aim, vp)
        } else {
            vp.center()
        };
        buffer.add_line(
            Point2D::new(c.x - 8.0, c.y),
            Point2D::new(c.x + 8.0, c.y),
            Color::GREEN,
            1.0,
        );
        buffer.add_line(
            Point2D::new(c.x, c.y - 8.0),
            Point2D::new(c.x, c.y + 8.0),
            Color::GREEN,
            1.0,
        );
    }

    fn mission_radar(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
        self.mission_radar_inner(vp, buffer, None);
    }

    #[doc(hidden)]
    pub fn trace_mission_status(&self) -> Vec<(i16, i16, String)> {
        if self.ticks > 0 {
            mission_status_texts(
                self.display_score,
                self.display_missile_ammo,
                self.display_gun_power,
                self.display_boost,
                self.display_shields,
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
        self.display_notice
    }

    #[doc(hidden)]
    pub fn trace_mission_death_texts(&self) -> Vec<ClassicTextCall> {
        let mut calls = Vec::new();
        if self.display_death {
            calls.push(classic_text(0, 0, 1, false, "Game Over".to_owned()));
        }
        if self.display_restart_prompt {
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
                self.display_state.throttle
            } else {
                self.state.throttle
            },
            if active {
                self.display_shields
            } else {
                self.shields
            },
            self.display_velocity,
            if active {
                self.display_gun_power
            } else {
                self.gun_power
            },
            if active {
                self.display_boost
            } else {
                self.boost
            },
        )
    }

    fn mission_radar_inner(
        &self,
        vp: &Viewport,
        buffer: &mut RenderBuffer,
        mut trace: Option<&mut Vec<[i16; 6]>>,
    ) {
        let cx = 232i16;
        let cy = 110i16;
        for (x1, y1, x2, y2) in [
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
        ] {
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
            &self.display_state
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
                        &self.enemy_display[i]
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
                        &self.hostile_missile_display[i]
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
                        &self.linked_display[i]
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
                    &self.pickup_display
                } else {
                    &self.pickup
                },
                0,
                15,
            );
        }
    }

    fn radar(&self, vp: &Viewport, buffer: &mut RenderBuffer) {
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
            14.0,
            Color::GREEN,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn radar_line(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    trace: &mut Option<&mut Vec<[i16; 6]>>,
    x1: i16,
    y1: i16,
    x2: i16,
    y2: i16,
    color: u8,
) {
    if let Some(trace) = trace.as_deref_mut() {
        trace.push([0, x1, y1, x2, y2, i16::from(color)]);
    }
    draw_direct_classic_line(x1, y1, x2, y2, ega_color(color), vp, buffer);
}

fn translate(a: Point3D, b: Point3D) -> Point3D {
    Point3D::new(a.x + b.x, a.y + b.y, a.z + b.z)
}

// The original stores model coordinates in right/up/forward order, while the
// preview mesh uses forward/left/up. Runtime model exponents 1 and 0 scale
// enemy/linked and projectile/pickup geometry respectively.
fn classic_vertex(v: [i16; 3], basis: Basis, scale: f32) -> Point3D {
    transform(
        Point3D::new(
            f32::from(v[2]) * scale,
            -f32::from(v[0]) * scale,
            f32::from(v[1]) * scale,
        ),
        basis,
    )
}

/// Text calls made by the normal-color DOS mission HUD, in center-relative pixels.
#[doc(hidden)]
pub fn mission_status_texts(
    score: i32,
    ammo: i16,
    gun: i16,
    boost: i16,
    shields: i16,
) -> Vec<(i16, i16, String)> {
    let mut lines = vec![(160, -160, format!("SCORE: {score:6}"))];
    if shields > 0 {
        if ammo > 0 {
            lines.push((160, -144, format!("MISSILES: {ammo}")));
        }
        if gun > 0 {
            lines.push((160, -128, "EXTRA FIRE POWER".to_owned()));
        }
        if boost > 0 {
            lines.push((160, -112, "EXTRA THRUST".to_owned()));
        }
    }
    lines
}

/// Original text calls, before the DOS bitmap/vector font rasterizers.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassicTextCall {
    pub x: i16,
    pub y: i16,
    pub color: i16,
    pub centered: i16,
    pub vector: bool,
    pub text: String,
}

fn classic_text(x: i16, y: i16, centered: i16, vector: bool, text: String) -> ClassicTextCall {
    ClassicTextCall {
        x,
        y,
        color: 12,
        centered,
        vector,
        text,
    }
}

#[doc(hidden)]
pub fn postgame_text_calls(
    postgame: &PostGame,
    scores: &[i32; 10],
    names: &[[u8; 4]; 10],
) -> Vec<ClassicTextCall> {
    match postgame.screen {
        PostGameScreen::Title => {
            let mut calls = vec![
                classic_text(0, -150, 1, false, "PROTECT PODS".to_owned()),
                classic_text(0, -64, 1, false, "DESTROY ALIENS".to_owned()),
                classic_text(0, 48, 1, false, "COLLECT SATELLITES".to_owned()),
            ];
            for (i, (enemy, pickup)) in [
                ("Pirate", "Extra SHIELDS"),
                ("Fighter", "Extra MISSILES"),
                ("Guardian", "Extra THRUST"),
                ("Commander", "Extra FIRE POWER"),
            ]
            .into_iter()
            .enumerate()
            {
                let x = i as i16 * 128 - 192;
                calls.push(classic_text(x, 16, 1, false, enemy.to_owned()));
                calls.push(classic_text(x, 108, 1, false, pickup.to_owned()));
            }
            calls.push(classic_text(
                0,
                150,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
        PostGameScreen::Initials => {
            let mut input = classic_text(
                0,
                0,
                1,
                false,
                String::from_utf8_lossy(&postgame.initials).into_owned(),
            );
            input.color = 15;
            vec![
                input,
                classic_text(0, -64, 1, false, "Congratulations!".to_owned()),
                classic_text(
                    0,
                    -32,
                    1,
                    false,
                    format!(
                        "Your score is ranked {}",
                        10 - postgame.score_slot.expect("score slot")
                    ),
                ),
                classic_text(0, 64, 1, false, "Enter your initials".to_owned()),
            ]
        }
        PostGameScreen::Scores => {
            let mut calls = vec![classic_text(
                0,
                -136,
                1,
                false,
                "High Score Table".to_owned(),
            )];
            for i in 0..10 {
                let y = 112 - i as i16 * 24;
                for x in [-160, -161] {
                    calls.push(classic_text(x, y, 0, true, format!("{:8}", scores[i])));
                }
                calls.push(classic_text(
                    0,
                    y - 4,
                    1,
                    false,
                    "................".to_owned(),
                ));
                let end = names[i].iter().position(|&c| c == 0).unwrap_or(4);
                calls.push(classic_text(
                    100,
                    y - 4,
                    0,
                    false,
                    String::from_utf8_lossy(&names[i][..end]).into_owned(),
                ));
            }
            calls.push(classic_text(
                0,
                136,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
        PostGameScreen::SelectLevel => {
            let mut calls = vec![classic_text(
                0,
                -136,
                1,
                false,
                "Select Start Level".to_owned(),
            )];
            for i in 0..8 {
                for x in [0, 1] {
                    calls.push(classic_text(x, -110 + i * 32, 0, true, (i + 1).to_string()));
                }
            }
            calls.push(classic_text(
                0,
                136,
                1,
                false,
                "Press ENTER to start".to_owned(),
            ));
            calls
        }
    }
}

#[doc(hidden)]
pub fn stage_intro_texts(stage: i16, quotas: [i16; 4], pirate_speed: i16) -> Vec<ClassicTextCall> {
    let mut calls = vec![classic_text(
        0,
        -150,
        1,
        false,
        format!("Level {}", stage.wrapping_add(1)),
    )];
    let names = ["Pirate", "Fighter", "Guardian", "Commander"];
    let speeds = [pirate_speed, 700, 1100, 900];
    let turns = [24, 24, 32, 32];
    let shields = [2, 2, 4, 8];
    for i in 0..4 {
        let y = -108 + i as i16 * 64;
        calls.push(classic_text(
            64,
            y,
            0,
            false,
            format!("Speed Factor    {}", speeds[i]),
        ));
        calls.push(classic_text(
            64,
            y + 10,
            0,
            false,
            format!("Turn Factor     {}", turns[i]),
        ));
        calls.push(classic_text(
            64,
            y + 20,
            0,
            false,
            format!("Shield Strength {}", shields[i]),
        ));
        for x in [-128, -129] {
            calls.push(classic_text(x, y + 12, 0, true, format!("{}", quotas[i])));
        }
        calls.push(classic_text(-256, y + 8, 0, false, names[i].to_owned()));
    }
    calls.push(classic_text(
        0,
        136,
        1,
        false,
        "Press ENTER to continue".to_owned(),
    ));
    calls
}

#[doc(hidden)]
pub fn interstage_texts(stage: i16, linked: i16, score: i32) -> Vec<ClassicTextCall> {
    let level = stage.wrapping_add(1);
    vec![
        classic_text(160, -160, 0, false, format!("SCORE: {score:6}")),
        classic_text(
            0,
            48,
            1,
            false,
            format!("Bonus {linked} x {}", level.wrapping_mul(1000)),
        ),
        classic_text(0, -64, 1, false, format!("Level {level} Completed")),
        classic_text(0, 136, 1, false, "Press ENTER to continue".to_owned()),
    ]
}

fn vector_scale(value: i16, scale: i16) -> i16 {
    if scale < 0 {
        value.wrapping_shl((-i32::from(scale)) as u32)
    } else {
        value.wrapping_shr(scale as u32)
    }
}

/// Original 6a2a calls to the line renderer, before viewport mapping.
#[doc(hidden)]
pub fn classic_vector_glyph_lines(
    models: &ClassicModels,
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
    character: u8,
) -> Vec<[i16; 5]> {
    let Some(points) = models.vector_glyph(character) else {
        return Vec::new();
    };
    vector_glyph_segments(points, x, y, color, scale)
}

fn vector_glyph_segments(
    points: &[(i16, i16)],
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
) -> Vec<[i16; 5]> {
    points
        .windows(2)
        .map(|p| {
            [
                x.wrapping_add(vector_scale(p[0].0, scale)),
                y.wrapping_add(vector_scale(p[0].1, scale)),
                x.wrapping_add(vector_scale(p[1].0, scale)),
                y.wrapping_add(vector_scale(p[1].1, scale)),
                color,
            ]
        })
        .collect()
}

/// Original 6b37 centered vector text calls, before viewport mapping.
#[doc(hidden)]
pub fn classic_vector_text_lines(
    models: &ClassicModels,
    x: i16,
    y: i16,
    color: i16,
    scale: i16,
    text: &[u8],
) -> Vec<[i16; 5]> {
    vector_text_positions(x, y, scale, text)
        .into_iter()
        .flat_map(|(character, cursor, top)| {
            classic_vector_glyph_lines(models, cursor, top, color, scale, character)
        })
        .collect()
}

fn vector_text_positions(x: i16, y: i16, scale: i16, text: &[u8]) -> Vec<(u8, i16, i16)> {
    let text = &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())];
    let advance = vector_scale(16, scale).wrapping_add(4).wrapping_sub(scale);
    let mut cursor = x.wrapping_sub((text.len() as i16).wrapping_mul(advance) >> 1);
    let top = y.wrapping_sub(advance >> 1);
    let mut positions = Vec::with_capacity(text.len());
    for &character in text {
        positions.push((character, cursor, top));
        cursor = cursor.wrapping_add(advance);
    }
    positions
}

fn draw_classic_vector_lines(vp: &Viewport, buffer: &mut RenderBuffer, lines: Vec<[i16; 5]>) {
    for [x1, y1, x2, y2, color] in lines {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer);
    }
}

fn draw_classic_text_calls(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    models: Option<&ClassicModels>,
    calls: Vec<ClassicTextCall>,
) {
    for call in calls {
        if call.vector {
            if let Some(models) = models {
                draw_classic_vector_lines(
                    vp,
                    buffer,
                    classic_vector_text_lines(
                        models,
                        call.x,
                        call.y,
                        call.color,
                        call.centered,
                        call.text.as_bytes(),
                    ),
                );
                continue;
            }
            let (x, y, size) = (
                320.0 + f32::from(call.x) - call.text.len() as f32 * 10.0,
                175.0 + f32::from(call.y) + 7.0,
                20.0,
            );
            buffer.add_text(
                call.text,
                Point2D::new(x * vp.width / 640.0, y * vp.height / 350.0),
                size * vp.height / 350.0,
                ega_color(call.color as u8),
            );
        } else {
            let x = (320 + i32::from(call.x)).div_euclid(8) * 8
                - if call.centered != 0 {
                    (call.text.len().div_ceil(2) * 8) as i32
                } else {
                    0
                };
            buffer.add_classic_bitmap_text(
                call.text,
                Point2D::new(
                    x as f32 * vp.width / 640.0,
                    (175.0 + f32::from(call.y)) * vp.height / 350.0,
                ),
                vp.width / 640.0,
                vp.height / 350.0,
                ega_color(call.color as u8),
            );
        }
    }
}

fn ega_color(index: u8) -> Color {
    const PALETTE: [[u8; 3]; 16] = [
        [0, 0, 0],
        [0, 0, 170],
        [0, 170, 0],
        [0, 170, 170],
        [170, 0, 0],
        [170, 0, 170],
        [170, 85, 0],
        [170, 170, 170],
        [85, 85, 85],
        [85, 85, 255],
        [85, 255, 85],
        [85, 255, 255],
        [255, 85, 85],
        [255, 85, 255],
        [255, 255, 85],
        [255, 255, 255],
    ];
    let c = PALETTE[usize::from(index)];
    Color::rgb(
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    )
}

/// Recovered color-mode 250f line calls after the central reticle. The inputs
/// are the displayed controller values, not the post-correction velocity.
#[doc(hidden)]
pub fn mission_instrument_lines(
    throttle: i32,
    shields: i16,
    velocity: Axis3,
    gun: i16,
    boost: i16,
) -> Vec<[i16; 5]> {
    mission_instrument_lines_mode(throttle, shields, velocity, gun, boost, false)
}

fn mission_instrument_lines_mode(
    throttle: i32,
    shields: i16,
    velocity: Axis3,
    gun: i16,
    boost: i16,
    wireframe: bool,
) -> Vec<[i16; 5]> {
    let mut lines = Vec::new();
    let mut line = |x1, y1, x2, y2, color| lines.push([x1, y1, x2, y2, color]);
    let (vx, vy) = (-288i16, 118i16);
    let throttle = (throttle as i16) >> 1;
    line(vx - 16, vy - 72, vx - 16, vy + 56, 4);
    line(vx - 16, vy, vx + 16, vy, 4);
    if throttle != 0 {
        let start = if throttle > 0 { vy - 1 } else { vy + 1 };
        let end = vy.wrapping_sub(throttle);
        line(vx + 8, start, vx + 8, end, 10);
        line(vx - 8, start, vx - 8, end, 10);
        line(vx - 8, start, vx + 8, start, 10);
        line(vx - 8, end, vx + 8, end, 10);
    }
    let (sx, sy) = (-240i16, 46i16);
    let health = shields.wrapping_mul(4);
    line(sx - 16, sy, sx - 16, sy + 128, 4);
    line(sx - 16, sy + 128, sx + 16, sy + 128, 4);
    if health > 0 {
        let start = sy + 127;
        let end = (sy + 128).wrapping_sub(health);
        line(sx + 8, start, sx + 8, end, 10);
        line(sx - 8, start, sx - 8, end, 10);
        line(sx - 8, start, sx + 8, start, 10);
        line(sx - 8, end, sx + 8, end, 10);
    }
    if !wireframe {
        let (x, y) = (-232i16, -100i16);
        line(x - 72, y, x + 72, y, 4);
        line(x, y - 64, x, y + 64, 4);
        line(x - 64, y + 32, x + 64, y - 32, 4);
        line(x, y, x + (velocity.x >> 2), y, 10);
        line(x, y, x, y + (velocity.y >> 2), 10);
        let forward = velocity.z >> 3;
        line(x, y, x + forward * 2, y - forward, 10);
    }
    if gun > 0 {
        let mut y = -118i16;
        for threshold in [64, 128, 192] {
            if gun > threshold {
                line(160, y, 288, y, 10);
                y += 1;
            }
        }
        let part = gun & 63;
        line(160, y, 160 + if part == 0 { 128 } else { part * 2 }, y, 10);
    }
    if boost > 0 {
        let mut y = -102i16;
        for threshold in [1024, 2048, 3072] {
            if boost > threshold {
                line(160, y, 288, y, 10);
                y += 1;
            }
        }
        let part = boost & 1023;
        line(160, y, 160 + if part == 0 { 128 } else { part >> 3 }, y, 10);
    }
    lines
}

/// Original V and S instrument glyphs, before line rasterization.
#[doc(hidden)]
pub fn mission_instrument_glyph_lines(models: &ClassicModels) -> Vec<[i16; 5]> {
    [(-314, b'V'), (-266, b'S')]
        .into_iter()
        .flat_map(|(x, character)| classic_vector_glyph_lines(models, x, 46, 4, 1, character))
        .collect()
}

fn draw_mission_instruments(
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    models: Option<&ClassicModels>,
    throttle: i32,
    shields: i16,
    (velocity, wireframe): (Axis3, bool),
    (gun, boost): (i16, i16),
) {
    let screen = |x: i16, y: i16| {
        Point2D::new(
            vp.width * (0.5 + f32::from(x) / 640.0),
            vp.height * (0.5 + f32::from(y) / 350.0),
        )
    };
    for [x1, y1, x2, y2, color] in
        mission_instrument_lines_mode(throttle, shields, velocity, gun, boost, wireframe)
    {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer);
    }
    if let Some(models) = models {
        draw_classic_vector_lines(vp, buffer, mission_instrument_glyph_lines(models));
    } else {
        for (text, x, y) in [("V", -314, 46), ("S", -266, 46)] {
            buffer.add_text(
                text.to_owned(),
                screen(x, y),
                12.0 * vp.height / 350.0,
                ega_color(4),
            );
        }
    }
}

#[doc(hidden)]
pub fn mission_reticle_lines(locked: bool) -> Vec<[i16; 5]> {
    const NORMAL: [(i16, i16, i16, i16); 4] = [
        (0, -40, 0, -12),
        (0, 40, 0, 12),
        (48, 0, 16, 0),
        (-48, 0, -16, 0),
    ];
    const LOCKED: [(i16, i16, i16, i16); 12] = [
        (-40, -15, -20, -30),
        (-40, -15, -10, -7),
        (-20, -30, -10, -7),
        (40, -15, 20, -30),
        (40, -15, 10, -7),
        (20, -30, 10, -7),
        (-40, 15, -20, 30),
        (-40, 15, -10, 7),
        (-20, 30, -10, 7),
        (40, 15, 20, 30),
        (40, 15, 10, 7),
        (20, 30, 10, 7),
    ];
    let segments = if locked { &LOCKED[..] } else { &NORMAL[..] };
    let color = if locked { 10 } else { 12 };
    segments
        .iter()
        .map(|&(x1, y1, x2, y2)| [x1, y1, x2, y2, color])
        .collect()
}

fn draw_mission_reticle(vp: &Viewport, buffer: &mut RenderBuffer, locked: bool) {
    for [x1, y1, x2, y2, color] in mission_reticle_lines(locked) {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(color as u8), vp, buffer);
    }
}

fn draw_mission_mouse_indicator(vp: &Viewport, buffer: &mut RenderBuffer, x: i16, y: i16) {
    let x = x - 320;
    let y = y - 175;
    for [x1, y1, x2, y2] in [
        [x - 32, y - 8, x - 24, y - 16],
        [x + 40, y - 8, x + 32, y - 16],
        [x + 40, y + 16, x + 32, y + 24],
        [x - 32, y + 16, x - 24, y + 24],
    ] {
        draw_direct_classic_line(x1, y1, x2, y2, ega_color(12), vp, buffer);
    }
}

fn fallback_classic_model() -> ClassicModel {
    ClassicModel {
        vertices: vec![
            [0, 0, 160],
            [0, 0, -160],
            [160, 0, 0],
            [-160, 0, 0],
            [0, 160, 0],
            [0, -160, 0],
        ],
        faces: [
            (2, 4, 0),
            (4, 3, 0),
            (3, 5, 0),
            (5, 2, 0),
            (4, 2, 1),
            (3, 4, 1),
            (5, 3, 1),
            (2, 5, 1),
        ]
        .into_iter()
        .map(|(a, b, c)| crate::classic_models::Face {
            color: 14,
            vertices: vec![a, b, c],
        })
        .collect(),
    }
}

struct QueuedFace {
    depth: i32,
    order: u64,
    points: Vec<Point2D>,
    color: Color,
    projectile: Option<QueuedProjectile>,
}

struct QueuedProjectile {
    center: Point2D,
    pixel: Point2D,
    kind: i16,
    radius: i16,
    inner_radius: i16,
    x: i16,
    y: i16,
}

/// Project local vertices and order visible faces using generated DOS rules.
#[cfg(test)]
fn queue_classic_model(
    observer: &Flight,
    vp: &Viewport,
    (buffer, faces, priority): (&mut RenderBuffer, &mut Vec<QueuedFace>, u8),
    (pos, basis): (Vec3, Basis),
    model: &ClassicModel,
    exponent: i16,
) {
    queue_classic_model_mode(
        observer,
        vp,
        (buffer, faces, priority),
        (pos, basis),
        model,
        exponent,
        false,
    );
}

fn queue_classic_model_mode(
    observer: &Flight,
    vp: &Viewport,
    (buffer, faces, priority): (&mut RenderBuffer, &mut Vec<QueuedFace>, u8),
    (pos, basis): (Vec3, Basis),
    model: &ClassicModel,
    exponent: i16,
    wireframe: bool,
) {
    let view = netwars_spatial::model_view(observer, pos, basis, exponent);
    if view.mode == 0 {
        return;
    }
    let screen = |x: i16, y: i16| {
        Point2D::new(
            vp.width * (0.5 + f32::from(x) / 640.0),
            vp.height * (0.5 + f32::from(y) / 350.0),
        )
    };
    if view.mode == 1 {
        draw_distant_marker(view.center_screen.0, view.center_screen.1, vp, buffer);
        return;
    }
    let projected: Vec<_> = model
        .vertices
        .iter()
        .map(|&v| {
            netwars_spatial::model_vertex(
                &view,
                Axis3 {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                },
                exponent,
            )
        })
        .collect();
    let mut edges = std::collections::HashSet::new();
    for face in &model.faces {
        let Some(vertices) = face
            .vertices
            .iter()
            .map(|&i| projected[i])
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if vertices.len() >= 3
            && !netwars_spatial::face_visible([
                (vertices[0].x, vertices[0].y),
                (vertices[1].x, vertices[1].y),
                (vertices[2].x, vertices[2].y),
            ])
        {
            continue;
        }
        if wireframe && vertices.len() >= 3 {
            let color = match face.color {
                0 | 8 => 7,
                1..=7 => face.color + 8,
                value => value,
            };
            for i in 0..vertices.len() {
                let next = (i + 1) % vertices.len();
                let a = face.vertices[i];
                let b = face.vertices[next];
                if !edges.insert((a.min(b), a.max(b))) {
                    continue;
                }
                faces.push(QueuedFace {
                    depth: vertices[i].depth_key,
                    order: (u64::from(priority) << 32) | faces.len() as u64,
                    points: vec![
                        screen(vertices[i].x, vertices[i].y),
                        screen(vertices[next].x, vertices[next].y),
                    ],
                    color: ega_color(color),
                    projectile: None,
                });
            }
            continue;
        }
        faces.push(QueuedFace {
            depth: vertices.iter().map(|v| v.depth_key).max().unwrap_or(0),
            order: (u64::from(priority) << 32) | faces.len() as u64,
            points: vertices.iter().map(|v| screen(v.x, v.y)).collect(),
            color: ega_color(face.color),
            projectile: None,
        });
    }
}

/// Original distant-object marker, in center-relative DOS pixel coordinates.
#[doc(hidden)]
pub fn distant_marker_pixels(x: i16, y: i16) -> Vec<(i16, i16)> {
    if !netwars_spatial::distant_marker_visible(x, y) {
        return Vec::new();
    }
    vec![(x, y - 1), (x - 1, y), (x, y), (x + 1, y), (x, y + 1)]
}

/// Draw the five logical pixels rather than GPU lines with ambiguous endpoints.
#[doc(hidden)]
pub fn draw_distant_marker(x: i16, y: i16, vp: &Viewport, buffer: &mut RenderBuffer) {
    draw_classic_marker(x, y, Color::WHITE, vp, buffer);
}

#[doc(hidden)]
pub fn draw_classic_marker(x: i16, y: i16, color: Color, vp: &Viewport, buffer: &mut RenderBuffer) {
    for (x, y) in distant_marker_pixels(x, y) {
        draw_classic_pixel(x, y, color, vp, buffer);
    }
}

fn draw_classic_pixel(x: i16, y: i16, color: Color, vp: &Viewport, buffer: &mut RenderBuffer) {
    let sx = vp.width / 640.0;
    let sy = vp.height / 350.0;
    let x = (320.0 + f32::from(x)) * sx;
    let y = (175.0 + f32::from(y)) * sy;
    buffer.add_polygon(
        vec![
            Point2D::new(x, y),
            Point2D::new(x + sx, y),
            Point2D::new(x + sx, y + sy),
            Point2D::new(x, y + sy),
        ],
        color,
    );
}

/// Original star pixels in center-relative DOS coordinates, clipped separately.
#[doc(hidden)]
pub fn classic_star_pixels(x: i16, y: i16, index: i16) -> Vec<(i16, i16)> {
    let mask = netwars_spatial::star_pixel_mask(x, y, index);
    let mut pixels = Vec::with_capacity(2);
    if mask & 1 != 0 {
        pixels.push((x, y));
    }
    if mask & 2 != 0 {
        pixels.push((x.wrapping_add(1), y));
    }
    pixels
}

#[doc(hidden)]
pub fn draw_classic_star(x: i16, y: i16, index: i16, vp: &Viewport, buffer: &mut RenderBuffer) {
    for (x, y) in classic_star_pixels(x, y, index) {
        draw_classic_pixel(x, y, Color::WHITE, vp, buffer);
    }
}

fn queue_projectile(
    observer: &Flight,
    pos: Vec3,
    ttl: i16,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    let Some(p) = netwars_spatial::projectile_primitive(observer, pos, ttl) else {
        return;
    };
    queue_disc(p, vp, faces, priority);
}

fn queue_explosion(
    observer: &Flight,
    pos: Vec3,
    age: i16,
    directions: &[Axis3],
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    let Some(view) = netwars_spatial::explosion_view(observer, pos, age) else {
        return;
    };
    for (index, &direction) in directions.iter().enumerate() {
        if let Some(fragment) =
            netwars_spatial::explosion_fragment(observer, &view, direction, index as i16)
        {
            queue_disc(fragment, vp, faces, priority);
        }
    }
}

fn queue_disc(
    p: netwars_spatial::ProjectilePrimitive,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    let center = Point2D::new(
        vp.width * (0.5 + f32::from(p.x) / 640.0),
        vp.height * (0.5 + f32::from(p.y) / 350.0),
    );
    let scale = |radius: i16| {
        Point2D::new(
            f32::from(radius) * vp.width / 640.0,
            f32::from(radius) * vp.height / 350.0,
        )
    };
    faces.push(QueuedFace {
        depth: i32::from(p.depth),
        order: (u64::from(priority) << 32) | faces.len() as u64,
        points: Vec::new(),
        color: ega_color(p.color as u8),
        projectile: Some(QueuedProjectile {
            center,
            pixel: scale(1),
            kind: p.kind,
            radius: p.outer,
            inner_radius: p.inner,
            x: p.x,
            y: p.y,
        }),
    });
}

fn draw_queued_projectile(buffer: &mut RenderBuffer, p: &QueuedProjectile, color: Color) {
    let vp = Viewport::new(p.pixel.x * 640.0, p.pixel.y * 350.0);
    let spans = classic_projectile_spans(p.kind, p.x, p.y, p.radius, p.inner_radius);
    draw_classic_spans(&spans, color, &vp, buffer);
}

fn draw_direct_classic_line(
    x1: i16,
    y1: i16,
    x2: i16,
    y2: i16,
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    let spans = crate::line::classic_direct_line_spans(x1, y1, x2, y2);
    draw_classic_spans(&spans, color, vp, buffer);
}

#[doc(hidden)]
pub fn draw_classic_spans(
    spans: &[(i16, i16, i16)],
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    let sx = vp.width / 640.0;
    let sy = vp.height / 350.0;
    for &(x1, x2, y) in spans {
        let left = (320.0 + f32::from(x1)) * sx;
        let right = (321.0 + f32::from(x2)) * sx;
        let top = (175.0 + f32::from(y)) * sy;
        let bottom = top + sy;
        buffer.add_polygon(
            vec![
                Point2D::new(left, top),
                Point2D::new(right, top),
                Point2D::new(right, bottom),
                Point2D::new(left, bottom),
            ],
            color,
        );
    }
}

/// DOS 139e/1496 circle and ring scanlines, clipped to the normal viewport.
#[doc(hidden)]
pub fn classic_projectile_spans(
    kind: i16,
    x: i16,
    y: i16,
    outer: i16,
    inner: i16,
) -> Vec<(i16, i16, i16)> {
    let mut spans = Vec::new();
    if outer > 128 || y.wrapping_sub(outer) > 174 || y.wrapping_add(outer) < -175 {
        return spans;
    }
    if kind == 0 && outer <= 1 {
        if netwars_spatial::distant_marker_visible(x, y) {
            spans.extend([(x, x, y - 1), (x - 1, x + 1, y), (x, x, y + 1)]);
        }
        return spans;
    }
    let width = |radius: i16, dy: i16| {
        let value = radius
            .wrapping_mul(radius)
            .wrapping_sub(dy.wrapping_mul(dy)) as u16;
        netwars_spatial::circle_width_lookup(i64::from(value))
    };
    let mut add = |a: i16, b: i16, row: i16| {
        if !(-175..=174).contains(&row) {
            return;
        }
        let (left, right) = if a <= b { (a, b) } else { (b, a) };
        if left <= 319 && right >= -320 {
            spans.push((left.max(-320), right.min(319), row));
        }
    };
    for dy in (1..=outer).rev() {
        let w = width(outer, dy);
        for row in [y.wrapping_add(dy), y.wrapping_sub(dy)] {
            if kind == 0 || dy >= inner {
                add(x.wrapping_sub(w), x.wrapping_add(w), row);
            } else {
                let inside = width(inner, dy);
                add(x.wrapping_sub(w), x.wrapping_sub(inside), row);
                add(x.wrapping_add(w), x.wrapping_add(inside), row);
            }
        }
    }
    let w = width(outer, 0);
    if kind == 0 {
        add(x.wrapping_sub(w), x.wrapping_add(w), y);
    } else {
        let inside = width(inner, 0);
        add(x.wrapping_sub(w), x.wrapping_sub(inside), y);
        add(x.wrapping_add(w), x.wrapping_add(inside), y);
    }
    spans
}

#[cfg(test)]
fn draw_queued_faces(buffer: &mut RenderBuffer, faces: &mut [QueuedFace], vp: &Viewport) {
    draw_queued_faces_mode(buffer, faces, vp, false);
}

fn draw_queued_faces_mode(
    buffer: &mut RenderBuffer,
    faces: &mut [QueuedFace],
    vp: &Viewport,
    wireframe: bool,
) {
    sort_queued_faces_mode(faces, wireframe);
    for face in faces {
        if let Some(projectile) = &face.projectile {
            draw_queued_projectile(buffer, projectile, face.color);
        } else {
            let points: Vec<_> = face
                .points
                .iter()
                .map(|p| {
                    (
                        (p.x * 640.0 / vp.width - 320.0).round() as i16,
                        (p.y * 350.0 / vp.height - 175.0).round() as i16,
                    )
                })
                .collect();
            let spans = if points.len() == 2 {
                crate::line::classic_line_spans(points[0].0, points[0].1, points[1].0, points[1].1)
            } else {
                crate::polygon::classic_polygon_spans(&points)
            };
            draw_classic_spans(&spans, face.color, vp, buffer);
        }
    }
}

fn sort_queued_faces(faces: &mut [QueuedFace]) {
    sort_queued_faces_mode(faces, false);
}

fn sort_queued_faces_mode(faces: &mut [QueuedFace], wireframe: bool) {
    if wireframe {
        faces.sort_unstable_by(|a, b| b.order.cmp(&a.order));
    } else {
        faces.sort_unstable_by(|a, b| b.depth.cmp(&a.depth).then(a.order.cmp(&b.order)));
    }
}

/// Exposes a model queue for the local DOS CPU oracle.
#[doc(hidden)]
pub struct ClassicQueueFace {
    pub depth: i32,
    pub color: u8,
    pub kind: i16,
    pub points: Vec<(i16, i16)>,
}

fn trace_queue_face(face: &QueuedFace) -> ClassicQueueFace {
    let color = (0..16)
        .find(|&index| ega_color(index) == face.color)
        .unwrap();
    let points = if let Some(p) = &face.projectile {
        vec![
            (
                (p.center.x - 320.0).round() as i16,
                (p.center.y - 175.0).round() as i16,
            ),
            (p.radius, if p.kind == 1 { p.inner_radius } else { 0 }),
        ]
    } else {
        face.points
            .iter()
            .map(|p| ((p.x - 320.0).round() as i16, (p.y - 175.0).round() as i16))
            .collect()
    };
    let kind = face
        .projectile
        .as_ref()
        .map_or(face.points.len() as i16, |p| p.kind);
    ClassicQueueFace {
        depth: face.depth,
        color,
        kind,
        points,
    }
}

/// Exposes the mission explosion queue for comparison with a local DOS image.
#[doc(hidden)]
pub fn trace_explosion_queue(
    observer: &Flight,
    position: Vec3,
    age: i16,
    directions: &[Axis3],
) -> Vec<ClassicQueueFace> {
    let mut faces = Vec::new();
    queue_explosion(
        observer,
        position,
        age,
        directions,
        &Viewport::new(640.0, 350.0),
        &mut faces,
        0,
    );
    sort_queued_faces(&mut faces);
    faces
        .into_iter()
        .map(|face| {
            let projectile = face.projectile.unwrap();
            ClassicQueueFace {
                depth: face.depth,
                color: (0..16)
                    .find(|&index| ega_color(index) == face.color)
                    .unwrap(),
                kind: projectile.kind,
                points: vec![
                    (
                        (projectile.center.x - 320.0).round() as i16,
                        (projectile.center.y - 175.0).round() as i16,
                    ),
                    (projectile.radius, 0),
                ],
            }
        })
        .collect()
}

#[doc(hidden)]
pub fn trace_classic_model_queue(
    observer: &Flight,
    models: &[(Vec3, Basis, &ClassicModel, i16)],
) -> Vec<ClassicQueueFace> {
    trace_classic_model_queue_mode(observer, models, false)
}

#[doc(hidden)]
pub fn trace_classic_model_queue_mode(
    observer: &Flight,
    models: &[(Vec3, Basis, &ClassicModel, i16)],
    wireframe: bool,
) -> Vec<ClassicQueueFace> {
    let mut buffer = RenderBuffer::new();
    let mut faces = Vec::new();
    let viewport = Viewport::new(640.0, 350.0);
    for &(position, basis, model, exponent) in models {
        queue_classic_model_mode(
            observer,
            &viewport,
            (&mut buffer, &mut faces, 0),
            (position, basis),
            model,
            exponent,
            wireframe,
        );
    }
    sort_queued_faces_mode(&mut faces, wireframe);
    faces
        .into_iter()
        .map(|face| {
            let color = (0..16)
                .find(|&index| ega_color(index) == face.color)
                .unwrap();
            let points: Vec<_> = face
                .points
                .into_iter()
                .map(|p| ((p.x - 320.0).round() as i16, (p.y - 175.0).round() as i16))
                .collect();
            ClassicQueueFace {
                depth: face.depth,
                color,
                kind: points.len() as i16,
                points,
            }
        })
        .collect()
}

fn draw_classic_model(
    camera: &Camera,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    center: Point3D,
    basis: Basis,
    model: &ClassicModel,
    scale: f32,
) {
    for face in &model.faces {
        let edge_count = if face.vertices.len() == 2 {
            1
        } else {
            face.vertices.len()
        };
        for i in 0..edge_count {
            let a = model.vertices[face.vertices[i]];
            let b = model.vertices[face.vertices[(i + 1) % face.vertices.len()]];
            line(
                camera,
                vp,
                buffer,
                translate(center, classic_vertex(a, basis, scale)),
                translate(center, classic_vertex(b, basis, scale)),
                ega_color(face.color),
            );
        }
    }
}

fn draw_preview_enemy(
    camera: &Camera,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    center: Point3D,
    basis: Basis,
    mesh: &WireframeMesh,
    (locked, kind): (bool, i16),
) {
    for &(a, b) in &mesh.edges {
        let p = translate(center, transform(mesh.vertices[a], basis));
        let q = translate(center, transform(mesh.vertices[b], basis));
        let color = if locked {
            Color::YELLOW
        } else if kind == 4 {
            Color::rgb(1.0, 0.55, 0.05)
        } else if kind == 1 {
            Color::rgb(0.9, 0.3, 0.25)
        } else if kind == 3 {
            Color::rgb(1.0, 0.35, 0.85)
        } else {
            Color::RED
        };
        line(camera, vp, buffer, p, q, color);
    }
}

fn burst(camera: &Camera, vp: &Viewport, buffer: &mut RenderBuffer, center: Point3D, size: f32) {
    for i in 0..12 {
        let angle = i as f32 * std::f32::consts::TAU / 12.0;
        let tip = Point3D::new(
            center.x + size * angle.cos(),
            center.y + size * angle.sin(),
            center.z + size * (angle * 2.0).sin(),
        );
        line(camera, vp, buffer, center, tip, Color::YELLOW);
    }
}

fn practice_targets() -> [Target; 8] {
    [
        (0, 0, 4500),
        (800, 700, 6500),
        (-1500, -600, 5500),
        (2300, 1400, 7000),
        (-2800, 2100, 9000),
        (3500, -1800, 8000),
        (0, 3200, 6000),
        (-4000, -2600, 11000),
    ]
    .map(|(x, y, z)| Target {
        pos: Vec3 {
            x: x * 65536,
            y: y * 65536,
            z: z * 65536,
        },
        active: 1,
        phase: 0,
        hp: 32,
    })
}

pub fn units(raw: i64) -> f64 {
    raw as f64 / 65536.0
}

// Player-relative subtraction occurs before conversion, preserving local precision.
pub fn relative_point(pos: Vec3, origin: Vec3) -> Point3D {
    Point3D::new(
        units(pos.z.wrapping_sub(origin.z)) as f32,
        -units(pos.x.wrapping_sub(origin.x)) as f32,
        units(pos.y.wrapping_sub(origin.y)) as f32,
    )
}
fn direction(a: Axis3) -> Point3D {
    Point3D::new(
        f32::from(a.z) / 16384.0,
        -f32::from(a.x) / 16384.0,
        f32::from(a.y) / 16384.0,
    )
}
fn transform(v: Point3D, basis: Basis) -> Point3D {
    let f = direction(basis.forward);
    let r = direction(basis.right);
    let u = direction(basis.up);
    Point3D::new(
        v.x * f.x - v.y * r.x + v.z * u.x,
        v.x * f.y - v.y * r.y + v.z * u.y,
        v.x * f.z - v.y * r.z + v.z * u.z,
    )
}
fn line(
    camera: &Camera,
    vp: &Viewport,
    buf: &mut RenderBuffer,
    a: Point3D,
    b: Point3D,
    color: Color,
) {
    if let Some((p, q)) = camera.project_line(a, b, vp) {
        buf.add_line(p, q, color, 1.0);
    }
}

/// Ship-local contact coordinates: right, up (height), forward.
pub fn radar_contact(origin: Vec3, basis: Basis, pos: Vec3) -> Point3D {
    let delta = [
        units(pos.x.wrapping_sub(origin.x)),
        units(pos.y.wrapping_sub(origin.y)),
        units(pos.z.wrapping_sub(origin.z)),
    ];
    let dot = |a: Axis3| {
        ((delta[0] * f64::from(a.x) + delta[1] * f64::from(a.y) + delta[2] * f64::from(a.z))
            / 16384.0) as f32
    };
    Point3D::new(dot(basis.right), dot(basis.up), dot(basis.forward))
}

pub fn landmarks(origin: Vec3) -> impl Iterator<Item = Vec3> {
    // A fixed world lattice, culled around the observer. Moving between cells
    // reveals more landmarks; it does not move or wrap the ship or world.
    const SPACING: i64 = 3000 * 65536;
    let cells = [
        origin.x.div_euclid(SPACING),
        origin.y.div_euclid(SPACING),
        origin.z.div_euclid(SPACING),
    ];
    (-2i64..=2).flat_map(move |x| {
        (-2i64..=2).flat_map(move |y| {
            (-2i64..=2).map(move |z| Vec3 {
                x: (cells[0] + x)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
                y: (cells[1] + y)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
                z: (cells[2] + z)
                    .wrapping_mul(SPACING)
                    .wrapping_add(SPACING / 2),
            })
        })
    })
}

#[cfg(test)]
mod classic_render_tests {
    use super::*;

    #[test]
    fn projectile_scanlines_match_original_dos_fixtures() {
        let fixture = include_str!("../tests/fixtures/dos-projectile-raster-v206.txt");
        let mut cases = 0;
        for line in fixture
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (input, expected) = line.split_once('\t').unwrap();
            let args: Vec<i16> = input
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            let expected: Vec<i16> = expected
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            let mut spans = classic_projectile_spans(args[0], args[1], args[2], args[3], args[4]);
            spans.sort_unstable_by_key(|&(left, right, y)| (y, left, right));
            let mut merged: Vec<(i16, i16, i16)> = Vec::new();
            for (left, right, y) in spans {
                if let Some(last) = merged.last_mut() {
                    if last.2 == y && i32::from(left) <= i32::from(last.1) + 1 {
                        last.1 = last.1.max(right);
                        continue;
                    }
                }
                merged.push((left, right, y));
            }
            let mut actual = vec![merged.len() as i16];
            for (left, right, y) in merged {
                actual.extend([left, right, y]);
            }
            assert_eq!(actual, expected, "input {input}");
            cases += 1;
        }
        assert!(cases >= 200);
    }

    #[test]
    fn vector_glyph_scaling_and_centered_advance_follow_dos_rules() {
        assert_eq!(
            vector_glyph_segments(&[(0, 0), (16, 8), (8, 16)], 4, -3, 4, 1),
            [[4, -3, 12, 1, 4], [12, 1, 8, 5, 4]]
        );
        assert_eq!(
            vector_text_positions(0, 0, 0, b"A-3\0Z"),
            [(b'A', -30, -10), (b'-', -10, -10), (b'3', 10, -10)]
        );
        assert_eq!(vector_text_positions(0, 0, 1, b"V"), [(b'V', -5, -5)]);
    }

    #[test]
    fn mission_speaker_events_follow_successful_shots_and_are_drained() {
        let mut scene = FlightScene::mission();
        scene.linked_objects = [Enemy::default(); 6];
        let input = Input {
            fire: true,
            ..Input::default()
        };
        scene.tick(input);
        assert_eq!(scene.take_speaker_events(), vec![SpeakerCue::Shot]);
        assert!(scene.take_speaker_events().is_empty());
        scene.tick(input);
        assert!(scene.take_speaker_events().is_empty());
        scene.tick(input);
        assert!(scene.take_speaker_events().is_empty());
        scene.tick(input);
        assert_eq!(scene.take_speaker_events(), vec![SpeakerCue::Shot]);
    }

    #[test]
    fn mission_damage_does_not_add_host_only_border() {
        let mut scene = FlightScene::mission();
        let viewport = Viewport::new(640.0, 350.0);
        let mut normal = RenderBuffer::new();
        scene.render_completed_mission_frame(&viewport, &mut normal);
        scene.damage_flash = 6;
        let mut hit = RenderBuffer::new();
        scene.render_completed_mission_frame(&viewport, &mut hit);
        assert_eq!(hit.commands, normal.commands);
    }

    #[test]
    fn mouse_steering_drives_mission_pilot_and_survives_restart() {
        let mut scene = FlightScene::mission();
        scene.set_mouse_aim(Some((639, 0)));
        let collision = begin_collision_tick(scene.collision);
        let expected = step_mouse_powered_pilot(
            &scene.state,
            collision,
            Input::default(),
            scene.boost,
            639,
            0,
        );
        scene.tick(Input::default());
        assert_eq!(scene.state, expected.output.state);
        scene.restart();
        assert_eq!(scene.mouse_aim, Some((639, 0)));
        scene.shields = 0;
        let expected = step_mouse_dead_pilot(
            &scene.state,
            begin_collision_tick(scene.collision),
            Input::default(),
            639,
            0,
        );
        scene.tick(Input::default());
        assert_eq!(scene.state, expected.state);
        scene.set_mouse_aim(None);
        assert_eq!(scene.mouse_aim, None);
    }

    #[test]
    fn postgame_selection_and_initials_lines_use_dos_pixel_positions() {
        use crate::draw::DrawCommand;
        let scene = FlightScene::mission();
        let viewport = Viewport::new(640.0, 350.0);
        let has_span = |buffer: &RenderBuffer, left, right, y| {
            buffer.commands.iter().any(|command| {
                matches!(command, DrawCommand::Polygon { points, color }
                    if *color == ega_color(10) && points.as_slice() == [
                    Point2D::new(left, y), Point2D::new(right, y),
                    Point2D::new(right, y + 1.0), Point2D::new(left, y + 1.0),
                ])
            })
        };
        let mut post = PostGame::opening();
        post.key(13);
        for level in [0, 7] {
            post.level = level;
            let mut buffer = RenderBuffer::new();
            scene.render_postgame(&post, &viewport, &mut buffer);
            assert!(has_span(
                &buffer,
                224.0,
                417.0,
                49.0 + f32::from(level) * 32.0
            ));
        }
        let mut buffer = RenderBuffer::new();
        scene.render_postgame(&PostGame::new(Some(3)), &viewport, &mut buffer);
        assert!(has_span(&buffer, 288.0, 353.0, 184.0));
    }

    #[test]
    fn mission_instruments_match_native_line_observations() {
        for line in include_str!("../tests/fixtures/dos-instruments-v206.txt")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (input, expected) = line.split_once('\t').unwrap();
            let w: Vec<i32> = input
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            let lines = mission_instrument_lines(
                w[0],
                w[1] as i16,
                Axis3 {
                    x: w[2] as i16,
                    y: w[3] as i16,
                    z: w[4] as i16,
                },
                w[5] as i16,
                w[6] as i16,
            );
            let actual: Vec<i32> = std::iter::once(lines.len() as i32)
                .chain(lines.into_iter().flatten().map(i32::from))
                .collect();
            let expected: Vec<i32> = expected
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            assert_eq!(actual, expected, "{input}");
        }
    }

    #[test]
    fn mission_instruments_draw_original_ega_pixels() {
        use crate::draw::DrawCommand;
        use std::collections::BTreeMap;
        for line in include_str!("../tests/fixtures/dos-instrument-pixels-v206.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
        {
            let (input, expected) = line.split_once('\t').unwrap();
            let w: Vec<i32> = input
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            let expected: Vec<i16> = expected
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            assert_eq!(expected.len(), 1 + expected[0] as usize * 3);
            let expected: BTreeMap<_, _> = expected[1..]
                .chunks_exact(3)
                .map(|p| ((p[0], p[1]), p[2]))
                .collect();
            let mut buffer = RenderBuffer::new();
            draw_mission_instruments(
                &Viewport::new(640.0, 350.0),
                &mut buffer,
                None,
                w[0],
                w[1] as i16,
                (
                    Axis3 {
                        x: w[2] as i16,
                        y: w[3] as i16,
                        z: w[4] as i16,
                    },
                    false,
                ),
                (w[5] as i16, w[6] as i16),
            );
            let mut actual = BTreeMap::new();
            for command in buffer.commands {
                if let DrawCommand::Polygon { points, color } = command {
                    let color = if color == ega_color(10) {
                        10
                    } else {
                        assert_eq!(color, ega_color(4));
                        4
                    };
                    let left = points[0].x as i16 - 320;
                    let right = points[1].x as i16 - 320;
                    let y = points[0].y as i16 - 175;
                    for x in left..right {
                        actual.insert((x, y), color);
                    }
                }
            }
            assert_eq!(actual, expected, "{input}");
        }
    }

    #[test]
    fn stage_text_matches_original_call_fixtures() {
        for line in include_str!("../tests/fixtures/dos-stage-text-v206.txt").lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let (input, expected) = line.split_once('\t').unwrap();
            let words: Vec<_> = input.split_whitespace().collect();
            let num = |i: usize| words[i].parse::<i32>().unwrap();
            let calls = if words[0] == "intro" {
                stage_intro_texts(
                    num(1) as i16,
                    [num(2) as i16, num(3) as i16, num(4) as i16, num(5) as i16],
                    num(6) as i16,
                )
            } else {
                let stage = num(1) as i16;
                let linked = num(2) as i16;
                let score = finish_stage(stage, linked, num(3), 32).score;
                interstage_texts(stage, linked, score)
            };
            let mut actual = vec![calls.len() as i32];
            for call in calls {
                actual.extend([
                    i32::from(call.vector),
                    i32::from(call.x),
                    i32::from(call.y),
                    i32::from(call.color),
                    i32::from(call.centered),
                    call.text.len() as i32,
                ]);
                actual.extend(call.text.bytes().map(i32::from));
            }
            let expected: Vec<i32> = expected
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            assert_eq!(actual, expected, "{input}");
        }
    }

    #[test]
    fn stage_intro_draws_four_enemy_records_and_advances_both_bases() {
        let mut scene = FlightScene::mission();
        scene.classic_models = None;
        let before = scene.state;
        scene.stage_intro_frame();
        assert_eq!(scene.state, step_stage_intro(&before));
        assert_eq!(scene.intro_basis, step_interstage_model(Basis::default()));
        assert_eq!(scene.ticks, 0);
        let queues = scene.trace_stage_intro_queues();
        assert_eq!(queues.len(), 4);
        assert!(queues.iter().all(|queue| !queue.is_empty()));
        for pair in queues.windows(2) {
            assert_eq!(pair[0].len(), pair[1].len());
            for (left, right) in pair[0].iter().zip(&pair[1]) {
                for (&a, &b) in left.points.iter().zip(&right.points) {
                    assert_eq!((a.0, a.1 + 64), b);
                }
            }
        }
        let mut buffer = RenderBuffer::new();
        scene.render_stage_intro(&Viewport::new(640.0, 350.0), &mut buffer);
        assert!(buffer.commands.iter().any(
            |cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == "Speed Factor    500")
        ));
        assert!(buffer.commands.iter().any(
            |cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == "Shield Strength 8")
        ));
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, pos, style: crate::draw::TextStyle::ClassicBitmap {pixel_width, pixel_height}, .. } if text == "Level 1" && *pos == Point2D::new(288.0, 25.0) && *pixel_width == 1.0 && *pixel_height == 1.0)));
    }

    #[test]
    fn interstage_renders_one_rotating_model_per_surviving_object() {
        let mut scene = FlightScene::mission();
        scene.classic_models = None;
        scene.linked_remaining = 3;
        scene.mission.as_mut().unwrap().remaining = 1;
        scene.enemies[0] = Enemy {
            active: 2,
            phase: -1,
            visual_scale: 64,
            ..Enemy::default()
        };
        scene.tick(Input::default());
        assert_eq!(scene.battle_status(), BattleStatus::Victory);
        let player = scene.state;
        scene.interstage_frame();
        assert_ne!(scene.interstage_basis, Basis::default());
        assert_eq!(scene.state, player);
        let queues = scene.trace_interstage_queues();
        assert_eq!(queues.len(), 3);
        assert!(!queues[0].is_empty());
        for (left, right) in queues[0].iter().zip(&queues[1]) {
            assert_eq!(
                (left.depth, left.color, left.kind),
                (right.depth, right.color, right.kind)
            );
            for (&a, &b) in left.points.iter().zip(&right.points) {
                assert_eq!((a.0 + 48, a.1), b);
            }
        }
        let mut buffer = RenderBuffer::new();
        scene.render(&Viewport::new(640.0, 350.0), &mut buffer);
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == "Bonus 3 x 1000")));
        assert!(scene.continue_mission());
        assert_eq!(scene.battle_status(), BattleStatus::Playing);
    }

    #[test]
    fn death_screen_retains_original_text_for_countdown_prompt_and_exit() {
        let mut scene = FlightScene::mission();
        scene.shields = 0;
        for _ in 0..64 {
            scene.tick(Input::default());
            assert_eq!(
                scene
                    .trace_mission_death_texts()
                    .iter()
                    .map(|c| c.text.as_str())
                    .collect::<Vec<_>>(),
                ["Game Over"]
            );
        }
        scene.tick(Input::default());
        assert_eq!(
            scene
                .trace_mission_death_texts()
                .iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>(),
            ["Game Over", "Press ENTER to restart"]
        );
        scene.acknowledge_death();
        scene.tick(Input::default());
        assert!(scene.game_over);
        assert_eq!(scene.shields, 32);
        assert_eq!(scene.display_shields, 0);
        assert_eq!(scene.trace_mission_death_texts().len(), 2);
        assert_eq!(scene.trace_mission_status().len(), 1);

        let mut high = FlightScene::mission();
        high.shields = 0;
        high.score = 1001;
        for _ in 0..65 {
            high.tick(Input::default());
        }
        assert!(high.game_over && high.new_high_score);
        assert_eq!(
            high.trace_mission_death_texts()
                .iter()
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>(),
            ["Game Over"]
        );
    }

    #[test]
    fn mission_notice_matches_original_injected_frame_fixtures() {
        let mut current_case = 0;
        let mut scene = FlightScene::mission();
        for line in include_str!("../tests/fixtures/dos-mission-notices-v206.txt").lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let (input, expected) = line.split_once('\t').unwrap();
            let parts: Vec<usize> = input
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            let (case, tick) = (parts[0], parts[1]);
            if current_case != case {
                current_case = case;
                scene = FlightScene::mission();
                if case <= 4 || case == 6 {
                    scene.pickup = Enemy {
                        active: if case == 6 { 3 } else { case as i16 },
                        ..Enemy::default()
                    };
                }
                if case >= 5 {
                    let mut enemy = fighter_at(Vec3::default(), Basis::default());
                    enemy.speed = 0;
                    scene.enemies[0] = enemy;
                    scene.targets[0] = Target {
                        active: 2,
                        hp: 2,
                        ..Target::default()
                    };
                    scene.mission.as_mut().unwrap().spawn.quotas[0] = 7;
                }
            }
            scene.tick_with_controls(PilotInput {
                flight: Input::default(),
                missile: case == 6 && tick == 1,
            });
            let notice = scene.trace_mission_notice();
            let mut actual = vec![i32::from(notice.is_some())];
            if let Some(text) = notice {
                actual.extend([0, -80, 10, 1, text.len() as i32]);
                actual.extend(text.bytes().map(i32::from));
            }
            let expected: Vec<i32> = expected
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            assert_eq!(actual, expected, "case {case}, tick {tick}");
        }
    }

    #[test]
    fn mission_status_matches_original_text_call_fixtures() {
        for line in include_str!("../tests/fixtures/dos-mission-status-v206.txt").lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let (input, expected) = line.split_once('\t').unwrap();
            let values: Vec<i32> = input
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            let calls = mission_status_texts(
                values[0],
                values[1] as i16,
                values[2] as i16,
                values[3] as i16,
                values[4] as i16,
            );
            let mut actual = vec![calls.len() as i32];
            for (x, y, text) in calls {
                actual.extend([i32::from(x), i32::from(y), 12, 0, text.len() as i32]);
                actual.extend(text.bytes().map(i32::from));
            }
            let expected: Vec<i32> = expected
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            assert_eq!(actual, expected, "{input}");
        }
    }

    #[test]
    fn victory_keeps_the_viewer_from_the_last_mission_frame() {
        let mut scene = FlightScene::mission();
        scene.score = 42;
        scene.missile_ammo = 3;
        scene.state.pos = Vec3 {
            x: 123 * 65536,
            y: 456 * 65536,
            z: 789 * 65536,
        };
        let last_position = scene.state.pos;
        scene.mission.as_mut().unwrap().remaining = 1;
        scene.enemies[0] = Enemy {
            active: 2,
            phase: -1,
            visual_scale: 64,
            ..Enemy::default()
        };
        scene.tick(Input::default());
        assert_eq!(scene.battle_status(), BattleStatus::Victory);
        assert_eq!(scene.state.pos, Vec3::default());
        assert_eq!(scene.display_state.pos, last_position);
        assert!(scene.score > scene.display_score);
        let mut buffer = RenderBuffer::new();
        scene.render_completed_mission_frame(&Viewport::new(640.0, 350.0), &mut buffer);
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == &format!("SCORE: {:6}", scene.display_score))));
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, pos, style: crate::draw::TextStyle::ClassicBitmap { .. }, .. } if text.starts_with("SCORE:") && *pos == Point2D::new(480.0, 15.0))));
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == "MISSILES: 3")));
        assert!(!buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text.starts_with("NETWARS / MISSION"))));
    }

    #[test]
    fn linked_object_retirement_keeps_its_last_explosion_frame() {
        let mut scene = FlightScene::mission();
        scene.linked_objects[0].phase = -1;
        scene.linked_objects[0].visual_scale = 63;
        scene.tick(Input::default());
        assert_eq!(scene.linked_objects[0].active, 0);
        assert_eq!(scene.linked_display[0].active, 1);
        assert_eq!(scene.linked_display[0].phase, -1);
        assert_eq!(scene.linked_display[0].visual_scale, 64);
        scene.tick(Input::default());
        assert_eq!(scene.linked_display[0].active, 0);
    }

    #[test]
    fn missile_kill_keeps_the_already_submitted_enemy_model_for_that_frame() {
        let mut scene = FlightScene::mission();
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 4500 * 65536,
        };
        scene.enemies[0] = fighter_at(pos, Basis::default());
        scene.targets[0] = Target {
            pos,
            active: 2,
            phase: 0,
            hp: 2,
        };
        scene.missiles[0] = Missile {
            pos,
            active: 1,
            phase: 0,
            target: Some(0),
            ..Missile::default()
        };
        scene.tick(Input::default());
        assert_eq!(scene.enemies[0].phase, -1);
        assert_eq!(scene.enemy_display[0].phase, 0);
        assert_eq!(scene.missile_display[0].phase, -1);
        assert_eq!(scene.missile_display[0].visual_scale, 2);
        scene.tick(Input::default());
        assert_eq!(scene.enemy_display[0].phase, -1);
        assert_eq!(scene.enemy_display[0].visual_scale, 2);
    }

    #[test]
    fn mission_retains_expiring_shots_for_the_frame_that_drew_them() {
        let mut scene = FlightScene::mission();
        let shot = Shot {
            pos: Vec3 {
                x: 0,
                y: 0,
                z: 2000 * 65536,
            },
            ..Shot::default()
        };
        scene.bullets[0] = Bullet {
            shot,
            remaining: 1,
            impact_remaining: 0,
        };
        scene.hostile_shots[0] = HostileShot { shot, ttl: 1 };
        scene.tick_with_controls(PilotInput::default());
        assert_eq!(scene.bullets[0].remaining, 0);
        assert_eq!(scene.hostile_shots[0].ttl, 0);
        assert_eq!(scene.player_shot_display[0].unwrap().1, 0);
        assert_eq!(scene.hostile_shot_display[0].unwrap().1, 0);
        scene.tick_with_controls(PilotInput::default());
        assert!(scene.player_shot_display[0].is_none());
        assert!(scene.hostile_shot_display[0].is_none());
        scene.bullets[0] = Bullet {
            shot,
            remaining: 0,
            impact_remaining: 8,
        };
        scene.tick_with_controls(PilotInput::default());
        assert_eq!(scene.player_shot_display[0].unwrap().1, -7);
        for _ in 0..7 {
            scene.tick_with_controls(PilotInput::default());
        }
        assert!(scene.player_shot_display[0].is_none());
    }

    #[test]
    fn mixed_projectile_and_model_queues_match_original_insertion_order() {
        use crate::classic_models::Face;
        let model = ClassicModel {
            vertices: vec![
                [-100, -100, 0],
                [100, -100, 0],
                [100, 100, 0],
                [-100, 100, 0],
                [0, 0, 180],
            ],
            faces: [
                (4, vec![0, 1, 2, 3]),
                (5, vec![2, 1, 0]),
                (6, vec![0, 4, 1]),
                (7, vec![1, 4, 2]),
                (8, vec![2, 4, 3]),
                (9, vec![3, 4, 0]),
                (10, vec![0, 4]),
            ]
            .into_iter()
            .map(|(color, vertices)| Face { color, vertices })
            .collect(),
        };
        let viewport = Viewport::new(640.0, 350.0);
        let fixture = include_str!("../tests/fixtures/dos-synthetic-mixed-queue-v206.txt");
        for row in fixture.lines().filter(|row| !row.starts_with('#')) {
            let (input, expected) = row.split_once('\t').unwrap();
            let w: Vec<i64> = input
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            let observer = Flight::default();
            let mut buffer = RenderBuffer::new();
            let mut faces = Vec::new();
            for i in 0..w[12] as usize {
                let at = 13 + 14 * i;
                let pos = Vec3 {
                    x: w[at + 1],
                    y: w[at + 2],
                    z: w[at + 3],
                };
                if w[at] == 13 {
                    queue_classic_model(
                        &observer,
                        &viewport,
                        (&mut buffer, &mut faces, 0),
                        (pos, Basis::default()),
                        &model,
                        w[at + 13] as i16,
                    );
                } else {
                    assert_eq!(w[at], 14);
                    queue_projectile(&observer, pos, w[at + 13] as i16, &viewport, &mut faces, 0);
                }
            }
            sort_queued_faces(&mut faces);
            let mut actual = vec![faces.len() as i64];
            for face in faces {
                let color = (0..16).find(|&i| ega_color(i) == face.color).unwrap();
                let kind = face
                    .projectile
                    .as_ref()
                    .map_or(face.points.len() as i16, |p| p.kind);
                actual.extend([i64::from(face.depth), i64::from(color), i64::from(kind)]);
                if let Some(p) = face.projectile {
                    actual.extend([
                        (p.center.x - 320.0).round() as i64,
                        (p.center.y - 175.0).round() as i64,
                        i64::from(p.radius),
                        if p.kind == 1 {
                            i64::from(p.inner_radius)
                        } else {
                            0
                        },
                    ]);
                } else {
                    for point in face.points {
                        actual.extend([
                            (point.x - 320.0).round() as i64,
                            (point.y - 175.0).round() as i64,
                        ]);
                    }
                }
            }
            let expected: Vec<i64> = expected
                .split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect();
            assert_eq!(actual, expected, "{input}");
        }
    }

    #[test]
    fn synthetic_model_scenes_match_original_whole_face_queues() {
        use crate::classic_models::Face;
        let model = ClassicModel {
            vertices: vec![
                [-100, -100, 0],
                [100, -100, 0],
                [100, 100, 0],
                [-100, 100, 0],
                [0, 0, 180],
            ],
            faces: [
                (4, vec![0, 1, 2, 3]),
                (5, vec![2, 1, 0]),
                (6, vec![0, 4, 1]),
                (7, vec![1, 4, 2]),
                (8, vec![2, 4, 3]),
                (9, vec![3, 4, 0]),
                (10, vec![0, 4]),
            ]
            .into_iter()
            .map(|(color, vertices)| Face { color, vertices })
            .collect(),
        };
        let vec3 = |w: &[i64], at| Vec3 {
            x: w[at],
            y: w[at + 1],
            z: w[at + 2],
        };
        let axis = |w: &[i64], at| Axis3 {
            x: w[at] as i16,
            y: w[at + 1] as i16,
            z: w[at + 2] as i16,
        };
        let basis = |w: &[i64], at| Basis {
            forward: axis(w, at),
            right: axis(w, at + 3),
            up: axis(w, at + 6),
        };
        for (fixture, wireframe, total) in [
            (
                include_str!("../tests/fixtures/dos-synthetic-face-queue-v206.txt"),
                false,
                128,
            ),
            (
                include_str!("../tests/fixtures/dos-synthetic-wire-queue-v206.txt"),
                true,
                160,
            ),
        ] {
            let mut count = 0;
            for row in fixture.lines().filter(|row| !row.starts_with('#')) {
                let (request, expected) = row.split_once('\t').unwrap();
                let w: Vec<i64> = request
                    .split_whitespace()
                    .map(|n| n.parse().unwrap())
                    .collect();
                let observer = Flight {
                    pos: vec3(&w, 0),
                    basis: basis(&w, 3),
                    ..Flight::default()
                };
                let entries: Vec<_> = (0..w[12] as usize)
                    .map(|i| {
                        let at = 13 + i * 14;
                        assert_eq!(w[at], 13);
                        (
                            vec3(&w, at + 1),
                            basis(&w, at + 4),
                            &model,
                            w[at + 13] as i16,
                        )
                    })
                    .collect();
                let faces = trace_classic_model_queue_mode(&observer, &entries, wireframe);
                let mut actual = vec![faces.len() as i64];
                for face in faces {
                    actual.extend([
                        i64::from(face.depth),
                        i64::from(face.color),
                        face.points.len() as i64,
                    ]);
                    for (x, y) in face.points {
                        actual.extend([i64::from(x), i64::from(y)]);
                    }
                }
                let expected: Vec<i64> = expected
                    .split_whitespace()
                    .map(|n| n.parse().unwrap())
                    .collect();
                assert_eq!(actual, expected, "scene {count}");
                count += 1;
            }
            assert_eq!(count, total);
        }
    }

    #[test]
    fn explosion_uses_full_npc_and_twelve_missile_directions() {
        let observer = Flight::default();
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 1000 * 65536,
        };
        let directions = [Axis3::default(); 38];
        assert_eq!(
            trace_explosion_queue(&observer, pos, 1, &directions).len(),
            38
        );
        assert_eq!(
            trace_explosion_queue(&observer, pos, 1, &directions[..12]).len(),
            12
        );
        assert_eq!(
            trace_explosion_queue(&observer, pos, 53, &directions).len(),
            12
        );
        assert_eq!(
            trace_explosion_queue(&observer, pos, 64, &directions).len(),
            1
        );
        assert!(trace_explosion_queue(&observer, pos, 65, &directions).is_empty());
    }

    #[test]
    fn mission_face_queue_matches_original_depth_order_and_ties() {
        use crate::draw::DrawCommand;
        for row in include_str!("../tests/fixtures/dos-depth-queue-v206.txt")
            .lines()
            .filter(|row| !row.starts_with('#'))
        {
            let (depths, expected) = row.split_once('\t').unwrap();
            let mut faces: Vec<_> = depths
                .split_whitespace()
                .enumerate()
                .map(|(i, depth)| QueuedFace {
                    depth: depth.parse().unwrap(),
                    order: i as u64,
                    points: vec![Point2D::new(i as f32, 0.0), Point2D::new(i as f32, 1.0)],
                    color: Color::WHITE,
                    projectile: None,
                })
                .collect();
            let mut buffer = RenderBuffer::new();
            draw_queued_faces(&mut buffer, &mut faces, &Viewport::new(640.0, 350.0));
            let actual: Vec<_> = buffer
                .commands
                .chunks_exact(2)
                .map(|commands| match &commands[0] {
                    DrawCommand::Polygon { points, .. } => points[0].x as usize,
                    _ => panic!("expected line pixels"),
                })
                .collect();
            assert_eq!(buffer.commands.len(), faces.len() * 2);
            let expected: Vec<usize> = expected
                .split_whitespace()
                .map(|value| value.parse().unwrap())
                .collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn queued_model_face_uses_dos_scanlines_at_scaled_viewport() {
        use crate::draw::DrawCommand;
        let vp = Viewport::new(1280.0, 700.0);
        let mut faces = vec![QueuedFace {
            depth: 1,
            order: 0,
            points: vec![
                Point2D::new(640.0, 350.0),
                Point2D::new(648.0, 350.0),
                Point2D::new(640.0, 358.0),
            ],
            color: Color::WHITE,
            projectile: None,
        }];
        let mut buffer = RenderBuffer::new();
        draw_queued_faces(&mut buffer, &mut faces, &vp);
        assert_eq!(buffer.commands.len(), 5);
        for (row, command) in buffer.commands.iter().enumerate() {
            let DrawCommand::Polygon { points, color } = command else {
                panic!("expected a scanline rectangle");
            };
            assert_eq!(*color, Color::WHITE);
            let y = 350.0 + 2.0 * row as f32;
            let right = 650.0 - 2.0 * row as f32;
            assert_eq!(
                points,
                &vec![
                    Point2D::new(640.0, y),
                    Point2D::new(right, y),
                    Point2D::new(right, y + 2.0),
                    Point2D::new(640.0, y + 2.0),
                ]
            );
        }
    }

    #[test]
    fn mission_faces_cull_backfaces_and_draw_farther_models_first() {
        use crate::classic_models::Face;
        use crate::draw::DrawCommand;
        let model = ClassicModel {
            vertices: vec![[0, 0, 0], [100, 0, 0], [0, 100, 0]],
            faces: vec![
                Face {
                    color: 12,
                    vertices: vec![0, 1, 2],
                },
                Face {
                    color: 14,
                    vertices: vec![0, 2, 1],
                },
                Face {
                    color: 10,
                    vertices: vec![0, 1],
                },
            ],
        };
        let observer = Flight::default();
        let viewport = Viewport::new(640.0, 350.0);
        let mut faces = Vec::new();
        let mut buffer = RenderBuffer::new();
        for distance in [1000, 2000] {
            queue_classic_model(
                &observer,
                &viewport,
                (&mut buffer, &mut faces, 0),
                (
                    Vec3 {
                        x: 0,
                        y: 0,
                        z: distance * 65536,
                    },
                    Basis::default(),
                ),
                &model,
                0,
            );
        }
        assert_eq!(faces.len(), 4);
        draw_queued_faces(&mut buffer, &mut faces, &viewport);
        let mut colors: Vec<_> = buffer
            .commands
            .iter()
            .map(|command| match command {
                DrawCommand::Polygon { color, .. } => *color,
                _ => panic!("expected filled face or line pixels"),
            })
            .collect();
        colors.dedup();
        assert_eq!(
            colors,
            [ega_color(12), ega_color(10), ega_color(12), ega_color(10)]
        );
        assert!(faces[0].depth > faces[2].depth);
    }

    #[test]
    fn mission_discards_faces_with_a_clipped_vertex_and_marks_distant_models() {
        use crate::classic_models::Face;
        let model = ClassicModel {
            vertices: vec![[0, 0, -100], [10, 0, 0], [0, 10, 0]],
            faces: vec![Face {
                color: 12,
                vertices: vec![0, 1, 2],
            }],
        };
        let observer = Flight::default();
        let viewport = Viewport::new(640.0, 350.0);
        let mut buffer = RenderBuffer::new();
        let mut faces = Vec::new();
        queue_classic_model(
            &observer,
            &viewport,
            (&mut buffer, &mut faces, 0),
            (
                Vec3 {
                    x: 0,
                    y: 0,
                    z: 100 * 65536,
                },
                Basis::default(),
            ),
            &model,
            0,
        );
        assert!(faces.is_empty());
        assert!(buffer.commands.is_empty());
        queue_classic_model(
            &observer,
            &viewport,
            (&mut buffer, &mut faces, 0),
            (
                Vec3 {
                    x: 0,
                    y: 0,
                    z: 1_000_000 * 65536,
                },
                Basis::default(),
            ),
            &model,
            0,
        );
        assert!(faces.is_empty());
        assert_eq!(buffer.commands.len(), 5);
        for (command, (x, y)) in buffer.commands.iter().zip([
            (320.0, 174.0),
            (319.0, 175.0),
            (320.0, 175.0),
            (321.0, 175.0),
            (320.0, 176.0),
        ]) {
            assert!(
                matches!(command, crate::draw::DrawCommand::Polygon { points, color }
                if *color == Color::WHITE && points[0] == Point2D::new(x, y))
            );
        }
    }

    #[test]
    fn mission_reticle_matches_original_hud_line_calls() {
        let records: Vec<Vec<i16>> = include_str!("../tests/fixtures/dos-reticle-v206.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                line.split_whitespace()
                    .map(|v| v.parse().unwrap())
                    .collect()
            })
            .collect();
        for locked in [false, true] {
            let expected: Vec<_> = records
                .iter()
                .filter(|row| row[0] == i16::from(locked))
                .map(|row| [row[1], row[2], row[3], row[4], row[5]])
                .collect();
            assert_eq!(mission_reticle_lines(locked), expected);
        }
    }

    #[test]
    fn mission_reticle_draws_original_ega_pixels() {
        use crate::draw::DrawCommand;
        use std::collections::BTreeSet;
        for locked in [false, true] {
            let mut expected = BTreeSet::new();
            for line in include_str!("../tests/fixtures/dos-reticle-pixels-v206.txt")
                .lines()
                .filter(|line| !line.starts_with('#'))
            {
                let row: Vec<i16> = line
                    .split_whitespace()
                    .map(|n| n.parse().unwrap())
                    .collect();
                if row[0] != i16::from(locked) {
                    continue;
                }
                assert_eq!(row.len(), 3 + row[2] as usize * 2);
                expected.extend(row[3..].chunks_exact(2).map(|p| (p[0], p[1], row[1])));
            }
            let mut buffer = RenderBuffer::new();
            draw_mission_reticle(&Viewport::new(640.0, 350.0), &mut buffer, locked);
            let mut actual = BTreeSet::new();
            for command in buffer.commands {
                let DrawCommand::Polygon { points, color } = command else {
                    panic!("expected reticle scanline");
                };
                let color = if color == ega_color(10) {
                    10
                } else {
                    assert_eq!(color, ega_color(12));
                    12
                };
                let left = points[0].x as i16 - 320;
                let right = points[1].x as i16 - 320;
                let y = points[0].y as i16 - 175;
                actual.extend((left..right).map(|x| (x, y, color)));
            }
            assert_eq!(actual, expected, "locked={locked}");
        }
    }

    #[test]
    fn classic_faces_draw_their_actual_edges_and_colors() {
        use crate::classic_models::Face;
        use crate::draw::DrawCommand;
        let model = ClassicModel {
            vertices: vec![[0, 0, 0], [10, 0, 0], [0, 10, 0]],
            faces: vec![
                Face {
                    color: 12,
                    vertices: vec![0, 1, 2],
                },
                Face {
                    color: 10,
                    vertices: vec![0, 1],
                },
            ],
        };
        let camera = Camera::new(
            Point3D::new(0.0, 0.0, 0.0),
            Point3D::new(1.0, 0.0, 0.0),
            Point3D::new(0.0, 0.0, 1.0),
            1.0,
            1.0,
            2000.0,
        );
        let mut buffer = RenderBuffer::new();
        draw_classic_model(
            &camera,
            &Viewport::new(640.0, 480.0),
            &mut buffer,
            Point3D::new(1000.0, 0.0, 0.0),
            Basis::default(),
            &model,
            1.0,
        );
        assert_eq!(buffer.line_count(), 4);
        assert!(
            matches!(&buffer.commands[0], DrawCommand::Line(line) if line.color == ega_color(12))
        );
        assert!(
            matches!(&buffer.commands[3], DrawCommand::Line(line) if line.color == ega_color(10))
        );
    }

    #[test]
    fn mission_radar_does_not_invent_landmarks() {
        use crate::draw::DrawCommand;
        let mut scene = FlightScene::mission();
        scene.linked_objects = [Enemy::default(); 6];
        let mut buffer = RenderBuffer::new();
        scene.mission_radar(&Viewport::new(1024.0, 768.0), &mut buffer);
        assert!(!buffer.commands.iter().any(|c| matches!(c,
            DrawCommand::Circle { color, .. } if *color == Color::CYAN)));
    }

    #[test]
    fn mission_radar_has_original_grid_contacts_and_zoom_bounds() {
        let mut scene = FlightScene::mission();
        scene.enemies[0] = Enemy {
            active: 2,
            phase: 0,
            pos: Vec3 {
                x: 1000 * 65536,
                y: 2000 * 65536,
                z: 3000 * 65536,
            },
            ..Enemy::default()
        };
        scene.hostile_missiles[0] = Missile {
            active: 1,
            phase: 0,
            pos: Vec3 {
                x: 0,
                y: 0,
                z: 2500 * 65536,
            },
            ..Missile::default()
        };
        let events = scene.trace_mission_radar();
        assert_eq!(events[0], [0, 152, 142, 312, 142, 4]);
        assert_eq!(events[9], [0, 175, 95, 289, 95, 4]);
        assert!(events.iter().any(|event| event[0] == 1 && event[5] == 10));
        assert!(events.iter().any(|event| event[0] == 1 && event[5] == 14));
        for _ in 0..20 {
            scene.zoom_radar(true);
        }
        assert_eq!(scene.radar_level, 2);
        for _ in 0..20 {
            scene.zoom_radar(false);
        }
        assert_eq!(scene.radar_level, -6);
        scene.restart();
        assert_eq!(scene.radar_level, -6);
    }

    #[test]
    fn mission_radar_draws_colored_five_pixel_contact_marker() {
        use crate::draw::DrawCommand;
        let mut scene = FlightScene::mission();
        scene.linked_objects = [Enemy::default(); 6];
        scene.enemies[0] = Enemy {
            active: 2,
            phase: 0,
            pos: Vec3 {
                x: 1000 * 65536,
                y: 2000 * 65536,
                z: 3000 * 65536,
            },
            ..Enemy::default()
        };
        let event = scene
            .trace_mission_radar()
            .into_iter()
            .find(|event| event[0] == 1 && event[5] == 10)
            .expect("visible enemy marker");
        let mut buffer = RenderBuffer::new();
        scene.mission_radar(&Viewport::new(640.0, 350.0), &mut buffer);
        let pixels = distant_marker_pixels(event[1], event[2]);
        assert_eq!(pixels.len(), 5);
        for (x, y) in pixels {
            assert!(
                buffer.commands.iter().any(|command| matches!(command,
                    DrawCommand::Polygon { points, color } if *color == ega_color(10)
                        && points[0] == Point2D::new(f32::from(x) + 320.0, f32::from(y) + 175.0)
                        && points[2] == Point2D::new(f32::from(x) + 321.0, f32::from(y) + 176.0)
                )),
                "missing marker pixel ({x}, {y})"
            );
        }
        let mut clipped = RenderBuffer::new();
        draw_classic_marker(
            319,
            174,
            ega_color(10),
            &Viewport::new(640.0, 350.0),
            &mut clipped,
        );
        assert!(clipped.commands.is_empty());
    }

    #[test]
    fn original_right_up_forward_coordinates_use_the_entity_basis_and_model_scale() {
        assert_eq!(
            classic_vertex([10, 20, 30], Basis::default(), 2.0),
            Point3D::new(60.0, -20.0, 40.0)
        );
        let rotated = Basis {
            forward: Axis3 {
                x: 16384,
                y: 0,
                z: 0,
            },
            right: Axis3 {
                x: 0,
                y: 0,
                z: -16384,
            },
            up: Axis3 {
                x: 0,
                y: 16384,
                z: 0,
            },
        };
        assert_eq!(
            classic_vertex([10, 20, 30], rotated, 1.0),
            Point3D::new(-10.0, -30.0, 20.0)
        );
    }
}
