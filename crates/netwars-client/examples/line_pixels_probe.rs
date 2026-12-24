//! Emit the clipped logical VGA pixels of synthetic line segments.
use netwars_client::line::{classic_direct_line_pixels, classic_line_pixels};
use std::io::{self, BufRead};

fn main() {
    let direct = std::env::args().nth(1).as_deref() == Some("direct");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<i16> = line
            .split_whitespace()
            .map(|word| word.parse().unwrap())
            .collect();
        let pixels = if direct {
            classic_direct_line_pixels(words[0], words[1], words[2], words[3])
        } else {
            classic_line_pixels(words[0], words[1], words[2], words[3])
        };
        let mut output = vec![pixels.len().to_string()];
        for (x, y) in pixels {
            output.extend([x.to_string(), y.to_string()]);
        }
        println!("{}", output.join(" "));
    }
}
