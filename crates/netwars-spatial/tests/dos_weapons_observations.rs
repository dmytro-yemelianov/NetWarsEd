//! Retained numeric observations; no original artifact or emulator needed in CI.
#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn weapons_match_retained_original_dos_routine_observations() {
    let mut count = 0;
    for (line_number, line) in include_str!("fixtures/dos-weapons-v206.txt")
        .lines()
        .enumerate()
    {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (request, observed) = line.split_once('\t').expect("request TAB observation");
        assert_eq!(
            wire::process(request).unwrap(),
            observed,
            "observation line {}",
            line_number + 1
        );
        count += 1;
    }
    assert_eq!(count, 79);
}
