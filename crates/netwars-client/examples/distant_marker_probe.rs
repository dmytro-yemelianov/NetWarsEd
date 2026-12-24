//! Logical pixels of the DOS distant-object marker, without GPU rasterization.
use netwars_client::spatial::distant_marker_pixels;
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let x: i16 = words.next().unwrap().parse().unwrap();
        let y: i16 = words.next().unwrap().parse().unwrap();
        let pixels = distant_marker_pixels(x, y);
        let mut out = vec![pixels.len().to_string()];
        for (x, y) in pixels {
            out.extend([x.to_string(), y.to_string()]);
        }
        println!("{}", out.join(" "));
    }
}
