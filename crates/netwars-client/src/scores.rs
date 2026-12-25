//! Local high scores in the original 40-byte score / 40-byte initials layout.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreBoard {
    pub scores: [i32; 10],
    pub names: [[u8; 4]; 10],
}

impl ScoreBoard {
    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() != 80 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "score file must contain 80 bytes",
            ));
        }
        let mut scores = [0i32; 10];
        let mut names = [[0u8; 4]; 10];
        for (i, score) in scores.iter_mut().enumerate() {
            *score = i32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        }
        if !scores.windows(2).all(|w| w[0] <= w[1]) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "scores are not sorted",
            ));
        }
        for (i, name) in names.iter_mut().enumerate() {
            name.copy_from_slice(&bytes[40 + i * 4..44 + i * 4]);
            let end = name.iter().position(|&c| c == 0).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "initials are not terminated")
            })?;
            if name[..end].iter().any(|&c| !(33..=126).contains(&c))
                || name[end..].iter().any(|&c| c != 0)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid initials",
                ));
            }
        }
        Ok(Self { scores, names })
    }
    pub fn encode(&self) -> [u8; 80] {
        let mut out = [0u8; 80];
        for (i, score) in self.scores.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&score.to_le_bytes());
        }
        for (i, name) in self.names.iter().enumerate() {
            out[40 + i * 4..44 + i * 4].copy_from_slice(name);
        }
        out
    }
}

pub fn default_score_path() -> PathBuf {
    if let Some(path) = std::env::var_os("NETWARSED_SCORE_FILE") {
        return PathBuf::from(path);
    }
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Library/Application Support/NetWarsEd/scores.dat");
    }
    #[cfg(target_os = "windows")]
    if let Some(root) = std::env::var_os("APPDATA") {
        return PathBuf::from(root).join("NetWarsEd/scores.dat");
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "windows")))]
    {
        if let Some(root) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(root).join("netwarsed/scores.dat");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local/share/netwarsed/scores.dat");
        }
    }
    PathBuf::from("netwarsed-scores.dat")
}

fn read_optional(path: &Path) -> io::Result<Option<Vec<u8>>> {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "score file must not be a symbolic link",
        ));
    }
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Reject malformed files and external changes instead of overwriting them.
pub struct ScoreStore {
    path: PathBuf,
    observed: Option<Vec<u8>>,
}
impl ScoreStore {
    pub fn open(path: PathBuf) -> io::Result<(Self, Option<ScoreBoard>)> {
        let observed = read_optional(&path)?;
        let board = observed.as_deref().map(ScoreBoard::decode).transpose()?;
        Ok((Self { path, observed }, board))
    }
    pub fn save(&mut self, board: &ScoreBoard) -> io::Result<()> {
        let bytes = board.encode();
        ScoreBoard::decode(&bytes)?;
        if read_optional(&self.path)? != self.observed {
            return Err(io::Error::other("score file changed since it was loaded"));
        }
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut tmp = self.path.as_os_str().to_os_string();
        tmp.push(format!(
            ".{}.{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let tmp = PathBuf::from(tmp);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        self.observed = Some(bytes.to_vec());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_file_round_trip_and_conflict_preservation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data/scores.dat");
        let (mut store, loaded) = ScoreStore::open(path.clone()).unwrap();
        assert!(loaded.is_none());
        let mut board = ScoreBoard {
            scores: netwars_spatial::INITIAL_HIGH_SCORES,
            names: [[0; 4]; 10],
        };
        board.names[2] = *b"ABC\0";
        store.save(&board).unwrap();
        let (_, loaded) = ScoreStore::open(path.clone()).unwrap();
        assert_eq!(loaded, Some(board.clone()));
        fs::write(&path, b"user data").unwrap();
        assert!(store.save(&board).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"user data");
        assert!(ScoreStore::open(path).is_err());
    }
}
