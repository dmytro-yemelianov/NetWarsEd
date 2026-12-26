//! Shared controlled scenario and numeric state used by the DOS trace fixture.
use crate::wire;
use netwars_client::spatial::{BattleStatus, FlightScene, PilotInput};
use netwars_spatial::{
    fighter_at, fighter_contact_model, setup_mission, Axis3, Basis, Input, Target, Vec3,
};

pub fn scene(scenario: &str) -> FlightScene {
    let mut scene = FlightScene::mission();
    scene.set_wireframe(std::env::var_os("NETWARS_WIREFRAME").is_some());
    if let Some(level) = selected_level(scenario) {
        scene.restart_at_level(level);
    }
    if let Some(stage) = campaign_start(scenario) {
        // The menu ends at the eighth level; a long game goes on.
        scene.stage = stage;
        scene.mission = Some(setup_mission(stage, scene.linked_remaining));
    }
    if matches!(
        scenario,
        "complete" | "complete_auto" | "loss" | "no_linked" | "mouse_loss"
    ) || selected_level(scenario).is_some()
        || campaign_start(scenario).is_some()
    {
        scene.stage_intro_frame();
    }
    if matches!(scenario, "no_linked" | "mouse_loss") {
        scene.linked_remaining = 0;
        for object in &mut scene.linked_objects {
            object.active = 0;
        }
    }
    if scenario == "duel" {
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 4500 * 65536,
        };
        let basis = Basis {
            forward: Axis3 {
                x: 0,
                y: 0,
                z: -16384,
            },
            right: Axis3 {
                x: -16384,
                y: 0,
                z: 0,
            },
            up: Axis3 {
                x: 0,
                y: 16384,
                z: 0,
            },
        };
        scene.enemies[0] = fighter_at(pos, basis);
        scene.targets[0] = Target {
            pos,
            active: 2,
            phase: 0,
            hp: 2,
        };
        scene.mission.as_mut().unwrap().spawn.quotas[0] = 7;
    }
    scene
}

/// `level4` starts there, without any input.
pub fn selected_level(scenario: &str) -> Option<i16> {
    scenario.strip_prefix("level")?.parse().ok()
}

/// `campaign8` fights on from the ninth stage with the autopilot. In `crowd8` the
/// player only watches, so that the enemies fill every slot.
pub fn campaign_start(scenario: &str) -> Option<i16> {
    let stage = scenario
        .strip_prefix("campaign")
        .or_else(|| scenario.strip_prefix("crowd"))?;
    stage.parse().ok()
}

fn direction_dot(axis: Axis3, v: [f64; 3]) -> f64 {
    (f64::from(axis.x) * v[0] + f64::from(axis.y) * v[1] + f64::from(axis.z) * v[2]) / 16384.0
}
fn control(err: f64, rate: i16) -> (bool, bool) {
    let desired = (err * 70.0).clamp(-24.0, 24.0);
    (
        desired < f64::from(rate) - 1.0,
        desired > f64::from(rate) + 1.0,
    )
}
fn autopilot(scene: &FlightScene) -> PilotInput {
    let mut input = PilotInput::default();
    let selected = scene
        .enemies
        .iter()
        .enumerate()
        .filter(|(i, e)| e.active > 0 && e.phase != -1 && scene.targets[*i].hp > 0)
        .map(|(i, e)| {
            let d = [
                e.pos.x.wrapping_sub(scene.state.pos.x) as f64 / 65536.0,
                e.pos.y.wrapping_sub(scene.state.pos.y) as f64 / 65536.0,
                e.pos.z.wrapping_sub(scene.state.pos.z) as f64 / 65536.0,
            ];
            let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            (i, e, d, distance)
        })
        .min_by(|a, b| a.3.total_cmp(&b.3));
    if let Some((i, enemy, mut d, distance)) = selected {
        let time = (distance / 1024.0).clamp(0.0, 20.0);
        for (component, axis) in d.iter_mut().zip([
            enemy.basis.forward.x,
            enemy.basis.forward.y,
            enemy.basis.forward.z,
        ]) {
            *component += f64::from(axis) * f64::from(enemy.speed) * time / 65536.0;
        }
        let right = direction_dot(scene.state.basis.right, d);
        let up = direction_dot(scene.state.basis.up, d);
        let forward = direction_dot(scene.state.basis.forward, d);
        let yaw = right.atan2(forward);
        let pitch = up.atan2((forward * forward + right * right).sqrt());
        (input.flight.yaw_left, input.flight.yaw_right) = control(yaw, scene.state.yaw_rate);
        (input.flight.pitch_up, input.flight.pitch_down) = control(pitch, scene.state.pitch_rate);
        input.flight.fire = forward > 0.0 && yaw.abs() < 0.12 && pitch.abs() < 0.12;
        let tracked = scene
            .missiles
            .iter()
            .any(|m| m.active > 0 && m.phase == 0 && m.target == Some(i as u8));
        input.missile = !tracked
            && scene.missile_ammo > 0
            && fighter_contact_model(&scene.state, enemy, 1).lock;
    }
    input
}

pub fn recorded_control(tick: usize) -> PilotInput {
    let line = include_str!("../fixtures/dos-first-mission-controls.txt")
        .lines()
        .nth(tick - 1)
        .expect("recorded mission control missing");
    let bits = line.as_bytes();
    assert_eq!(bits.len(), 8);
    assert!(bits.iter().all(|b| *b == b'0' || *b == b'1'));
    PilotInput {
        flight: Input {
            pitch_up: bits[0] == b'1',
            pitch_down: bits[1] == b'1',
            yaw_left: bits[2] == b'1',
            yaw_right: bits[3] == b'1',
            accelerate: bits[4] == b'1',
            decelerate: bits[5] == b'1',
            fire: bits[6] == b'1',
        },
        missile: bits[7] == b'1',
    }
}

pub fn step(scene: &mut FlightScene, scenario: &str, tick: usize) -> PilotInput {
    if matches!(
        scenario,
        "mouse" | "mouse_spin" | "mouse_reverse" | "mouse_loss"
    ) {
        let y = 175 + (tick * 11 % 121) as i16 - 60;
        scene.set_mouse_aim(Some((
            320 + (tick * 7 % 161) as i16 - 80,
            netwars_spatial::mouse_callback_y(y, scenario == "mouse_reverse", false),
        )));
        if scenario == "mouse_spin" && tick == 75 {
            scene.collision.immunity = 8;
            scene.collision.control_lock = 48;
            scene.collision.effect_ticks = 48;
            scene.collision.pitch = -48;
            scene.collision.roll = 48;
            scene.collision.yaw = 11;
        }
    }
    if (matches!(scenario, "complete" | "complete_auto") || campaign_start(scenario).is_some())
        && scene.battle_status() == BattleStatus::Victory
    {
        assert!(scene.continue_mission());
        for _ in 0..9 {
            scene.stage_intro_frame();
        }
        return PilotInput::default();
    }
    let input = if scenario == "loss" && scene.battle_status() == BattleStatus::Defeat {
        scene.acknowledge_death();
        PilotInput {
            missile: true,
            ..PilotInput::default()
        }
    } else if matches!(
        scenario,
        "maneuver" | "mouse" | "mouse_spin" | "mouse_reverse"
    ) {
        PilotInput {
            flight: Input {
                accelerate: tick <= 140,
                yaw_right: (40..90).contains(&tick),
                pitch_up: (90..130).contains(&tick),
                fire: (50..300).contains(&tick),
                ..Input::default()
            },
            missile: tick % 48 == 0,
        }
    } else if scenario == "duel" {
        PilotInput {
            flight: Input {
                fire: (3..25).contains(&tick),
                ..Input::default()
            },
            missile: tick == 2 || tick == 50,
        }
    } else if scenario == "complete" {
        recorded_control(tick)
    } else if campaign_start(scenario).is_some() {
        // The DOS side gets the same refill, so that the autopilot sees every stage.
        scene.shields = 32;
        scene.missile_ammo = 16;
        if scenario.starts_with("crowd") {
            PilotInput::default()
        } else {
            autopilot(scene)
        }
    } else if scenario == "complete_auto" {
        autopilot(scene)
    } else {
        PilotInput::default()
    };
    scene.tick_with_controls(input);
    input
}

pub fn snapshot(scene: &FlightScene) -> Vec<i64> {
    let mut v = wire::flight_words(scene.state);
    for enemy in scene.enemies {
        v.extend(wire::missile_words(enemy));
    }
    for object in scene.linked_objects {
        v.extend(wire::missile_words(object));
    }
    for missile in scene.hostile_missiles {
        v.extend(wire::missile_words(missile));
    }
    for missile in scene.missiles {
        v.extend(wire::missile_words(missile));
    }
    v.extend(wire::missile_words(scene.pickup));
    for bullet in scene.hostile_shots {
        v.extend([
            i64::from(bullet.ttl),
            bullet.shot.pos.x,
            bullet.shot.pos.y,
            bullet.shot.pos.z,
        ]);
    }
    v.extend(scene.targets.map(|t| i64::from(t.hp)));
    v.extend([
        i64::from(scene.shields),
        i64::from(scene.missile_ammo),
        i64::from(scene.boost),
        i64::from(scene.gun_power),
        i64::from(scene.linked_remaining),
        i64::from(scene.mission.unwrap().remaining),
        i64::from(scene.pickup_cycle),
        i64::from(scene.collision.immunity),
        i64::from(scene.collision.control_lock),
        i64::from(scene.collision.effect_ticks),
        i64::from(scene.collision.pitch),
        i64::from(scene.collision.roll),
        i64::from(scene.collision.yaw),
        i64::from(scene.collision.rng),
        i64::from(scene.score),
    ]);
    for bullet in scene.bullets {
        let ttl = if bullet.impact_remaining > 0 {
            -i64::from(bullet.impact_remaining)
        } else {
            i64::from(bullet.remaining)
        };
        v.push(ttl);
        v.extend([bullet.shot.pos.x, bullet.shot.pos.y, bullet.shot.pos.z]);
        v.extend([bullet.shot.vel.x, bullet.shot.vel.y, bullet.shot.vel.z]);
        for axis in [
            bullet.shot.basis.forward,
            bullet.shot.basis.right,
            bullet.shot.basis.up,
        ] {
            v.extend([i64::from(axis.x), i64::from(axis.y), i64::from(axis.z)]);
        }
    }
    let spawn = scene.mission.unwrap().spawn;
    v.extend(spawn.quotas.map(i64::from));
    v.extend([i64::from(spawn.cursor), i64::from(spawn.direction)]);
    for enemy in scene.enemies {
        v.push(enemy.target.map_or(-1, i64::from));
    }
    for object in scene.linked_objects {
        v.push(object.target.map_or(-1, i64::from));
    }
    for missile in scene.missiles {
        v.push(missile.target.map_or(-1, i64::from));
    }
    v.extend([
        i64::from(scene.stage_bonus),
        i64::from(scene.stage),
        i64::from(scene.battle_status() == BattleStatus::Victory),
        i64::from(scene.death_countdown.unwrap_or(-1)),
        i64::from(scene.game_over),
        i64::from(scene.new_high_score),
        i64::from(scene.battle_status() == BattleStatus::Defeat && !scene.game_over),
    ]);
    v.extend(scene.high_scores.map(i64::from));
    v
}
