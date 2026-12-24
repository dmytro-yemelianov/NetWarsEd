//! Trace clipped DOS-style star pixels and whole projected starfields.
use netwars_client::spatial::classic_star_pixels;
use netwars_spatial::{project_star, Axis3, Basis, STAR_DIRECTIONS};
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut words = line.split_whitespace();
        let command = words.next().unwrap();
        let values = words.map(|s| s.parse::<i16>().unwrap()).collect::<Vec<_>>();
        let pixels = if command == "pixel" {
            classic_star_pixels(values[0], values[1], values[2])
        } else {
            let axis = |i| Axis3 {
                x: values[i],
                y: values[i + 1],
                z: values[i + 2],
            };
            let basis = Basis {
                forward: axis(1),
                right: axis(4),
                up: axis(7),
            };
            STAR_DIRECTIONS
                .iter()
                .take(if values[0] == 0 { 256 } else { 64 })
                .enumerate()
                .flat_map(|(index, star)| {
                    project_star(basis, *star)
                        .map_or_else(Vec::new, |(x, y)| classic_star_pixels(x, y, index as i16))
                })
                .collect()
        };
        let mut out = vec![pixels.len().to_string()];
        for (x, y) in pixels {
            out.extend([x.to_string(), y.to_string()]);
        }
        println!("{}", out.join(" "));
    }
}
