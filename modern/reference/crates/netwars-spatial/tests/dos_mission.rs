#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;

#[test]
fn mission_setup_and_spawning_match_retained_dos_observations() {
    for fixture in [
        include_str!("fixtures/dos-mission-setup-v206.txt"),
        include_str!("fixtures/dos-npc-spawn-v206.txt"),
        include_str!("fixtures/dos-stars-v206.txt"),
        include_str!("fixtures/dos-death-v206.txt"),
        include_str!("fixtures/dos-pickups-v206.txt"),
        include_str!("fixtures/dos-powered-v206.txt"),
        include_str!("fixtures/dos-interstage-v206.txt"),
        include_str!("fixtures/dos-live-models-v206.txt"),
        include_str!("fixtures/dos-stage-intro-v206.txt"),
        include_str!("fixtures/dos-radar-blip-v206.txt"),
        include_str!("fixtures/dos-hud-velocity-v206.txt"),
        include_str!("fixtures/dos-speaker-tick-v206.txt"),
        include_str!("fixtures/dos-interstage-model-v206.txt"),
        include_str!("fixtures/dos-death-resolution-v206.txt"),
        include_str!("fixtures/dos-initials-edit-v206.txt"),
        include_str!("fixtures/dos-level-select-v206.txt"),
        include_str!("fixtures/dos-rng-seed-v206.txt"),
        include_str!("fixtures/dos-title-cycle-v206.txt"),
        include_str!("fixtures/dos-distant-marker-v206.txt"),
        include_str!("fixtures/dos-star-pixels-v206.txt"),
        include_str!("fixtures/dos-circle-width-v206.txt"),
        include_str!("fixtures/dos-polygon-slope-v206.txt"),
        include_str!("fixtures/dos-line-boundary-v206.txt"),
        include_str!("fixtures/dos-face-winding-v206.txt"),
        include_str!("fixtures/dos-model-projection-v206.txt"),
        include_str!("fixtures/dos-projectile-projection-v206.txt"),
        include_str!("fixtures/dos-explosion-projection-v206.txt"),
    ] {
        let mut count = 0;
        for line in fixture
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (request, expected) = line.split_once('\t').expect("request TAB response");
            assert_eq!(wire::process(request).unwrap(), expected, "{request}");
            count += 1;
        }
        assert!(count >= 96);
    }
}

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn mission_setup_and_spawning_match_lean() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let mut input = String::new();
    let mut expected = Vec::new();
    for fixture in [
        include_str!("fixtures/dos-mission-setup-v206.txt"),
        include_str!("fixtures/dos-npc-spawn-v206.txt"),
        include_str!("fixtures/dos-stars-v206.txt"),
        include_str!("fixtures/dos-death-v206.txt"),
        include_str!("fixtures/dos-pickups-v206.txt"),
        include_str!("fixtures/dos-powered-v206.txt"),
        include_str!("fixtures/dos-interstage-v206.txt"),
        include_str!("fixtures/dos-live-models-v206.txt"),
        include_str!("fixtures/dos-stage-intro-v206.txt"),
        include_str!("fixtures/dos-radar-blip-v206.txt"),
        include_str!("fixtures/dos-hud-velocity-v206.txt"),
        include_str!("fixtures/dos-speaker-tick-v206.txt"),
        include_str!("fixtures/dos-interstage-model-v206.txt"),
        include_str!("fixtures/dos-death-resolution-v206.txt"),
        include_str!("fixtures/dos-initials-edit-v206.txt"),
        include_str!("fixtures/dos-level-select-v206.txt"),
        include_str!("fixtures/dos-rng-seed-v206.txt"),
        include_str!("fixtures/dos-title-cycle-v206.txt"),
        include_str!("fixtures/dos-distant-marker-v206.txt"),
        include_str!("fixtures/dos-star-pixels-v206.txt"),
        include_str!("fixtures/dos-circle-width-v206.txt"),
        include_str!("fixtures/dos-polygon-slope-v206.txt"),
        include_str!("fixtures/dos-line-boundary-v206.txt"),
        include_str!("fixtures/dos-face-winding-v206.txt"),
        include_str!("fixtures/dos-model-projection-v206.txt"),
        include_str!("fixtures/dos-projectile-projection-v206.txt"),
        include_str!("fixtures/dos-explosion-projection-v206.txt"),
    ] {
        for line in fixture
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (request, _) = line.split_once('\t').unwrap();
            input.push_str(request);
            input.push('\n');
            expected.push(wire::process(request).unwrap());
        }
    }
    let exe = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../lean/.lake/build/bin/netwars_ir");
    let mut child = Command::new(exe)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()).unwrap());
    let actual = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    writer.join().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(actual, expected);
}
