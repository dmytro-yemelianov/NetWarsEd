//! Versioned modern-IR persistence. Simulation remains in generated no_std Rust.
mod codec;
mod identity;
pub mod replay;
pub mod snapshot;
mod storage;

pub use identity::{digest_hex, profile_digest, profile_digest_for, state_digest, Digest};
pub use snapshot::Checkpoint;
pub use storage::{
    read_checkpoint, read_replay, read_snapshot, save_checkpoint, save_replay, save_snapshot,
};

use netwars_ir::combat::{
    Ruleset, State, Vec2, ARENA_HALF, BULLET_MAX_AGE, FIRE_INTERVAL, INITIAL_HP, MAX_SPEED,
};
use std::{fmt, io};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Format(&'static str),
    UnsupportedVersion(u16),
    ProfileMismatch { file: Digest, engine: Digest },
    ChecksumMismatch,
    InvalidState(String),
    Limit(&'static str),
    Divergence { record: usize, detail: String },
    RecordingStateMismatch,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Format(reason) => write!(f, "invalid recording format: {reason}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported recording version {v}"),
            Self::ProfileMismatch { file, engine } => write!(
                f,
                "rules profile mismatch: file {}, engine {}",
                digest_hex(file),
                digest_hex(engine)
            ),
            Self::ChecksumMismatch => write!(f, "recording checksum mismatch"),
            Self::InvalidState(reason) => write!(f, "invalid simulation state: {reason}"),
            Self::Limit(reason) => write!(f, "recording limit: {reason}"),
            Self::Divergence { record, detail } => {
                write!(f, "replay diverged at record {record}: {detail}")
            }
            Self::RecordingStateMismatch => {
                write!(f, "simulation changed outside the recorded action stream")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Structural invariants of the compiled gameplay profile, not reachability.
pub fn validate_state(state: &State) -> Result<()> {
    validate_state_for(Ruleset::ArenaV2, state)
}

pub fn validate_state_for(ruleset: Ruleset, state: &State) -> Result<()> {
    let in_arena = |p: Vec2| {
        (-ARENA_HALF..ARENA_HALF).contains(&p.x) && (-ARENA_HALF..ARENA_HALF).contains(&p.y)
    };
    for (i, s) in state.ships.iter().enumerate() {
        if s.hp < 0 || s.hp > INITIAL_HP || s.cooldown > FIRE_INTERVAL {
            return Err(Error::InvalidState(format!(
                "ship[{i}] HP or cooldown out of range"
            )));
        }
        if s.alive && (s.generation == 0 || s.hp == 0) {
            return Err(Error::InvalidState(format!(
                "ship[{i}] is alive without a valid generation and HP"
            )));
        }
        if ruleset == Ruleset::ArenaV2 && s.alive {
            let x = i128::from(s.vel.x);
            let y = i128::from(s.vel.y);
            if !in_arena(s.pos) || x * x + y * y > i128::from(MAX_SPEED).pow(2) {
                return Err(Error::InvalidState(format!(
                    "ship[{i}] exceeds arena or speed bounds"
                )));
            }
        }
    }
    for (i, p) in state.projectiles.iter().enumerate() {
        if p.ttl > BULLET_MAX_AGE {
            return Err(Error::InvalidState(format!(
                "projectile[{i}].ttl exceeds lifetime"
            )));
        }
        if p.alive
            && (p.generation == 0
                || p.ttl == 0
                || p.owner.generation == 0
                || p.owner.generation > state.ships[p.owner.slot.get()].generation)
        {
            return Err(Error::InvalidState(format!(
                "projectile[{i}] has invalid lifetime or historical owner"
            )));
        }
        if ruleset == Ruleset::ArenaV2 && p.alive && !in_arena(p.pos) {
            return Err(Error::InvalidState(format!(
                "projectile[{i}] exceeds arena bounds"
            )));
        }
    }
    Ok(())
}
