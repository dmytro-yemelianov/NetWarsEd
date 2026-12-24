//! Numeric line calls for the recovered normal-mode flight instruments.
use netwars_client::spatial::mission_instrument_lines;
use netwars_spatial::Axis3;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let w: Vec<i32> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(w.len(), 7);
        let velocity = Axis3 {
            x: w[2] as i16,
            y: w[3] as i16,
            z: w[4] as i16,
        };
        let lines = mission_instrument_lines(w[0], w[1] as i16, velocity, w[5] as i16, w[6] as i16);
        let mut out = vec![lines.len().to_string()];
        for line in lines {
            out.extend(line.map(|n| n.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
