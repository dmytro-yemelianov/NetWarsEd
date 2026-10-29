use crate::{
    identity::{checksum, identify},
    profile_digest_for, validate_state_for, Error, Result,
};
use netwars_ir::combat::*;

pub(crate) const HEADER_BYTES: usize = 8 + 2 + 32;
pub(crate) const STATE_BYTES: usize = 4 + MAX_SHIPS * (4 + 29) + MAX_PROJECTILES * 28;
pub(crate) const CHECKSUM_BYTES: usize = 32;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }
    pub fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self
            .cursor
            .checked_add(N)
            .ok_or(Error::Format("offset overflow"))?;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or(Error::Format("truncated data"))?;
        let mut out = [0; N];
        out.copy_from_slice(slice);
        self.cursor = end;
        Ok(out)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes::<1>()?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }
    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_le_bytes(self.bytes()?))
    }
    pub fn boolean(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Format("noncanonical boolean")),
        }
    }
    pub fn slot(&mut self) -> Result<ShipIndex> {
        ShipIndex::new(usize::from(self.u8()?)).ok_or(Error::Format("player slot out of range"))
    }
    pub fn owner(&mut self) -> Result<ShipHandle> {
        Ok(ShipHandle {
            slot: self.slot()?,
            generation: self.u32()?,
        })
    }
    pub fn projectile_id(&mut self) -> Result<ProjectileHandle> {
        let slot = self.u8()?;
        if usize::from(slot) >= MAX_PROJECTILES {
            return Err(Error::Format("projectile slot out of range"));
        }
        Ok(ProjectileHandle {
            slot,
            generation: self.u32()?,
        })
    }
    fn vec(&mut self) -> Result<Vec2> {
        Ok(Vec2 {
            x: self.i32()?,
            y: self.i32()?,
        })
    }
    pub fn state(&mut self, ruleset: Ruleset) -> Result<State> {
        let mut state = State {
            tick: self.u32()?,
            ..State::default()
        };
        for score in &mut state.scores {
            *score = self.i32()?;
        }
        for s in &mut state.ships {
            *s = Ship {
                alive: self.boolean()?,
                generation: self.u32()?,
                pos: self.vec()?,
                vel: self.vec()?,
                heading: self.u16()?,
                cooldown: self.u16()?,
                hp: self.i32()?,
            };
        }
        for p in &mut state.projectiles {
            *p = Projectile {
                alive: self.boolean()?,
                generation: self.u32()?,
                pos: self.vec()?,
                vel: self.vec()?,
                ttl: self.u16()?,
                owner: self.owner()?,
            };
        }
        validate_state_for(ruleset, &state)?;
        Ok(state)
    }
    pub fn finished(&self) -> Result<()> {
        if self.cursor == self.bytes.len() {
            Ok(())
        } else {
            Err(Error::Format("trailing data"))
        }
    }
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.cursor
    }
}

fn put_vec(out: &mut Vec<u8>, v: Vec2) {
    out.extend(v.x.to_le_bytes());
    out.extend(v.y.to_le_bytes());
}
pub(crate) fn put_owner(out: &mut Vec<u8>, h: ShipHandle) {
    out.push(h.slot.get() as u8);
    out.extend(h.generation.to_le_bytes());
}
pub(crate) fn put_projectile_id(out: &mut Vec<u8>, h: ProjectileHandle) {
    out.push(h.slot);
    out.extend(h.generation.to_le_bytes());
}

pub(crate) fn put_state(out: &mut Vec<u8>, s: &State) {
    // A new State field must force a codec review rather than be omitted.
    let State {
        tick,
        scores,
        ships,
        projectiles,
    } = s;
    out.extend(tick.to_le_bytes());
    for score in scores {
        out.extend(score.to_le_bytes());
    }
    for sh in ships {
        out.push(u8::from(sh.alive));
        out.extend(sh.generation.to_le_bytes());
        put_vec(out, sh.pos);
        put_vec(out, sh.vel);
        out.extend(sh.heading.to_le_bytes());
        out.extend(sh.cooldown.to_le_bytes());
        out.extend(sh.hp.to_le_bytes());
    }
    for p in projectiles {
        out.push(u8::from(p.alive));
        out.extend(p.generation.to_le_bytes());
        put_vec(out, p.pos);
        put_vec(out, p.vel);
        out.extend(p.ttl.to_le_bytes());
        put_owner(out, p.owner);
    }
}

pub(crate) fn header(magic: &[u8; 8], version: u16, ruleset: Ruleset) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(magic);
    out.extend(version.to_le_bytes());
    out.extend(profile_digest_for(ruleset));
    out
}

pub(crate) fn seal(mut bytes: Vec<u8>) -> Vec<u8> {
    let digest = checksum(&bytes);
    bytes.extend(digest);
    bytes
}

pub(crate) fn open<'a>(
    bytes: &'a [u8],
    magic: &[u8; 8],
    versions: &[u16],
) -> Result<(Reader<'a>, u16, Ruleset)> {
    if bytes.len() < HEADER_BYTES + CHECKSUM_BYTES {
        return Err(Error::Format("truncated header"));
    }
    let (body, digest) = bytes.split_at(bytes.len() - CHECKSUM_BYTES);
    if checksum(body).as_slice() != digest {
        return Err(Error::ChecksumMismatch);
    }
    let mut r = Reader::new(body);
    if &r.bytes::<8>()? != magic {
        return Err(Error::Format("wrong magic"));
    }
    let version = r.u16()?;
    if !versions.contains(&version) {
        return Err(Error::UnsupportedVersion(version));
    }
    let ruleset = identify(r.bytes()?)?;
    Ok((r, version, ruleset))
}
