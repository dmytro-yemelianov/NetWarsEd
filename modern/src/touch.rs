//! Touch controls: a floating stick, action buttons and menu taps.
//!
//! Touches become the same keys, clicks and pointer positions that the desktop
//! controls produce, so the game rules do not know about them. All positions are
//! logical pixels, which are 3/4 as wide as they are high on the display.
use crate::{
    control_editor::{Editor, Outcome},
    controls::{Control, Controls, Insets, Placed, Screen},
    hud60::{add_centered, add_frame, add_rect},
    input::Input,
    properties::{LOGICAL_HEIGHT, LOGICAL_PIXEL_WIDTH, LOGICAL_WIDTH},
};
use netwars_client::{
    classic_menu::{ClassicMenu, MENU_X},
    draw::{Color, DrawCommand, Point2D, RenderBuffer},
    spatial_controls::SteeringMode,
};
use winit::{
    event::{ElementState, MouseButton},
    keyboard::KeyCode,
};

/// What a touch means on the current screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TouchScreen {
    /// Level choice, stage introductions and results: a touch is a click.
    #[default]
    Tap,
    /// Title and scores: also a click, with a menu made for fingers.
    Title,
    Playing,
    Paused,
    Initials,
    /// Moving and resizing the controls, over any other screen.
    Editor,
}

/// Pointer position with no pitch and no yaw in the original mouse rules.
const POINTER_CENTER: (f32, f32) = (316.0, 171.0);
/// Pointer travel at full deflection. It gives the keyboard's top turn rate.
const POINTER_TRAVEL: (f32, f32) = (192.0, 96.0);

const MENU_BAR: f32 = 23.0;
const MENU_BAR_REACH: f32 = 30.0;
const MENU_CELL: f32 = LOGICAL_WIDTH / 6.0;
const MENU_ROW: (f32, f32) = (220.0, 38.0);
const MENU_LABELS: [&str; 6] = ["GAME", "CONTROLS", "SOUND", "GRAPHICS", "LAYOUT", "HELP"];
/// The cell that opens the control editor; it is not in the original menu.
const LAYOUT_CELL: usize = 4;
/// The original menu items that make sense on a touch screen, by their index.
const MENU_ITEMS: [&[(usize, &str)]; 4] = [
    &[(0, "START NEW GAME")],
    &[(1, "NORMAL UP/DOWN"), (2, "REVERSED UP/DOWN")],
    &[(1, "SOUND ON"), (0, "SOUND OFF")],
    &[(1, "SOLID SHIPS"), (0, "WIREFRAME")],
];

/// The large menu row at `index`: x, y, width and height.
fn menu_row(group: usize, index: usize) -> (f32, f32, f32, f32) {
    let x = group as f32 * MENU_CELL;
    let y = MENU_BAR + index as f32 * MENU_ROW.1;
    (x, y, MENU_ROW.0, MENU_ROW.1)
}

/// Move a tap on the large menu to the same item of the original one.
pub fn menu_cursor(point: (f32, f32), menu: &ClassicMenu) -> (f32, f32) {
    if point.1 < if menu.open { MENU_BAR } else { MENU_BAR_REACH } {
        let cell = (point.0 / MENU_CELL) as usize;
        // Right of the four menus the original bar opens the help.
        let x = MENU_X.get(cell).map_or(400.0, |x| f32::from(*x) + 10.0);
        return (x, 5.0);
    }
    if !menu.open {
        return point;
    }
    for (index, (item, _)) in MENU_ITEMS[menu.group].iter().enumerate() {
        let (x, y, w, h) = menu_row(menu.group, index);
        if (x..x + w).contains(&point.0) && (y..y + h).contains(&point.1) {
            return (
                f32::from(MENU_X[menu.group]) + 10.0,
                17.0 + *item as f32 * 12.0,
            );
        }
    }
    // Next to the menu: the original closes it.
    (600.0, 200.0)
}

/// Draw the large title menu in place of the original one.
pub fn render_menu(buffer: &mut RenderBuffer, touch: &Touch, menu: &ClassicMenu) {
    let bar = Color::rgba(0.55, 0.05, 0.05, 1.0);
    let (left, right) = touch.window.edges;
    add_rect(buffer, left, 0.0, right - left, MENU_BAR, bar);
    for (cell, label) in MENU_LABELS.iter().enumerate() {
        let x = cell as f32 * MENU_CELL;
        let w = MENU_CELL;
        if menu.open && menu.group == cell {
            add_rect(buffer, x, 0.0, w, MENU_BAR, Color::rgba(0.8, 0.1, 0.1, 1.0));
        }
        add_centered(buffer, label, x + w / 2.0, 17.0, 10.0, Color::WHITE);
    }
    if !menu.open {
        return;
    }
    let items = MENU_ITEMS[menu.group];
    for (index, (item, label)) in items.iter().enumerate() {
        let (x, y, w, h) = menu_row(menu.group, index);
        let selected = menu.selected[menu.group][*item];
        add_rect(buffer, x, y, w, h, bar);
        add_frame(buffer, x, y, w, h, Color::WHITE);
        let color = if selected {
            Color::YELLOW
        } else {
            Color::WHITE
        };
        if selected {
            let mark = Point2D::new(x + 14.0, y + h / 2.0);
            buffer.add_circle(mark, 4.0, color, true);
        }
        let text = Point2D::new(x + 28.0, y + h / 2.0 + 5.0);
        buffer.add_text(*label, text, 10.0, color);
    }
}

struct Rect {
    key: KeyCode,
    label: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn contains(&self, point: (f32, f32)) -> bool {
        (self.x..self.x + self.w).contains(&point.0) && (self.y..self.y + self.h).contains(&point.1)
    }
}

const PAUSE: [Rect; 4] = [
    pause_row(KeyCode::Escape, "RESUME", 0),
    pause_row(KeyCode::KeyM, "SOUND ON / OFF", 1),
    // No desktop key does this; `began` opens the editor.
    pause_row(KeyCode::KeyL, "EDIT CONTROLS", 2),
    pause_row(KeyCode::KeyR, "RESTART MISSION", 3),
];

const fn pause_row(key: KeyCode, label: &'static str, index: usize) -> Rect {
    Rect {
        key,
        label,
        x: 180.0,
        y: 104.0 + index as f32 * 42.0,
        w: 280.0,
        h: 38.0,
    }
}

/// Three rows of nine: the letters, then delete. The confirm bar is below.
const PAD: (f32, f32, f32, f32) = (68.0, 208.0, 56.0, 34.0);
const PAD_KEYS: &[u8; 27] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ<";
const PAD_DONE: Rect = Rect {
    key: KeyCode::Enter,
    label: "DONE",
    x: 236.0,
    y: 314.0,
    w: 168.0,
    h: 32.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Stick {
        origin: (f32, f32),
        now: (f32, f32),
        /// Travel for full deflection, in rows.
        radius: f32,
    },
    Key(KeyCode),
    /// Touched something without a held action, or started on another screen.
    Idle,
}

#[derive(Clone, Debug, Default)]
pub struct Touch {
    active: bool,
    screen: TouchScreen,
    fingers: Vec<(u64, Grip)>,
    window: Screen,
    controls: Controls,
    editor: Option<Editor>,
    saved: bool,
}

impl Touch {
    /// Whether the player uses touch, so the game should draw touch controls.
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Place the controls for a window in pixels.
    pub fn set_window(&mut self, window: (f32, f32), insets: Insets, wide: bool) {
        self.window = Screen::new(window, insets, wide);
    }

    pub fn set_controls(&mut self, controls: Controls) {
        self.controls = controls;
    }

    /// The control profiles, once after the player saved them.
    pub fn take_saved(&mut self) -> Option<&Controls> {
        std::mem::take(&mut self.saved).then_some(&self.controls)
    }

    /// The control editor covers the game's own screen.
    pub fn screen(&self, game: TouchScreen) -> TouchScreen {
        if self.editor.is_some() {
            TouchScreen::Editor
        } else {
            game
        }
    }

    fn placed(&self) -> [Placed; Control::ALL.len()] {
        let controls = self.editor.as_ref().map_or(&self.controls, |e| &e.controls);
        controls.place(&self.window)
    }

    /// Forget every finger, for example when the app loses focus.
    pub fn release(&mut self) {
        self.fingers.clear();
        if let Some(editor) = &mut self.editor {
            editor.release();
        }
    }

    fn deflection(&self) -> Option<(f32, f32)> {
        self.fingers.iter().find_map(|(_, grip)| match grip {
            Grip::Stick {
                origin,
                now,
                radius,
            } => {
                let x = (now.0 - origin.0) * LOGICAL_PIXEL_WIDTH / radius;
                let y = (now.1 - origin.1) / radius;
                let length = x.hypot(y).max(1.0);
                Some((x / length, y / length))
            }
            _ => None,
        })
    }

    fn holds(&self, key: KeyCode) -> bool {
        self.fingers.iter().any(|(_, grip)| *grip == Grip::Key(key))
    }

    /// Pointer position for the original mouse steering, centered without a stick.
    pub fn pointer(&self, steering: SteeringMode) -> Option<(f32, f32)> {
        if !self.active {
            return None;
        }
        let (x, y) = self.deflection().unwrap_or_default();
        // Squaring part of the travel makes small corrections easier.
        let curve = |value: f32| value * (0.35 + 0.65 * value.abs());
        let y = POINTER_CENTER.1 + curve(y) * POINTER_TRAVEL.1;
        Some((
            POINTER_CENTER.0 + curve(x) * POINTER_TRAVEL.0,
            if steering == SteeringMode::ReversedMouse {
                // The rules mirror a reversed pointer; keep its resting point neutral.
                LOGICAL_HEIGHT - (2.0 * POINTER_CENTER.1 - y)
            } else {
                y
            },
        ))
    }
}

fn key(input: &mut Input, key: KeyCode, state: ElementState) {
    input.key(key, state, false, None, false);
}

fn tap_key(input: &mut Input, code: KeyCode) {
    key(input, code, ElementState::Pressed);
    key(input, code, ElementState::Released);
}

/// With keyboard steering selected, the stick presses the arrow keys instead.
fn sync_arrows(input: &mut Input) {
    let (x, y) = input.touch.deflection().unwrap_or_default();
    for (code, held) in [
        (KeyCode::ArrowLeft, x < -0.4),
        (KeyCode::ArrowRight, x > 0.4),
        (KeyCode::ArrowUp, y < -0.4),
        (KeyCode::ArrowDown, y > 0.4),
    ] {
        if held != input.is_held(code) {
            let state = if held {
                ElementState::Pressed
            } else {
                ElementState::Released
            };
            key(input, code, state);
        }
    }
}

/// Let go of everything when the screen changes, so a held button cannot act on
/// the next screen. Its finger stays idle until it is lifted.
pub fn set_screen(input: &mut Input, screen: TouchScreen) {
    let screen = input.touch.screen(screen);
    if input.touch.screen == screen {
        return;
    }
    input.touch.screen = screen;
    release_all(input);
}

fn release_all(input: &mut Input) {
    for index in 0..input.touch.fingers.len() {
        let grip = std::mem::replace(&mut input.touch.fingers[index].1, Grip::Idle);
        if let Grip::Key(code) = grip {
            key(input, code, ElementState::Released);
        }
    }
    if input.touch.active {
        sync_arrows(input);
    }
}

/// A finger went down at `point` in logical pixels and `cursor` in window pixels.
pub fn began(input: &mut Input, id: u64, point: (f32, f32), cursor: (f32, f32)) {
    input.touch.active = true;
    ended(input, id);
    let grip = match input.touch.screen {
        TouchScreen::Title
            if point.1 < MENU_BAR_REACH && (point.0 / MENU_CELL).floor() == LAYOUT_CELL as f32 =>
        {
            open_editor(input);
            return;
        }
        TouchScreen::Editor => {
            edit(input, id, point);
            return;
        }
        TouchScreen::Tap | TouchScreen::Title => {
            input.cursor = cursor;
            input.mouse(MouseButton::Left, ElementState::Pressed);
            input.mouse(MouseButton::Left, ElementState::Released);
            Grip::Idle
        }
        TouchScreen::Playing => {
            let placed = input.touch.placed();
            // Fingers are wider than the drawn circles; the nearest button wins.
            let button = placed
                .iter()
                .filter(|button| button.reach(point) <= 1.35)
                .filter_map(|button| Some((button.control.key()?, button.reach(point))))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            // Anywhere else in the stick's half of the screen steers.
            let middle = LOGICAL_WIDTH / 2.0;
            let steers = (point.0 < middle) == (placed[0].center.0 < middle);
            if let Some((code, _)) = button {
                key(input, code, ElementState::Pressed);
                Grip::Key(code)
            } else if steers && input.touch.deflection().is_none() {
                Grip::Stick {
                    origin: point,
                    now: point,
                    radius: placed[0].radius,
                }
            } else {
                Grip::Idle
            }
        }
        TouchScreen::Paused => {
            if let Some(button) = PAUSE.iter().find(|button| button.contains(point)) {
                if button.key == KeyCode::KeyL {
                    open_editor(input);
                    return;
                }
                if button.key == KeyCode::KeyR {
                    // Restart and leave the pause in the same frame.
                    tap_key(input, KeyCode::Escape);
                }
                tap_key(input, button.key);
            }
            Grip::Idle
        }
        TouchScreen::Initials => {
            let column = ((point.0 - PAD.0) / PAD.2).floor();
            let row = ((point.1 - PAD.1) / PAD.3).floor();
            if PAD_DONE.contains(point) {
                tap_key(input, PAD_DONE.key);
            } else if (0.0..9.0).contains(&column) && (0.0..3.0).contains(&row) {
                match PAD_KEYS[row as usize * 9 + column as usize] {
                    b'<' => tap_key(input, KeyCode::Backspace),
                    letter => input.characters.push(letter as char),
                }
            }
            Grip::Idle
        }
    };
    input.touch.fingers.push((id, grip));
}

fn open_editor(input: &mut Input) {
    input.touch.editor = Some(Editor::new(input.touch.controls));
    set_screen(input, TouchScreen::Editor);
}

fn edit(input: &mut Input, id: u64, point: (f32, f32)) {
    let touch = &mut input.touch;
    let Some(editor) = &mut touch.editor else {
        return;
    };
    match editor.began(&touch.window, id, point) {
        Outcome::Editing => return,
        Outcome::Cancelled => {}
        Outcome::Saved => {
            touch.controls = editor.controls;
            touch.saved = true;
        }
    }
    // The next frame sets the screen below; until then touches do nothing.
    touch.editor = None;
}

pub fn moved(input: &mut Input, id: u64, point: (f32, f32)) {
    if let Some(editor) = &mut input.touch.editor {
        editor.moved(&input.touch.window, id, point);
        return;
    }
    for (finger, grip) in &mut input.touch.fingers {
        if let (true, Grip::Stick { now, .. }) = (*finger == id, grip) {
            *now = point;
        }
    }
    sync_arrows(input);
}

pub fn ended(input: &mut Input, id: u64) {
    if let Some(editor) = &mut input.touch.editor {
        editor.ended(&input.touch.window, id);
    }
    let Some(index) = input.touch.fingers.iter().position(|(f, _)| *f == id) else {
        return;
    };
    match input.touch.fingers.swap_remove(index).1 {
        Grip::Key(code) if !input.touch.holds(code) => key(input, code, ElementState::Released),
        Grip::Stick { .. } => sync_arrows(input),
        _ => {}
    }
}

/// Weapon state shown on the missile button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MissileState {
    pub ammo: i16,
    pub locked: bool,
}

/// Circle that looks round on the display.
fn add_round(buffer: &mut RenderBuffer, center: (f32, f32), radius: f32, fill: Color, edge: Color) {
    const SIDES: usize = 40;
    let points: Vec<_> = (0..SIDES)
        .map(|side| {
            let (sin, cos) = (side as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
            Point2D::new(
                center.0 + cos * radius / LOGICAL_PIXEL_WIDTH,
                center.1 + sin * radius,
            )
        })
        .collect();
    buffer.add_polygon(points.clone(), fill);
    for side in 0..SIDES {
        buffer.add_line(points[side], points[(side + 1) % SIDES], edge, 1.0);
    }
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::rgba(color.r, color.g, color.b, alpha)
}

/// Name the tap instead of the key in the original prompts, keeping their width.
pub fn reword_hints(buffer: &mut RenderBuffer) {
    for command in &mut buffer.commands {
        if let DrawCommand::Text { text, .. } = command {
            for (key, tap) in [("Press ENTER", "Tap"), ("Press F1", "Tap")] {
                if text.starts_with(key) {
                    *text = format!("{:^1$}", text.replace(key, tap), text.len());
                }
            }
        }
    }
}

/// Draw the controls for the current screen on top of the frame.
pub fn render(
    buffer: &mut RenderBuffer,
    touch: &Touch,
    screen: TouchScreen,
    missile: MissileState,
) {
    match screen {
        TouchScreen::Tap | TouchScreen::Title => {}
        TouchScreen::Playing => render_controls(buffer, touch, missile),
        TouchScreen::Editor => {
            let (left, right) = touch.window.edges;
            // Enough of the game stays visible to see what the controls would cover.
            let shade = Color::rgba(0.0, 0.0, 0.0, 0.72);
            add_rect(
                buffer,
                left,
                -LOGICAL_HEIGHT,
                right - left,
                3.0 * LOGICAL_HEIGHT,
                shade,
            );
            render_controls(buffer, touch, missile);
            if let Some(editor) = &touch.editor {
                editor.render(buffer, &touch.window);
            }
        }
        TouchScreen::Paused => {
            add_rect(
                buffer,
                164.0,
                70.0,
                312.0,
                208.0,
                Color::rgba(0.02, 0.05, 0.10, 0.9),
            );
            add_frame(buffer, 164.0, 70.0, 312.0, 208.0, Color::CYAN);
            add_centered(
                buffer,
                "PAUSED",
                LOGICAL_WIDTH / 2.0,
                95.0,
                12.0,
                Color::CYAN,
            );
            for button in &PAUSE {
                add_button(buffer, button, Color::WHITE);
            }
        }
        TouchScreen::Initials => {
            // Cover the original keyboard prompt below the initials.
            add_rect(
                buffer,
                PAD.0,
                PAD.1,
                PAD.2 * 9.0,
                PAD.3 * 3.0,
                Color::rgba(0.02, 0.05, 0.10, 1.0),
            );
            for (index, letter) in PAD_KEYS.iter().enumerate() {
                let x = PAD.0 + (index % 9) as f32 * PAD.2;
                let y = PAD.1 + (index / 9) as f32 * PAD.3;
                let label = match letter {
                    b'<' => "DEL",
                    _ => std::str::from_utf8(std::slice::from_ref(letter)).unwrap_or(""),
                };
                add_frame(
                    buffer,
                    x + 2.0,
                    y + 2.0,
                    PAD.2 - 4.0,
                    PAD.3 - 4.0,
                    with_alpha(Color::CYAN, 0.6),
                );
                add_centered(
                    buffer,
                    label,
                    x + PAD.2 / 2.0,
                    y + PAD.3 / 2.0 + 5.0,
                    10.0,
                    Color::WHITE,
                );
            }
            add_button(buffer, &PAD_DONE, Color::GREEN);
        }
    }
}

/// Draw the stick and the buttons where the active profile has them.
fn render_controls(buffer: &mut RenderBuffer, touch: &Touch, missile: MissileState) {
    for (index, button) in touch.placed().into_iter().enumerate() {
        let mark = touch
            .editor
            .as_ref()
            .and_then(|editor| editor.mark(&touch.window, index));
        let Some(key) = button.control.key() else {
            let origin = touch
                .fingers
                .iter()
                .find_map(|(_, grip)| match grip {
                    Grip::Stick { origin, .. } => Some(*origin),
                    _ => None,
                })
                .unwrap_or(button.center);
            let (x, y) = touch.deflection().unwrap_or_default();
            let knob = (
                origin.0 + x * button.radius / LOGICAL_PIXEL_WIDTH,
                origin.1 + y * button.radius,
            );
            let edge = mark.unwrap_or(with_alpha(Color::CYAN, 0.45));
            let fill = with_alpha(Color::CYAN, 0.06);
            add_round(buffer, origin, button.radius, fill, edge);
            add_round(
                buffer,
                knob,
                button.radius * 0.36,
                with_alpha(Color::CYAN, 0.3),
                with_alpha(Color::CYAN, 0.7),
            );
            continue;
        };
        let color = match button.control {
            Control::Fire => Color::RED,
            Control::Missile if touch.editor.is_some() => Color::WHITE,
            Control::Missile if missile.ammo <= 0 => Color::DIM_GRAY,
            Control::Missile if missile.locked => Color::YELLOW,
            Control::Missile => Color::WHITE,
            _ => Color::CYAN,
        };
        let fill = with_alpha(color, if touch.holds(key) { 0.45 } else { 0.12 });
        let edge = mark.unwrap_or(with_alpha(color, 0.7));
        add_round(buffer, button.center, button.radius, fill, edge);
        let (x, y) = button.center;
        // Text of at least four letters' width fits inside the circle.
        let text = |label: &str| (1.9 * button.radius / label.len().max(4) as f32).min(10.0);
        if button.control == Control::Missile {
            let status = if missile.ammo <= 0 {
                "EMPTY"
            } else if missile.locked {
                "LOCKED"
            } else {
                "NO LOCK"
            };
            let size = text("MISSILE");
            add_centered(buffer, "MISSILE", x, y - 1.0, size, color);
            add_centered(buffer, status, x, y + size + 3.0, size, color);
        } else {
            let label = match button.control {
                Control::Pause => "II",
                control => control.name(),
            };
            let size = text(label);
            add_centered(buffer, label, x, y + size / 2.0, size, color);
        }
    }
}

fn add_button(buffer: &mut RenderBuffer, button: &Rect, color: Color) {
    let fill = Color::rgba(0.06, 0.18, 0.32, 0.95);
    add_rect(buffer, button.x, button.y, button.w, button.h, fill);
    add_frame(buffer, button.x, button.y, button.w, button.h, Color::CYAN);
    add_centered(
        buffer,
        button.label,
        button.x + button.w / 2.0,
        button.y + button.h / 2.0 + 5.0,
        10.0,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        control60::ControlRates60,
        controls::tests::{screen, DEVICES},
        game::Game,
        hud60::tests::{assert_text_is_clear, assert_text_is_inside},
    };
    use netwars_client::postgame::{PostGame, PostGameScreen};
    use netwars_client::spatial::DISPLAY_STEP;

    const WINDOW: (f32, f32) = (LOGICAL_WIDTH * LOGICAL_PIXEL_WIDTH, LOGICAL_HEIGHT);

    /// One displayed frame, in the order the app shell uses.
    fn draw(game: &mut Game, input: &mut Input) {
        game.frame(DISPLAY_STEP, input, WINDOW);
        input.end_frame();
        set_screen(input, game.touch_screen());
    }

    fn down(input: &mut Input, id: u64, point: (f32, f32)) {
        began(input, id, point, (point.0 * LOGICAL_PIXEL_WIDTH, point.1));
    }

    fn tap(game: &mut Game, input: &mut Input, point: (f32, f32)) {
        down(input, 99, point);
        ended(input, 99);
        draw(game, input);
    }

    fn center(button: &Rect) -> (f32, f32) {
        (button.x + button.w / 2.0, button.y + button.h / 2.0)
    }

    /// Position of a button in the standard profile on the default screen.
    fn flight(key: KeyCode) -> (f32, f32) {
        let placed = Touch::default().placed();
        let button = placed.iter().find(|b| b.control.key() == Some(key));
        button.unwrap().center
    }

    /// From the title to a running mission with taps alone.
    fn playing() -> (Game, Input) {
        let (mut game, mut input) = (Game::new(false), Input::default());
        input.touch.set_active(true);
        draw(&mut game, &mut input);
        for point in [(320.0, 325.0), (320.0, 64.0), (320.0, 175.0)] {
            assert_ne!(game.touch_screen(), TouchScreen::Playing);
            tap(&mut game, &mut input, point);
        }
        assert_eq!(game.touch_screen(), TouchScreen::Playing);
        (game, input)
    }

    fn rates(touch: &Touch, steering: SteeringMode) -> (i64, i64) {
        let (x, y) = touch.pointer(steering).unwrap();
        let y = netwars_spatial::mouse_callback_y(
            y as i16,
            steering == SteeringMode::ReversedMouse,
            false,
        );
        ControlRates60::default().step_mouse(Default::default(), x as i16, y)
    }

    #[test]
    fn stick_rests_neutral_and_reaches_the_keyboard_rate() {
        let mut input = Input::default();
        input.touch.set_active(true);
        set_screen(&mut input, TouchScreen::Playing);
        for steering in [SteeringMode::Mouse, SteeringMode::ReversedMouse] {
            assert_eq!(rates(&input.touch, steering), (0, 0));
        }
        down(&mut input, 1, (150.0, 250.0));
        assert_eq!(rates(&input.touch, SteeringMode::Mouse), (0, 0));
        for (point, pitch, yaw) in [
            ((300.0, 250.0), 0, 24),
            ((0.0, 250.0), 0, -24),
            ((150.0, 100.0), -24, 0),
            ((150.0, 349.0), 24, 0),
        ] {
            moved(&mut input, 1, point);
            let one = 65536;
            let normal = rates(&input.touch, SteeringMode::Mouse);
            assert!(
                (normal.0 - pitch * one).abs() <= one,
                "{point:?} {normal:?}"
            );
            assert!((normal.1 - yaw * one).abs() <= one, "{point:?} {normal:?}");
            let reversed = rates(&input.touch, SteeringMode::ReversedMouse);
            assert!((reversed.0 + pitch * one).abs() <= one, "{reversed:?}");
            assert_eq!(reversed.1, normal.1);
        }
        ended(&mut input, 1);
        assert_eq!(rates(&input.touch, SteeringMode::Mouse), (0, 0));
    }

    #[test]
    fn stick_presses_the_arrows_for_keyboard_steering() {
        let mut input = Input::default();
        set_screen(&mut input, TouchScreen::Playing);
        down(&mut input, 1, (150.0, 250.0));
        moved(&mut input, 1, (220.0, 200.0));
        assert!(input.is_held(KeyCode::ArrowRight) && input.is_held(KeyCode::ArrowUp));
        ended(&mut input, 1);
        assert!(!input.is_held(KeyCode::ArrowRight) && !input.is_held(KeyCode::ArrowUp));
    }

    #[test]
    fn steering_and_every_button_work_at_the_same_time() {
        let (mut game, mut input) = playing();
        let before = game.scene.state;
        let ticks = game.scene.ticks;
        down(&mut input, 1, (150.0, 250.0));
        moved(&mut input, 1, (210.0, 250.0));
        down(&mut input, 2, flight(KeyCode::Space));
        down(&mut input, 3, flight(KeyCode::ShiftLeft));
        assert!(input.is_held(KeyCode::Space) && input.is_held(KeyCode::ShiftLeft));
        for _ in 0..30 {
            draw(&mut game, &mut input);
        }
        let mission = game.mission60_state().unwrap();
        assert!(game.scene.ticks > ticks);
        assert_ne!(
            game.scene.state.basis, before.basis,
            "the ship did not turn"
        );
        assert!(mission.combat.player.flight.state.throttle > before.throttle);
        ended(&mut input, 2);
        assert!(!input.is_held(KeyCode::Space) && input.is_held(KeyCode::ShiftLeft));
    }

    #[test]
    fn pause_menu_resumes_mutes_and_restarts() {
        let (mut game, mut input) = playing();
        let pause = flight(KeyCode::Escape);
        tap(&mut game, &mut input, pause);
        assert_eq!(game.touch_screen(), TouchScreen::Paused);
        let muted = game.audio_muted();
        tap(&mut game, &mut input, center(&PAUSE[1]));
        assert_ne!(game.audio_muted(), muted);
        tap(&mut game, &mut input, (20.0, 20.0));
        assert_eq!(game.touch_screen(), TouchScreen::Paused);
        tap(&mut game, &mut input, center(&PAUSE[0]));
        assert_eq!(game.touch_screen(), TouchScreen::Playing);
        tap(&mut game, &mut input, pause);
        tap(&mut game, &mut input, center(&PAUSE[3]));
        assert!(game.intro, "restart shows the stage introduction");
        tap(&mut game, &mut input, (320.0, 175.0));
        assert_eq!(game.touch_screen(), TouchScreen::Playing);
    }

    #[test]
    fn leaving_the_app_pauses_the_mission_and_drops_the_fingers() {
        let (mut game, mut input) = playing();
        down(&mut input, 1, (150.0, 250.0));
        down(&mut input, 2, flight(KeyCode::Space));
        input.focus_lost();
        game.pause();
        draw(&mut game, &mut input);
        assert_eq!(game.touch_screen(), TouchScreen::Paused);
        assert!(!input.is_held(KeyCode::Space));
        // A lifted finger that was already forgotten changes nothing.
        ended(&mut input, 2);
    }

    #[test]
    fn a_held_button_does_not_act_on_the_next_screen() {
        let mut input = Input::default();
        set_screen(&mut input, TouchScreen::Playing);
        down(&mut input, 1, flight(KeyCode::Enter));
        input.end_frame();
        set_screen(&mut input, TouchScreen::Tap);
        assert!(!input.is_held(KeyCode::Enter) && !input.is_pressed(KeyCode::Enter));
        assert!(!input.click());
    }

    #[test]
    fn initials_are_typed_on_the_pad() {
        let mut game = Game::new(false);
        game.postgame = Some(PostGame::after_game(Some(0), PostGameScreen::Title));
        let mut input = Input::default();
        input.touch.set_active(true);
        draw(&mut game, &mut input);
        let letter = |c: u8| {
            let index = PAD_KEYS.iter().position(|k| *k == c).unwrap();
            (
                PAD.0 + (index % 9) as f32 * PAD.2 + PAD.2 / 2.0,
                PAD.1 + (index / 9) as f32 * PAD.3 + PAD.3 / 2.0,
            )
        };
        for c in *b"DZ<Y" {
            tap(&mut game, &mut input, letter(c));
        }
        let typed = &game.postgame.as_ref().unwrap().initials;
        assert!(typed.starts_with(b"DY"), "{typed:?}");
        tap(&mut game, &mut input, center(&PAD_DONE));
        assert_ne!(game.touch_screen(), TouchScreen::Initials);
    }

    #[test]
    fn the_large_menu_selects_the_original_items() {
        let (mut game, mut input) = (Game::new(false), Input::default());
        input.touch.set_active(true);
        draw(&mut game, &mut input);
        let row = |group, index| {
            let (x, y, w, h) = menu_row(group, index);
            (x + w - 5.0, y + h / 2.0)
        };
        for (index, muted) in [(1, true), (0, false)] {
            tap(&mut game, &mut input, (2.5 * MENU_CELL, 20.0));
            tap(&mut game, &mut input, row(2, index));
            assert_eq!(game.audio_muted(), muted);
        }
        // A tap beside an open menu only closes it.
        tap(&mut game, &mut input, (20.0, 20.0));
        tap(&mut game, &mut input, (500.0, 250.0));
        assert_eq!(game.touch_screen(), TouchScreen::Title);
        tap(&mut game, &mut input, (20.0, 20.0));
        tap(&mut game, &mut input, row(0, 0));
        assert_eq!(game.touch_screen(), TouchScreen::Tap);
        for (group, items) in MENU_ITEMS.iter().enumerate() {
            let menu = ClassicMenu {
                open: true,
                group,
                ..Default::default()
            };
            for (index, (item, _)) in items.iter().enumerate() {
                let (x, y) = menu_cursor(row(group, index), &menu);
                let mut original = menu.clone();
                original.step(0, (x as i16, y as i16), false);
                assert_eq!((original.group, original.item), (group, *item));
            }
            let mut buffer = RenderBuffer::new();
            render_menu(&mut buffer, &Touch::default(), &menu);
            assert_text_is_clear(&buffer, "menu");
            assert_text_is_inside(&buffer, (0.0, 0.0, LOGICAL_WIDTH, LOGICAL_HEIGHT));
        }
    }

    #[test]
    fn iphone_controls_work_beside_the_instruments() {
        let (mut game, mut input) = playing();
        input.touch.window = screen(DEVICES[3]);
        let [stick, fire, ..] = input.touch.placed();
        assert!(fire.center.0 > LOGICAL_WIDTH && stick.center.0 < 0.0);
        down(&mut input, 1, stick.center);
        down(&mut input, 2, fire.center);
        assert!(input.is_held(KeyCode::Space) && input.touch.deflection().is_some());
        // After the mission a tap on the old fire button must not skip the result.
        ended(&mut input, 2);
        input.end_frame();
        set_screen(&mut input, TouchScreen::Tap);
        down(&mut input, 2, fire.center);
        let before = game.touch_screen();
        draw(&mut game, &mut input);
        assert_eq!(game.touch_screen(), before);
    }

    #[test]
    fn a_left_handed_profile_steers_on_the_right() {
        let (_, mut input) = playing();
        input.touch.controls.active = 1;
        down(&mut input, 1, (20.0, 330.0));
        assert_eq!(input.touch.deflection(), None);
        down(&mut input, 2, (560.0, 330.0));
        moved(&mut input, 2, (600.0, 330.0));
        assert!(input.touch.deflection().unwrap().0 > 0.5);
    }

    #[test]
    fn the_editor_opens_from_the_pause_and_changes_the_mission_controls() {
        let (mut game, mut input) = playing();
        tap(&mut game, &mut input, flight(KeyCode::Escape));
        for save in [false, true] {
            tap(&mut game, &mut input, center(&PAUSE[2]));
            assert_eq!(input.touch.screen, TouchScreen::Editor);
            let fire = input.touch.placed()[1].center;
            down(&mut input, 1, fire);
            moved(&mut input, 1, (fire.0 - 20.0, fire.1 + 30.0));
            ended(&mut input, 1);
            draw(&mut game, &mut input);
            assert!(game.touch_screen() == TouchScreen::Paused);
            assert!(!input.is_held(KeyCode::Space));
            let label = if save { "SAVE" } else { "CANCEL" };
            let button = input.touch.editor.as_ref().unwrap().button(label);
            tap(&mut game, &mut input, button);
            assert_eq!(input.touch.screen, TouchScreen::Paused);
            let now = input.touch.placed()[1].center;
            if save {
                assert!((now.0 - (fire.0 - 20.0)).abs() < 0.01, "{now:?}");
                assert!(input.touch.take_saved().is_some());
            } else {
                assert_eq!(now, fire);
            }
            assert!(input.touch.take_saved().is_none());
        }
        tap(&mut game, &mut input, center(&PAUSE[0]));
        let moved_fire = input.touch.placed()[1].center;
        down(&mut input, 1, moved_fire);
        assert!(input.is_held(KeyCode::Space));
    }

    #[test]
    fn the_editor_opens_from_the_title_without_starting_a_game() {
        let (mut game, mut input) = (Game::new(false), Input::default());
        input.touch.set_active(true);
        draw(&mut game, &mut input);
        tap(&mut game, &mut input, (4.5 * MENU_CELL, 10.0));
        assert_eq!(input.touch.screen, TouchScreen::Editor);
        // Leaving the app during a drag lets go of the control.
        let fire = input.touch.placed()[1].center;
        down(&mut input, 1, fire);
        input.focus_lost();
        moved(&mut input, 1, (300.0, 300.0));
        assert_eq!(input.touch.placed()[1].center, fire);
        let cancel = input.touch.editor.as_ref().unwrap().button("CANCEL");
        tap(&mut game, &mut input, cancel);
        assert_eq!(input.touch.screen, TouchScreen::Title);
    }

    #[test]
    fn labels_are_clear_and_buttons_do_not_overlap() {
        for screen in [
            TouchScreen::Playing,
            TouchScreen::Paused,
            TouchScreen::Initials,
        ] {
            for ammo in [0, 16] {
                for locked in [false, true] {
                    let mut buffer = RenderBuffer::new();
                    let missile = MissileState { ammo, locked };
                    render(&mut buffer, &Touch::default(), screen, missile);
                    assert_text_is_clear(&buffer, "touch");
                    assert_text_is_inside(&buffer, (0.0, 0.0, LOGICAL_WIDTH, LOGICAL_HEIGHT));
                }
            }
        }
    }

    #[test]
    fn prompts_name_the_tap() {
        let (mut game, mut input) = (Game::new(false), Input::default());
        input.touch.set_active(true);
        let frame = game.frame(DISPLAY_STEP, &input, WINDOW);
        let texts: Vec<_> = frame
            .commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"    Tap to start    "), "{texts:?}");
        assert!(texts.iter().all(|text| !text.contains("Press")));
        input.end_frame();
    }
}
