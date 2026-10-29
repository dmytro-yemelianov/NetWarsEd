//! Match navigation and audio preferences, independent of graphics/input APIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Playing,
    Paused,
    Finished,
    Controls,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Resume,
    Restart,
    Sound,
    Volume,
    Controls,
    Back,
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    None,
    Resume,
    Restart,
    Quit,
}

pub struct Menu {
    pub screen: Screen,
    pub selected: usize,
    pub muted: bool,
    pub volume: u8,
    back: Screen,
}
impl Menu {
    pub fn new(playing: bool) -> Self {
        Self {
            screen: if playing {
                Screen::Playing
            } else {
                Screen::Title
            },
            selected: 0,
            muted: false,
            volume: 50,
            back: Screen::Title,
        }
    }
    pub fn is_playing(&self) -> bool {
        self.screen == Screen::Playing
    }
    pub fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.selected = 0;
    }
    pub fn items(&self, replay: bool, can_resume: bool) -> Vec<(Action, String)> {
        if self.screen == Screen::Playing {
            return vec![];
        }
        if self.screen == Screen::Controls {
            return vec![(Action::Back, "BACK".into())];
        }
        let mut items = Vec::new();
        if self.screen == Screen::Paused && can_resume {
            items.push((
                Action::Resume,
                if replay {
                    "RESUME REPLAY"
                } else {
                    "RESUME MATCH"
                }
                .into(),
            ));
        }
        items.push((
            Action::Restart,
            if replay {
                "REPLAY AGAIN"
            } else if self.screen == Screen::Title {
                "START MATCH"
            } else {
                "NEW MATCH"
            }
            .into(),
        ));
        items.push((
            Action::Sound,
            format!("SOUND  {}", if self.muted { "OFF" } else { "ON" }),
        ));
        items.push((Action::Volume, format!("VOLUME  {}%", self.volume)));
        items.push((Action::Controls, "CONTROLS".into()));
        items.push((Action::Quit, "QUIT".into()));
        items
    }
    pub fn navigate(&mut self, direction: i32, count: usize) {
        if count > 0 {
            self.selected =
                (self.selected as i64 + i64::from(direction)).rem_euclid(count as i64) as usize;
        }
    }
    pub fn adjust_volume(&mut self, direction: i8) {
        self.volume = (i16::from(self.volume) + i16::from(direction) * 10).clamp(0, 100) as u8;
    }
    pub fn choose(&mut self, action: Action) -> Intent {
        match action {
            Action::Resume => Intent::Resume,
            Action::Restart => Intent::Restart,
            Action::Quit => Intent::Quit,
            Action::Sound => {
                self.muted = !self.muted;
                Intent::None
            }
            Action::Volume => {
                self.volume = if self.volume >= 100 {
                    0
                } else {
                    self.volume + 10
                };
                Intent::None
            }
            Action::Controls => {
                self.back = self.screen;
                self.show(Screen::Controls);
                Intent::None
            }
            Action::Back => {
                self.show(self.back);
                Intent::None
            }
        }
    }
    pub fn escape(&mut self) -> Intent {
        match self.screen {
            Screen::Playing => {
                self.show(Screen::Paused);
                Intent::None
            }
            Screen::Paused => Intent::Resume,
            Screen::Controls => self.choose(Action::Back),
            Screen::Title | Screen::Finished => Intent::Quit,
        }
    }
}
