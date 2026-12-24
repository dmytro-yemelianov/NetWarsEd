use crate::{
    codec::{self, Reader},
    digest_hex, state_digest, validate_state_for, Digest, Error, Result,
};
use netwars_ir::combat::*;

pub const MAGIC: &[u8; 8] = b"NWRP\r\n\x1a\n";
pub const MAX_RECORDS: usize = 250_000;
pub const MAX_REPLAY_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Step(JointInput),
    Spawn {
        slot: u8,
        pos: Vec2,
        heading: u16,
    },
    /// Explicit match/checkpoint replacement; starts a new identity namespace.
    Reset(Box<State>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Step(Vec<Event>),
    Spawn(ShipHandle),
    Reset,
    Rejected(StepError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub action: Action,
    pub outcome: Outcome,
    pub state_digest: Digest,
}

#[derive(Clone, Debug)]
pub struct Replay {
    ruleset: Ruleset,
    initial: State,
    records: Vec<Record>,
    final_state: State,
}

/// Owns the authoritative state while recording: operations and expectations
/// cannot accidentally be captured from different simulation timelines.
pub struct Recorder {
    replay: Replay,
    encoded_bytes: usize,
}
impl Recorder {
    pub fn new(initial: State) -> Result<Self> {
        Self::with_rules(Ruleset::ArenaV2, initial)
    }
    pub fn with_rules(ruleset: Ruleset, initial: State) -> Result<Self> {
        validate_state_for(ruleset, &initial)?;
        Ok(Self {
            replay: Replay {
                ruleset,
                initial,
                final_state: initial,
                records: Vec::new(),
            },
            encoded_bytes: codec::HEADER_BYTES + codec::STATE_BYTES * 2 + 4 + codec::CHECKSUM_BYTES,
        })
    }
    pub fn state(&self) -> &State {
        &self.replay.final_state
    }
    pub fn len(&self) -> usize {
        self.replay.records.len()
    }
    pub fn is_empty(&self) -> bool {
        self.replay.records.is_empty()
    }
    pub fn apply(&mut self, mut action: Action) -> Result<Outcome> {
        if self.len() == MAX_RECORDS {
            return Err(Error::Limit("too many actions"));
        }
        let mut candidate = self.replay.final_state;
        if self.replay.ruleset == Ruleset::LegacyV1 {
            if let Action::Step(input) = &mut action {
                for ship in &mut input.ships {
                    ship.brake = false;
                }
            }
        }
        let outcome = execute(self.replay.ruleset, &mut candidate, &action)?;
        validate_state_for(self.replay.ruleset, &candidate)?;
        let mut encoded = Vec::new();
        put_action(&mut encoded, &action, self.replay.ruleset);
        put_outcome(&mut encoded, &outcome)?;
        let new_size = self.encoded_bytes + encoded.len() + 32;
        if new_size > MAX_REPLAY_BYTES {
            return Err(Error::Limit("replay exceeds 64 MiB"));
        }
        self.replay.records.push(Record {
            action,
            outcome: outcome.clone(),
            state_digest: state_digest(&candidate),
        });
        self.replay.final_state = candidate;
        self.encoded_bytes = new_size;
        Ok(outcome)
    }
    pub fn replay(&self) -> &Replay {
        &self.replay
    }
    pub fn finish(self) -> Replay {
        self.replay
    }
}

fn execute(ruleset: Ruleset, state: &mut State, action: &Action) -> Result<Outcome> {
    Ok(match action {
        Action::Step(input) => match step_for(ruleset, state, input) {
            Ok(events) => Outcome::Step(events.as_slice().to_vec()),
            Err(error) => Outcome::Rejected(error),
        },
        Action::Spawn { slot, pos, heading } => {
            match spawn_ship_for(ruleset, state, usize::from(*slot), *pos, *heading) {
                Ok(handle) => Outcome::Spawn(handle),
                Err(error) => Outcome::Rejected(error),
            }
        }
        Action::Reset(replacement) => {
            validate_state_for(ruleset, replacement)?;
            *state = **replacement;
            Outcome::Reset
        }
    })
}

impl Replay {
    pub fn ruleset(&self) -> Ruleset {
        self.ruleset
    }
    pub fn initial(&self) -> &State {
        &self.initial
    }
    pub fn final_state(&self) -> &State {
        &self.final_state
    }
    pub fn records(&self) -> &[Record] {
        &self.records
    }
    pub fn verify(&self) -> Result<State> {
        let mut player = Player::new(self);
        while player.advance()?.is_some() {}
        Ok(*player.state())
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.verify()?;
        let version = match self.ruleset {
            Ruleset::LegacyV1 => 1,
            Ruleset::ArenaV2 => 2,
        };
        let mut out = codec::header(MAGIC, version, self.ruleset);
        codec::put_state(&mut out, &self.initial);
        out.extend((self.records.len() as u32).to_le_bytes());
        for record in &self.records {
            put_action(&mut out, &record.action, self.ruleset);
            put_outcome(&mut out, &record.outcome)?;
            out.extend(record.state_digest);
            if out.len() + codec::STATE_BYTES + codec::CHECKSUM_BYTES > MAX_REPLAY_BYTES {
                return Err(Error::Limit("replay exceeds 64 MiB"));
            }
        }
        codec::put_state(&mut out, &self.final_state);
        Ok(codec::seal(out))
    }
    /// Decodes and checks file integrity. Call verify() or advance a Player to
    /// establish agreement with the simulation; a checksum alone is not that.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_REPLAY_BYTES {
            return Err(Error::Limit("replay exceeds 64 MiB"));
        }
        let (mut r, version, ruleset) = codec::open(bytes, MAGIC, &[1, 2])?;
        if version
            != match ruleset {
                Ruleset::LegacyV1 => 1,
                Ruleset::ArenaV2 => 2,
            }
        {
            return Err(Error::Format("replay version and ruleset disagree"));
        }
        let initial = r.state(ruleset)?;
        let count = r.u32()? as usize;
        if count > MAX_RECORDS {
            return Err(Error::Limit("too many actions"));
        }
        // The smallest record is a rejected spawn (46 bytes). Do not allocate
        // from an untrusted count until the file can at least contain it.
        if count > r.remaining().saturating_sub(codec::STATE_BYTES) / 46 {
            return Err(Error::Format("action count exceeds remaining data"));
        }
        let mut records = Vec::with_capacity(count);
        for _ in 0..count {
            let action = read_action(&mut r, ruleset)?;
            let outcome = read_outcome(&mut r)?;
            if !matches!(
                (&action, &outcome),
                (Action::Step(_), Outcome::Step(_) | Outcome::Rejected(_))
                    | (
                        Action::Spawn { .. },
                        Outcome::Spawn(_) | Outcome::Rejected(_)
                    )
                    | (Action::Reset(_), Outcome::Reset)
            ) {
                return Err(Error::Format("action/outcome kind mismatch"));
            }
            records.push(Record {
                action,
                outcome,
                state_digest: r.bytes()?,
            });
        }
        let final_state = r.state(ruleset)?;
        r.finished()?;
        Ok(Self {
            ruleset,
            initial,
            records,
            final_state,
        })
    }
}

pub struct Player<'a> {
    replay: &'a Replay,
    state: State,
    cursor: usize,
}
impl<'a> Player<'a> {
    pub fn ruleset(&self) -> Ruleset {
        self.replay.ruleset
    }
    pub fn new(replay: &'a Replay) -> Self {
        Self {
            replay,
            state: replay.initial,
            cursor: 0,
        }
    }
    pub fn state(&self) -> &State {
        &self.state
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn next_record(&self) -> Option<&'a Record> {
        self.replay.records.get(self.cursor)
    }
    pub fn is_finished(&self) -> bool {
        self.cursor == self.replay.records.len()
    }
    pub fn rewind(&mut self) {
        self.state = self.replay.initial;
        self.cursor = 0;
    }
    pub fn advance(&mut self) -> Result<Option<&'a Outcome>> {
        let ordinal = self.cursor + 1;
        let Some(record) = self.replay.records.get(self.cursor) else {
            if self.state != self.replay.final_state {
                return Err(Error::Divergence {
                    record: ordinal,
                    detail: "final checkpoint differs".into(),
                });
            }
            return Ok(None);
        };
        let mut candidate = self.state;
        let actual = execute(self.replay.ruleset, &mut candidate, &record.action)?;
        if actual != record.outcome {
            return Err(Error::Divergence {
                record: ordinal,
                detail: format!("outcome: expected {:?}, got {actual:?}", record.outcome),
            });
        }
        let digest = state_digest(&candidate);
        if digest != record.state_digest {
            return Err(Error::Divergence {
                record: ordinal,
                detail: format!(
                    "state: expected {}, got {}",
                    digest_hex(&record.state_digest),
                    digest_hex(&digest)
                ),
            });
        }
        if ordinal == self.replay.records.len() && candidate != self.replay.final_state {
            return Err(Error::Divergence {
                record: ordinal + 1,
                detail: "final checkpoint differs".into(),
            });
        }
        self.state = candidate;
        self.cursor += 1;
        Ok(Some(&record.outcome))
    }
    /// Seeking is transactional, including when a corrupt action is encountered.
    pub fn seek(&mut self, record: usize) -> Result<()> {
        if record > self.replay.records.len() {
            return Err(Error::Format("seek beyond replay"));
        }
        let mut candidate = Self::new(self.replay);
        for _ in 0..record {
            candidate.advance()?;
        }
        if candidate.is_finished() {
            candidate.advance()?;
        }
        *self = candidate;
        Ok(())
    }
}

fn put_action(out: &mut Vec<u8>, action: &Action, ruleset: Ruleset) {
    match action {
        Action::Step(joint) => {
            out.push(0);
            for i in joint.ships {
                out.extend(i.turn.to_le_bytes());
                out.extend(i.thrust.to_le_bytes());
                out.push(u8::from(i.fire));
                if ruleset == Ruleset::ArenaV2 {
                    out.push(u8::from(i.brake));
                }
            }
        }
        Action::Spawn { slot, pos, heading } => {
            out.push(1);
            out.push(*slot);
            out.extend(pos.x.to_le_bytes());
            out.extend(pos.y.to_le_bytes());
            out.extend(heading.to_le_bytes());
        }
        Action::Reset(state) => {
            out.push(2);
            codec::put_state(out, state);
        }
    }
}

fn read_action(r: &mut Reader<'_>, ruleset: Ruleset) -> Result<Action> {
    match r.u8()? {
        0 => {
            let mut input = JointInput::default();
            for i in &mut input.ships {
                *i = ShipInput {
                    turn: r.i32()?,
                    thrust: r.i32()?,
                    fire: r.boolean()?,
                    brake: if ruleset == Ruleset::ArenaV2 {
                        r.boolean()?
                    } else {
                        false
                    },
                };
            }
            Ok(Action::Step(input))
        }
        1 => Ok(Action::Spawn {
            slot: r.u8()?,
            pos: Vec2 {
                x: r.i32()?,
                y: r.i32()?,
            },
            heading: r.u16()?,
        }),
        2 => Ok(Action::Reset(Box::new(r.state(ruleset)?))),
        _ => Err(Error::Format("unknown action tag")),
    }
}

fn error_tag(e: StepError) -> u8 {
    match e {
        StepError::InvalidTurn => 0,
        StepError::InvalidThrust => 1,
        StepError::EventOverflow => 2,
        StepError::InvalidSlot => 3,
        StepError::Occupied => 4,
        StepError::GenerationExhausted => 5,
    }
}
fn read_error(r: &mut Reader<'_>) -> Result<StepError> {
    match r.u8()? {
        0 => Ok(StepError::InvalidTurn),
        1 => Ok(StepError::InvalidThrust),
        2 => Ok(StepError::EventOverflow),
        3 => Ok(StepError::InvalidSlot),
        4 => Ok(StepError::Occupied),
        5 => Ok(StepError::GenerationExhausted),
        _ => Err(Error::Format("unknown simulation error tag")),
    }
}

fn put_outcome(out: &mut Vec<u8>, outcome: &Outcome) -> Result<()> {
    match outcome {
        Outcome::Step(events) => {
            if events.len() > EVENT_CAPACITY {
                return Err(Error::Format("event count exceeds capacity"));
            }
            out.push(0);
            out.extend((events.len() as u16).to_le_bytes());
            for e in events {
                match *e {
                    Event::Spawned { owner, projectile } => {
                        out.push(0);
                        codec::put_owner(out, owner);
                        codec::put_projectile_id(out, projectile);
                    }
                    Event::Expired(p) => {
                        out.push(1);
                        codec::put_projectile_id(out, p);
                    }
                    Event::Cooldown(s) => {
                        out.push(2);
                        codec::put_owner(out, s);
                    }
                    Event::NoCapacity(s) => {
                        out.push(3);
                        codec::put_owner(out, s);
                    }
                    Event::Hit { projectile, target } => {
                        out.push(4);
                        codec::put_projectile_id(out, projectile);
                        codec::put_owner(out, target);
                    }
                    Event::Destroyed(s) => {
                        out.push(5);
                        codec::put_owner(out, s);
                    }
                    Event::ScoreChanged { player, score } => {
                        out.push(6);
                        out.push(player.get() as u8);
                        out.extend(score.to_le_bytes());
                    }
                    Event::None => {
                        return Err(Error::Format("unused event in active event prefix"))
                    }
                }
            }
        }
        Outcome::Spawn(h) => {
            out.push(1);
            codec::put_owner(out, *h);
        }
        Outcome::Reset => out.push(2),
        Outcome::Rejected(e) => {
            out.push(3);
            out.push(error_tag(*e));
        }
    }
    Ok(())
}

fn read_outcome(r: &mut Reader<'_>) -> Result<Outcome> {
    match r.u8()? {
        0 => {
            let count = usize::from(r.u16()?);
            if count > EVENT_CAPACITY {
                return Err(Error::Format("event count exceeds capacity"));
            }
            let mut events = Vec::with_capacity(count);
            for _ in 0..count {
                events.push(match r.u8()? {
                    0 => Event::Spawned {
                        owner: r.owner()?,
                        projectile: r.projectile_id()?,
                    },
                    1 => Event::Expired(r.projectile_id()?),
                    2 => Event::Cooldown(r.owner()?),
                    3 => Event::NoCapacity(r.owner()?),
                    4 => Event::Hit {
                        projectile: r.projectile_id()?,
                        target: r.owner()?,
                    },
                    5 => Event::Destroyed(r.owner()?),
                    6 => Event::ScoreChanged {
                        player: r.slot()?,
                        score: r.i32()?,
                    },
                    _ => return Err(Error::Format("unknown event tag")),
                });
            }
            Ok(Outcome::Step(events))
        }
        1 => Ok(Outcome::Spawn(r.owner()?)),
        2 => Ok(Outcome::Reset),
        3 => Ok(Outcome::Rejected(read_error(r)?)),
        _ => Err(Error::Format("unknown outcome tag")),
    }
}
