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

/// Render and UI state supplied by the modern 60 Hz mission engine.
pub struct MissionPresentation {
    pub state: Flight,
    pub display_state: Flight,
    pub targets: [Target; 8],
    pub enemies: [Enemy; 8],
    pub linked: [Enemy; 6],
    pub missiles: [Missile; MISSILE_CAPACITY],
    pub hostile_missiles: [Missile; MISSILE_CAPACITY],
    pub player_shots: [Option<(Vec3, i16)>; LOCAL_PROJECTILES],
    pub hostile_shots: [Option<(Vec3, i16)>; HOSTILE_CAPACITY],
    pub pickup: Enemy,
    pub mission: MissionSetup,
    pub stage: i16,
    pub score: i32,
    pub stage_bonus: i32,
    pub shields: i16,
    pub ammo: i16,
    pub boost: i16,
    pub gun_power: i16,
    pub linked_remaining: i16,
    pub collision: CollisionState,
    pub ticks: u64,
    pub death_countdown: Option<i16>,
    pub death_ready: bool,
    pub game_over: bool,
    pub new_high_score: bool,
    pub notice: Option<&'static str>,
    pub damage_flash: bool,
    pub explosion_ages: ExplosionAges,
}

/// Q16 ages used for smooth display while the original integer state remains intact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExplosionAges {
    pub enemies: [u32; 8],
    pub linked: [u32; 6],
    pub missiles: [u32; MISSILE_CAPACITY],
    pub hostile_missiles: [u32; MISSILE_CAPACITY],
    pub pickup: u32,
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
    notice: Option<&'static str>,
    pub shields: i16,
    pub collision: CollisionState,
    pub missile_ammo: i16,
    pub missile_status: MissileStatus,
    pub ticks: u64,
    pub radar_range: f32,
    pub radar_level: i16,
    accumulator: f64,
    mode: EncounterMode,
    presentation: PresentationState,
    render: RenderSettings,
}

mod state;
use state::{PresentationState, RenderSettings};
mod visual;
pub use visual::{ViewRays, VisualFrame};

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
            notice: None,
            shields: INITIAL_SHIELDS,
            collision: CollisionState::default(),
            missile_ammo: INITIAL_MISSILE_AMMO,
            missile_status: MissileStatus::Ready,
            ticks: 0,
            radar_range: 6000.0,
            radar_level: -1,
            accumulator: 0.0,
            mode,
            presentation: PresentationState::default(),
            render: RenderSettings::default(),
        }
    }

    pub fn mode(&self) -> EncounterMode {
        self.mode
    }

    /// Update the visual state for the modern standalone practice simulation.
    /// The caller owns simulation and timing; this does not run a DOS tick.
    pub fn present_practice_snapshot(
        &mut self,
        state: Flight,
        targets: [Target; 8],
        shots: [Option<(Vec3, i16)>; LOCAL_PROJECTILES],
        missiles: [Missile; MISSILE_CAPACITY],
        ammo: i16,
        ticks: u64,
    ) {
        assert_eq!(self.mode, EncounterMode::Practice);
        self.state = state;
        self.presentation.display_state = state;
        self.targets = targets;
        for (index, target) in self.targets.iter().enumerate() {
            self.presentation.target_locks[index] =
                target.active > 0 && target.phase != -1 && target_contact(&state, target.pos).lock;
        }
        self.presentation.launch_enabled =
            self.presentation.target_locks.iter().any(|locked| *locked);
        self.presentation.player_shot_display = shots;
        self.missiles = missiles;
        self.presentation.missile_display = missiles;
        self.missile_ammo = ammo;
        self.ticks = ticks;
    }

    /// Synchronize rendering and postgame state without advancing DOS logic.
    pub fn present_mission_snapshot(&mut self, view: MissionPresentation) {
        assert_eq!(self.mode, EncounterMode::Mission);
        if view.game_over && view.new_high_score && !self.game_over {
            let slot = self
                .high_scores
                .iter()
                .skip(1)
                .position(|&old| view.score < old)
                .unwrap_or(9);
            if slot > 0 {
                self.high_score_names.copy_within(1..slot + 1, 0);
            }
            self.high_score_names[slot] = [0; 4];
            self.high_score_slot = Some(slot);
            self.high_scores = insert_high_score(self.high_scores, view.score).scores;
        }
        self.state = view.state;
        self.presentation.display_state = view.display_state;
        self.presentation.display_velocity =
            hud_velocity(view.display_state.basis, view.display_state.vel);
        self.targets = view.targets;
        self.enemies = view.enemies;
        self.presentation.enemy_display = view.enemies;
        self.linked_objects = view.linked;
        self.presentation.linked_display = view.linked;
        self.missiles = view.missiles;
        self.presentation.missile_display = view.missiles;
        self.hostile_missiles = view.hostile_missiles;
        self.presentation.hostile_missile_display = view.hostile_missiles;
        self.presentation.player_shot_display = view.player_shots;
        self.presentation.hostile_shot_display = view.hostile_shots;
        self.pickup = view.pickup;
        self.presentation.pickup_display = view.pickup;
        self.mission = Some(view.mission);
        self.stage = view.stage;
        self.score = view.score;
        self.presentation.display_score = view.score;
        self.stage_bonus = view.stage_bonus;
        self.intermission_awarded = view.mission.remaining == 0 && view.shields > 0;
        self.shields = view.shields;
        self.presentation.display_shields = view.shields;
        self.missile_ammo = view.ammo;
        self.presentation.display_missile_ammo = view.ammo;
        self.boost = view.boost;
        self.presentation.display_boost = view.boost;
        self.gun_power = view.gun_power;
        self.presentation.display_gun_power = view.gun_power;
        self.linked_remaining = view.linked_remaining;
        self.collision = view.collision;
        self.ticks = view.ticks;
        self.death_countdown = view.death_countdown;
        self.death_ready = view.death_ready;
        self.game_over = view.game_over;
        self.new_high_score = view.new_high_score;
        self.notice = view.notice;
        self.presentation.display_notice = if view.shields > 0 && view.collision.effect_ticks > 0 {
            view.notice
        } else {
            None
        };
        self.presentation.damage_flash = u8::from(view.damage_flash);
        self.presentation.explosion_ages = Some(view.explosion_ages);
        self.presentation.display_death = view.shields <= 0;
        self.presentation.display_restart_prompt = view.death_ready;
        for (i, enemy) in self.enemies.iter().enumerate() {
            self.presentation.target_locks[i] = enemy.active > 0
                && enemy.phase != -1
                && fighter_contact_model(&view.state, enemy, 1).lock;
        }
        self.presentation.launch_enabled =
            self.presentation.target_locks.iter().any(|locked| *locked);
    }

    pub fn set_wireframe(&mut self, wireframe: bool) {
        self.render.wireframe = wireframe;
    }

    /// Draw model faces as GPU geometry rather than DOS pixel spans.
    /// Move the mission instruments apart for a view wider than the DOS screen.
    pub fn set_instrument_spread(&mut self, logical_pixels: f32) {
        self.render.instrument_spread = logical_pixels;
    }

    pub fn set_smooth_geometry(&mut self, enabled: bool) {
        self.render.smooth_geometry = enabled;
    }

    /// Leave the practice status lines to the host and draw small labels.
    pub fn set_compact_text(&mut self, enabled: bool) {
        self.render.compact_text = enabled;
    }

    pub(super) fn label_size(&self) -> f32 {
        if self.render.compact_text {
            7.0
        } else {
            14.0
        }
    }

    pub fn wireframe(&self) -> bool {
        self.render.wireframe
    }

    /// Select cursor steering at a DOS logical screen coordinate, or keyboard steering.
    pub fn set_mouse_aim(&mut self, position: Option<(i16, i16)>) {
        self.presentation.mouse_aim = position.map(|(x, y)| (x.clamp(0, 639), y.clamp(0, 350)));
    }

    /// Advance one original stage-intro orientation frame without advancing play.
    pub fn stage_intro_frame(&mut self) {
        if self.mode == EncounterMode::Mission {
            self.state = step_stage_intro(&self.state);
            self.presentation.intro_basis = step_interstage_model(self.presentation.intro_basis);
        }
    }

    pub fn intro_bases(&self) -> (Basis, Basis) {
        (self.presentation.intro_basis, self.state.basis)
    }

    pub fn set_intro_bases(&mut self, model: Basis, observer: Basis) {
        self.presentation.intro_basis = model;
        self.state.basis = observer;
    }

    pub fn interstage_basis(&self) -> Basis {
        self.presentation.interstage_basis
    }

    pub fn set_interstage_basis(&mut self, basis: Basis) {
        self.presentation.interstage_basis = basis;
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
        let mouse_aim = self.presentation.mouse_aim;
        let wireframe = self.render.wireframe;
        let smooth_geometry = self.render.smooth_geometry;
        let compact_text = self.render.compact_text;
        *self = Self::new(self.mode);
        self.radar_range = zoom;
        self.radar_level = radar_level;
        self.high_scores = scores;
        self.high_score_names = names;
        self.presentation.mouse_aim = mouse_aim;
        self.render.wireframe = wireframe;
        self.render.smooth_geometry = smooth_geometry;
        self.render.compact_text = compact_text;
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
        self.presentation.interstage_basis = Basis::default();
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
        self.presentation.player_shot_display = [None; LOCAL_PROJECTILES];
        self.presentation.hostile_shot_display = [None; HOSTILE_CAPACITY];
        // Original stage setup 1d11 clears the shared notice timer.
        self.collision = reset_stage_notice(self.collision);
        self.notice = None;
        self.presentation.display_notice = None;
        self.presentation.display_death = false;
        self.presentation.display_restart_prompt = false;
        self.state.throttle = 0;
        self.ticks = 0;
        self.accumulator = 0.0;
        self.presentation.target_locks = [false; 8];
        self.presentation.launch_enabled = false;
        self.stage_bonus = 0;
        self.intermission_awarded = false;
        self.presentation.intro_basis = Basis::default();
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
        self.presentation.speaker_events.clear();
        self.presentation.damage_flash = self.presentation.damage_flash.saturating_sub(1);
        self.collision = begin_collision_tick(self.collision);
        let before = self.state;
        let result = if self.mode == EncounterMode::Mission
            && self.shields <= 0
            && self.presentation.mouse_aim.is_some()
        {
            let (x, y) = self.presentation.mouse_aim.expect("mouse aim checked");
            step_mouse_dead_pilot(&before, self.collision, input.flight, x, y)
        } else if self.mode == EncounterMode::Mission && self.shields <= 0 {
            step_dead_pilot(&before, self.collision, input.flight)
        } else if self.mode == EncounterMode::Mission && self.presentation.mouse_aim.is_some() {
            let (x, y) = self.presentation.mouse_aim.expect("mouse aim checked");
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
            self.presentation.display_velocity = hud_velocity(result.state.basis, before.vel);
        }
        self.collision = result.collision;
        if input.missile && self.shields > 0 {
            let target =
                self.presentation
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
                self.presentation.launch_enabled,
                slot.is_some(),
                target.map(|i| i as u8),
            );
            self.missile_ammo = outcome.ammo;
            if self.mode == EncounterMode::Mission
                && (!self.presentation.launch_enabled || outcome.missile.is_some())
            {
                self.collision = short_notice(self.collision);
                self.notice = Some(if self.presentation.launch_enabled {
                    "Missile Launched"
                } else {
                    "No Target"
                });
            }
            self.missile_status = if let (Some(i), Some(missile)) = (slot, outcome.missile) {
                self.missiles[i] = missile;
                MissileStatus::Launched
            } else if !self.presentation.launch_enabled {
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
                        self.presentation.speaker_events.push(SpeakerCue::Shot);
                    }
                }
            }
        }
        for (i, bullet) in self.bullets.iter_mut().enumerate() {
            self.presentation.player_shot_display[i] = None;
            if bullet.impact_remaining > 0 {
                bullet.impact_remaining -= 1;
                if bullet.impact_remaining > 0 {
                    self.presentation.player_shot_display[i] =
                        Some((bullet.shot.pos, -i16::from(bullet.impact_remaining)));
                }
            } else if bullet.remaining > 0 {
                bullet.remaining -= 1;
                bullet.shot.pos = integrate_position(bullet.shot.pos, bullet.shot.vel);
                self.presentation.player_shot_display[i] =
                    Some((bullet.shot.pos, i16::from(bullet.remaining)));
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
                            self.presentation.speaker_events.push(SpeakerCue::Explosion);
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
                        self.presentation.speaker_events.push(SpeakerCue::Explosion);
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
                                self.presentation.speaker_events.push(SpeakerCue::Alert);
                            }
                            if old.active == 4 && old.phase == 3 && body.phase == 4 {
                                self.presentation.speaker_events.push(SpeakerCue::Explosion);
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
                                        self.presentation.speaker_events.push(SpeakerCue::Alert);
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
                self.presentation.enemy_display[i] = body;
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
                        self.presentation.speaker_events.push(SpeakerCue::Damage);
                        self.notice = Some("COLLISION");
                    }
                    self.presentation.damage_flash = 6;
                }
                self.presentation.target_locks[i] =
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
                self.presentation.target_locks[i] = target.active > 0
                    && target.phase != -1
                    && target_contact(&self.state, target.pos).lock;
            }
        }
        self.presentation.launch_enabled = self.presentation.target_locks.iter().any(|v| *v);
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
            self.presentation.hostile_missile_display[i] = display;
            *missile = out.state;
            self.shields = out.shields;
            if out.hit {
                if self.mode == EncounterMode::Mission {
                    self.presentation.speaker_events.push(SpeakerCue::Damage);
                }
                self.presentation.damage_flash = 6;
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
            self.presentation.missile_display[slot] = display;
            *missile = outcome.state;
            if let Some(i) = index {
                if outcome.hit {
                    if self.mode == EncounterMode::Mission && self.shields != 0 {
                        self.presentation.speaker_events.push(SpeakerCue::Explosion);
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
                self.presentation.linked_display[i] = *object;
                if previous.active > 0 && previous.phase == -1 && object.active == 0 {
                    // 786e queues age 64, then retires the linked object.
                    self.presentation.linked_display[i].active = previous.active;
                }
            }
        }
        for (i, bullet) in self.hostile_shots.iter_mut().enumerate() {
            let before_ttl = bullet.ttl;
            let outcome = step_hostile(bullet, self.state.pos, self.shields);
            self.presentation.hostile_shot_display[i] = if before_ttl > 0 {
                Some((outcome.state.shot.pos, before_ttl - 1))
            } else {
                None
            };
            *bullet = outcome.state;
            self.shields = outcome.shields;
            if outcome.hit {
                if self.mode == EncounterMode::Mission {
                    self.presentation.speaker_events.push(SpeakerCue::Damage);
                }
                self.presentation.damage_flash = 6;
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
            self.presentation.pickup_display = out.state;
            if previous.active > 0 && out.state.active == 0 {
                self.presentation.pickup_display.active = previous.active;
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
                    self.presentation.speaker_events.push(SpeakerCue::Pickup);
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
            self.presentation.display_notice =
                if self.shields > 0 && self.collision.effect_ticks > 0 {
                    self.notice
                } else {
                    None
                };
        }
        if self.mode != EncounterMode::Mission || self.shields > 0 {
            self.collision = end_collision_tick(self.collision);
        }
        let hud_shields = self.shields;
        self.presentation.display_death = self.mode == EncounterMode::Mission && self.shields <= 0;
        self.presentation.display_restart_prompt = false;
        if self.presentation.display_death {
            let death = resolve_death(
                self.death_countdown.unwrap_or(64),
                self.score,
                self.high_scores[0],
                self.death_ack_pending,
            );
            self.death_ack_pending = false;
            self.death_countdown = Some(death.countdown);
            self.death_ready = death.action != DeathAction::Countdown;
            self.presentation.display_restart_prompt = matches!(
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
        self.presentation.display_state = self.state;
        self.presentation.display_shields = hud_shields;
        self.presentation.display_boost = self.boost;
        self.presentation.display_gun_power = self.gun_power;
        self.presentation.display_score = self.score;
        self.presentation.display_missile_ammo = self.missile_ammo;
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
        std::mem::take(&mut self.presentation.speaker_events)
    }

    /// Take only the final selector event while retaining the event allocation.
    pub fn take_last_speaker_event(&mut self) -> Option<SpeakerCue> {
        let cue = self.presentation.speaker_events.last().copied();
        self.presentation.speaker_events.clear();
        cue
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
            self.presentation.interstage_basis =
                step_interstage_model(self.presentation.interstage_basis);
        }
    }
}

mod presentation;
mod presentation_backdrop;
mod presentation_entities;
mod presentation_hud;
mod presentation_projectiles;
mod presentation_screens;
mod presentation_world;
use presentation_world::WorldRender;

mod geometry;
mod geometry_hud;
mod geometry_instruments;
mod geometry_models;
mod geometry_primitives;
mod geometry_text;
use geometry::*;
pub use geometry::{landmarks, radar_contact, relative_point, units};
use geometry_hud::*;
pub use geometry_hud::{
    mission_instrument_glyph_lines, mission_instrument_lines, mission_reticle_lines,
};
use geometry_instruments::*;
use geometry_models::*;
pub use geometry_models::{
    trace_classic_model_queue, trace_classic_model_queue_mode, trace_explosion_queue,
    ClassicQueueFace, MAX_VERTICES as MAX_MODEL_VERTICES,
};
use geometry_primitives::*;
pub use geometry_primitives::{
    classic_projectile_spans, classic_star_pixels, distant_marker_pixels, draw_classic_marker,
    draw_classic_spans, draw_classic_star, draw_distant_marker,
};
use geometry_text::*;
pub use geometry_text::{
    classic_vector_glyph_lines, classic_vector_text_lines, interstage_texts, mission_status_texts,
    postgame_text_calls, stage_intro_texts, ClassicTextCall,
};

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
        scene.presentation.damage_flash = 6;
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
        assert_eq!(scene.presentation.mouse_aim, Some((639, 0)));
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
        assert_eq!(scene.presentation.mouse_aim, None);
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
                MissionInstrumentState {
                    throttle: w[0],
                    shields: w[1] as i16,
                    velocity: Axis3 {
                        x: w[2] as i16,
                        y: w[3] as i16,
                        z: w[4] as i16,
                    },
                    gun: w[5] as i16,
                    boost: w[6] as i16,
                    wireframe: false,
                    smooth: false,
                },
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
        scene.render.classic_models = None;
        let before = scene.state;
        scene.stage_intro_frame();
        assert_eq!(scene.state, step_stage_intro(&before));
        assert_eq!(
            scene.presentation.intro_basis,
            step_interstage_model(Basis::default())
        );
        assert_eq!(scene.ticks, 0);
        let queues = scene.trace_stage_intro_queues();
        assert_eq!(queues.len(), 4);
        assert!(queues.iter().all(|queue| !queue.is_empty()));
        // The rows are 64 lines apart and each shows a different ship.
        for (row, queue) in queues.iter().enumerate() {
            let middle = row as i16 * 64 - 96;
            assert!(queue
                .iter()
                .flat_map(|face| &face.points)
                .all(|point| (point.1 - middle).abs() < 32));
        }
        for pair in queues.windows(2) {
            let colors = |queue: &[ClassicQueueFace]| {
                let mut colors: Vec<_> = queue.iter().map(|face| face.color).collect();
                colors.sort_unstable();
                colors
            };
            assert_ne!(colors(&pair[0]), colors(&pair[1]));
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
        scene.render.classic_models = None;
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
        assert_ne!(scene.presentation.interstage_basis, Basis::default());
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
        assert_eq!(scene.presentation.display_shields, 0);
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
        assert_eq!(scene.presentation.display_state.pos, last_position);
        assert!(scene.score > scene.presentation.display_score);
        let mut buffer = RenderBuffer::new();
        scene.render_completed_mission_frame(&Viewport::new(640.0, 350.0), &mut buffer);
        assert!(buffer.commands.iter().any(|cmd| matches!(cmd, crate::draw::DrawCommand::Text { text, .. } if text == &format!("SCORE: {:6}", scene.presentation.display_score))));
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
        assert_eq!(scene.presentation.linked_display[0].active, 1);
        assert_eq!(scene.presentation.linked_display[0].phase, -1);
        assert_eq!(scene.presentation.linked_display[0].visual_scale, 64);
        scene.tick(Input::default());
        assert_eq!(scene.presentation.linked_display[0].active, 0);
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
        assert_eq!(scene.presentation.enemy_display[0].phase, 0);
        assert_eq!(scene.presentation.missile_display[0].phase, -1);
        assert_eq!(scene.presentation.missile_display[0].visual_scale, 2);
        scene.tick(Input::default());
        assert_eq!(scene.presentation.enemy_display[0].phase, -1);
        assert_eq!(scene.presentation.enemy_display[0].visual_scale, 2);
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
        assert_eq!(scene.presentation.player_shot_display[0].unwrap().1, 0);
        assert_eq!(scene.presentation.hostile_shot_display[0].unwrap().1, 0);
        scene.tick_with_controls(PilotInput::default());
        assert!(scene.presentation.player_shot_display[0].is_none());
        assert!(scene.presentation.hostile_shot_display[0].is_none());
        scene.bullets[0] = Bullet {
            shot,
            remaining: 0,
            impact_remaining: 8,
        };
        scene.tick_with_controls(PilotInput::default());
        assert_eq!(scene.presentation.player_shot_display[0].unwrap().1, -7);
        for _ in 0..7 {
            scene.tick_with_controls(PilotInput::default());
        }
        assert!(scene.presentation.player_shot_display[0].is_none());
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
                    points: vec![Point2D::new(i as f32, 0.0), Point2D::new(i as f32, 1.0)].into(),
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
            ]
            .into(),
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
