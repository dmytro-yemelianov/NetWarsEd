//! Conformance test harness and fixture loader for NetWars.

use netwars_core::canonical;
use netwars_kernel::types::GameState;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureInput {
    pub turn: i16,
    pub thrust: i16,
    pub fire: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureJointInput {
    pub ships: Vec<FixtureInput>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureShip {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub heading: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureScenario {
    pub name: String,
    pub initial_ships: Vec<FixtureShip>,
    pub trace: Vec<FixtureJointInput>,
    pub expected_canonical: String,
}

/// Helper to render canonical state.
pub fn canonical_record(s: &GameState) -> String {
    canonical::record(s)
}
