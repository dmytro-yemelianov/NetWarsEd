use netwars_client::line::{classic_direct_line_pixels, classic_line_pixels};

#[test]
fn synthetic_lines_match_original_ega_pixel_order() {
    let mut count = 0;
    for line in include_str!("fixtures/dos-line-raster-v206.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let (input, output) = line.split_once('\t').unwrap();
        let coordinates: Vec<i16> = input
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let expected: Vec<i16> = output
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let pixels = classic_line_pixels(
            coordinates[0],
            coordinates[1],
            coordinates[2],
            coordinates[3],
        );
        let mut actual = vec![pixels.len() as i16];
        for (x, y) in pixels {
            actual.extend([x, y]);
        }
        assert_eq!(actual, expected, "line {coordinates:?}");
        count += 1;
    }
    assert!(count >= 200);
}

#[test]
fn direct_lines_match_original_ega_pixel_order() {
    let mut count = 0;
    for line in include_str!("fixtures/dos-direct-line-raster-v206.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let (input, output) = line.split_once('\t').unwrap();
        let coordinates: Vec<i16> = input
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let expected: Vec<i16> = output
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let pixels = classic_direct_line_pixels(
            coordinates[0],
            coordinates[1],
            coordinates[2],
            coordinates[3],
        );
        let mut actual = vec![pixels.len() as i16];
        for (x, y) in pixels {
            actual.extend([x, y]);
        }
        assert_eq!(actual, expected, "direct line {coordinates:?}");
        count += 1;
    }
    assert!(count >= 100);
}
