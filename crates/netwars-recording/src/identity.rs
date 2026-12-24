use netwars_ir::combat::{Ruleset, State};
use sha2::{Digest as _, Sha256};
use std::sync::OnceLock;

pub type Digest = [u8; 32];

// Identity of the frozen v1 generator, confirmed by the committed v1 fixture.
pub const LEGACY_V1_DIGEST: Digest = [
    0x14, 0xaf, 0x90, 0x53, 0xa1, 0x47, 0x3e, 0xe9, 0x84, 0x07, 0x3a, 0x71, 0xd7, 0x47, 0xb5, 0x75,
    0x31, 0x5a, 0xa8, 0x0c, 0x72, 0x3b, 0x0c, 0x04, 0x75, 0xd6, 0x61, 0x54, 0xb3, 0x78, 0x24, 0x88,
];

pub fn profile_digest_for(ruleset: Ruleset) -> Digest {
    match ruleset {
        Ruleset::LegacyV1 => LEGACY_V1_DIGEST,
        Ruleset::ArenaV2 => profile_digest(),
    }
}

pub(crate) fn identify(file: Digest) -> crate::Result<Ruleset> {
    if file == LEGACY_V1_DIGEST {
        Ok(Ruleset::LegacyV1)
    } else if file == profile_digest() {
        Ok(Ruleset::ArenaV2)
    } else {
        Err(crate::Error::ProfileMismatch {
            file,
            engine: profile_digest(),
        })
    }
}

/// Conservative compatibility identity: any generated-code/profile edit changes
/// it. CRLF checkouts normalize to LF before hashing. This is not a signature.
pub fn profile_digest() -> Digest {
    static VALUE: OnceLock<Digest> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let mut hash = Sha256::new();
        hash.update(b"netwars/modern-ir/compiled-rules/v1\0");
        for source in [
            include_bytes!("../../netwars-ir/src/lib.rs").as_slice(),
            include_bytes!("../../netwars-ir/src/combat.rs").as_slice(),
            include_bytes!("../../../profiles/modern-ir.yaml").as_slice(),
        ] {
            let normalized: Vec<_> = source
                .iter()
                .enumerate()
                .filter_map(|(i, &b)| {
                    if b == b'\r' && source.get(i + 1) == Some(&b'\n') {
                        None
                    } else {
                        Some(b)
                    }
                })
                .collect();
            hash.update((normalized.len() as u64).to_le_bytes());
            hash.update(normalized);
        }
        hash.finalize().into()
    })
}

pub fn state_digest(state: &State) -> Digest {
    let mut hash = Sha256::new();
    hash.update(b"netwars/modern-ir/state/v1\0");
    let mut payload = Vec::with_capacity(crate::codec::STATE_BYTES);
    crate::codec::put_state(&mut payload, state);
    hash.update(payload);
    hash.finalize().into()
}

pub fn digest_hex(digest: &Digest) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for byte in digest {
        write!(out, "{byte:02x}").expect("writing to String");
    }
    out
}

pub(crate) fn checksum(bytes: &[u8]) -> Digest {
    Sha256::digest(bytes).into()
}
