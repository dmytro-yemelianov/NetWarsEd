//! Trace immediate mission entry and subsequent BIOS-phase waits.
use std::io::{self, BufRead};

use netwars_client::spatial::{BiosPhase, FlightScene, PilotInput, DISPLAY_STEP};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read clock trace");
        let units: Vec<u32> = line
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let mut phase = BiosPhase::default();
        phase
            .advance(DISPLAY_STEP * f64::from(units[0]) / 16.0)
            .unwrap();
        let mut scene = FlightScene::mission();
        scene
            .start_after_intro(phase.phase(), PilotInput::default())
            .unwrap();
        let mut output = vec![scene.ticks.to_string()];
        for &duration in &units[1..] {
            let dt = DISPLAY_STEP * f64::from(duration) / 16.0;
            phase.advance(dt).unwrap();
            output.push(
                scene
                    .frame_with_controls(dt, |_| PilotInput::default())
                    .unwrap()
                    .to_string(),
            );
        }
        println!("{}", output.join(" "));
    }
}
