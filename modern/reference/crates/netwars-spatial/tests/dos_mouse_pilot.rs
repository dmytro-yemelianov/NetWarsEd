#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn mouse_pilot_matches_retained_dos_observations() {
    let mut count = 0;
    for line in [
        include_str!("fixtures/dos-mouse-pilot-v206.txt"),
        include_str!("fixtures/dos-mouse-callback-v206.txt"),
    ]
    .into_iter()
    .flat_map(str::lines)
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let (request, expected) = line.split_once('\t').unwrap();
        assert_eq!(wire::process(request).unwrap(), expected, "{request}");
        count += 1;
    }
    assert!(count >= 40);
}

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn mouse_pilot_matches_lean_ir() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    let rows: Vec<_> = [
        include_str!("fixtures/dos-mouse-pilot-v206.txt"),
        include_str!("fixtures/dos-mouse-callback-v206.txt"),
    ]
    .into_iter()
    .flat_map(str::lines)
    .filter(|line| !line.is_empty() && !line.starts_with('#'))
    .map(|line| line.split_once('\t').unwrap())
    .collect();
    let executable = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../lean/.lake/build/bin/netwars_ir");
    let mut child = Command::new(executable)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let requests = rows
        .iter()
        .map(|(request, _)| format!("{request}\n"))
        .collect::<String>();
    let writer = std::thread::spawn(move || input.write_all(requests.as_bytes()).unwrap());
    let actual = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    writer.join().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(actual.len(), rows.len());
    for ((request, expected), result) in rows.iter().zip(actual) {
        assert_eq!(result, *expected, "{request}");
    }
}
