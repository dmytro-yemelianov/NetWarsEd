use netwars_client::bot::BotController;
use netwars_kernel::step::{MAX_THRUST, MAX_TURN};
use netwars_kernel::types::{GameState, ShipSlot, Vec2};

#[test]
fn dead_bot_produces_zero_input() {
    let mut state = GameState::empty();
    state.ships[1] = ShipSlot {
        alive: false,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 0,
        score: 0,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    assert_eq!(input.turn, 0);
    assert_eq!(input.thrust, 0);
    assert!(!input.fire);
}

#[test]
fn bot_steers_toward_detected_target() {
    let mut state = GameState::empty();

    // Bot 1 at (0, 0) facing East (heading = 0)
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
        score: 0,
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
        score: 0,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    // Bot should steer counter-clockwise (positive turn)
    assert!(input.turn > 0, "Bot should turn left towards North target");
    assert!(input.turn <= MAX_TURN);
    assert!(input.thrust > 0);
}

#[test]
fn bot_fires_when_aligned_and_within_range() {
    let mut state = GameState::empty();

    // Bot 1 at origin facing East (heading = 0)
    state.ships[1] = ShipSlot {
        alive: true,
        generation: 1,
        pos: Vec2 { x: 0, y: 0 },
        vel: Vec2 { x: 0, y: 0 },
        heading: 0,
        cooldown: 0,
        hp: 4,
        score: 0,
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
        score: 0,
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
    let mut state = GameState::empty();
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
        score: 0,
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
        score: 0,
    };

    let bot = BotController::new(1);
    let input = bot.update(&state);

    assert!(input.turn >= -MAX_TURN && input.turn <= MAX_TURN);
    assert!(input.thrust >= -MAX_THRUST && input.thrust <= MAX_THRUST);
}
