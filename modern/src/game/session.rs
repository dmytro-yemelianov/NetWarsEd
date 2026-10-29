//! Mutually exclusive runtime sessions and their owned clocks/worlds.
use crate::{clock60::FixedClock60, mission60::Mission60, practice60::Practice60};

pub(super) enum Session {
    Legacy,
    Mission(Box<MissionSession>),
    Practice(Box<PracticeSession>),
}

#[derive(Default)]
pub(super) struct MissionSession {
    pub(super) world: Option<Mission60>,
    pub(super) clock: FixedClock60,
}

pub(super) struct PracticeSession {
    pub(super) world: Practice60,
    pub(super) clock: FixedClock60,
    pub(super) ticks: u64,
}

impl Session {
    pub(super) fn is_mission(&self) -> bool {
        matches!(self, Self::Mission(_))
    }

    pub(super) fn is_practice(&self) -> bool {
        matches!(self, Self::Practice(_))
    }

    pub(super) fn mission(&self) -> Option<&MissionSession> {
        match self {
            Self::Mission(session) => Some(session),
            Self::Legacy | Self::Practice(_) => None,
        }
    }

    pub(super) fn mission_mut(&mut self) -> Option<&mut MissionSession> {
        match self {
            Self::Mission(session) => Some(session),
            Self::Legacy | Self::Practice(_) => None,
        }
    }

    #[cfg(test)]
    pub(super) fn practice(&self) -> Option<&PracticeSession> {
        match self {
            Self::Practice(session) => Some(session),
            Self::Legacy | Self::Mission(_) => None,
        }
    }

    pub(super) fn practice_mut(&mut self) -> Option<&mut PracticeSession> {
        match self {
            Self::Practice(session) => Some(session),
            Self::Legacy | Self::Mission(_) => None,
        }
    }

    pub(super) fn reset_mission_clock(&mut self) {
        if let Some(session) = self.mission_mut() {
            session.clock.reset();
        }
    }
}
