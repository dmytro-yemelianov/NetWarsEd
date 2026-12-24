//! Original vector glyph/text line calls using a local verified image.
use netwars_client::{
    classic_models::local_models,
    spatial::{
        classic_vector_glyph_lines, classic_vector_text_lines, mission_instrument_glyph_lines,
        stage_intro_texts,
    },
};
use std::io::{self, BufRead};
fn main() {
    let models = local_models().expect("verified local DOS image required");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let values: Vec<_> = line.split_whitespace().collect();
        assert_eq!(values.len(), 6);
        let x = values[1].parse::<i16>().unwrap();
        let y = values[2].parse::<i16>().unwrap();
        let color = values[3].parse::<i16>().unwrap();
        let scale = values[4].parse::<i16>().unwrap();
        let bytes: Vec<u8> = values[5]
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let lines = match values[0] {
            "hud" => mission_instrument_glyph_lines(&models),
            "intro" => {
                assert_eq!(bytes.len(), 4);
                let quotas = [
                    i16::from(bytes[0]),
                    i16::from(bytes[1]),
                    i16::from(bytes[2]),
                    i16::from(bytes[3]),
                ];
                stage_intro_texts(0, quotas, 500)
                    .into_iter()
                    .filter(|call| call.vector)
                    .flat_map(|call| {
                        classic_vector_text_lines(
                            &models,
                            call.x,
                            call.y,
                            call.color,
                            call.centered,
                            call.text.as_bytes(),
                        )
                    })
                    .collect()
            }
            "glyph" => {
                assert_eq!(bytes.len(), 1);
                classic_vector_glyph_lines(&models, x, y, color, scale, bytes[0])
            }
            "text" => classic_vector_text_lines(&models, x, y, color, scale, &bytes),
            _ => panic!("unknown request"),
        };
        let mut out = vec![lines.len().to_string()];
        for line in lines {
            out.extend(line.map(|v| v.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
