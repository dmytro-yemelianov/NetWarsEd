//! The authoritative step function.
//!
//! Validation runs to completion before any mutation, so a rejected input
//! leaves the state byte-identical. No branch in this module can panic.

use crate::bam::{bam_add, bam_cos, bam_sin, Bam};
use crate::fx::{fx_add, fx_mul, Fx};
use crate::types::*;

pub const MAX_TURN: i16 = 2048;
pub const MAX_THRUST: i16 = 1024;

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

pub fn step(state: &mut GameState, input: &JointInput) -> Result<StepOutcome, StepError> {
    match validate(input) {
        Some(e) => Err(e),
        None => {
            let out = StepOutcome { events: [Event::None; MAX_EVENTS], event_count: 0 };
            motion_phase(state, input);
            state.tick += 1;
            Ok(out)
        }
    }
}
