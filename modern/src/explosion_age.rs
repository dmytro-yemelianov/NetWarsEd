use crate::time60::FractionalStepper;

/// Q16 presentation age without changing the original integer game state.
pub(crate) fn visual_age_q16(age: i16, fraction: &FractionalStepper) -> u32 {
    let whole = u32::from(age.max(0) as u16) << 16;
    let fractional_q16 =
        fraction.remainder().max(0) * (1 << 16) / crate::time60::DOS_INTERVAL_DENOMINATOR;
    whole + fractional_q16 as u32
}
