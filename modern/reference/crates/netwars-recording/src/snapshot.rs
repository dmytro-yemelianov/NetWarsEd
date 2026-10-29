use crate::{codec, validate_state_for, Error, Result};
use netwars_ir::combat::{Ruleset, State};

pub const MAGIC: &[u8; 8] = b"NWSS\r\n\x1a\n";
pub const SNAPSHOT_BYTES: usize = codec::HEADER_BYTES + codec::STATE_BYTES + codec::CHECKSUM_BYTES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub ruleset: Ruleset,
    pub state: State,
}

pub fn encode(state: &State) -> Result<Vec<u8>> {
    encode_checkpoint(&Checkpoint {
        ruleset: Ruleset::ArenaV2,
        state: *state,
    })
}

pub fn encode_checkpoint(checkpoint: &Checkpoint) -> Result<Vec<u8>> {
    validate_state_for(checkpoint.ruleset, &checkpoint.state)?;
    let mut bytes = codec::header(MAGIC, 1, checkpoint.ruleset);
    codec::put_state(&mut bytes, &checkpoint.state);
    Ok(codec::seal(bytes))
}

pub fn decode(bytes: &[u8]) -> Result<State> {
    let checkpoint = decode_checkpoint(bytes)?;
    if checkpoint.ruleset != Ruleset::ArenaV2 {
        return Err(Error::Format(
            "legacy snapshot requires a ruleset-aware checkpoint loader",
        ));
    }
    Ok(checkpoint.state)
}

pub fn decode_checkpoint(bytes: &[u8]) -> Result<Checkpoint> {
    if bytes.len() != SNAPSHOT_BYTES {
        return Err(Error::Format("snapshot length mismatch"));
    }
    let (mut reader, _, ruleset) = codec::open(bytes, MAGIC, &[1])?;
    let state = reader.state(ruleset)?;
    reader.finished()?;
    Ok(Checkpoint { ruleset, state })
}
