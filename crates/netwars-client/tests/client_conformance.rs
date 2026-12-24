use netwars_client::draw::{RenderBuffer, Viewport};
use netwars_client::engine::{GameEngine, TICK_DURATION_SECS};
use netwars_ir::combat::{step, JointInput, ShipInput, MAX_SHIPS};

#[test]
fn client_engine_preserves_100_percent_determinism_with_kernel() {
    let mut engine = GameEngine::new(0, &[1, 2]);

    // Clone initial state for independent headless parallel replay
    let mut canonical_state = engine.state;

    let mut joint_trace: Vec<JointInput> = Vec::new();

    // Simulate 500 ticks (5 seconds of combat)
    let total_ticks = 500;
    for tick_idx in 0..total_ticks {
        // Player input: alternating turn, thrust and occasional shots
        let player_input = ShipInput {
            turn: if tick_idx % 60 < 30 { 512 } else { -512 },
            thrust: 800,
            fire: tick_idx % 25 == 0,
            brake: tick_idx % 100 >= 90,
        };

        // Capture joint input that the engine will apply
        let mut joint = JointInput {
            ships: [
                ShipInput {
                    turn: 0,
                    thrust: 0,
                    fire: false,
                    brake: false,
                },
                ShipInput {
                    turn: 0,
                    thrust: 0,
                    fire: false,
                    brake: false,
                },
                ShipInput {
                    turn: 0,
                    thrust: 0,
                    fire: false,
                    brake: false,
                },
                ShipInput {
                    turn: 0,
                    thrust: 0,
                    fire: false,
                    brake: false,
                },
            ],
        };
        joint.ships[0] = player_input;
        for i in 0..MAX_SHIPS {
            if let Some(bot) = &engine.bots[i] {
                joint.ships[i] = bot.update(&engine.state);
            }
        }
        joint_trace.push(joint);

        // Update engine by exactly one tick duration
        let steps = engine.update(TICK_DURATION_SECS, player_input).unwrap();
        assert_eq!(steps, 1);
    }

    assert_eq!(engine.tick_count, total_ticks as u64);

    // Now replay the captured joint input trace on canonical_state
    for joint in joint_trace {
        step(&mut canonical_state, &joint).unwrap();
    }

    // Compare projectiles, persistent scores and identities as well as ships.
    assert_eq!(engine.state, canonical_state);
}

#[test]
fn client_render_scene_produces_valid_vector_geometry() {
    let mut engine = GameEngine::new(0, &[1, 2]);
    let vp = Viewport::new(1280.0, 720.0);
    let mut buf = RenderBuffer::new();

    // Advance 10 ticks so ships are moving and active
    for _ in 0..10 {
        let input = ShipInput {
            turn: 200,
            thrust: 600,
            fire: true,
            brake: false,
        };
        engine.update(TICK_DURATION_SECS, input).unwrap();
    }

    engine.render_scene(&vp, &mut buf);

    // Verify commands were generated for ships, radar and HUD
    assert!(
        buf.total_commands() >= 20,
        "RenderBuffer should contain projected wireframes and HUD"
    );
    assert!(
        buf.line_count() >= 10,
        "RenderBuffer should contain projected 3D lines"
    );
}
