//! Render-independent text calls for comparison with the DOS HUD.
use netwars_client::spatial::mission_status_texts;
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let values: Vec<i32> = line
            .unwrap()
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(values.len(), 5);
        let lines = mission_status_texts(
            values[0],
            values[1] as i16,
            values[2] as i16,
            values[3] as i16,
            values[4] as i16,
        );
        let mut out = vec![lines.len().to_string()];
        for (x, y, text) in lines {
            out.extend([
                x.to_string(),
                y.to_string(),
                "12".to_owned(),
                "0".to_owned(),
                text.len().to_string(),
            ]);
            out.extend(text.bytes().map(|b| b.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
