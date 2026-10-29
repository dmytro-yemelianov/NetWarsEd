//! Binary snapshot encode and decode for GameState.
//!
//! Layout is canonical, fixed-length, little-endian, starting with 4-byte
//! magic `NWS1` and 2-byte version `1`.

use netwars_kernel::types::*;

pub const MAGIC: &[u8; 4] = b"NWS1";
pub const VERSION: u16 = 1;
pub const SHIP_SIZE: usize = 31;
pub const PROJ_SIZE: usize = 25;
pub const HEADER_SIZE: usize = 10;
pub const SCALARS_SIZE: usize = 8;
pub const SNAPSHOT_SIZE: usize =
    HEADER_SIZE + MAX_SHIPS * SHIP_SIZE + MAX_PROJECTILES * PROJ_SIZE + SCALARS_SIZE;

#[derive(Debug, PartialEq, Eq)]
pub enum SnapshotError {
    EmptyBlob,
    Truncated {
        expected: usize,
        actual: usize,
    },
    InvalidMagic,
    UnsupportedVersion(u16),
    InvalidCapacity {
        max_ships: u16,
        max_projectiles: u16,
    },
    InvalidBoolean(u8),
    InvalidHandle {
        index: u16,
        max: usize,
    },
    InvalidTtl(u16),
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapshotError::EmptyBlob => write!(f, "empty snapshot blob"),
            SnapshotError::Truncated { expected, actual } => {
                write!(f, "truncated blob: expected {expected} bytes, got {actual}")
            }
            SnapshotError::InvalidMagic => write!(f, "invalid snapshot magic"),
            SnapshotError::UnsupportedVersion(v) => {
                write!(f, "unsupported snapshot version: {v}")
            }
            SnapshotError::InvalidCapacity {
                max_ships,
                max_projectiles,
            } => {
                write!(
                    f,
                    "invalid capacity header: ships={max_ships}, projs={max_projectiles}"
                )
            }
            SnapshotError::InvalidBoolean(b) => write!(f, "invalid boolean byte: {b}"),
            SnapshotError::InvalidHandle { index, max } => {
                write!(f, "invalid handle index: {index} >= max {max}")
            }
            SnapshotError::InvalidTtl(ttl) => write!(f, "invalid projectile ttl: {ttl}"),
        }
    }
}

impl std::error::Error for SnapshotError {}

/// Encode GameState into a compact, canonical binary snapshot.
pub fn encode(state: &GameState) -> Vec<u8> {
    let mut buf = Vec::with_capacity(SNAPSHOT_SIZE);

    // Header (10 bytes)
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&VERSION.to_le_bytes());
    buf.extend_from_slice(&(MAX_SHIPS as u16).to_le_bytes());
    buf.extend_from_slice(&(MAX_PROJECTILES as u16).to_le_bytes());

    // Ships (MAX_SHIPS * 29 bytes)
    for sh in &state.ships {
        buf.push(if sh.alive { 1 } else { 0 });
        buf.extend_from_slice(&sh.generation.to_le_bytes());
        buf.extend_from_slice(&sh.pos.x.to_le_bytes());
        buf.extend_from_slice(&sh.pos.y.to_le_bytes());
        buf.extend_from_slice(&sh.vel.x.to_le_bytes());
        buf.extend_from_slice(&sh.vel.y.to_le_bytes());
        buf.extend_from_slice(&sh.heading.to_le_bytes());
        buf.extend_from_slice(&sh.cooldown.to_le_bytes());
        buf.extend_from_slice(&sh.hp.to_le_bytes());
        buf.extend_from_slice(&sh.score.to_le_bytes());
    }

    // Projectiles (MAX_PROJECTILES * 25 bytes)
    for p in &state.projectiles {
        buf.push(if p.alive { 1 } else { 0 });
        buf.extend_from_slice(&p.generation.to_le_bytes());
        buf.extend_from_slice(&p.pos.x.to_le_bytes());
        buf.extend_from_slice(&p.pos.y.to_le_bytes());
        buf.extend_from_slice(&p.vel.x.to_le_bytes());
        buf.extend_from_slice(&p.vel.y.to_le_bytes());
        buf.extend_from_slice(&p.ttl.to_le_bytes());
        buf.extend_from_slice(&p.owner.index.to_le_bytes());
        buf.extend_from_slice(&p.owner.generation.to_le_bytes());
    }

    // Scalars (8 bytes)
    buf.extend_from_slice(&state.tick.to_le_bytes());
    buf.extend_from_slice(&state.rng.to_le_bytes());

    buf
}

/// Decode a binary snapshot into a GameState, verifying magic, version, capacity,
/// length, and field bounds.
pub fn decode(bytes: &[u8]) -> Result<GameState, SnapshotError> {
    if bytes.is_empty() {
        return Err(SnapshotError::EmptyBlob);
    }
    if bytes.len() != SNAPSHOT_SIZE {
        return Err(SnapshotError::Truncated {
            expected: SNAPSHOT_SIZE,
            actual: bytes.len(),
        });
    }

    // Validate magic
    if &bytes[0..4] != MAGIC {
        return Err(SnapshotError::InvalidMagic);
    }

    // Validate version
    let ver = u16::from_le_bytes([bytes[4], bytes[5]]);
    if ver != VERSION {
        return Err(SnapshotError::UnsupportedVersion(ver));
    }

    // Validate capacities
    let max_s = u16::from_le_bytes([bytes[6], bytes[7]]);
    let max_p = u16::from_le_bytes([bytes[8], bytes[9]]);
    if max_s != MAX_SHIPS as u16 || max_p != MAX_PROJECTILES as u16 {
        return Err(SnapshotError::InvalidCapacity {
            max_ships: max_s,
            max_projectiles: max_p,
        });
    }

    let mut offset = HEADER_SIZE;
    let mut state = GameState::empty();

    // Decode ships
    for i in 0..MAX_SHIPS {
        let alive_byte = bytes[offset];
        offset += 1;
        let alive = match alive_byte {
            0 => false,
            1 => true,
            b => return Err(SnapshotError::InvalidBoolean(b)),
        };

        let gen = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let px = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let py = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let vx = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let vy = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let heading = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let cooldown = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let hp = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let score = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;

        state.ships[i] = ShipSlot {
            alive,
            generation: gen,
            pos: Vec2 { x: px, y: py },
            vel: Vec2 { x: vx, y: vy },
            heading,
            cooldown,
            hp,
            score,
        };
    }

    // Decode projectiles
    for i in 0..MAX_PROJECTILES {
        let alive_byte = bytes[offset];
        offset += 1;
        let alive = match alive_byte {
            0 => false,
            1 => true,
            b => return Err(SnapshotError::InvalidBoolean(b)),
        };

        let gen = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let px = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let py = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let vx = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let vy = i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        offset += 4;
        let ttl = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let o_idx = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;
        let o_gen = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        offset += 2;

        if alive {
            if ttl > BULLET_MAX_AGE {
                return Err(SnapshotError::InvalidTtl(ttl));
            }
            if (o_idx as usize) >= MAX_SHIPS {
                return Err(SnapshotError::InvalidHandle {
                    index: o_idx,
                    max: MAX_SHIPS,
                });
            }
        }

        state.projectiles[i] = ProjSlot {
            alive,
            generation: gen,
            pos: Vec2 { x: px, y: py },
            vel: Vec2 { x: vx, y: vy },
            ttl,
            owner: Handle {
                index: o_idx,
                generation: o_gen,
            },
        };
    }

    // Scalars
    state.tick = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
    offset += 4;
    state.rng = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());

    Ok(state)
}
