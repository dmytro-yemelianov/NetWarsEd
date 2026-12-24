use netwars_client::{
    engine::{GameEngine, TICK_DURATION_SECS},
    session::{distinct_paths, Options, Playback},
};
use netwars_ir::combat::{JointInput, ShipInput, State, Vec2};
use netwars_recording::replay::{Action, Outcome, Recorder};

#[test]
fn graphical_playback_uses_the_captured_inputs_for_different_frame_schedules() {
    let mut engine = GameEngine::new(0, &[1, 2, 3]);
    engine.start_recording().unwrap();
    for t in 0..500 {
        engine
            .update(
                TICK_DURATION_SECS,
                ShipInput {
                    turn: -31,
                    thrust: 512,
                    fire: t % 11 == 0,
                    brake: false,
                },
            )
            .unwrap();
        if t == 199 {
            engine.restart().unwrap();
        }
    }
    let replay = engine.stop_recording().unwrap();
    let expected_events: Vec<_> = replay
        .records()
        .iter()
        .flat_map(|r| match &r.outcome {
            Outcome::Step(events) => events.clone(),
            _ => vec![],
        })
        .collect();
    for delta in [TICK_DURATION_SECS / 2.0, 1.0] {
        let mut player = Playback::new(&replay).unwrap();
        let mut events = Vec::new();
        for _ in 0..2000 {
            events.extend(player.frame(delta, false).unwrap());
            if player.is_finished() {
                break;
            }
        }
        assert!(player.is_finished());
        assert_eq!(player.state(), replay.final_state());
        assert_eq!(events, expected_events);
        player.frame(10.0, true).unwrap();
        assert_eq!(player.cursor(), 0);
        assert_eq!(player.state(), replay.initial());
    }
}

#[test]
fn zero_time_actions_are_bounded_and_successful_ticks_use_logical_time() {
    let mut recorder = Recorder::new(State::default()).unwrap();
    for _ in 0..2048 {
        recorder.apply(Action::Reset(Box::default())).unwrap();
    }
    recorder
        .apply(Action::Spawn {
            slot: 0,
            pos: Vec2::default(),
            heading: 0,
        })
        .unwrap();
    let mut bad = JointInput::default();
    bad.ships[0].turn = 2049;
    recorder.apply(Action::Step(bad)).unwrap();
    recorder.apply(Action::Step(JointInput::default())).unwrap();
    let replay = recorder.finish();
    let mut player = Playback::new(&replay).unwrap();
    player.frame(0.0, false).unwrap();
    assert!(player.cursor() > 0 && player.cursor() < 2048);
    for _ in 0..5 {
        player.frame(0.0, false).unwrap();
    }
    assert_eq!(player.cursor(), replay.records().len() - 1);
    assert_eq!(player.state().tick, 0);
    assert!(player.frame(f32::INFINITY, false).is_err());
    player.frame(TICK_DURATION_SECS, false).unwrap();
    assert!(player.is_finished());
    assert_eq!(player.state().tick, 1);
}

#[test]
fn startup_modes_and_path_aliases_are_checked_before_writing() {
    let parse = |args: &[&str]| Options::parse(args.iter().map(|s| s.to_string()));
    assert!(parse(&["--record", "a.nwr", "--load", "b.nws"]).is_ok());
    assert!(parse(&["--replay", "a.nwr", "--record", "b.nwr"]).is_err());
    assert!(parse(&["--replay", "a.nwr", "--load", "b.nws"]).is_err());
    assert!(parse(&["--record"]).is_err());
    assert!(parse(&["--record", "a", "--record", "b"]).is_err());
    assert!(parse(&["--record", "a", "--snapshot", "a"]).is_err());
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("record.nwr");
    std::fs::write(&source, []).unwrap();
    let alias = dir.path().join("./record.nwr");
    assert!(distinct_paths(&source, &alias).is_err());
    let out = dir.path().join("./new.nwr");
    assert!(distinct_paths(&dir.path().join("new.nwr"), &out).is_err());
    #[cfg(unix)]
    {
        let real = dir.path().join("real");
        let alias = dir.path().join("alias");
        std::fs::create_dir(&real).unwrap();
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        assert!(distinct_paths(&real.join("missing/file"), &alias.join("missing/file")).is_err());
    }
}
