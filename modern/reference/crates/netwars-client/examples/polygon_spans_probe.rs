//! Trace the DOS-style logical scanlines for synthetic polygons.
use netwars_client::polygon::classic_polygon_spans;
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let values: Vec<i16> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let points: Vec<_> = values
            .chunks_exact(2)
            .map(|pair| (pair[0], pair[1]))
            .collect();
        let spans = classic_polygon_spans(&points);
        let mut output = vec![spans.len().to_string()];
        for (left, right, y) in spans {
            output.extend([left.to_string(), right.to_string(), y.to_string()]);
        }
        println!("{}", output.join(" "));
    }
}
