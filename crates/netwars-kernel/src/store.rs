//! Fixed-capacity entity store with generation-guarded handles.
//!
//! Liveness is always checked before generation: a generation match on a dead
//! slot never resolves. That ordering is what keeps a wrapped generation from
//! resurrecting a stale handle.

use crate::fx::Fx;
use crate::types::*;

const NO_HANDLE: Handle = Handle {
    index: 0,
    generation: 0,
};

impl GameState {
    pub fn empty() -> GameState {
        let ship = ShipSlot {
            alive: false,
            generation: 0,
            pos: Vec2 { x: 0, y: 0 },
            vel: Vec2 { x: 0, y: 0 },
            heading: 0,
            cooldown: 0,
            hp: 0,
            score: 0,
        };
        let proj = ProjSlot {
            alive: false,
            generation: 0,
            pos: Vec2 { x: 0, y: 0 },
            vel: Vec2 { x: 0, y: 0 },
            ttl: 0,
            owner: NO_HANDLE,
        };
        GameState {
            ships: [ship; MAX_SHIPS],
            projectiles: [proj; MAX_PROJECTILES],
            tick: 0,
            rng: 1,
        }
    }
}

fn next_generation(g: u16) -> u16 {
    (((g as u32) + 1) % 65536) as u16
}

pub fn ship_alive(state: &GameState, h: Handle) -> bool {
    let i: usize = h.index as usize;
    if i >= MAX_SHIPS {
        false
    } else {
        state.ships[i].alive && state.ships[i].generation == h.generation
    }
}

pub fn live_ship_count(state: &GameState) -> usize {
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < MAX_SHIPS {
        if state.ships[i].alive {
            n += 1;
        }
        i += 1;
    }
    n
}

pub fn live_projectile_count(state: &GameState) -> usize {
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < MAX_PROJECTILES {
        if state.projectiles[i].alive {
            n += 1;
        }
        i += 1;
    }
    n
}

pub fn spawn_ship(state: &mut GameState, x: Fx, y: Fx, heading: u16) -> Option<Handle> {
    let mut chosen: usize = MAX_SHIPS;
    let mut i: usize = 0;
    while i < MAX_SHIPS {
        if !state.ships[i].alive && chosen == MAX_SHIPS {
            chosen = i;
        }
        i += 1;
    }
    if chosen == MAX_SHIPS {
        None
    } else {
        let g = next_generation(state.ships[chosen].generation);
        state.ships[chosen].alive = true;
        state.ships[chosen].generation = g;
        state.ships[chosen].pos = Vec2 { x, y };
        state.ships[chosen].vel = Vec2 { x: 0, y: 0 };
        state.ships[chosen].heading = heading;
        state.ships[chosen].cooldown = 0;
        state.ships[chosen].hp = 1;
        state.ships[chosen].score = 0;
        Some(Handle {
            index: chosen as u16,
            generation: g,
        })
    }
}

pub fn destroy_ship(state: &mut GameState, h: Handle) -> bool {
    if ship_alive(state, h) {
        let i: usize = h.index as usize;
        state.ships[i].alive = false;
        true
    } else {
        false
    }
}

pub fn alloc_projectile(
    state: &mut GameState,
    x: Fx,
    y: Fx,
    vx: Fx,
    vy: Fx,
    owner: Handle,
) -> Option<Handle> {
    let mut chosen: usize = MAX_PROJECTILES;
    let mut i: usize = 0;
    while i < MAX_PROJECTILES {
        if !state.projectiles[i].alive && chosen == MAX_PROJECTILES {
            chosen = i;
        }
        i += 1;
    }
    if chosen == MAX_PROJECTILES {
        None
    } else {
        let g = next_generation(state.projectiles[chosen].generation);
        state.projectiles[chosen].alive = true;
        state.projectiles[chosen].generation = g;
        state.projectiles[chosen].pos = Vec2 { x, y };
        state.projectiles[chosen].vel = Vec2 { x: vx, y: vy };
        state.projectiles[chosen].ttl = BULLET_MAX_AGE;
        state.projectiles[chosen].owner = owner;
        Some(Handle {
            index: chosen as u16,
            generation: g,
        })
    }
}
