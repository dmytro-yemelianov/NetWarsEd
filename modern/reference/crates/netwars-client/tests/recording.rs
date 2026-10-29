use netwars_client::engine::{EngineError, GameEngine, TICK_DURATION_SECS};
use netwars_ir::combat::ShipInput;
use netwars_recording::{
    replay::{Action, Outcome},
    snapshot, Error,
};

#[test]
fn live_capture_replays_inputs_resets_and_loaded_checkpoints() {
    let mut live = GameEngine::new(2, &[0, 1, 3]);
    let mut control = GameEngine::new(2, &[0, 1, 3]);
    live.start_recording().unwrap();
    let mut checkpoint = None;
    for tick in 0..500 {
        let input = ShipInput {
            brake: tick % 31 == 0,
            turn: if tick % 7 == 0 { 512 } else { -31 },
            thrust: 512,
            fire: tick % 3 == 0,
        };
        live.update(TICK_DURATION_SECS, input).unwrap();
        control.update(TICK_DURATION_SECS, input).unwrap();
        assert_eq!(live.state, control.state);
        assert_eq!(live.recent_events, control.recent_events);
        if tick == 73 {
            checkpoint = Some(snapshot::decode(&snapshot::encode(&live.state).unwrap()).unwrap());
        }
        if tick == 199 {
            live.restart().unwrap();
            control.restart().unwrap();
        }
        if tick == 299 {
            live.restore(checkpoint.unwrap()).unwrap();
            control.restore(checkpoint.unwrap()).unwrap();
        }
    }
    let replay = live.stop_recording().unwrap();
    assert_eq!(replay.verify().unwrap(), live.state);
    assert_eq!(replay.records().len(), 502);
    assert_eq!(
        replay
            .records()
            .iter()
            .filter(|r| matches!(r.action, Action::Reset(_)))
            .count(),
        2
    );
}

#[test]
fn invalid_inputs_are_captured_without_advancing_simulation() {
    let mut live = GameEngine::new(0, &[1]);
    let initial = live.state;
    live.start_recording().unwrap();
    let result = live.update(
        TICK_DURATION_SECS,
        ShipInput {
            turn: 2049,
            ..ShipInput::default()
        },
    );
    assert!(matches!(result, Err(EngineError::Step(_))));
    assert_eq!(live.state, initial);
    let replay = live.stop_recording().unwrap();
    assert!(matches!(replay.records()[0].outcome, Outcome::Rejected(_)));
    assert_eq!(replay.verify().unwrap(), initial);
}

#[test]
fn capture_rejects_out_of_band_state_edits_and_nonfinite_frame_time() {
    let mut live = GameEngine::new(0, &[1]);
    live.start_recording().unwrap();
    let initial = live.state;
    for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0] {
        assert!(matches!(
            live.update(dt, ShipInput::default()),
            Err(EngineError::InvalidDeltaTime)
        ));
        assert_eq!(live.state, initial);
        assert!(live.recording().unwrap().records().is_empty());
    }
    live.state.scores[0] = 99;
    assert!(matches!(
        live.update(TICK_DURATION_SECS, ShipInput::default()),
        Err(EngineError::Recording(Error::RecordingStateMismatch))
    ));
    assert!(live.recording().unwrap().records().is_empty());
    assert_eq!(live.recording().unwrap().final_state(), &initial);
}
