use netwars_core::canonical;
use netwars_core::snapshot;
use netwars_kernel::step::*;
use netwars_kernel::store::*;
use netwars_kernel::types::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct FixtureData {
    name: String,
    description: String,
    expected_canonical: String,
}

fn check_or_save_fixture(name: &str, description: &str, final_state: &GameState) {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture_path = manifest_dir.join("../../tests/fixtures").join(format!("{}.json", name));
    let actual_canonical = canonical::record(final_state);

    if !fixture_path.exists() || std::env::var("UPDATE_FIXTURES").is_ok() {
        if let Some(parent) = fixture_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let data = FixtureData {
            name: name.to_string(),
            description: description.to_string(),
            expected_canonical: actual_canonical.clone(),
        };
        let json = serde_json::to_string_pretty(&data).expect("serialize fixture");
        fs::write(&fixture_path, json).expect("write fixture");
    }

    let content = fs::read_to_string(&fixture_path).expect("read fixture");
    let data: FixtureData = serde_json::from_str(&content).expect("parse fixture");
    assert_eq!(
        actual_canonical, data.expected_canonical,
        "Fixture mismatch for scenario: {}",
        name
    );
}

fn idle_joint() -> JointInput {
    JointInput {
        ships: [ShipInput {
            turn: 0,
            thrust: 0,
            fire: false,
        }; MAX_SHIPS],
    }
}

#[test]
fn fixture_01_idle() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    for _ in 0..10 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "idle",
        "One ship sits idle for 10 ticks with zero inputs",
        &s,
    );
}

#[test]
fn fixture_02_turn_left() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut inp = idle_joint();
    inp.ships[0].turn = -100;
    for _ in 0..5 {
        step(&mut s, &inp).unwrap();
    }
    check_or_save_fixture(
        "turn_left",
        "One ship turns left for 5 ticks",
        &s,
    );
}

#[test]
fn fixture_03_turn_right() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut inp = idle_joint();
    inp.ships[0].turn = 200;
    for _ in 0..5 {
        step(&mut s, &inp).unwrap();
    }
    check_or_save_fixture(
        "turn_right",
        "One ship turns right for 5 ticks",
        &s,
    );
}

#[test]
fn fixture_04_accelerate() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut inp = idle_joint();
    inp.ships[0].thrust = 100;
    for _ in 0..5 {
        step(&mut s, &inp).unwrap();
    }
    check_or_save_fixture(
        "accelerate",
        "One ship thrusts along heading 0 for 5 ticks",
        &s,
    );
}

#[test]
fn fixture_05_decelerate() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut fwd = idle_joint();
    fwd.ships[0].thrust = 100;
    for _ in 0..5 {
        step(&mut s, &fwd).unwrap();
    }
    let mut turn = idle_joint();
    turn.ships[0].turn = 2048; // 16 ticks * 2048 = 32768 (180 deg)
    for _ in 0..16 {
        step(&mut s, &turn).unwrap();
    }
    let mut rev = idle_joint();
    rev.ships[0].thrust = 100;
    for _ in 0..5 {
        step(&mut s, &rev).unwrap();
    }
    check_or_save_fixture(
        "decelerate",
        "One ship accelerates forward then turns 180 deg and thrusts backwards",
        &s,
    );
}

#[test]
fn fixture_06_single_shot() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    for _ in 0..5 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "single_shot",
        "One ship fires a single projectile followed by 5 idle ticks",
        &s,
    );
}

#[test]
fn fixture_07_hold_fire() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    for _ in 0..15 {
        step(&mut s, &fire_inp).unwrap();
    }
    check_or_save_fixture(
        "hold_fire",
        "One ship holds fire for 15 ticks exercising cooldown and reload",
        &s,
    );
}

#[test]
fn fixture_08_fire_at_cooldown_boundary() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    for _ in 1..10 {
        step(&mut s, &idle_joint()).unwrap();
    }
    step(&mut s, &fire_inp).unwrap();
    check_or_save_fixture(
        "fire_at_cooldown_boundary",
        "One ship fires at tick 0 and fires again exactly on tick 10 at expiration",
        &s,
    );
}

#[test]
fn fixture_09_miss() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 0, 500 * 65536, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    for _ in 0..20 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "miss",
        "Projectile passes perpendicular to target without hitting",
        &s,
    );
}

#[test]
fn fixture_10_grazing_hit() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 100 * 65536, 0, 16384).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    step(&mut s, &idle_joint()).unwrap();
    check_or_save_fixture(
        "grazing_hit",
        "Projectile spawns within collision reach of target ship and registers a hit",
        &s,
    );
}

#[test]
fn fixture_11_lifetime_expiry() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    for _ in 0..151 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "lifetime_expiry",
        "Projectile flies until bulletMaxAge (150) ticks and expires",
        &s,
    );
}

#[test]
fn fixture_12_multiple_hit_candidates() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 80 * 65536, 0, 0).unwrap();
    spawn_ship(&mut s, 90 * 65536, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    step(&mut s, &idle_joint()).unwrap();
    check_or_save_fixture(
        "multiple_hit_candidates",
        "Two candidate ships within collision reach, hits first candidate in index order",
        &s,
    );
}

#[test]
fn fixture_13_simultaneous_shots() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 500 * 65536, 0, 32768).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    fire_inp.ships[1].fire = true;
    step(&mut s, &fire_inp).unwrap();
    for _ in 0..5 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "simultaneous_shots",
        "Two ships fire at each other simultaneously on the same tick",
        &s,
    );
}

#[test]
fn fixture_14_owner_dies_midflight() {
    let mut s = GameState::empty();
    let h0 = spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 100 * 65536, 0, 0).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    step(&mut s, &fire_inp).unwrap();
    destroy_ship(&mut s, h0);
    step(&mut s, &idle_joint()).unwrap();
    check_or_save_fixture(
        "owner_dies_midflight",
        "Owner ship is destroyed while projectile is in flight; projectile still resolves hit",
        &s,
    );
}

#[test]
fn fixture_15_slot_reuse() {
    let mut s = GameState::empty();
    let h0 = spawn_ship(&mut s, 0, 0, 0).unwrap();
    destroy_ship(&mut s, h0);
    let h0_new = spawn_ship(&mut s, 50 * 65536, 50 * 65536, 1000).unwrap();
    assert_eq!(h0_new.index, h0.index);
    assert_ne!(h0_new.generation, h0.generation);
    step(&mut s, &idle_joint()).unwrap();
    check_or_save_fixture(
        "slot_reuse",
        "Ship slot is destroyed and reused with an incremented generation handle",
        &s,
    );
}

#[test]
fn fixture_16_save_load_midcombat() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 200 * 65536, 0, 32768).unwrap();
    let mut fire_inp = idle_joint();
    fire_inp.ships[0].fire = true;
    for _ in 0..3 {
        step(&mut s, &fire_inp).unwrap();
    }
    let blob = snapshot::encode(&s);
    let mut restored = snapshot::decode(&blob).unwrap();
    for _ in 0..3 {
        step(&mut restored, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "save_load_midcombat",
        "Simulation state encoded to binary snapshot and restored mid-combat",
        &restored,
    );
}

#[test]
fn fixture_17_empty_scene() {
    let mut s = GameState::empty();
    for _ in 0..10 {
        step(&mut s, &idle_joint()).unwrap();
    }
    check_or_save_fixture(
        "empty_scene",
        "Empty scene with no entities stepped for 10 ticks",
        &s,
    );
}

#[test]
fn fixture_18_full_scene() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 500 * 65536, 0, 16384).unwrap();
    spawn_ship(&mut s, 0, 500 * 65536, 32768).unwrap();
    spawn_ship(&mut s, 500 * 65536, 500 * 65536, 49152).unwrap();
    let mut inp = idle_joint();
    inp.ships[0].fire = true;
    inp.ships[1].thrust = 50;
    inp.ships[2].turn = 100;
    inp.ships[3].fire = true;
    for _ in 0..10 {
        step(&mut s, &inp).unwrap();
    }
    check_or_save_fixture(
        "full_scene",
        "All 4 ship slots populated and active with mixed inputs for 10 ticks",
        &s,
    );
}

#[test]
fn fixture_19_invalid_input() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    let mut bad_inp = idle_joint();
    bad_inp.ships[0].thrust = 30000; // invalid thrust
    assert!(step(&mut s, &bad_inp).is_err());
    check_or_save_fixture(
        "invalid_input",
        "Invalid input out of range is rejected and leaves state completely unchanged",
        &s,
    );
}

#[test]
fn fixture_20_repeated_input() {
    let mut s = GameState::empty();
    spawn_ship(&mut s, 0, 0, 0).unwrap();
    spawn_ship(&mut s, 200 * 65536, 200 * 65536, 16384).unwrap();
    let mut inp = idle_joint();
    inp.ships[0].turn = 50;
    inp.ships[0].thrust = 20;
    inp.ships[1].turn = -50;
    inp.ships[1].thrust = 30;
    for _ in 0..50 {
        step(&mut s, &inp).unwrap();
    }
    check_or_save_fixture(
        "repeated_input",
        "Deterministic trajectory over 50 ticks under continuous steering and thrust",
        &s,
    );
}
