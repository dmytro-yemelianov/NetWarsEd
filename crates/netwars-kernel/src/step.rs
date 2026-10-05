//! The authoritative step function.
//!
//! Validation runs to completion before any mutation, so a rejected input
//! leaves the state byte-identical. No branch in this module can panic.

use crate::bam::{bam_add, bam_cos, bam_sin, Bam};
use crate::fx::{fx_add, fx_mul, Fx};
use crate::store::{alloc_projectile, ship_alive};
use crate::types::*;

pub const MAX_TURN: i16 = 2048;
pub const MAX_THRUST: i16 = 1024;

/// Projectile muzzle speed in Q16.16 units per tick.
pub const PROJECTILE_SPEED: Fx = 8 * 65536;

/// Collision radii in Q16.16. Magnitudes follow the NetWarsGL reference
/// (SHIP_RADIUS 96, BULLET_RADIUS 30) at status `proposed`.
pub const SHIP_RADIUS: Fx = 96 * 65536;
pub const PROJ_RADIUS: Fx = 30 * 65536;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipInput {
    pub turn: i16,
    pub thrust: i16,
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
                let me = Handle {
                    index: i as u16,
                    generation: state.ships[i].generation,
                };
                if state.ships[i].cooldown > 0 {
                    push_event(
                        out,
                        Event::FireRejected {
                            ship: me,
                            reason: FireReject::Cooldown,
                        },
                    );
                } else {
                    let h = state.ships[i].heading;
                    let vx = fx_add(state.ships[i].vel.x, fx_mul(PROJECTILE_SPEED, bam_cos(h)));
                    let vy = fx_add(state.ships[i].vel.y, fx_mul(PROJECTILE_SPEED, bam_sin(h)));
                    let px = state.ships[i].pos.x;
                    let py = state.ships[i].pos.y;
                    match alloc_projectile(state, px, py, vx, vy, me) {
                        Some(p) => {
                            state.ships[i].cooldown = FIRE_INTERVAL;
                            push_event(
                                out,
                                Event::ProjectileSpawned {
                                    owner: me,
                                    projectile: p,
                                },
                            );
                        }
                        None => {
                            push_event(
                                out,
                                Event::FireRejected {
                                    ship: me,
                                    reason: FireReject::NoCapacity,
                                },
                            );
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
            state.projectiles[i].pos.x =
                fx_add(state.projectiles[i].pos.x, state.projectiles[i].vel.x);
            state.projectiles[i].pos.y =
                fx_add(state.projectiles[i].pos.y, state.projectiles[i].vel.y);

            if state.projectiles[i].ttl > 0 {
                state.projectiles[i].ttl -= 1;
            }
            if state.projectiles[i].ttl == 0 {
                state.projectiles[i].alive = false;
                let ph = Handle {
                    index: i as u16,
                    generation: state.projectiles[i].generation,
                };
                push_event(out, Event::ProjectileExpired { projectile: ph });
            }
        }
        i += 1;
    }
}

/// Squared distance, computed with saturation so it is total.
fn dist_sq(ax: Fx, ay: Fx, bx: Fx, by: Fx) -> Fx {
    let dx = crate::fx::fx_sub(ax, bx);
    let dy = crate::fx::fx_sub(ay, by);
    fx_add(fx_mul(dx, dx), fx_mul(dy, dy))
}

/// Resolve every projectile against every ship.
///
/// The inner loop contains no `break`: it scans all ship slots and records the
/// lowest matching index in a local. This keeps the traversal deterministic
/// and keeps control flow inside the extractable subset, which forbids
/// transferring control out of a nested loop.
fn collision_phase(state: &mut GameState, out: &mut StepOutcome) {
    let reach = fx_add(SHIP_RADIUS, PROJ_RADIUS);
    let reach_sq = fx_mul(reach, reach);

    let mut p: usize = 0;
    while p < MAX_PROJECTILES {
        if state.projectiles[p].alive {
            let px = state.projectiles[p].pos.x;
            let py = state.projectiles[p].pos.y;
            let owner = state.projectiles[p].owner;

            let mut target: usize = MAX_SHIPS;
            let mut sidx: usize = 0;
            while sidx < MAX_SHIPS {
                let is_owner = (sidx as u16) == owner.index
                    && state.ships[sidx].generation == owner.generation;
                if state.ships[sidx].alive && !is_owner && target == MAX_SHIPS {
                    let d = dist_sq(px, py, state.ships[sidx].pos.x, state.ships[sidx].pos.y);
                    if d <= reach_sq {
                        target = sidx;
                    }
                }
                sidx += 1;
            }

            if target < MAX_SHIPS {
                let ph = Handle {
                    index: p as u16,
                    generation: state.projectiles[p].generation,
                };
                let th = Handle {
                    index: target as u16,
                    generation: state.ships[target].generation,
                };

                state.projectiles[p].alive = false;
                push_event(
                    out,
                    Event::Hit {
                        projectile: ph,
                        target: th,
                    },
                );

                state.ships[target].hp -= 1;
                if state.ships[target].hp <= 0 {
                    state.ships[target].alive = false;
                    push_event(out, Event::ShipDestroyed { ship: th });

                    // Credit the owner only if that exact identity is still live.
                    let oi: usize = owner.index as usize;
                    if oi < MAX_SHIPS
                        && state.ships[oi].alive
                        && state.ships[oi].generation == owner.generation
                    {
                        state.ships[oi].score += 1;
                        push_event(
                            out,
                            Event::ScoreChanged {
                                ship: owner,
                                score: state.ships[oi].score,
                            },
                        );
                    }
                }
            }
        }
        p += 1;
    }
}

pub fn step(state: &mut GameState, input: &JointInput) -> Result<StepOutcome, StepError> {
    match validate(input) {
        Some(e) => Err(e),
        None => {
            let mut out = StepOutcome {
                events: [Event::None; MAX_EVENTS],
                event_count: 0,
            };
            motion_phase(state, input);
            weapon_phase(state, input, &mut out);
            projectile_phase(state, &mut out);
            collision_phase(state, &mut out);
            state.tick += 1;
            Ok(out)
        }
    }
}

/// What a single actor can see. Separate from the full state on purpose:
/// a controller must never read what a player could not.
#[derive(Clone, Copy)]
pub struct Observation {
    pub self_pos: Vec2,
    pub self_vel: Vec2,
    pub self_heading: Bam,
    pub self_cooldown: u16,
    pub self_score: i32,
    pub visible_ships: [Vec2; MAX_SHIPS],
    pub visible_ship_count: usize,
    pub tick: u32,
}

pub fn observe(state: &GameState, actor: Handle) -> Option<Observation> {
    if !ship_alive(state, actor) {
        None
    } else {
        let i: usize = actor.index as usize;
        let mut vis: [Vec2; MAX_SHIPS] = [Vec2 { x: 0, y: 0 }; MAX_SHIPS];
        let mut n: usize = 0;
        let mut k: usize = 0;
        while k < MAX_SHIPS {
            if state.ships[k].alive && k != i {
                vis[n] = state.ships[k].pos;
                n += 1;
            }
            k += 1;
        }
        Some(Observation {
            self_pos: state.ships[i].pos,
            self_vel: state.ships[i].vel,
            self_heading: state.ships[i].heading,
            self_cooldown: state.ships[i].cooldown,
            self_score: state.ships[i].score,
            visible_ships: vis,
            visible_ship_count: n,
            tick: state.tick,
        })
    }
}
