#[allow(dead_code)]
#[path = "support/missile_wire.rs"]
mod wire;
use netwars_spatial::{initial_linked_objects, type_four_at, type_one_at, Basis, Vec3};
use std::{
    fmt::Write as _,
    io::{BufRead, BufReader, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

#[test]
#[ignore = "requires built Lean executable; run tools/ir/check.sh"]
fn raider_states_and_linked_effects_match_lean() {
    let mut requests = String::new();
    let mut expected = Vec::new();
    for kind in [1, 4] {
        for phase in [-1, 0, 1, 2, 3, 4] {
            for target_phase in [-1, 0, 1, 2] {
                for i in 0..40 {
                    let mut npc = if kind == 1 {
                        type_one_at(Vec3::default(), Basis::default(), 500)
                    } else {
                        type_four_at(Vec3::default(), Basis::default())
                    };
                    npc.phase = phase;
                    npc.visual_scale = [-1, 0, 1, 2, 3, 4, 5, 63, 64][i % 9];
                    npc.pos.x = (i as i64 - 20) * 200 * 65536;
                    npc.pos.z = 4000 * 65536;
                    let mut linked = initial_linked_objects()[i % 6];
                    linked.phase = target_phase;
                    if i % 7 == 0 {
                        linked.active = 0;
                    }
                    let mut words = wire::missile_words(npc);
                    words.extend([0, 0, 0]);
                    words.extend(wire::missile_words(linked));
                    words.extend([i64::from(i % 2 != 0), i64::from(i % 3 != 0)]);
                    let line = format!("raider {}", wire::join(&words));
                    expected.push(wire::process(&line).unwrap());
                    writeln!(requests, "{line}").unwrap();
                }
            }
        }
    }
    let exe =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lean/.lake/build/bin/netwars_ir");
    let mut child = Command::new(exe)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(requests.as_bytes()).unwrap());
    let actual: Vec<_> = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .collect::<Result<_, _>>()
        .unwrap();
    writer.join().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(a, e, "request {i}");
    }
    println!("{} raider requests match Lean", actual.len());
}
