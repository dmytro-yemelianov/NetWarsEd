use crate::{
    replay::{Replay, MAX_REPLAY_BYTES},
    snapshot, Checkpoint, Error, Result,
};
use netwars_ir::combat::State;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::Limit("file exceeds format size limit"));
    }
    Ok(bytes)
}

/// Write a complete sibling temporary file, sync it, then atomically replace
/// the requested destination. Failed encoding/writing leaves the old file.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut chosen = None;
    for _ in 0..32 {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".netwars-{}-{id}.tmp", std::process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => {
                chosen = Some((temporary, file));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let (temporary, mut file) = chosen.ok_or(Error::Limit("cannot allocate temporary file"))?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub fn read_snapshot(path: impl AsRef<Path>) -> Result<State> {
    snapshot::decode(&read_bounded(path.as_ref(), snapshot::SNAPSHOT_BYTES)?)
}
pub fn save_snapshot(path: impl AsRef<Path>, state: &State) -> Result<()> {
    atomic_write(path.as_ref(), &snapshot::encode(state)?)
}
pub fn read_checkpoint(path: impl AsRef<Path>) -> Result<Checkpoint> {
    snapshot::decode_checkpoint(&read_bounded(path.as_ref(), snapshot::SNAPSHOT_BYTES)?)
}
pub fn save_checkpoint(path: impl AsRef<Path>, checkpoint: &Checkpoint) -> Result<()> {
    atomic_write(path.as_ref(), &snapshot::encode_checkpoint(checkpoint)?)
}
pub fn read_replay(path: impl AsRef<Path>) -> Result<Replay> {
    Replay::decode(&read_bounded(path.as_ref(), MAX_REPLAY_BYTES)?)
}
pub fn save_replay(path: impl AsRef<Path>, replay: &Replay) -> Result<()> {
    atomic_write(path.as_ref(), &replay.encode()?)
}
