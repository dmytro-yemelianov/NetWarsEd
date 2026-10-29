//! Integer 60 Hz scheduler and original-time action cadence.
use std::time::Duration;

pub const SIMULATION_HZ: u128 = 60;
pub const NANOS_PER_SECOND: u128 = 1_000_000_000;

/// Timestamp cadence for actions whose original period remains meaningful,
/// such as spawn quotas and shot decisions. The simulation still steps at 60 Hz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReferencePulse60 {
    phase: u32,
    tick: u16,
}

impl ReferencePulse60 {
    pub fn step(&mut self) -> bool {
        self.phase += crate::time60::DOS_INTERVAL_NUMERATOR as u32;
        if self.phase >= crate::time60::DOS_INTERVAL_DENOMINATOR as u32 {
            self.phase -= crate::time60::DOS_INTERVAL_DENOMINATOR as u32;
            self.tick = self.tick.wrapping_add(1);
            true
        } else {
            false
        }
    }

    pub fn tick(&self) -> u16 {
        self.tick
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedClock60 {
    phase: u128,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickBatch {
    pub steps: u32,
    pub dropped: u128,
}

impl FixedClock60 {
    /// Accumulate wall time exactly and limit catch-up work to `max_steps`.
    /// Excess full ticks are dropped; the fractional phase is retained.
    pub fn advance(&mut self, elapsed: Duration, max_steps: u32) -> TickBatch {
        let elapsed_units = elapsed.as_nanos() * SIMULATION_HZ + self.phase;
        let due = elapsed_units / NANOS_PER_SECOND;
        self.phase = elapsed_units % NANOS_PER_SECOND;
        let steps = due.min(u128::from(max_steps)) as u32;
        TickBatch {
            steps,
            dropped: due - u128::from(steps),
        }
    }

    pub fn phase(&self) -> u128 {
        self.phase
    }

    pub fn reset(&mut self) {
        self.phase = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_is_exactly_sixty_ticks_without_float_drift() {
        let mut clock = FixedClock60::default();
        let mut ticks = 0u32;
        for _ in 0..1_000 {
            let result = clock.advance(Duration::from_millis(1), 60);
            ticks += result.steps;
            assert_eq!(result.dropped, 0);
        }
        assert_eq!(ticks, 60);
        assert_eq!(clock.phase(), 0);
    }

    #[test]
    fn catchup_limit_discards_whole_ticks_but_preserves_phase() {
        let mut clock = FixedClock60::default();
        let result = clock.advance(Duration::from_millis(175), 3);
        assert_eq!(
            result,
            TickBatch {
                steps: 3,
                dropped: 7
            }
        );
        assert_eq!(clock.phase(), NANOS_PER_SECOND / 2);
        let result = clock.advance(Duration::from_millis(25), 3);
        assert_eq!(
            result,
            TickBatch {
                steps: 2,
                dropped: 0
            }
        );
        assert_eq!(clock.phase(), 0);
    }

    #[test]
    fn enormous_duration_does_not_overflow() {
        let mut clock = FixedClock60::default();
        let elapsed = Duration::new(u64::MAX, 999_999_999);
        let result = clock.advance(elapsed, 8);
        assert_eq!(result.steps, 8);
        assert_eq!(
            result.dropped + u128::from(result.steps),
            elapsed.as_nanos() * 60 / NANOS_PER_SECOND
        );
        assert!(clock.phase() < NANOS_PER_SECOND);
    }

    #[test]
    fn action_clock_tracks_original_bios_time_without_making_it_the_simulation_rate() {
        let mut clock = ReferencePulse60::default();
        let mut pulses = 0u64;
        for step in 1..=100_000u64 {
            pulses += u64::from(clock.step());
            assert_eq!(pulses, step * 59_659 / 196_608);
        }
        assert_eq!(clock.tick(), pulses as u16);
    }
}
