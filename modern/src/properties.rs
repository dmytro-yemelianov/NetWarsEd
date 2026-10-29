//! Host presentation and scheduling defaults.
//!
//! Logical dimensions and pixel aspect are compatibility invariants of the
//! classic projection, not independent gameplay or user settings.
pub const LOGICAL_WIDTH: f32 = 640.0;
pub const LOGICAL_HEIGHT: f32 = 350.0;
pub const LOGICAL_PIXEL_WIDTH: f32 = 3.0 / 4.0;
pub const DISPLAY_WIDTH: f32 = LOGICAL_WIDTH * LOGICAL_PIXEL_WIDTH;
pub const DEFAULT_WINDOW_WIDTH: f64 = 1024.0;
pub const DEFAULT_WINDOW_HEIGHT: f64 = 560.0;
pub const MAX_CATCH_UP_STEPS: u32 = 8;
pub const MSAA_SAMPLES: u32 = 4;
pub const INITIAL_VERTEX_BUFFER_BYTES: u64 = 4096;
/// Angular units per original BIOS interval, converted to 60 Hz by the integrator.
pub const INTRO_MODEL_ANGULAR_RATE: i64 = 32;
pub const INTRO_OBSERVER_ANGULAR_RATE: i64 = -16;
