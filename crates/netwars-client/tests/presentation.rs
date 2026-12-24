use netwars_client::{
    audio::{synthesize, synthesize_speaker, SAMPLE_RATE},
    draw::{RenderBuffer, Viewport},
    effects::{capture, Cue, CueKind, Effects, MAX_BURSTS, MAX_CUES},
    engine::{GameEngine, TICK_DURATION_SECS},
    menu::{Action as MenuAction, Intent, Menu, Screen},
    session::Playback,
};
use netwars_ir::combat::*;
use netwars_recording::replay::{Action, Recorder};

fn duel() -> State {
    let mut state = State::default();
    spawn_ship(&mut state, 0, Vec2::default(), 0).unwrap();
    spawn_ship(
        &mut state,
        1,
        Vec2 {
            x: 500 * 65536,
            y: 0,
        },
        32768,
    )
    .unwrap();
    state
}

#[test]
fn cues_capture_post_tick_positions_before_a_projectile_slot_is_reused() {
    let mut state = duel();
    let target = ShipHandle {
        slot: ShipIndex::new(1).unwrap(),
        generation: 1,
    };
    let owner = ShipHandle {
        slot: ShipIndex::new(0).unwrap(),
        generation: 1,
    };
    state.ships[1].hp = 1;
    state.projectiles[0] = Projectile {
        alive: true,
        generation: 7,
        pos: state.ships[1].pos,
        vel: Vec2 { x: 65536, y: 0 },
        ttl: 10,
        owner,
    };
    let events = step(&mut state, &JointInput::default()).unwrap();
    let mut cues = Vec::new();
    capture(&state, events.as_slice(), &mut cues);
    assert_eq!(cues.len(), 2);
    assert_eq!(
        cues[0],
        Cue {
            kind: CueKind::Impact,
            pos: Vec2 {
                x: 501 * 65536,
                y: 0
            },
            owner: Some(owner),
            target: Some(target)
        }
    );
    assert_eq!(cues[1].kind, CueKind::Explosion);
    let captured = cues.clone();
    state.projectiles[0].generation += 1;
    state.projectiles[0].pos.x = -1000 * 65536;
    assert_eq!(cues, captured);
    let mut stale = Vec::new();
    capture(&state, &events.as_slice()[..1], &mut stale);
    assert!(
        stale.is_empty(),
        "stale handles must never locate a newer projectile"
    );
}

#[test]
fn live_and_replay_capture_identical_cues_even_with_multiple_ticks_per_frame() {
    let mut live = GameEngine::new(0, &[1, 2, 3]);
    live.start_recording().unwrap();
    let mut expected = Vec::new();
    for _ in 0..60 {
        live.update(
            TICK_DURATION_SECS,
            ShipInput {
                fire: true,
                ..ShipInput::default()
            },
        )
        .unwrap();
        expected.extend_from_slice(&live.recent_cues);
    }
    let replay = live.stop_recording().unwrap();
    let mut player = Playback::new(&replay).unwrap();
    player.frame(0.6, false).unwrap();
    assert_eq!(player.cues(), expected);
    assert_eq!(*player.state(), live.state);
    player.frame(0.0, false).unwrap();
    assert!(
        player.cues().is_empty(),
        "old events must not sound again on a frame without a tick"
    );
    player.frame(1.0, true).unwrap();
    assert!(player.reset_in_frame());
    assert!(player.cues().is_empty());
}

#[test]
fn replay_resets_discard_earlier_effects_within_the_same_frame() {
    let mut recorder = Recorder::new(duel()).unwrap();
    let mut input = JointInput::default();
    input.ships[0].fire = true;
    recorder.apply(Action::Step(input)).unwrap();
    recorder.apply(Action::Reset(Box::new(duel()))).unwrap();
    let replay = recorder.finish();
    let mut player = Playback::new(&replay).unwrap();
    player.frame(1.0, false).unwrap();
    assert!(player.reset_in_frame());
    assert!(player.cues().is_empty());
    assert_eq!(player.state(), replay.final_state());
}

#[test]
fn effect_lifetimes_capacity_sound_distance_and_rendering_do_not_mutate_state() {
    let mut state = duel();
    state.ships[0].pos.x = ARENA_HALF - 100 * 65536;
    let owner = ShipHandle {
        slot: ShipIndex::new(1).unwrap(),
        generation: 1,
    };
    let cue = Cue {
        kind: CueKind::Shot,
        pos: Vec2 {
            x: -ARENA_HALF + 100 * 65536,
            y: 0,
        },
        owner: Some(owner),
        target: None,
    };
    let mut effects = Effects::default();
    let mix = effects.frame(0.0, &[cue], Ruleset::ArenaV2, &state, 0);
    assert!(mix[0] > 0.2, "nearby shots across the seam remain audible");
    let mut legacy = Effects::default();
    assert_eq!(
        legacy.frame(0.0, &[cue], Ruleset::LegacyV1, &state, 0),
        [0.0; 3]
    );
    let mut buf = RenderBuffer::new();
    let before = state;
    effects.render(
        Ruleset::ArenaV2,
        &state,
        0,
        &Viewport::new(1024.0, 768.0),
        &mut buf,
    );
    assert!(buf.line_count() > 0);
    assert_eq!(state, before);
    for _ in 0..5 {
        effects.frame(0.0, &[cue; MAX_CUES], Ruleset::ArenaV2, &state, 0);
    }
    assert_eq!(effects.len(), MAX_BURSTS);
    effects.frame(1.0, &[], Ruleset::ArenaV2, &state, 0);
    assert!(effects.is_empty());
    let mut cues = Vec::new();
    let mut input = JointInput::default();
    input.ships[0].fire = true;
    let events = step(&mut state, &input).unwrap();
    for _ in 0..MAX_CUES + 1 {
        capture(&state, events.as_slice(), &mut cues);
    }
    assert_eq!(cues.len(), MAX_CUES);
    effects.clear();
    assert!(effects.is_empty());
}

#[test]
fn synthesized_sounds_decode_have_headroom_and_fade_to_silence() {
    for kind in [CueKind::Shot, CueKind::Impact, CueKind::Explosion] {
        let wave = synthesize(kind);
        let mut reader = hound::WavReader::new(std::io::Cursor::new(wave)).unwrap();
        assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
        assert_eq!(reader.spec().channels, 1);
        let samples = reader
            .samples::<i16>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(samples.len() > 4000 && samples.len() < SAMPLE_RATE as usize);
        assert_eq!(samples[0], 0);
        assert_eq!(*samples.last().unwrap(), 0);
        let peak = samples.iter().map(|&s| i32::from(s).abs()).max().unwrap();
        assert!((3000..28000).contains(&peak));
        let energy =
            |s: &[i16]| s.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / s.len() as f64;
        assert!(
            energy(&samples[..samples.len() / 2]) > energy(&samples[samples.len() / 2..]) * 3.0
        );
    }
}

#[test]
fn speaker_synthesis_delays_one_tick_and_tracks_pit_divisors() {
    let wave = synthesize_speaker(&[1000, 2000]);
    let mut reader = hound::WavReader::new(std::io::Cursor::new(wave)).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    let samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let boundary = ((u64::from(SAMPLE_RATE) * 65536) / 1_193_180) as usize;
    assert!(samples[..boundary].iter().all(|&s| s == 0));
    let crossings = |s: &[i16]| s.windows(2).filter(|p| p[0] != p[1]).count();
    let first = crossings(&samples[boundary + 1..boundary * 2]);
    let second = crossings(&samples[boundary * 2 + 1..boundary * 3 - 2]);
    assert!(first > second * 19 / 10 && first < second * 21 / 10);
    assert!(samples[boundary + 1..].iter().any(|&s| s > 0));
    assert!(samples[boundary + 1..].iter().any(|&s| s < 0));
}

#[test]
fn menu_pause_controls_resume_and_replay_actions_preserve_audio_settings() {
    let mut menu = Menu::new(false);
    assert_eq!(menu.screen, Screen::Title);
    assert_eq!(menu.choose(MenuAction::Restart), Intent::Restart);
    assert!(
        !menu.is_playing(),
        "only commit play after restart succeeds"
    );
    menu.show(Screen::Playing);
    assert_eq!(menu.escape(), Intent::None);
    assert_eq!(menu.screen, Screen::Paused);
    menu.choose(MenuAction::Sound);
    menu.adjust_volume(-2);
    menu.choose(MenuAction::Controls);
    assert_eq!(menu.screen, Screen::Controls);
    menu.escape();
    assert_eq!(menu.screen, Screen::Paused);
    assert!(menu.muted);
    assert_eq!(menu.volume, 30);
    assert_eq!(menu.escape(), Intent::Resume);
    assert_eq!(menu.screen, Screen::Paused);
    menu.show(Screen::Finished);
    assert!(!menu
        .items(true, true)
        .iter()
        .any(|(a, _)| *a == MenuAction::Resume));
    assert!(menu
        .items(true, true)
        .iter()
        .any(|(_, s)| s == "REPLAY AGAIN"));
    menu.adjust_volume(127);
    assert_eq!(menu.volume, 100);
    menu.adjust_volume(-127);
    assert_eq!(menu.volume, 0);
    menu.navigate(-1, 5);
    assert_eq!(menu.selected, 4);
    assert_eq!(menu.choose(MenuAction::Quit), Intent::Quit);
}
