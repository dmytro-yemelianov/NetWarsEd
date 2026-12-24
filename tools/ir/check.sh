#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
./tools/ir/generate.sh --check
cargo test --locked -p netwars-ir
cargo test --locked -p netwars-ir --test differential -- --ignored --nocapture
cargo test --locked --release -p netwars-ir --test differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial
cargo test --locked -p netwars-spatial --test differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test missile_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test missile_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test enemy_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test enemy_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test collision_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test collision_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test dos_mouse_pilot -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test dos_mouse_pilot -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test guard_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test guard_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test linked_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test linked_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test hostile_missile_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test hostile_missile_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test raider_differential -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test raider_differential -- --ignored --nocapture
cargo test --locked -p netwars-spatial --test dos_mission -- --ignored --nocapture
cargo test --locked --release -p netwars-spatial --test dos_mission -- --ignored --nocapture
