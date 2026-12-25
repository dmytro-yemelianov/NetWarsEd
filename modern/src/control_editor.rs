//! The screen where the player moves and resizes the touch controls.
use crate::{
    controls::{
        Control, Controls, Preset, Profile, Screen, Spots, MAX_RADIUS, MIN_RADIUS, PROFILES,
    },
    hud60::{add_centered, add_frame, add_rect},
    properties::LOGICAL_WIDTH,
};
use netwars_client::draw::{Color, RenderBuffer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Profile(usize),
    Preset(Preset),
    Smaller,
    Larger,
    MovePanel,
    Cancel,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Editing,
    Cancelled,
    Saved,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub controls: Controls,
    selected: usize,
    /// Finger, and where it holds the selected control.
    drag: Option<(u64, (f32, f32))>,
    low: bool,
}

type Area = (f32, f32, f32, f32);
/// Low enough for two places that do not overlap, so every control can be reached.
const PANEL: (f32, f32) = (440.0, 163.0);
const TITLE: f32 = 16.0;
const ROW: f32 = 33.0;
const GAP: f32 = 3.0;

fn contains(area: Area, point: (f32, f32)) -> bool {
    (area.0..area.0 + area.2).contains(&point.0) && (area.1..area.1 + area.3).contains(&point.1)
}

fn panel(low: bool) -> Area {
    let x = (LOGICAL_WIDTH - PANEL.0) / 2.0;
    (x, if low { 167.0 } else { 2.0 }, PANEL.0, PANEL.1)
}

impl Editor {
    pub fn new(controls: Controls) -> Self {
        Self {
            controls,
            selected: 1,
            drag: None,
            low: false,
        }
    }

    fn profile(&mut self) -> &mut Profile {
        &mut self.controls.profiles[self.controls.active]
    }

    fn change(&mut self, screen: &Screen, change: impl FnOnce(&mut Spots, usize)) {
        let selected = self.selected;
        let profile = self.profile();
        let mut spots = profile.spots(screen);
        change(&mut spots, selected);
        // Keep what the player sees, not a position beyond the edge.
        let placed = screen.place(Control::ALL[selected], spots[selected]);
        spots[selected] = screen.spot(placed.center, placed.radius);
        profile.custom = Some(spots);
    }

    fn buttons(&self) -> Vec<(Action, Area, &'static str)> {
        const NAMES: [&str; PROFILES] = ["PROFILE 1", "PROFILE 2", "PROFILE 3", "PROFILE 4"];
        let (x, y, w, _) = panel(self.low);
        let (x, w) = (x + GAP, w - GAP);
        let row = |index: usize| y + TITLE + index as f32 * (ROW + GAP);
        let cell = |count: usize, index: usize, line: usize| {
            let step = w / count as f32;
            (x + index as f32 * step, row(line), step - GAP, ROW)
        };
        let mut buttons = Vec::new();
        for (index, name) in NAMES.into_iter().enumerate() {
            buttons.push((Action::Profile(index), cell(4, index, 0), name));
        }
        for (index, preset) in Preset::ALL.into_iter().enumerate() {
            buttons.push((Action::Preset(preset), cell(4, index, 1), preset.label()));
        }
        buttons.push((Action::Smaller, cell(4, 0, 2), "SMALLER"));
        buttons.push((Action::Larger, cell(4, 3, 2), "LARGER"));
        for (index, (action, label)) in [
            (Action::MovePanel, "MOVE PANEL"),
            (Action::Cancel, "CANCEL"),
            (Action::Save, "SAVE"),
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push((action, cell(3, index, 3), label));
        }
        buttons
    }

    pub fn began(&mut self, screen: &Screen, id: u64, point: (f32, f32)) -> Outcome {
        if self.drag.is_some() {
            return Outcome::Editing;
        }
        if contains(panel(self.low), point) {
            let hit = self.buttons().into_iter().find(|b| contains(b.1, point));
            return hit.map_or(Outcome::Editing, |(action, ..)| self.act(screen, action));
        }
        let placed = self.controls.place(screen);
        let nearest = (0..placed.len())
            .filter(|&i| placed[i].reach(point) <= 1.35)
            .min_by(|&a, &b| placed[a].reach(point).total_cmp(&placed[b].reach(point)));
        if let Some(index) = nearest {
            let center = placed[index].center;
            self.selected = index;
            self.drag = Some((id, (center.0 - point.0, center.1 - point.1)));
        }
        Outcome::Editing
    }

    pub fn moved(&mut self, screen: &Screen, id: u64, point: (f32, f32)) {
        let Some((_, grip)) = self.drag.filter(|(finger, _)| *finger == id) else {
            return;
        };
        let center = (point.0 + grip.0, point.1 + grip.1);
        self.change(screen, |spots, i| {
            spots[i] = screen.spot(center, spots[i].radius);
        });
    }

    pub fn ended(&mut self, screen: &Screen, id: u64) {
        if self.drag.is_none_or(|(finger, _)| finger != id) {
            return;
        }
        self.drag = None;
        // Do not cover the control that was just put down.
        let center = self.controls.place(screen)[self.selected].center;
        if contains(panel(self.low), center) && !contains(panel(!self.low), center) {
            self.low = !self.low;
        }
    }

    /// Let go, for example when the app leaves the screen.
    pub fn release(&mut self) {
        self.drag = None;
    }

    fn act(&mut self, screen: &Screen, action: Action) -> Outcome {
        match action {
            Action::Profile(index) => self.controls.active = index,
            Action::Preset(preset) => *self.profile() = Profile::new(preset),
            Action::Smaller | Action::Larger => {
                let factor = if action == Action::Larger {
                    1.1
                } else {
                    1.0 / 1.1
                };
                self.change(screen, |spots, i| {
                    spots[i].radius = (spots[i].radius * factor).clamp(MIN_RADIUS, MAX_RADIUS);
                });
            }
            Action::MovePanel => self.low = !self.low,
            Action::Cancel => return Outcome::Cancelled,
            Action::Save => return Outcome::Saved,
        }
        Outcome::Editing
    }

    /// Edge color of a control: selected, or too close to another one.
    pub fn mark(&self, screen: &Screen, index: usize) -> Option<Color> {
        let placed = self.controls.place(screen);
        let crowded = (0..placed.len()).any(|i| i != index && placed[i].overlaps(&placed[index]));
        if index == self.selected {
            Some(Color::YELLOW)
        } else {
            crowded.then_some(Color::RED)
        }
    }

    pub fn render(&self, buffer: &mut RenderBuffer, screen: &Screen) {
        // While a finger moves a control, nothing may hide it.
        if self.drag.is_some() {
            return;
        }
        let area = panel(self.low);
        let (x, y, w, h) = area;
        add_rect(buffer, x, y, w, h, Color::rgba(0.02, 0.05, 0.10, 0.92));
        add_frame(buffer, x, y, w, h, Color::CYAN);
        add_centered(
            buffer,
            "DRAG A CONTROL TO MOVE IT",
            x + w / 2.0,
            y + 13.0,
            8.0,
            Color::CYAN,
        );
        let profile = self.controls.profiles[self.controls.active];
        for (action, (x, y, w, h), label) in self.buttons() {
            let on = match action {
                Action::Profile(index) => index == self.controls.active,
                Action::Preset(preset) => profile == Profile::new(preset),
                _ => false,
            };
            let fill = if on {
                Color::rgba(0.10, 0.42, 0.55, 1.0)
            } else {
                Color::rgba(0.06, 0.18, 0.32, 1.0)
            };
            add_rect(buffer, x, y, w, h, fill);
            add_frame(buffer, x, y, w, h, Color::CYAN);
            let color = match action {
                Action::Save => Color::GREEN,
                _ => Color::WHITE,
            };
            add_centered(buffer, label, x + w / 2.0, y + h / 2.0 + 5.0, 10.0, color);
        }
        let spot = profile.spots(screen)[self.selected];
        let normal = profile.preset.spots(screen)[self.selected].radius;
        let middle = y + TITLE + 2.0 * (ROW + GAP) + ROW / 2.0;
        let name = Control::ALL[self.selected].name();
        let size = format!("SIZE {:.0}%", spot.radius / normal * 100.0);
        add_centered(buffer, name, x + w / 2.0, middle - 2.0, 10.0, Color::YELLOW);
        add_centered(
            buffer,
            &size,
            x + w / 2.0,
            middle + 13.0,
            10.0,
            Color::WHITE,
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        controls::tests::{screen, DEVICES},
        hud60::tests::{assert_text_is_clear, assert_text_is_inside},
    };

    impl Editor {
        /// Middle of the button with this label.
        pub(crate) fn button(&self, label: &str) -> (f32, f32) {
            let buttons = self.buttons();
            let (_, (x, y, w, h), _) = buttons.iter().find(|b| b.2 == label).unwrap();
            (x + w / 2.0, y + h / 2.0)
        }
    }

    fn press(editor: &mut Editor, screen: &Screen, label: &str) -> Outcome {
        let point = editor.button(label);
        let outcome = editor.began(screen, 7, point);
        editor.ended(screen, 7);
        outcome
    }

    #[test]
    fn dragging_moves_one_control_and_keeps_it_on_the_screen() {
        for device in DEVICES {
            let screen = screen(device);
            let mut editor = Editor::new(Controls::default());
            let before = editor.controls.place(&screen);
            let fire = before[1].center;
            // Hold it off center: it must not jump to the finger.
            editor.began(&screen, 1, (fire.0 + 5.0, fire.1 - 4.0));
            editor.moved(&screen, 2, (0.0, 0.0));
            assert_eq!(editor.controls, Controls::default(), "a different finger");
            editor.moved(&screen, 1, (fire.0 - 25.0, fire.1 - 14.0));
            let after = editor.controls.place(&screen);
            assert!((after[1].center.0 - (fire.0 - 30.0)).abs() < 0.01);
            assert!((after[1].center.1 - (fire.1 - 10.0)).abs() < 0.01);
            for i in [0, 2, 3, 4, 5] {
                assert_eq!(after[i], before[i]);
            }
            editor.moved(&screen, 1, (-5_000.0, 5_000.0));
            let corner = editor.controls.place(&screen)[1];
            editor.ended(&screen, 1);
            // Dragging back in responds at once: the overshoot is not stored.
            let spot = editor.controls.profiles[0].custom.unwrap()[1];
            assert!((spot.x - corner.radius).abs() < 0.01 && spot.y < 350.0);
        }
    }

    #[test]
    fn sizes_profiles_and_presets_are_independent() {
        let screen = screen(DEVICES[3]);
        let mut editor = Editor::new(Controls::default());
        let radius = |editor: &Editor| editor.controls.place(&screen)[1].radius;
        let normal = radius(&editor);
        press(&mut editor, &screen, "LARGER");
        assert!((radius(&editor) / normal - 1.1).abs() < 0.001);
        for _ in 0..40 {
            press(&mut editor, &screen, "SMALLER");
        }
        assert_eq!(radius(&editor), MIN_RADIUS);
        press(&mut editor, &screen, "PROFILE 3");
        assert_eq!(editor.controls.profiles[2], Profile::new(Preset::Big));
        press(&mut editor, &screen, "LEFTY");
        assert_eq!(
            editor.controls.profiles[2],
            Profile::new(Preset::LeftHanded)
        );
        press(&mut editor, &screen, "PROFILE 1");
        assert_eq!(radius(&editor), MIN_RADIUS);
        press(&mut editor, &screen, "STANDARD");
        assert_eq!(radius(&editor), normal);
        assert_eq!(press(&mut editor, &screen, "CANCEL"), Outcome::Cancelled);
        assert_eq!(press(&mut editor, &screen, "SAVE"), Outcome::Saved);
    }

    #[test]
    fn the_panel_never_traps_a_control() {
        for device in DEVICES {
            let screen = screen(device);
            for preset in Preset::ALL {
                for control in 0..Control::ALL.len() {
                    let mut editor = Editor::new(Controls::default());
                    *editor.profile() = Profile::new(preset);
                    let center = editor.controls.place(&screen)[control].center;
                    if contains(panel(editor.low), center) {
                        press(&mut editor, &screen, "MOVE PANEL");
                    }
                    editor.began(&screen, 1, center);
                    assert_eq!(editor.selected, control, "{device:?} {preset:?}");
                    // Drop it in the middle: the panel gives way if it can.
                    editor.moved(&screen, 1, (320.0, 60.0));
                    editor.ended(&screen, 1);
                    assert!(!contains(panel(editor.low), (320.0, 60.0)));
                }
            }
        }
    }

    #[test]
    fn panel_text_fits_in_both_places() {
        for low in [false, true] {
            for selected in 0..Control::ALL.len() {
                let mut editor = Editor::new(Controls::default());
                (editor.low, editor.selected) = (low, selected);
                let mut buffer = RenderBuffer::new();
                editor.render(&mut buffer, &screen(DEVICES[0]));
                assert_text_is_clear(&buffer, "editor");
                assert_text_is_inside(&buffer, panel(low));
                for (_, (_, _, w, _), label) in editor.buttons() {
                    assert!(label.len() as f32 * 10.0 <= w - 4.0, "{label}");
                }
            }
        }
    }
}
