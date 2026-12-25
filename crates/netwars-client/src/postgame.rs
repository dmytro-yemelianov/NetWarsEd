//! Single-player postgame and level-selection input state.
use netwars_spatial::{
    edit_initials, select_level, step_interstage_model, step_stage_intro, Basis, Flight,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostGameScreen {
    Initials,
    Title,
    Scores,
    SelectLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PostGameAction {
    None,
    InitialsCommitted { slot: usize, name: [u8; 4] },
    StartLevel(i16),
}

pub struct PostGame {
    pub screen: PostGameScreen,
    pub initials: Vec<u8>,
    pub score_slot: Option<usize>,
    pub level: i16,
    pub(crate) selector_model_basis: Basis,
    pub(crate) selector_observer: Flight,
    menu_screen: PostGameScreen,
    menu_ticks: i16,
    menu_phase: f64,
}

impl PostGame {
    pub fn new(score_slot: Option<usize>) -> Self {
        assert!(score_slot.is_none_or(|slot| slot < 10));
        Self {
            screen: if score_slot.is_some() {
                PostGameScreen::Initials
            } else {
                PostGameScreen::Scores
            },
            initials: Vec::new(),
            score_slot,
            level: 0,
            selector_model_basis: Basis::default(),
            selector_observer: Flight::default(),
            menu_screen: PostGameScreen::Scores,
            menu_ticks: 0,
            menu_phase: 0.0,
        }
    }

    pub fn opening() -> Self {
        let mut post = Self::new(None);
        post.screen = PostGameScreen::Title;
        post.menu_screen = PostGameScreen::Title;
        post
    }

    pub fn after_game(score_slot: Option<usize>, menu_screen: PostGameScreen) -> Self {
        let mut post = Self::new(score_slot);
        post.menu_screen = if menu_screen == PostGameScreen::Title {
            PostGameScreen::Title
        } else {
            PostGameScreen::Scores
        };
        if score_slot.is_none() {
            post.screen = post.menu_screen;
        }
        post
    }

    pub fn menu_screen(&self) -> PostGameScreen {
        self.menu_screen
    }

    /// Advance the BIOS-timer driven title/score carousel by real elapsed time.
    pub fn advance_menu(&mut self, dt: f64) {
        if !dt.is_finite() || dt < 0.0 {
            return;
        }
        let total = self.menu_phase + dt;
        if !total.is_finite() {
            return;
        }
        let step = crate::spatial::DISPLAY_STEP;
        let ticks = (total / step + 1e-12).floor() as u64;
        self.menu_phase = (total - ticks as f64 * step).max(0.0);
        if self.screen == PostGameScreen::SelectLevel {
            return;
        }
        self.menu_ticks = self.menu_ticks.wrapping_add(ticks as u16 as i16);
        if matches!(self.screen, PostGameScreen::Title | PostGameScreen::Scores) {
            let index = i16::from(self.screen == PostGameScreen::Scores);
            let (next, counter) = netwars_spatial::cycle_title_menu(index, self.menu_ticks);
            self.menu_ticks = counter;
            self.screen = if next == 0 {
                PostGameScreen::Title
            } else {
                PostGameScreen::Scores
            };
            self.menu_screen = self.screen;
        }
    }

    /// Advance one original level-selector model and observer animation frame.
    pub fn selector_frame(&mut self) {
        if matches!(
            self.screen,
            PostGameScreen::Title | PostGameScreen::SelectLevel
        ) {
            self.selector_model_basis = step_interstage_model(self.selector_model_basis);
            self.selector_observer = step_stage_intro(&self.selector_observer);
        }
    }

    pub fn selector_bases(&self) -> (Basis, Basis) {
        (self.selector_model_basis, self.selector_observer.basis)
    }

    pub fn set_selector_bases(&mut self, model: Basis, observer: Basis) {
        self.selector_model_basis = model;
        self.selector_observer.basis = observer;
    }

    /// `key` uses DOS ASCII or its extended-key word encoding.
    pub fn key(&mut self, key: i16) -> PostGameAction {
        match self.screen {
            PostGameScreen::Initials => {
                let result = edit_initials(self.initials.len() as i16, key);
                match result.action {
                    1 => self.initials.push(key as u8),
                    2 => {
                        self.initials.pop();
                    }
                    3 => {
                        let mut name = [0; 4];
                        name[..self.initials.len()].copy_from_slice(&self.initials);
                        self.screen = PostGameScreen::Scores;
                        self.menu_screen = PostGameScreen::Scores;
                        return PostGameAction::InitialsCommitted {
                            slot: self.score_slot.expect("initials require a score"),
                            name,
                        };
                    }
                    _ => {}
                }
                debug_assert_eq!(self.initials.len(), result.length as usize);
                PostGameAction::None
            }
            PostGameScreen::Title | PostGameScreen::Scores => {
                if key == 13 {
                    self.screen = PostGameScreen::SelectLevel;
                    self.level = 0;
                    self.selector_model_basis = Basis::default();
                    self.selector_observer = Flight::default();
                }
                PostGameAction::None
            }
            PostGameScreen::SelectLevel => {
                let result = select_level(self.level, key);
                self.level = result.level;
                match result.action {
                    1 => return PostGameAction::StartLevel(self.level),
                    2 => {
                        self.screen = self.menu_screen;
                        self.menu_ticks = 0;
                        // Re-entering 5419 resets the displayed object's basis;
                        // the selector's observer orientation is retained.
                        self.selector_model_basis = Basis::default();
                    }
                    _ => {}
                };
                PostGameAction::None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_cycles_after_201_interrupts_and_selector_escape_restores_menu() {
        let mut post = PostGame::opening();
        let step = crate::spatial::DISPLAY_STEP;
        post.advance_menu(step * 200.0);
        assert_eq!(post.screen, PostGameScreen::Title);
        post.advance_menu(step);
        assert_eq!(post.screen, PostGameScreen::Scores);
        post.advance_menu(step * 201.0);
        assert_eq!(post.screen, PostGameScreen::Title);
        post.advance_menu(step * 0.25);
        post.key(13);
        assert_eq!(post.screen, PostGameScreen::SelectLevel);
        post.advance_menu(step * 0.5);
        post.selector_frame();
        let observer = post.selector_observer;
        post.key(27);
        assert_eq!(post.screen, PostGameScreen::Title);
        assert_eq!(post.menu_screen(), PostGameScreen::Title);
        assert_eq!(post.selector_model_basis, Basis::default());
        assert_eq!(post.selector_observer, observer);
        post.advance_menu(step * 0.25);
        assert_eq!(post.menu_ticks, 1);
        let post = PostGame::after_game(None, PostGameScreen::Title);
        assert_eq!(post.screen, PostGameScreen::Title);
    }

    #[test]
    fn selector_animates_only_while_open_and_reinitializes_on_reentry() {
        let mut post = PostGame::new(None);
        post.selector_frame();
        assert_eq!(post.selector_model_basis, Basis::default());
        post.key(13);
        post.selector_frame();
        assert_ne!(post.selector_model_basis, Basis::default());
        assert_ne!(post.selector_observer.basis, Flight::default().basis);
        post.key(0x5000);
        assert_eq!(post.level, 1);
        post.key(27);
        post.key(13);
        assert_eq!(post.level, 0);
        assert_eq!(post.selector_model_basis, Basis::default());
        assert_eq!(post.selector_observer, Flight::default());
    }

    #[test]
    fn initials_accept_three_bytes_erase_and_commit_before_selection() {
        let mut post = PostGame::new(Some(4));
        for key in [b'A', b'B', b'C', b'D'] {
            assert_eq!(post.key(i16::from(key)), PostGameAction::None);
        }
        assert_eq!(post.initials, b"ABC");
        post.key(8);
        post.key(b'Z' as i16);
        assert_eq!(
            post.key(13),
            PostGameAction::InitialsCommitted {
                slot: 4,
                name: *b"ABZ\0"
            }
        );
        assert_eq!(post.screen, PostGameScreen::Scores);
        post.key(13);
        assert_eq!(post.screen, PostGameScreen::SelectLevel);
        for _ in 0..9 {
            post.key(0x5000);
        }
        assert_eq!(post.key(13), PostGameAction::StartLevel(7));
    }

    #[test]
    fn scene_keeps_names_aligned_with_scores_and_level_restart() {
        use crate::spatial::FlightScene;
        use netwars_spatial::{setup_mission, Input};
        let mut scene = FlightScene::mission();
        for (i, name) in scene.high_score_names.iter_mut().enumerate() {
            name[..3].fill(b'A' + i as u8);
        }
        scene.score = 2000;
        scene.shields = 0;
        scene.death_countdown = Some(0);
        scene.tick(Input::default());
        assert_eq!(scene.high_score_slot, Some(1));
        assert_eq!(scene.high_scores[..3], [2000, 2000, 3000]);
        assert_eq!(&scene.high_score_names[0], b"BBB\0");
        assert_eq!(&scene.high_score_names[1], b"\0\0\0\0");
        let mut post = PostGame::new(scene.high_score_slot);
        for key in b"XYZ" {
            post.key(i16::from(*key));
        }
        if let PostGameAction::InitialsCommitted { slot, name } = post.key(13) {
            assert!(scene.commit_high_score(slot, name));
        } else {
            panic!("expected committed initials");
        }
        scene.restart_at_level(3);
        assert_eq!(scene.mission, Some(setup_mission(3, 6)));
        assert_eq!(&scene.high_score_names[1], b"XYZ\0");
        assert_eq!(scene.high_scores[1], 2000);
        assert!(!scene.game_over);
    }
}
