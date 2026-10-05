//! Core value types for the kernel. All capacities are compile-time constants
//! because the kernel may not allocate.

use crate::bam::Bam;
use crate::fx::Fx;

pub const MAX_SHIPS: usize = 4;
pub const MAX_PROJECTILES: usize = 64;
pub const MAX_EVENTS: usize = 128;

/// Ticks a projectile lives before expiring. 150 ticks = 1500 ms at 100 Hz.
pub const BULLET_MAX_AGE: u16 = 150;
/// Ticks between permitted shots. 10 ticks = 100 ms at 100 Hz.
pub const FIRE_INTERVAL: u16 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    pub index: u16,
    pub generation: u16,
}

#[derive(Clone, Copy)]
pub struct Vec2 {
    pub x: Fx,
    pub y: Fx,
}

#[derive(Clone, Copy)]
pub struct ShipSlot {
    pub alive: bool,
    pub generation: u16,
    pub pos: Vec2,
    pub vel: Vec2,
    pub heading: Bam,
    pub cooldown: u16,
    pub hp: i32,
    pub score: i32,
}

#[derive(Clone, Copy)]
pub struct ProjSlot {
    pub alive: bool,
    pub generation: u16,
    pub pos: Vec2,
    pub vel: Vec2,
    pub ttl: u16,
    /// The owner identity at spawn time. Kept even after the owner dies, so
    /// scoring attributes to the historical identity rather than a reused slot.
    pub owner: Handle,
}

#[derive(Clone, Copy)]
pub struct GameState {
    pub ships: [ShipSlot; MAX_SHIPS],
    pub projectiles: [ProjSlot; MAX_PROJECTILES],
    pub tick: u32,
    /// Reserved. The spike takes no random decisions, so `step` must leave
    /// this untouched; that invariant is claim NW-M-002.
    pub rng: u32,
}

/// The capacity bound discovered in the NetWarsGL reference, where
/// `MAX_BULLETS = BULLET_MAX_AGE / PLAYER_BULLET_INTERVAL`. Generalised to all
/// ships: the store must hold every projectile that can be in flight at once.
///
/// This is claim NW-M-008. When it holds, a fire request can never be refused
/// for lack of capacity.
pub const fn capacity_is_adequate() -> bool {
    let per_ship = (BULLET_MAX_AGE as usize + FIRE_INTERVAL as usize - 1) / FIRE_INTERVAL as usize;
    MAX_PROJECTILES >= MAX_SHIPS * per_ship
}
