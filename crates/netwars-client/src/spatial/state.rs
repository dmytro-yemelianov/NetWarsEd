//! State owned by presentation and rendering rather than mission simulation.
use super::*;

pub(super) struct PresentationState {
    pub(super) player_shot_display: [Option<(Vec3, i16)>; LOCAL_PROJECTILES],
    pub(super) hostile_shot_display: [Option<(Vec3, i16)>; HOSTILE_CAPACITY],
    pub(super) enemy_display: [Enemy; 8],
    pub(super) linked_display: [Enemy; 6],
    pub(super) missile_display: [Missile; MISSILE_CAPACITY],
    pub(super) hostile_missile_display: [Missile; MISSILE_CAPACITY],
    pub(super) pickup_display: Enemy,
    pub(super) display_state: Flight,
    pub(super) display_velocity: Axis3,
    pub(super) display_shields: i16,
    pub(super) display_boost: i16,
    pub(super) display_gun_power: i16,
    pub(super) display_score: i32,
    pub(super) display_missile_ammo: i16,
    pub(super) display_notice: Option<&'static str>,
    pub(super) display_death: bool,
    pub(super) display_restart_prompt: bool,
    pub(super) speaker_events: Vec<SpeakerCue>,
    pub(super) interstage_basis: Basis,
    pub(super) intro_basis: Basis,
    pub(super) target_locks: [bool; 8],
    pub(super) launch_enabled: bool,
    pub(super) mouse_aim: Option<(i16, i16)>,
    pub(super) damage_flash: u8,
    pub(super) explosion_ages: Option<ExplosionAges>,
}

impl Default for PresentationState {
    fn default() -> Self {
        Self {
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
            display_notice: None,
            display_death: false,
            display_restart_prompt: false,
            speaker_events: Vec::new(),
            interstage_basis: Basis::default(),
            intro_basis: Basis::default(),
            target_locks: [false; 8],
            launch_enabled: false,
            mouse_aim: None,
            damage_flash: 0,
            explosion_ages: None,
        }
    }
}

pub(super) struct RenderSettings {
    pub(super) mesh: WireframeMesh,
    pub(super) classic_models: Option<std::sync::Arc<ClassicModels>>,
    pub(super) wireframe: bool,
    pub(super) smooth_geometry: bool,
    pub(super) compact_text: bool,
    /// Distance to move the mission instruments out to the sides.
    pub(super) instrument_spread: f32,
}

impl RenderSettings {
    /// The user's original model, or this project's stand-in.
    pub(super) fn model(&self, kind: ModelKind) -> &ClassicModel {
        match &self.classic_models {
            Some(models) => models.model(kind),
            None => crate::stand_in_models::model(kind),
        }
    }

    pub(super) fn explosion_directions(&self) -> &[Axis3; 38] {
        match &self.classic_models {
            Some(models) => models.explosion_directions(),
            None => crate::stand_in_models::explosion_directions(),
        }
    }
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            mesh: interceptor(),
            classic_models: local_models(),
            wireframe: false,
            smooth_geometry: false,
            compact_text: false,
            instrument_spread: 0.0,
        }
    }
}
