//! Binary angular measure: 65536 units per full turn.
//!
//! The table index is `bam >> 6`, which maps u16 into 0..=1023 by
//! construction, so the lookup is total without a bounds check.

use crate::fx::Fx;
use crate::sintable::SIN_TABLE;

pub type Bam = u16;

pub const BAM_FULL_TURN: u32 = 65536;
pub const BAM_QUARTER: Bam = 16384;

pub fn bam_add(a: Bam, b: Bam) -> Bam {
    let sum: u32 = (a as u32) + (b as u32);
    (sum % BAM_FULL_TURN) as Bam
}

pub fn bam_sin(a: Bam) -> Fx {
    // a >> 6 is in 0..=1023 for every u16, so this index is always in range.
    let index: usize = (a >> 6) as usize;
    SIN_TABLE[index]
}

pub fn bam_cos(a: Bam) -> Fx {
    bam_sin(bam_add(a, BAM_QUARTER))
}
