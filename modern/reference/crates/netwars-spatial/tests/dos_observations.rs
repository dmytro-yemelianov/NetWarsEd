//! Numeric observations retained from executing original controller/spawn bytes.
//! This test needs no third-party artifact or emulator at build/test time.
#[path = "support/wire.rs"]
#[allow(dead_code)] // Shared with the differential and interactive probe harnesses.
mod wire;

#[test]
fn reconstructed_flight_matches_retained_dos_routine_observations() {
    let observations = include_str!("fixtures/dos-flight-v206.txt");
    let mut count = 0;
    for (index, line) in observations.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (request, observed) = line.split_once('\t').expect("request TAB observation");
        let (state, input) = wire::parse(request).expect("well-formed observed request");
        let result = netwars_spatial::step(&state, input);
        assert_eq!(
            wire::response(result),
            observed,
            "observation line {}",
            index + 1
        );
        count += 1;
    }
    assert_eq!(count, 25, "retained evidence must not silently disappear");
}
