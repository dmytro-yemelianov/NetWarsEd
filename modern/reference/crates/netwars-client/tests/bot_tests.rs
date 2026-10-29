use netwars_client::bot::BotController;
use netwars_ir::combat::{Ship as ShipSlot, State as GameState, Vec2};
use netwars_ir::combat::{MAX_THRUST, MAX_TURN};

#[test]
fn dead_bot_produces_zero_input() {
    let mut state = GameState::default();
    state.ships[1] = ShipSlot {
        alive: false,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 0,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    assert_eq!(input.turn, 0);
    assert_eq!(input.thrust, 0);
    assert!(!input.fire);
}

#[test]
fn bot_steers_toward_detected_target() {
    let mut state = GameState::default();

    // Bot 1 at (0, 0) facing East (heading = 0)
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    // Target Player 0 is North at (0, 1000 * 65536)
    // Angle to target is +90 deg (16384 in BAM)
    state.ships[0] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 {
            x: 0,
            y: 1000 * 65536,
        },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    // Bot should steer counter-clockwise (positive turn)
    assert!(input.turn > 0, "Bot should turn left towards North target");
    assert!(input.turn <= MAX_TURN);
    assert_eq!(input.thrust, 0, "turn before accelerating sideways");
    state.ships[1].heading = 16384;
    assert!(bot.update(&state).thrust > 0);
}

#[test]
fn bot_fires_when_aligned_and_within_range() {
    let mut state = GameState::default();

    // Bot 1 at origin facing East (heading = 0)
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    // Target 0 directly ahead at (800 * 65536, 0)
    state.ships[0] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 {
            x: 800 * 65536,
            y: 0,
        },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
    };

    let bot = BotController::new(1);

    // With cooldown == 0, bot fires
    let input = bot.update(&state);
    assert!(input.fire, "Bot must fire when directly aligned in range");

    // With cooldown > 0, bot holds fire
    state.ships[1].cooldown = 5;
    let input_cooling = bot.update(&state);
    assert!(!input_cooling.fire, "Bot must not fire while on cooldown");
}

#[test]
fn bot_inputs_always_satisfy_kernel_bounds() {
    let mut state = GameState::default();
    state.ships[0] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 {
            x: -5000 * 65536,
            y: 4000 * 65536,
        },
        vel: Vec2 { x: 0, y: 0 },
        heading: 32000,
        cooldown: 0,
        hp: 4,
    };
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 {
            x: 3000 * 65536,
            y: -2000 * 65536,
        },
        vel: Vec2 { x: 0, y: 0 },
        heading: 1000,
        cooldown: 0,
        hp: 4,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    assert!(input.turn >= -MAX_TURN && input.turn <= MAX_TURN);
    assert!(input.thrust >= 0 && input.thrust <= MAX_THRUST);
}

#[test]
fn exactly_opposite_target_does_not_overflow_signed_angle_error() {
    let mut state = GameState::default();
    state.ships[1] = ShipSlot {
        alive: true,
        hp: 4,
        heading: 32768,
        ..ShipSlot::default()
    };
    state.ships[0] = ShipSlot {
        alive: true,
        hp: 4,
        pos: Vec2 {
            x: 1000 * 65536,
            y: 0,
        },
        ..ShipSlot::default()
    };
    let input = BotController::new(1).update(&state);
    assert_eq!(input.turn, -MAX_TURN);
    assert!(!input.fire);
}
