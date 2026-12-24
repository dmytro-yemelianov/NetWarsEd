//! Single-player DOS title menu state and input handling.

pub const LABELS: [&str; 4] = ["G_ame", "C_ontrols", "S_ound", "Gr_aphics"];
pub const ITEMS: [&[&str]; 4] = [
    &["Start new game", "Exit this mode"],
    &["Keyboard", "Normal Mouse", "Reversed Mouse"],
    &["None", "PC Speaker"],
    &["Lines", "Polygons"],
];
pub const MENU_X: [i16; 4] = [16, 72, 160, 224];
pub const LABEL_WIDTH: [i16; 4] = [48, 80, 56, 80];
pub const POPUP_WIDTH: [i16; 4] = [128, 128, 96, 80];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassicMenu {
    pub open: bool,
    pub group: usize,
    pub item: usize,
    pub selected: [[bool; 3]; 4],
    pub mouse_enabled: bool,
    pub mouse_reversed: bool,
    pub sound_enabled: bool,
    pub sound_aux: bool,
    pub wireframe: bool,
}

impl Default for ClassicMenu {
    fn default() -> Self {
        Self {
            open: false,
            group: 0,
            item: 0,
            selected: [
                [false; 3],
                [true, false, false],
                [false, true, false],
                [false, true, false],
            ],
            mouse_enabled: false,
            mouse_reversed: false,
            sound_enabled: true,
            sound_aux: false,
            wireframe: false,
        }
    }
}

impl ClassicMenu {
    /// Process one original menu update. Returns an unconsumed DOS key code.
    pub fn step(&mut self, mut key: i16, cursor: (i16, i16), mut click: bool) -> i16 {
        if (0..256).contains(&key) {
            key = (key as u8).to_ascii_uppercase() as i16;
        }
        for group in 0..4 {
            let hotkey = [b'G', b'C', b'S', b'R'][group] as i16;
            let left = MENU_X[group] - 16;
            if key == hotkey
                || (click
                    && cursor.0 > left
                    && cursor.0 < MENU_X[group] + LABEL_WIDTH[group]
                    && cursor.1 < 11)
            {
                click = false;
                key = 0;
                self.open = true;
                self.group = group;
                self.item = 0;
            }
        }
        if self.open {
            let left = MENU_X[self.group] - 16;
            let right = MENU_X[self.group] + POPUP_WIDTH[self.group];
            let bottom = 11 + ITEMS[self.group].len() as i16 * 12;
            if cursor.0 > left && cursor.0 < right && cursor.1 > 11 && cursor.1 < bottom {
                self.item = ((cursor.1 - 11) / 12) as usize;
            }
            if click {
                key = if cursor.1 < 11 && cursor.0 > 320 {
                    0x3b00
                } else if cursor.0 > left && cursor.0 < right && cursor.1 > 11 && cursor.1 < bottom
                {
                    13
                } else {
                    27
                };
            }
            if key == 27 {
                self.open = false;
                key = 0;
            }
            if key == 13 || key == 32 {
                if key == 13 {
                    self.open = false;
                }
                key = 0;
                self.selected[self.group] = [false; 3];
                self.selected[self.group][self.item] = true;
                match (self.group, self.item) {
                    (0, 0) => {
                        self.selected[0][0] = false;
                        key = 13;
                    }
                    (0, 1) => {
                        self.selected[0][1] = false;
                        key = 27;
                    }
                    (1, 0) => self.mouse_enabled = false,
                    (1, 1) => {
                        self.mouse_enabled = true;
                        self.mouse_reversed = false;
                    }
                    (1, 2) => {
                        self.mouse_enabled = true;
                        self.mouse_reversed = true;
                    }
                    (2, 0) => {
                        self.sound_aux = false;
                        self.sound_enabled = false;
                    }
                    (2, 1) => self.sound_enabled = true,
                    (3, 0) => self.wireframe = true,
                    (3, 1) => self.wireframe = false,
                    _ => unreachable!(),
                }
            }
            match key {
                0x4800 => {
                    key = 0;
                    self.item = self.item.saturating_sub(1);
                }
                0x5000 => {
                    key = 0;
                    self.item = (self.item + 1).min(ITEMS[self.group].len() - 1);
                }
                0x4d00 => {
                    key = 0;
                    if self.group < 3 {
                        self.group += 1;
                        self.item = 0;
                    }
                }
                0x4b00 => {
                    key = 0;
                    if self.group > 0 {
                        self.group -= 1;
                        self.item = 0;
                    }
                }
                _ => {}
            }
        } else if click && cursor.1 < 11 && cursor.0 > 320 {
            key = 0x3b00;
        }
        key
    }
}
