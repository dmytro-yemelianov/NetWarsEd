#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn linked_phases_match_retained_dos_cpu_observations() {
    let mut count = 0;
    for (i, line) in include_str!("fixtures/dos-linked-phases-v206.txt")
        .lines()
        .enumerate()
    {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (request, expected) = line.split_once('\t').expect("request TAB response");
        assert_eq!(
            wire::process(request).unwrap(),
            expected,
            "observation line {}",
            i + 1
        );
        count += 1;
    }
    assert_eq!(count, 64);
}
