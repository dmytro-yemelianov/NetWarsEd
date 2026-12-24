//! Frame-clock trace for comparison with the original DOS timer instructions.
use std::io::{self, BufRead};

use netwars_client::spatial::{FlightScene, DISPLAY_STEP};
use netwars_spatial::Input;

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read clock trace");
        let mut scene = FlightScene::practice();
        let output: Vec<_> = line
            .split_whitespace()
            .map(|unit| {
                let units: u32 = unit.parse().expect("sixteenths of a BIOS period");
                scene
                    .frame(DISPLAY_STEP * f64::from(units) / 16.0, Input::default())
                    .expect("valid frame duration")
                    .to_string()
            })
            .collect();
        println!("{}", output.join(" "));
    }
}
