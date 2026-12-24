//! UI-independent startup options and logical-time playback.
use netwars_ir::combat::{Event, Ruleset, State};
use netwars_recording::{
    replay::{Outcome, Player, Replay},
    Error, Result,
};
use std::path::{Component, Path, PathBuf};

pub const GUI_USAGE: &str = "usage: netwars-client [--record match.nwr | --replay match.nwr] [--load state.nws] [--snapshot checkpoint.nws]";

#[derive(Debug)]
pub struct Options {
    pub record: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub load: Option<PathBuf>,
    pub snapshot: PathBuf,
}

fn path_identity(path: &Path) -> std::io::Result<PathBuf> {
    let mut ancestor = std::env::current_dir()?.join(path);
    let mut suffix = Vec::new();
    loop {
        if let Ok(mut resolved) = ancestor.canonicalize() {
            for part in suffix.into_iter().rev() {
                match Path::new(&part).components().next() {
                    Some(Component::CurDir) => {}
                    Some(Component::ParentDir) => {
                        resolved.pop();
                    }
                    _ => {
                        resolved.push(part);
                        if let Ok(canonical) = resolved.canonicalize() {
                            resolved = canonical;
                        }
                    }
                }
            }
            return Ok(resolved);
        }
        let part = ancestor
            .components()
            .next_back()
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "path has no resolvable ancestor",
                )
            })?
            .as_os_str()
            .to_os_string();
        suffix.push(part);
        if !ancestor.pop() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "path has no resolvable ancestor",
            ));
        }
    }
}

pub fn distinct_paths(a: &Path, b: &Path) -> Result<()> {
    if path_identity(a)? == path_identity(b)? {
        Err(Error::Format("input and output paths must differ"))
    } else {
        Ok(())
    }
}

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut out = Self {
            record: None,
            replay: None,
            load: None,
            snapshot: "out/checkpoint.nws".into(),
        };
        let mut args = args.into_iter();
        let mut snapshot_set = false;
        while let Some(flag) = args.next() {
            let target = match flag.as_str() {
                "--record" => &mut out.record,
                "--replay" => &mut out.replay,
                "--load" => &mut out.load,
                "--snapshot" => {
                    if snapshot_set {
                        return Err(Error::Format("duplicate --snapshot option"));
                    }
                    out.snapshot = args
                        .next()
                        .ok_or(Error::Format("missing snapshot path"))?
                        .into();
                    snapshot_set = true;
                    continue;
                }
                _ => return Err(Error::Format(GUI_USAGE)),
            };
            if target.is_some() {
                return Err(Error::Format("duplicate startup option"));
            }
            *target = Some(
                args.next()
                    .ok_or(Error::Format("missing startup path"))?
                    .into(),
            );
        }
        if out.replay.is_some() && (out.record.is_some() || out.load.is_some()) {
            return Err(Error::Format(
                "replay cannot be combined with record or load",
            ));
        }
        for input in [&out.record, &out.replay].into_iter().flatten() {
            distinct_paths(input, &out.snapshot)?;
        }
        if let (Some(record), Some(load)) = (&out.record, &out.load) {
            distinct_paths(record, load)?;
        }
        Ok(out)
    }
}

pub struct Playback<'a> {
    player: Player<'a>,
    accumulator: f64,
    cues: Vec<crate::effects::Cue>,
    reset: bool,
}
impl<'a> Playback<'a> {
    pub fn ruleset(&self) -> Ruleset {
        self.player.ruleset()
    }
    pub fn new(replay: &'a Replay) -> Result<Self> {
        replay.verify()?;
        Ok(Self {
            player: Player::new(replay),
            accumulator: 0.0,
            cues: Vec::new(),
            reset: false,
        })
    }
    pub fn state(&self) -> &State {
        self.player.state()
    }
    pub fn cursor(&self) -> usize {
        self.player.cursor()
    }
    pub fn is_finished(&self) -> bool {
        self.player.is_finished()
    }
    pub fn cues(&self) -> &[crate::effects::Cue] {
        &self.cues
    }
    pub fn reset_in_frame(&self) -> bool {
        self.reset
    }
    pub fn frame(&mut self, dt: f32, rewind: bool) -> Result<Vec<Event>> {
        self.cues.clear();
        self.reset = false;
        if rewind {
            self.player.rewind();
            self.accumulator = 0.0;
            self.reset = true;
            return Ok(Vec::new());
        }
        if !dt.is_finite() || dt < 0.0 {
            return Err(Error::Format("invalid playback frame time"));
        }
        let quantum = f64::from(crate::engine::TICK_DURATION_SECS);
        self.accumulator += f64::from(dt);
        let mut events = Vec::new();
        // Bound work per frame while retaining the unconsumed time and cursor.
        for _ in 0..1024 {
            let Some(record) = self.player.next_record() else {
                break;
            };
            let tick = matches!(record.outcome, Outcome::Step(_));
            if tick && self.accumulator < quantum {
                break;
            }
            match self.player.advance()? {
                Some(Outcome::Step(batch)) => {
                    crate::effects::capture(self.player.state(), batch, &mut self.cues);
                    events.extend_from_slice(batch);
                }
                Some(Outcome::Reset) => {
                    self.cues.clear();
                    self.reset = true;
                }
                _ => {}
            }
            if tick {
                self.accumulator -= quantum;
            }
        }
        Ok(events)
    }
}
