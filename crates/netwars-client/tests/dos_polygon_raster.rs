use netwars_client::polygon::classic_polygon_spans;

#[test]
fn synthetic_faces_match_original_dos_scanlines() {
    let mut cases = 0;
    for line in include_str!("fixtures/dos-polygon-raster-v206.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let (input, output) = line.split_once('\t').unwrap();
        let coordinates: Vec<i16> = input
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let points: Vec<_> = coordinates.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        let expected: Vec<i16> = output
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let spans = classic_polygon_spans(&points);
        let mut actual = vec![spans.len() as i16];
        for (left, right, y) in spans {
            actual.extend([left, right, y]);
        }
        assert_eq!(actual, expected, "polygon {points:?}");
        cases += 1;
    }
    assert!(cases >= 180);
}
