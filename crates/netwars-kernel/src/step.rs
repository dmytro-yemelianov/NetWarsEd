//! The authoritative step function.
//!
//! Validation runs to completion before any mutation, so a rejected input
//! leaves the state byte-identical. No branch in this module can panic.

use crate::bam::{bam_add, bam_cos, bam_sin, Bam};
use crate::fx::{fx_add, fx_mul, Fx};
use crate::store::alloc_projectile;
use crate::types::*;

pub const MAX_TURN: i16 = 2048;
pub const MAX_THRUST: i16 = 1024;

/// Projectile muzzle speed in Q16.16 units per tick.
pub const PROJECTILE_SPEED: Fx = 8 * 65536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepError {
    TurnOutOfRange,
    ThrustOutOfRange,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FireReject {
    Cooldown,
    OwnerDead,
    NoCapacity,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    ProjectileSpawned { owner: Handle, projectile: Handle },
    ProjectileExpired { projectile: Handle },
    Hit { projectile: Handle, target: Handle },
    ShipDestroyed { ship: Handle },
    ScoreChanged { ship: Handle, score: i32 },
    FireRejected { ship: Handle, reason: FireReject },
}

#[derive(Clone, Copy)]
pub struct ShipInput {
    pub turn: i16,
    pub thrust: i16,
    pub fire: bool,
}

#[derive(Clone, Copy)]
pub struct JointInput {
    pub ships: [ShipInput; MAX_SHIPS],
}

pub struct StepOutcome {
    pub events: [Event; MAX_EVENTS],
    pub event_count: usize,
}

#[allow(dead_code)]
pub(crate) fn push_event(out: &mut StepOutcome, e: Event) {
    if out.event_count < MAX_EVENTS {
        out.events[out.event_count] = e;
        out.event_count += 1;
    }
}

fn validate(input: &JointInput) -> Option<StepError> {
    let mut i: usize = 0;
    let mut err: Option<StepError> = None;
    while i < MAX_SHIPS {
        let t = input.ships[i].turn;
        let th = input.ships[i].thrust;
        if (t > MAX_TURN || t < -MAX_TURN) && err.is_none() {
            err = Some(StepError::TurnOutOfRange);
        }
        if (th > MAX_THRUST || th < 0) && err.is_none() {
            err = Some(StepError::ThrustOutOfRange);
        }
        i += 1;
    }
    err
}

/// Turn a signed delta into a BAM rotation without leaving integer arithmetic.
fn apply_turn(heading: Bam, delta: i16) -> Bam {
    if delta >= 0 {
        bam_add(heading, (delta as i32 % 65536) as u16)
    } else {
        let back = ((-(delta as i32)) % 65536) as u16;
        bam_add(heading, ((65536 - (back as u32)) % 65536) as u16)
    }
}

fn motion_phase(state: &mut GameState, input: &JointInput) {
    let mut i: usize = 0;
    while i < MAX_SHIPS {
        if state.ships[i].alive {
            let h = apply_turn(state.ships[i].heading, input.ships[i].turn);
            state.ships[i].heading = h;

            let thrust: Fx = (input.ships[i].thrust as i32) << 6;
            if thrust > 0 {
                let ax = fx_mul(thrust, bam_cos(h));
                let ay = fx_mul(thrust, bam_sin(h));
                state.ships[i].vel.x = fx_add(state.ships[i].vel.x, ax);
                state.ships[i].vel.y = fx_add(state.ships[i].vel.y, ay);
            }

            state.ships[i].pos.x = fx_add(state.ships[i].pos.x, state.ships[i].vel.x);
            state.ships[i].pos.y = fx_add(state.ships[i].pos.y, state.ships[i].vel.y);
        }
        i += 1;
    }
}

fn weapon_phase(state: &mut GameState, input: &JointInput, out: &mut StepOutcome) {
    let mut i: usize = 0;
    while i < MAX_SHIPS {
        if state.ships[i].alive {
            if state.ships[i].cooldown > 0 {
                state.ships[i].cooldown -= 1;
            }

            if input.ships[i].fire {
                let me = Handle { index: i as u16, generation: state.ships[i].generation };
                if state.ships[i].cooldown > 0 {
                    push_event(out, Event::FireRejected { ship: me, reason: FireReject::Cooldown });
                } else {
                    let h = state.ships[i].heading;
                    let vx = fx_add(state.ships[i].vel.x, fx_mul(PROJECTILE_SPEED, bam_cos(h)));
                    let vy = fx_add(state.ships[i].vel.y, fx_mul(PROJECTILE_SPEED, bam_sin(h)));
                    let px = state.ships[i].pos.x;
                    let py = state.ships[i].pos.y;
                    match alloc_projectile(state, px, py, vx, vy, me) {
                        Some(p) => {
                            state.ships[i].cooldown = FIRE_INTERVAL;
                            push_event(out, Event::ProjectileSpawned { owner: me, projectile: p });
                        }
                        None => {
                            push_event(out, Event::FireRejected { ship: me, reason: FireReject::NoCapacity });
                        }
                    }
                }
            }
        }
        i += 1;
    }
}

fn projectile_phase(state: &mut GameState, out: &mut StepOutcome) {
    let mut i: usize = 0;
    while i < MAX_PROJECTILES {
        if state.projectiles[i].alive {
            state.projectiles[i].pos.x = fx_add(state.projectiles[i].pos.x, state.projectiles[i].vel.x);
            state.projectiles[i].pos.y = fx_add(state.projectiles[i].pos.y, state.projectiles[i].vel.y);

            if state.projectiles[i].ttl > 0 {
                state.projectiles[i].ttl -= 1;
            }
            if state.projectiles[i].ttl == 0 {
                state.projectiles[i].alive = false;
                let ph = Handle { index: i as u16, generation: state.projectiles[i].generation };
                push_event(out, Event::ProjectileExpired { projectile: ph });
            }
        }
        i += 1;
    }
}

pub fn step(state: &mut GameState, input: &JointInput) -> Result<StepOutcome, StepError> {
    match validate(input) {
        Some(e) => Err(e),
        None => {
            let mut out = StepOutcome { events: [Event::None; MAX_EVENTS], event_count: 0 };
            motion_phase(state, input);
            weapon_phase(state, input, &mut out);
            projectile_phase(state, &mut out);
            state.tick += 1;
            Ok(out)
        }
    }
}
