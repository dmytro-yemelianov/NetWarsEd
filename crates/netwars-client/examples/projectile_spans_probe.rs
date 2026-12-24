//! Trace clipped logical scanlines for original projectile primitives.
use netwars_client::spatial::classic_projectile_spans;
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let values: Vec<i16> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let spans = classic_projectile_spans(values[0], values[1], values[2], values[3], values[4]);
        let mut out = vec![spans.len().to_string()];
        for (left, right, y) in spans {
            out.extend([left.to_string(), right.to_string(), y.to_string()]);
        }
        println!("{}", out.join(" "));
    }
}
