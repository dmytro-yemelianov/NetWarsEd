//! Positions and sizes of the touch controls: presets, player profiles, their file.
//!
//! Lengths are display rows, 1/350 of the view height, both across and down. The
//! horizontal position counts from the nearest safe edge of the screen, so a profile
//! keeps its shape on another device.
use crate::{
    properties::{LOGICAL_HEIGHT, LOGICAL_PIXEL_WIDTH, LOGICAL_WIDTH},
    view::ViewRect,
};
use std::{fs, io, path::Path};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Stick,
    Fire,
    Missile,
    /// Lever that sets the speed.
    Throttle,
    Pause,
}

impl Control {
    pub const ALL: [Self; 5] = [
        Self::Stick,
        Self::Fire,
        Self::Missile,
        Self::Throttle,
        Self::Pause,
    ];

    /// The desktop key that a button presses; the stick and the lever have none.
    pub fn key(self) -> Option<KeyCode> {
        match self {
            Self::Stick | Self::Throttle => None,
            Self::Fire => Some(KeyCode::Space),
            Self::Missile => Some(KeyCode::Enter),
            Self::Pause => Some(KeyCode::Escape),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Stick => "STICK",
            Self::Fire => "FIRE",
            Self::Missile => "MISSILE",
            Self::Throttle => "THROTTLE",
            Self::Pause => "PAUSE",
        }
    }

    /// Half the width and height of the control for a radius of one.
    fn shape(self) -> (f32, f32) {
        match self {
            Self::Stick | Self::Pause => (1.0, 1.0),
            Self::Fire | Self::Missile => (1.0, 0.8),
            Self::Throttle => (0.5, 1.6),
        }
    }
}

/// Where a control is, in rows from the left or right safe edge and from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub right: bool,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

const fn left(x: f32, y: f32, radius: f32) -> Spot {
    Spot {
        right: false,
        x,
        y,
        radius,
    }
}

const fn right(x: f32, y: f32, radius: f32) -> Spot {
    Spot {
        right: true,
        x,
        y,
        radius,
    }
}

/// One spot for each of `Control::ALL`.
pub type Spots = [Spot; Control::ALL.len()];

pub const MIN_RADIUS: f32 = 16.0;
pub const MAX_RADIUS: f32 = 64.0;

/// Window pixels at the edges that controls must not use.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
}

/// Logical pixels between which controls may be placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Edges of the picture.
    pub edges: (f32, f32),
    left: f32,
    right: f32,
    bottom: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            edges: (0.0, LOGICAL_WIDTH),
            left: 0.0,
            right: LOGICAL_WIDTH,
            bottom: LOGICAL_HEIGHT,
        }
    }
}

/// A control at its logical position on the current screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub control: Control,
    pub center: (f32, f32),
    pub radius: f32,
}

impl Placed {
    /// Half the width in logical pixels and half the height in rows.
    pub fn half(&self) -> (f32, f32) {
        let (w, h) = self.control.shape();
        (w * self.radius / LOGICAL_PIXEL_WIDTH, h * self.radius)
    }

    /// Distance of a point from the center, where 1 is on the edge.
    pub fn reach(&self, point: (f32, f32)) -> f32 {
        let (w, h) = self.half();
        ((point.0 - self.center.0).abs() / w).max((point.1 - self.center.1).abs() / h)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let (a, b) = (self.half(), other.half());
        (self.center.0 - other.center.0).abs() < a.0 + b.0
            && (self.center.1 - other.center.1).abs() < a.1 + b.1
    }
}

impl Screen {
    pub fn new(window: (f32, f32), insets: Insets, wide: bool) -> Self {
        let view = ViewRect::fit(window.0, window.1);
        let frame = if wide {
            ViewRect::frame(window.0, window.1)
        } else {
            view
        };
        let x = |pixels: f32| (pixels - view.x) * LOGICAL_WIDTH / view.width;
        let below = (window.1 - insets.bottom - view.y) * LOGICAL_HEIGHT / view.height;
        Self {
            edges: (x(frame.x), x(frame.x + frame.width)),
            left: x(insets.left),
            right: x(window.0 - insets.right),
            bottom: below.min(LOGICAL_HEIGHT),
        }
    }

    /// Whether the buttons fit beside the classic instruments, as on an iPhone.
    fn is_roomy(&self) -> bool {
        (-self.left).min(self.right - LOGICAL_WIDTH) >= 94.0
    }

    /// Position on this screen, moved inside if the screen is smaller.
    pub fn place(&self, control: Control, spot: Spot) -> Placed {
        let mut placed = Placed {
            control,
            center: (0.0, spot.y),
            radius: spot.radius.clamp(MIN_RADIUS, MAX_RADIUS),
        };
        let (w, h) = placed.half();
        let x = if spot.right {
            self.right - spot.x / LOGICAL_PIXEL_WIDTH
        } else {
            self.left + spot.x / LOGICAL_PIXEL_WIDTH
        };
        placed.center = (
            x.min(self.right - w).max(self.left + w),
            spot.y.min(self.bottom - h).max(h),
        );
        placed
    }

    pub fn place_all(&self, spots: &Spots) -> [Placed; Control::ALL.len()] {
        std::array::from_fn(|i| self.place(Control::ALL[i], spots[i]))
    }

    pub fn spot(&self, center: (f32, f32), radius: f32) -> Spot {
        let right = center.0 > LOGICAL_WIDTH / 2.0;
        let x = if right {
            self.right - center.0
        } else {
            center.0 - self.left
        };
        Spot {
            right,
            x: x * LOGICAL_PIXEL_WIDTH,
            y: center.1,
            radius,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Standard,
    LeftHanded,
    Big,
    FourFingers,
}

impl Preset {
    pub const ALL: [Self; 4] = [
        Self::Standard,
        Self::LeftHanded,
        Self::Big,
        Self::FourFingers,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "STANDARD",
            Self::LeftHanded => "LEFTY",
            Self::Big => "BIG",
            Self::FourFingers => "4 FINGERS",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::LeftHanded => "left-handed",
            Self::Big => "big",
            Self::FourFingers => "four-fingers",
        }
    }

    /// Stick, fire, missile, throttle and pause. On a wide screen they stand beside
    /// the instruments, otherwise in the gaps between them.
    pub fn spots(self, screen: &Screen) -> Spots {
        if screen.is_roomy() {
            let standard = [
                left(44.0, 236.0, 42.0),
                right(40.0, 290.0, 36.0),
                right(40.0, 228.0, 34.0),
                right(40.0, 118.0, 42.0),
                right(40.0, 24.0, 16.0),
            ];
            return match self {
                Self::Standard => standard,
                Self::LeftHanded => standard.map(|spot| Spot {
                    right: !spot.right,
                    ..spot
                }),
                Self::Big => [
                    left(56.0, 236.0, 54.0),
                    right(46.0, 284.0, 44.0),
                    right(46.0, 208.0, 40.0),
                    right(46.0, 108.0, 40.0),
                    right(46.0, 22.0, 18.0),
                ],
                Self::FourFingers => [
                    left(44.0, 240.0, 42.0),
                    right(42.0, 250.0, 42.0),
                    right(42.0, 60.0, 38.0),
                    left(42.0, 108.0, 42.0),
                    right(42.0, 140.0, 18.0),
                ],
            };
        }
        match self {
            Self::Standard => [
                left(127.5, 262.0, 42.0),
                right(42.0, 208.0, 34.0),
                right(111.0, 206.0, 26.0),
                right(156.0, 282.0, 34.0),
                right(157.5, 24.0, 16.0),
            ],
            Self::LeftHanded => [
                right(170.0, 262.0, 42.0),
                left(42.0, 176.0, 34.0),
                left(114.0, 190.0, 26.0),
                left(128.0, 282.0, 34.0),
                left(157.5, 24.0, 16.0),
            ],
            Self::Big => [
                left(134.0, 262.0, 54.0),
                right(48.0, 200.0, 44.0),
                right(134.0, 194.0, 34.0),
                right(158.0, 281.0, 36.0),
                right(157.5, 24.0, 20.0),
            ],
            Self::FourFingers => [
                left(128.0, 268.0, 42.0),
                right(166.0, 280.0, 38.0),
                right(44.0, 200.0, 32.0),
                left(150.0, 150.0, 36.0),
                right(157.5, 24.0, 16.0),
            ],
        }
    }
}

/// A preset, until the player changes something in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub preset: Preset,
    pub custom: Option<Spots>,
}

impl Profile {
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            custom: None,
        }
    }

    pub fn spots(&self, screen: &Screen) -> Spots {
        self.custom.unwrap_or_else(|| self.preset.spots(screen))
    }
}

pub const PROFILES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub profiles: [Profile; PROFILES],
    pub active: usize,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            profiles: Preset::ALL.map(Profile::new),
            active: 0,
        }
    }
}

const HEADER: &str = "netwars-controls 2";
/// The first version had two buttons in place of the throttle lever.
const OLD_HEADER: &str = "netwars-controls 1";
const OLD_NAMES: [&str; 6] = ["stick", "fire", "missile", "fast", "slow", "pause"];

/// Size of the lever that takes the place of the two old buttons.
const OLD_THROTTLE: f32 = 40.0;

fn decode_spot(line: &str, name: &str) -> Option<Spot> {
    let mut words = line.split(' ');
    if words.next()? != name {
        return None;
    }
    let right = match words.next()? {
        "right" => true,
        "left" => false,
        _ => return None,
    };
    let mut values = [0.0; 3];
    for value in &mut values {
        *value = words.next()?.parse().ok().filter(|v: &f32| v.is_finite())?;
    }
    let [x, y, radius] = values;
    words.next().is_none().then_some(Spot {
        right,
        x,
        y,
        radius,
    })
}

impl Controls {
    pub fn place(&self, screen: &Screen) -> [Placed; Control::ALL.len()] {
        screen.place_all(&self.profiles[self.active].spots(screen))
    }

    /// One line per value: easy to read, and to correct by hand.
    pub fn encode(&self) -> String {
        let mut text = format!("{HEADER}\nactive {}\n", self.active + 1);
        for profile in &self.profiles {
            text += &format!("profile {}\n", profile.preset.id());
            for (control, spot) in Control::ALL.iter().zip(profile.custom.iter().flatten()) {
                text += &format!(
                    "{} {} {:.1} {:.1} {:.1}\n",
                    control.name().to_lowercase(),
                    if spot.right { "right" } else { "left" },
                    spot.x,
                    spot.y,
                    spot.radius
                );
            }
        }
        text
    }

    pub fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines().peekable();
        let old = match lines.next()? {
            HEADER => false,
            OLD_HEADER => true,
            _ => return None,
        };
        let active = lines
            .next()?
            .strip_prefix("active ")?
            .parse::<usize>()
            .ok()?;
        let mut controls = Self {
            active: active.checked_sub(1).filter(|index| *index < PROFILES)?,
            ..Self::default()
        };
        for profile in &mut controls.profiles {
            let id = lines.next()?.strip_prefix("profile ")?;
            *profile = Profile::new(Preset::ALL.into_iter().find(|p| p.id() == id)?);
            if lines.peek().is_none_or(|line| line.starts_with("profile ")) {
                continue;
            }
            let mut spots = [left(0.0, 0.0, 0.0); Control::ALL.len()];
            if old {
                let mut read = [left(0.0, 0.0, 0.0); OLD_NAMES.len()];
                for (name, spot) in OLD_NAMES.iter().zip(&mut read) {
                    *spot = decode_spot(lines.next()?, name)?;
                }
                let [stick, fire, missile, fast, slow, pause] = read;
                let throttle = Spot {
                    y: (fast.y + slow.y) / 2.0,
                    radius: OLD_THROTTLE,
                    ..fast
                };
                spots = [stick, fire, missile, throttle, pause];
            } else {
                for (control, spot) in Control::ALL.iter().zip(&mut spots) {
                    *spot = decode_spot(lines.next()?, &control.name().to_lowercase())?;
                }
            }
            profile.custom = Some(spots);
        }
        lines.next().is_none().then_some(controls)
    }

    /// The saved profiles, or the presets if there is no readable file.
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::decode(&text).unwrap_or_else(|| {
                eprintln!("Ignoring the unreadable control profiles in {path:?}");
                Self::default()
            }),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("Could not read the control profiles: {error}");
                }
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        // Replace the file in one step, so that a crash cannot leave half of it.
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, self.encode())?;
        fs::rename(&temporary, path)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Window size, side insets and bottom inset in points.
    pub(crate) const DEVICES: [(f32, f32, f32, f32); 9] = [
        (667.0, 375.0, 0.0, 0.0),
        (812.0, 375.0, 50.0, 21.0),
        (844.0, 390.0, 47.0, 21.0),
        (874.0, 402.0, 62.0, 21.0),
        (932.0, 430.0, 59.0, 21.0),
        (956.0, 440.0, 62.0, 21.0),
        (1024.0, 768.0, 0.0, 0.0),
        (1133.0, 744.0, 0.0, 20.0),
        (1210.0, 834.0, 0.0, 20.0),
    ];

    pub(crate) fn screen((width, height, side, bottom): (f32, f32, f32, f32)) -> Screen {
        let insets = Insets {
            left: side,
            right: side,
            bottom,
        };
        Screen::new((width, height), insets, true)
    }

    #[test]
    fn every_preset_fits_every_device() {
        for device in DEVICES {
            let (width, height, side, bottom) = device;
            let screen = screen(device);
            let view = ViewRect::fit(width, height);
            let point = view.height / LOGICAL_HEIGHT;
            for preset in Preset::ALL {
                let spots = preset.spots(&screen);
                let placed = screen.place_all(&spots);
                for (i, a) in placed.iter().enumerate() {
                    let at = format!("{preset:?} {width}x{height} {a:?}");
                    let x = view.x + a.center.0 * view.width / LOGICAL_WIDTH;
                    let y = view.y + a.center.1 * point;
                    let (w, h) = a.half();
                    let (w, h) = (w * view.width / LOGICAL_WIDTH, h * point);
                    assert!(x - w >= side - 0.5 && x + w <= width - side + 0.5, "{at}");
                    assert!(y - h >= -0.5 && y + h <= height - bottom + 0.5, "{at}");
                    // Apple asks for 44 points; a touch counts up to 1.35 times the size.
                    assert!(w.min(h) * 2.0 * 1.35 >= 44.0, "{at}");
                    // Presets must not depend on being moved back into the screen.
                    assert!((a.center.1 - spots[i].y).abs() < 0.01, "{at}");
                    for b in &placed[i + 1..] {
                        assert!(!a.overlaps(b), "{at} overlaps {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_position_survives_the_round_trip_and_stays_on_smaller_screens() {
        for device in DEVICES {
            let screen = screen(device);
            for center in [(60.0, 100.0), (600.0, 300.0), (321.0, 175.0)] {
                let placed = screen.place(Control::Fire, screen.spot(center, 20.0));
                assert!((placed.center.0 - center.0).abs() < 0.01);
                assert!((placed.center.1 - center.1).abs() < 0.01);
            }
            let far = screen.place(Control::Fire, right(9_000.0, -50.0, 500.0));
            assert_eq!(far.radius, MAX_RADIUS);
            assert!(far.center.1 >= far.half().1 && far.center.0 >= screen.left);
        }
    }

    #[test]
    fn a_layout_saved_with_two_speed_buttons_gets_the_lever() {
        let text = "netwars-controls 1\nactive 2\nprofile standard\nprofile big\n\
            stick left 50.0 230.0 40.0\nfire right 41.0 280.0 35.0\n\
            missile right 42.0 200.0 30.0\nfast left 43.0 60.0 22.0\n\
            slow left 44.0 120.0 23.0\npause right 45.0 30.0 18.0\n\
            profile big\nprofile four-fingers\n";
        let controls = Controls::decode(text).unwrap();
        assert_eq!(controls.active, 1);
        let expected = [
            left(50.0, 230.0, 40.0),
            right(41.0, 280.0, 35.0),
            right(42.0, 200.0, 30.0),
            left(43.0, 90.0, OLD_THROTTLE),
            right(45.0, 30.0, 18.0),
        ];
        assert_eq!(controls.profiles[1].custom, Some(expected));
        assert_eq!(Controls::decode(&controls.encode()), Some(controls));
    }

    #[test]
    fn profiles_are_saved_and_damaged_files_are_ignored() {
        let mut controls = Controls {
            active: 2,
            ..Controls::default()
        };
        let mut spots = Preset::Big.spots(&Screen::default());
        spots[1] = left(12.5, 90.0, 33.5);
        controls.profiles[1] = Profile {
            preset: Preset::Big,
            custom: Some(spots),
        };
        assert_eq!(Controls::decode(&controls.encode()), Some(controls));
        let dir = std::env::temp_dir().join(format!("netwars-controls-{}", std::process::id()));
        let path = dir.join("nested/controls.txt");
        assert_eq!(Controls::load(&path), Controls::default());
        controls.save(&path).unwrap();
        assert_eq!(Controls::load(&path), controls);
        let text = controls.encode();
        for bad in [
            String::new(),
            text.replace("active 3", "active 9"),
            text.replace("33.5", "NaN"),
            text.replace("fire", "fork"),
            text[..text.len() - 30].to_owned(),
            text.clone() + "extra\n",
        ] {
            assert_eq!(Controls::decode(&bad), None, "{bad}");
            fs::write(&path, &bad).unwrap();
            assert_eq!(Controls::load(&path), Controls::default());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
