//! Compare local DOS font row writes to the original bitmap text routine.
use netwars_client::{
    classic_models::local_models,
    draw::{classic_bitmap_pixels, classic_bitmap_rows},
};
use std::io::{self, BufRead};
fn main() {
    let models = local_models().expect("verified local DOS image required");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let values: Vec<_> = line.split_whitespace().collect();
        assert_eq!(values.len(), 4);
        let x: i32 = values[0].parse().unwrap();
        let y: i32 = values[1].parse().unwrap();
        let centered: bool = values[2] == "1";
        let text: Vec<u8> = values[3]
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let mut origin = (320 + x) / 8;
        if centered {
            origin -= text.len().div_ceil(2) as i32;
        }
        let rows = classic_bitmap_rows(models.bitmap_font(), &text);
        let mut out = vec![rows.len().to_string()];
        for (dx, dy, mask) in rows {
            let offset = (175 + y + dy) * 80 + origin + dx / 8;
            out.extend([offset.to_string(), mask.to_string()]);
        }
        let pixels: Vec<_> = classic_bitmap_pixels(models.bitmap_font(), &text).collect();
        out.push(pixels.len().to_string());
        for (dx, dy) in pixels {
            out.extend([(origin * 8 + dx).to_string(), (175 + y + dy).to_string()]);
        }
        println!("{}", out.join(" "));
    }
}
