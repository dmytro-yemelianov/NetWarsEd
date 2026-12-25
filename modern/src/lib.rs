//! Modern presentation over the independently verified classic simulation.
pub mod batch;
mod body_motion60;
pub mod clock60;
pub mod combat60;
pub mod control60;
pub mod control_editor;
pub mod controls;
pub mod enemy60;
mod explosion_age;
pub mod flight60;
pub mod game;
pub mod hostile60;
pub mod hostile_missile60;
pub mod hud60;
pub mod input;
pub mod linked60;
pub mod missile60;
pub mod mission60;
pub mod motion60;
pub mod orientation60;
pub mod pickup60;
pub mod practice60;
pub mod projectile60;
pub mod properties;
pub mod raider60;
mod rotation_integrator60;
pub mod ship_models;
pub mod sky;
pub mod spawn60;
pub mod touch;
pub mod view;

#[path = "generated/rotation60.rs"]
pub mod rotation60;
#[path = "generated/time60.rs"]
pub mod time60;

#[cfg(test)]
#[path = "../../crates/netwars-client/tests/support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[cfg(test)]
#[path = "../../crates/netwars-spatial/tests/support/missile_wire.rs"]
#[allow(dead_code)]
mod wire;
