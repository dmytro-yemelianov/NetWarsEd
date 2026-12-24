//! Numeric observations from the original type-3 routine, without binary assets.
#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn guard_states_and_shots_match_retained_dos_observations() {
    let mut count = 0;
    for (i, line) in include_str!("fixtures/dos-guards-v206.txt")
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
            i + 1
        );
        count += 1;
    }
    assert_eq!(count, 64);
}
