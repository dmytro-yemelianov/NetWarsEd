//! Retained numbers from isolated DOS machine-code execution, without assets.
#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn ram_tumble_and_rng_match_retained_dos_observations() {
    let mut count = 0;
    for (i, line) in include_str!("fixtures/dos-ramming-v206.txt")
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
