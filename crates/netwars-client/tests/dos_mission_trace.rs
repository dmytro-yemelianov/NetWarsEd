//! Retained observations from controlled consecutive DOS main-loop instructions.
#[path = "support/mission_trace.rs"]
mod mission_trace;
#[allow(dead_code)]
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
mod wire;

#[test]
fn mission_traces_match_retained_dos_observations() {
    verify_fixture(include_str!("fixtures/dos-mission-trace-v206.txt"), 30);
}

#[test]
fn type_four_and_lost_linked_objects_match_retained_dos_traces() {
    verify_fixture(
        include_str!("fixtures/dos-raider-mission-trace-v206.txt"),
        70,
    );
}

#[test]
fn mouse_missions_match_retained_dos_traces() {
    verify_fixture(
        include_str!("fixtures/dos-mouse-mission-trace-v206.txt"),
        30,
    );
}

#[test]
fn later_stages_match_retained_dos_traces() {
    verify_fixture(include_str!("fixtures/dos-later-stages-trace-v206.txt"), 48);
}

#[test]
fn mission_raiders_destroy_and_carry_away_claimed_objects() {
    let mut scene = mission_trace::scene("level4");
    for tick in 1..=730 {
        mission_trace::step(&mut scene, "level4", tick);
        match tick {
            480 => {
                assert_eq!(
                    (
                        scene.enemies[3].active,
                        scene.enemies[3].phase,
                        scene.enemies[3].target
                    ),
                    (4, 3, Some(1))
                );
                assert_eq!(
                    (
                        scene.linked_objects[1].active,
                        scene.linked_objects[1].phase,
                        scene.linked_objects[1].target
                    ),
                    (1, 1, Some(3))
                );
                assert_eq!(scene.linked_remaining, 6);
            }
            481 => assert_eq!(
                (
                    scene.enemies[3].phase,
                    scene.linked_objects[1].phase,
                    scene.linked_remaining
                ),
                (4, -1, 5)
            ),
            729 => {
                assert_eq!(
                    (
                        scene.enemies[0].active,
                        scene.enemies[0].phase,
                        scene.enemies[0].target
                    ),
                    (1, 4, Some(0))
                );
                assert_eq!(
                    (
                        scene.linked_objects[0].active,
                        scene.linked_objects[0].phase,
                        scene.linked_remaining
                    ),
                    (1, 2, 5)
                );
            }
            730 => assert_eq!(
                (
                    scene.enemies[0].active,
                    scene.linked_objects[0].active,
                    scene.linked_remaining
                ),
                (0, 0, 4)
            ),
            _ => {}
        }
    }
}

#[test]
fn missing_all_linked_objects_spawns_attackers_and_runs_death_countdown() {
    use netwars_client::spatial::BattleStatus;
    let mut scene = mission_trace::scene("no_linked");
    for tick in 1..=300 {
        mission_trace::step(&mut scene, "no_linked", tick);
        match tick {
            64 => {
                assert_eq!((scene.enemies[0].active, scene.enemies[0].phase), (4, 4));
                assert_eq!(scene.mission.unwrap().spawn.quotas[0], 7);
                assert_eq!(scene.linked_remaining, 0);
            }
            226 => assert_eq!(scene.shields, 0),
            290 | 300 => {
                assert_eq!(scene.battle_status(), BattleStatus::Defeat);
                assert!(scene.is_simulating());
            }
            _ => {}
        }
    }
}

fn verify_fixture(fixture: &str, minimum_records: usize) {
    let mut current = "";
    let mut tick = 0;
    let mut scene = mission_trace::scene("idle");
    let mut records = 0;
    for line in fixture
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let (header, fields) = line.split_once('\t').expect("scenario and observations");
        let (scenario, next_tick) = header.split_once(' ').expect("scenario and tick");
        let next_tick: usize = next_tick.parse().unwrap();
        if scenario != current {
            current = scenario;
            scene = mission_trace::scene(scenario);
            tick = 0;
        }
        assert!(next_tick > tick);
        while tick < next_tick {
            tick += 1;
            mission_trace::step(&mut scene, scenario, tick);
        }
        let actual = mission_trace::snapshot(&scene);
        for field in fields.split_whitespace() {
            let (index, expected) = field.split_once(':').unwrap();
            let index: usize = index.parse().unwrap();
            let expected: i64 = expected.parse().unwrap();
            assert_eq!(
                actual[index], expected,
                "{scenario} tick {tick} field {index}"
            );
        }
        records += 1;
    }
    assert!(
        records >= minimum_records,
        "DOS trace fixture is incomplete"
    );
}
