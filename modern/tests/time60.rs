use netwars_modern::{
    clock60::ReferencePulse60,
    combat60::Combat60,
    control60::ControlRates60,
    enemy60::Enemy60,
    flight60::Flight60,
    hostile60::HostileShot60,
    hostile_missile60::HostileMissile60,
    linked60::Linked60,
    missile60::Missile60,
    mission60::{Mission60, StageStatus60},
    motion60::Motion60,
    orientation60::Orientation60,
    pickup60::Pickup60,
    practice60::Practice60,
    projectile60::Projectile60,
    raider60::Raider60,
    rotation60::{rotate_basis, visual_range},
    spawn60::Spawn60,
    time60::{
        normalise_basis, AxisRate60, Countdown60, FractionalStepper, GunCadence60, Throttle60,
        AXIS_RATE_LIMIT, AXIS_RATE_UNIT, DOS_INTERVAL_DENOMINATOR, DOS_INTERVAL_NUMERATOR,
    },
};
use netwars_spatial::{
    bullet_hit, fighter_at, guard_at, initial_linked_objects, step_enemy_model,
    step_hostile_missile, step_linked_object_model, step_missile, step_pilot, step_powered_pilot,
    step_raider_model, type_four_at, type_one_at, Basis, CollisionState, Flight, Input, Missile,
    PickupResources, Shot, Target, Vec3,
};
#[path = "support/autopilot60.rs"]
mod autopilot60;

#[test]
fn adaptive_pilot_completes_the_first_sixty_hz_stage() {
    let mut mission = Mission60::new(0);
    let mut kills = 0u32;
    for _ in 0..6000 {
        let (input, missile) = autopilot60::controls(&mission);
        kills += u32::from(mission.step(input, missile, None).player.destroyed);
        if mission.status() != StageStatus60::Playing {
            break;
        }
    }
    assert_eq!(mission.status(), StageStatus60::Cleared);
    assert_eq!(mission.spawn.mission.remaining, 0);
    assert_eq!(kills, 8);
    assert!(mission.combat.shields > 0);
    assert!(mission.stage_bonus > 0);
    let score = mission.score;
    let ammo = mission.combat.player.missile_ammo;
    assert!(mission.continue_stage());
    assert_eq!(
        (mission.stage, mission.ticks, mission.status()),
        (1, 0, StageStatus60::Playing)
    );
    assert_eq!(
        (mission.score, mission.combat.player.missile_ammo),
        (score, ammo)
    );
    assert_eq!(mission.combat.player.flight.state.pos, Vec3::default());
    for _ in 0..211 {
        mission.step(Input::default(), false, None);
    }
    assert!(mission.combat.actor_state(0).is_some());
}

/// The pilot gets full shields and missiles, as in the DOS comparison of these stages.
#[test]
fn adaptive_pilot_completes_late_sixty_hz_stages() {
    for stage in [7, 13] {
        let mut mission = Mission60::new(stage);
        let mut kills = 0;
        while mission.status() == StageStatus60::Playing {
            assert!(mission.ticks < 20_000, "stage {stage} does not end");
            mission.combat.shields = 32;
            mission.combat.player.missile_ammo = 16;
            let (input, missile) = autopilot60::controls(&mission);
            kills += u32::from(mission.step(input, missile, None).player.destroyed);
        }
        assert_eq!((mission.status(), kills), (StageStatus60::Cleared, 32));
        assert!(mission.continue_stage());
        assert_eq!(mission.stage, stage + 1);
    }
}

#[test]
fn enemies_fill_the_slots_of_late_sixty_hz_stages() {
    for (stage, slots) in [(12, 4), (13, 5), (14, 6), (16, 8)] {
        let mut mission = Mission60::new(stage);
        let mut most = 0;
        for _ in 0..4000 {
            mission.combat.shields = 32;
            mission.step(Input::default(), false, None);
            most = most.max(
                (0..8)
                    .filter(|&slot| mission.combat.actor_state(slot).is_some())
                    .count(),
            );
        }
        assert_eq!(most, slots, "stage {stage}");
    }
}

#[test]
fn fourth_stage_transition_restores_linked_objects() {
    let mut mission = Mission60::new(3);
    mission.combat.linked_remaining = 2;
    for linked in mission.combat.linked.iter_mut().skip(2) {
        linked.state.active = 0;
    }
    mission.spawn.mission.remaining = 1;
    mission.spawn.mission.spawn.quotas = [0; 4];
    let enemy = fighter_at(
        Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        Basis::default(),
    );
    assert!(mission.combat.add_enemy(0, enemy, 1));
    mission.step(
        Input {
            fire: true,
            ..Input::default()
        },
        false,
        None,
    );
    for _ in 0..220 {
        mission.step(Input::default(), false, None);
    }
    assert_eq!(mission.status(), StageStatus60::Cleared);
    assert!(mission.continue_stage());
    assert_eq!((mission.stage, mission.combat.linked_remaining), (4, 6));
    assert!(mission
        .combat
        .linked
        .iter()
        .all(|linked| linked.state.active > 0));
}

#[test]
fn idle_player_loses_and_acknowledges_sixty_hz_mission() {
    let mut mission = Mission60::new(0);
    let mut first_defeat = None;
    for _ in 0..10_000 {
        if mission.status() == StageStatus60::PlayerDestroyed {
            first_defeat.get_or_insert(mission.ticks);
            mission.acknowledge_death();
        }
        mission.step(Input::default(), false, None);
        if mission.game_over {
            break;
        }
    }
    assert!(mission.game_over, "idle player must reach game over");
    assert_eq!(mission.status(), StageStatus60::PlayerDestroyed);
    assert!(first_defeat.is_some_and(|tick| tick > 1000));
    assert_eq!(mission.combat.shields, 32);
}

#[test]
fn generated_visual_range_matches_original_linked_object_rule() {
    for exponent in [0, 1] {
        for coordinate in [
            i64::MIN,
            -1_000_000_000,
            -3_480_108,
            -1,
            0,
            1,
            3_480_108,
            1_000_000_000,
            i64::MAX,
        ] {
            let mut linked = initial_linked_objects()[0];
            linked.pos = Vec3 {
                x: coordinate,
                y: 22,
                z: -99,
            };
            let observer = Vec3 {
                x: 15,
                y: 30,
                z: -50,
            };
            let expected =
                step_linked_object_model(&linked, linked.pos, None, observer, exponent).unwrap();
            assert_eq!(
                visual_range(linked.pos, observer, exponent),
                expected.visual_scale,
                "position {coordinate}, model exponent {exponent}"
            );
        }
    }
}

#[test]
fn pickup_rotates_and_applies_original_reward_at_sixty_hz() {
    let mut pickup = Pickup60::new(Missile {
        active: 1,
        ..Missile::default()
    });
    let mut resources = PickupResources {
        shields: 24,
        ..PickupResources::default()
    };
    assert!(!pickup.step(Vec3::default(), 1, &mut resources));
    assert_eq!(resources.shields, 24);
    assert_ne!(pickup.state.basis, Basis::default());
    assert!(pickup.step(Vec3::default(), 0, &mut resources));
    assert_eq!(resources.shields, 32);
    assert_eq!(pickup.state.active, 0);
}

#[test]
fn mission_collects_a_pickup_and_restores_shields() {
    let mut mission = Mission60::new(0);
    mission.combat.shields = 24;
    mission.pickup = Pickup60::new(Missile {
        active: 1,
        ..Missile::default()
    });
    mission.step(Input::default(), false, None);
    assert_eq!(mission.combat.shields, 32);
    assert_eq!(mission.pickup.state.active, 0);
}

#[test]
fn powered_flight_tracks_original_boost_usage_in_real_time() {
    let state = Flight {
        throttle: 144,
        ..Flight::default()
    };
    let mut modern = Flight60::from_flight(state).unwrap();
    let mut old = state;
    let mut boost = 100i16;
    let mut old_boost = 100i16;
    let mut phase = 0i128;
    for _ in 0..300 {
        modern.step_with_boost(Input::default(), None, None, Some(&mut boost));
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            let result =
                step_powered_pilot(&old, CollisionState::default(), Input::default(), old_boost);
            old = result.output.state;
            old_boost = result.boost;
        }
    }
    assert!(
        (boost - old_boost).abs() <= 3,
        "boost: 60 Hz {boost}, DOS {old_boost}"
    );
    assert!(
        (modern.state.pos.z - old.pos.z).abs() < old.pos.z.abs() / 5,
        "position: 60 Hz {}, DOS {}",
        modern.state.pos.z,
        old.pos.z
    );
}

#[test]
fn mission_gun_power_is_consumed_on_launch_and_changes_damage() {
    let mut world = Practice60::default();
    world.enable_powered_gun();
    world.gun_power = 2;
    world.targets[0] = Target {
        pos: Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        active: 1,
        hp: 2,
        ..Target::default()
    };
    let event = world.step(Input {
        fire: true,
        ..Input::default()
    });
    assert_eq!(
        (event.fired, event.destroyed, world.gun_power),
        (true, 1, 1)
    );
    assert_eq!((world.targets[0].hp, world.targets[0].phase), (0, -1));
}

#[test]
fn linked_object_rotates_in_three_dimensions_at_sixty_hz() {
    let initial = initial_linked_objects()[0];
    let mut modern = Linked60::new(initial);
    let mut original = initial;
    let mut phase = 0i128;
    for _ in 0..300 {
        assert!(modern.step(initial.pos, None, Vec3::default(), 1));
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            original =
                step_linked_object_model(&original, initial.pos, None, Vec3::default(), 1).unwrap();
        }
    }
    assert_eq!(modern.state.pos, initial.pos);
    assert_ne!(modern.state.basis, initial.basis);
    let a = modern.state.basis.forward;
    let b = original.basis.forward;
    let dot = i64::from(a.x) * i64::from(b.x)
        + i64::from(a.y) * i64::from(b.y)
        + i64::from(a.z) * i64::from(b.z);
    let norm = |a: netwars_spatial::Axis3| {
        ((i64::from(a.x).pow(2) + i64::from(a.y).pow(2) + i64::from(a.z).pow(2)) as f64).sqrt()
    };
    let cosine = dot as f64 / (norm(a) * norm(b));
    assert!(cosine > 0.95, "orientation difference, cosine {cosine}");
}

#[test]
fn linked_object_requires_owner_and_explosion_retires_after_original_time() {
    let mut state = initial_linked_objects()[0];
    state.phase = 1;
    let mut linked = Linked60::new(state);
    assert!(!linked.step(state.pos, None, Vec3::default(), 1));
    assert_eq!(linked.state, state);
    linked.state.phase = -1;
    linked.state.visual_scale = 1;
    for _ in 0..207 {
        assert!(linked.step(state.pos, None, Vec3::default(), 1));
    }
    assert_eq!(linked.state.active, 1);
    linked.step(state.pos, None, Vec3::default(), 1);
    assert_eq!(linked.state.active, 0);
}

#[test]
fn mission_spawn_uses_original_elapsed_time_while_world_steps_at_sixty_hz() {
    let ship = Flight::default();
    let mut spawn = Spawn60::new(0, 6);
    let mut enemies = [Missile::default(); 8];
    let mut targets = [Target::default(); 8];
    let mut clock = ReferencePulse60::default();
    for _ in 0..210 {
        let edge = clock.step();
        assert!(spawn
            .step(clock.tick(), edge, &ship, &mut enemies, &mut targets, 6)
            .is_none());
    }
    assert_eq!(clock.tick(), 63);
    let edge = clock.step();
    let index = spawn
        .step(clock.tick(), edge, &ship, &mut enemies, &mut targets, 6)
        .unwrap();
    assert_eq!(clock.tick(), 64);
    assert_eq!(index, 0);
    assert!(enemies[index].active > 0);
    assert_eq!(targets[index].pos, enemies[index].pos);
    assert_eq!(targets[index].active, enemies[index].active);
    assert!(targets[index].hp > 0);
}

#[test]
fn mission_world_spawns_an_actor_and_advances_it_at_sixty_hz() {
    let mut mission = Mission60::new(0);
    assert_eq!(mission.status(), StageStatus60::Playing);
    for _ in 0..210 {
        mission.step(Input::default(), false, None);
    }
    assert!(mission.combat.actor_state(0).is_none());
    mission.step(Input::default(), false, None);
    let spawned = mission.combat.actor_state(0).expect("first spawn");
    assert_eq!(mission.ticks, 211);
    assert!(spawned.active > 0);
    mission.step(Input::default(), false, None);
    assert_ne!(mission.combat.actor_state(0).unwrap().pos, spawned.pos);
}

#[test]
fn mission_awards_kill_score_and_stage_bonus_once_after_enemy_retires() {
    let mut mission = Mission60::new(0);
    mission.spawn.mission.remaining = 1;
    mission.spawn.mission.spawn.quotas = [0; 4];
    let enemy = fighter_at(
        Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        Basis::default(),
    );
    assert!(mission.combat.add_enemy(0, enemy, 1));
    mission.step(
        Input {
            fire: true,
            ..Input::default()
        },
        false,
        None,
    );
    assert_eq!(mission.score, 150);
    assert_eq!(mission.status(), StageStatus60::Playing);
    for _ in 0..220 {
        mission.step(Input::default(), false, None);
    }
    assert_eq!(mission.status(), StageStatus60::Cleared);
    assert_eq!(mission.stage_bonus, 6000);
    assert_eq!(mission.score, 6150);
    for _ in 0..5 {
        mission.step(Input::default(), false, None);
    }
    assert_eq!(mission.score, 6150, "stage bonus must not repeat");
}

#[test]
fn mission_death_countdown_and_acknowledgement_follow_original_elapsed_time() {
    let mut mission = Mission60::new(0);
    mission.combat.player.flight.state.vel = Vec3 {
        z: 1000,
        ..Vec3::default()
    };
    mission.combat.shields = 0;
    let pos = mission.combat.player.flight.state.pos;
    for _ in 0..214 {
        mission.step(
            Input {
                fire: true,
                accelerate: true,
                ..Input::default()
            },
            true,
            None,
        );
        assert_eq!(mission.status(), StageStatus60::Playing);
    }
    assert_eq!(mission.combat.player.flight.state.pos, pos);
    assert_eq!(mission.combat.player.missile_ammo, 16);
    mission.step(Input::default(), false, None);
    assert_eq!(mission.status(), StageStatus60::PlayerDestroyed);
    assert!(!mission.game_over);
    mission.acknowledge_death();
    for _ in 0..4 {
        mission.step(Input::default(), false, None);
    }
    assert!(mission.game_over);
    assert_eq!(mission.combat.shields, 32);
}

#[test]
fn fighter_moves_at_sixty_hz_and_keeps_original_shot_cadence() {
    let enemy = fighter_at(Vec3::default(), Basis::default());
    let observer = Vec3 {
        z: 100_000 * 65_536,
        ..Vec3::default()
    };
    let mut modern = Enemy60::new(enemy).unwrap();
    let mut original = enemy;
    let mut phase = 0i128;
    let mut reference_tick = 0u16;
    let mut modern_shots = 0;
    let mut original_shots = 0;
    for _ in 0..300 {
        phase += DOS_INTERVAL_NUMERATOR;
        let edge = phase >= DOS_INTERVAL_DENOMINATOR;
        if edge {
            phase -= DOS_INTERVAL_DENOMINATOR;
            reference_tick += 1;
        }
        let before = modern.state.pos;
        modern_shots += usize::from(
            modern
                .step(observer, reference_tick, edge, true, Vec3::default(), 1)
                .is_some(),
        );
        assert_ne!(modern.state.pos, before);
        if edge {
            let result = step_enemy_model(
                &original,
                observer,
                reference_tick,
                true,
                Vec3::default(),
                1,
            );
            original = result.state;
            original_shots += usize::from(result.shot.is_some());
        }
    }
    assert!(original_shots > 0);
    assert_eq!(modern_shots, original_shots);
    assert!((modern.state.pos.z - original.pos.z).abs() < original.pos.z.abs() / 10);
}

#[test]
fn hostile_shot_hits_after_one_original_step_and_applies_its_damage_once() {
    let shot = Shot::default();
    let mut hostile = HostileShot60::new(shot);
    let mut shields = 32;
    let player = Vec3 {
        z: 1024 * 65_536,
        ..Vec3::default()
    };
    // One original step is a little more than three 60 Hz steps.
    for _ in 0..3 {
        assert!(!hostile.step(player, &mut shields));
    }
    assert!(hostile.step(player, &mut shields));
    assert_eq!(shields, 31);
    assert!(hostile.expired());
    assert!(!hostile.step(player, &mut shields));
    assert_eq!(shields, 31);
}

#[test]
fn hostile_missile_homes_and_preserves_original_real_time_speed() {
    let missile = Missile {
        active: 2,
        speed: 1600,
        speed_limit: 1600,
        turn_limit: 8,
        ..Missile::default()
    };
    let player = Vec3 {
        z: 100_000 * 65_536,
        ..Vec3::default()
    };
    let mut modern = HostileMissile60::new(missile).unwrap();
    let mut original = missile;
    let mut shields = 32;
    let mut phase = 0i128;
    for _ in 0..300 {
        assert!(!modern.step(player, &mut shields));
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            original = step_hostile_missile(&original, player, 32).state;
        }
    }
    assert!(
        (modern.state.pos.z - original.pos.z).abs() < original.pos.z.abs() / 20,
        "60 Hz {:?}, original {:?}",
        modern.state,
        original
    );
    assert_eq!(shields, 32);
}

#[test]
fn hostile_missile_damages_shields_once_at_high_frequency_position() {
    let missile = Missile {
        active: 2,
        speed: 1600,
        speed_limit: 1600,
        acceleration: 50,
        turn_limit: 32,
        ..Missile::default()
    };
    let mut modern = HostileMissile60::new(missile).unwrap();
    let mut shields = 32;
    assert!(modern.step(Vec3::default(), &mut shields));
    assert_eq!((shields, modern.state.phase), (31, -1));
    assert!(!modern.step(Vec3::default(), &mut shields));
    assert_eq!(shields, 31);
}

#[test]
fn long_range_type_one_hostile_missile_retires_on_original_time_boundary() {
    let missile = Missile {
        active: 1,
        speed: 1600,
        speed_limit: 1600,
        turn_limit: 8,
        ..Missile::default()
    };
    let player = Vec3 {
        z: 100_000 * 65_536,
        ..Vec3::default()
    };
    let mut modern = HostileMissile60::new(missile).unwrap();
    let mut shields = 32;
    for _ in 0..3 {
        modern.step(player, &mut shields);
        assert_eq!(modern.state.active, 1);
    }
    modern.step(player, &mut shields);
    assert_eq!(modern.state.active, 0);
    assert_eq!(shields, 32);
}

#[test]
fn combat_combines_fighter_ai_hostile_shots_and_shield_damage() {
    let facing = Basis {
        forward: netwars_spatial::Axis3 {
            x: 0,
            y: 0,
            z: -16_384,
        },
        right: netwars_spatial::Axis3 {
            x: -16_384,
            y: 0,
            z: 0,
        },
        up: netwars_spatial::Axis3 {
            x: 0,
            y: 16_384,
            z: 0,
        },
    };
    let enemy = fighter_at(
        Vec3 {
            z: 5000 * 65_536,
            ..Vec3::default()
        },
        facing,
    );
    let mut combat = Combat60::new();
    assert!(combat.add_enemy(0, enemy, 2));
    let mut shots = 0;
    let mut hits = 0;
    for _ in 0..180 {
        let events = combat.step(Input::default(), false, None);
        shots += usize::from(events.hostile_shots);
        hits += usize::from(events.shield_hits);
    }
    assert!(shots > 0, "fighter did not fire");
    assert!(hits > 0, "hostile projectiles did not hit the player");
    assert_eq!(combat.shields, 32 - hits as i16);
    assert!(combat.player.targets[0].pos.z < enemy.pos.z);
}

#[test]
fn combat_player_hit_transitions_enemy_to_explosion() {
    let enemy = fighter_at(
        Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        Basis::default(),
    );
    let mut combat = Combat60::new();
    assert!(combat.add_enemy(0, enemy, 1));
    let event = combat.step(
        Input {
            fire: true,
            ..Input::default()
        },
        false,
        None,
    );
    assert_eq!(event.player.destroyed, 1);
    assert_eq!(combat.player.targets[0].phase, -1);
    assert_eq!(combat.player.targets[0].active, 2);
    for _ in 0..220 {
        combat.step(Input::default(), false, None);
    }
    assert_eq!(combat.player.targets[0].active, 0);
}

#[test]
fn explosion_presentation_age_advances_each_sixty_hz_update() {
    let mut combat = Combat60::new();
    let enemy = fighter_at(
        Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        Basis::default(),
    );
    assert!(combat.add_enemy(0, enemy, 1));
    combat.step(
        Input {
            fire: true,
            ..Input::default()
        },
        false,
        None,
    );
    let mut previous = combat.explosion_ages().enemies[0];
    let mut integer_ages = Vec::new();
    for _ in 0..6 {
        combat.step(Input::default(), false, None);
        let age = combat.explosion_ages().enemies[0];
        assert!(
            age > previous,
            "visible age must advance every simulation update"
        );
        integer_ages.push(age >> 16);
        previous = age;
    }
    assert!(
        integer_ages.windows(2).any(|pair| pair[0] == pair[1]),
        "original integer age may remain fixed while presentation keeps moving"
    );
}

#[test]
fn combat_raider_claims_a_linked_object() {
    let mut raider = type_one_at(Vec3::default(), Basis::default(), 500);
    raider.phase = 1;
    raider.visual_scale = 0;
    let mut combat = Combat60::new();
    assert!(combat.add_enemy(0, raider, 2));
    combat.step(Input::default(), false, None);
    assert_eq!(combat.actor_state(0).unwrap().target, Some(0));
    assert_eq!(combat.linked[0].state.phase, 1);
    assert_eq!(combat.linked[0].state.target, Some(0));
}

#[test]
fn combat_raider_launches_a_hostile_missile() {
    let mut raider = type_one_at(
        Vec3 {
            z: -2000 * 65_536,
            ..Vec3::default()
        },
        Basis::default(),
        500,
    );
    raider.visual_scale = 3;
    let mut combat = Combat60::new();
    assert!(combat.add_enemy(0, raider, 2));
    let events = combat.step(Input::default(), false, None);
    assert_eq!(events.hostile_missiles, 1);
    let mut hits = usize::from(events.shield_hits);
    for _ in 0..180 {
        hits += usize::from(combat.step(Input::default(), false, None).shield_hits);
    }
    assert!(hits > 0);
    assert!(combat.shields < 32);
}

#[test]
fn combat_ramming_applies_impact_and_time_scaled_immunity() {
    let enemy = fighter_at(Vec3::default(), Basis::default());
    let mut combat = Combat60::new();
    assert!(combat.add_enemy(0, enemy, 2));
    let events = combat.step(Input::default(), false, None);
    assert_eq!(events.shield_hits, 1, "actor {:?}", combat.actor_state(0));
    assert_eq!(combat.shields, 31);
    assert_eq!(combat.collision.immunity, 8);
    assert_eq!(combat.collision.control_lock, 48);
    assert_eq!(
        combat.player.flight.state.vel,
        netwars_spatial::IMPACT_VELOCITIES[0]
    );
    let basis = combat.player.flight.state.basis;
    for _ in 0..20 {
        combat.step(Input::default(), false, None);
    }
    assert_eq!(combat.shields, 31, "immunity must prevent repeated damage");
    assert!(combat.collision.control_lock > 0);
    assert_ne!(
        combat.player.flight.state.basis, basis,
        "impact should tumble the ship"
    );
    assert_eq!(
        combat.player.flight.state.vel,
        netwars_spatial::IMPACT_VELOCITIES[0]
    );
}

#[test]
fn guard_turns_toward_waypoint_and_destroyed_fighter_expires_in_real_time() {
    let guard = guard_at(Vec3::default(), Basis::default());
    let waypoint = Vec3 {
        x: 50_000 * 65_536,
        z: 100_000 * 65_536,
        ..Vec3::default()
    };
    let mut guard = Enemy60::new(guard).unwrap();
    for tick in 0..120 {
        guard.step(Vec3::default(), tick, true, false, waypoint, 1);
    }
    assert!(guard.state.pos.x > 0);
    let mut dead = fighter_at(Vec3::default(), Basis::default());
    dead.phase = -1;
    dead.visual_scale = 2;
    let mut dead = Enemy60::new(dead).unwrap();
    for tick in 0..207 {
        dead.step(Vec3::default(), tick, true, false, waypoint, 1);
    }
    assert_eq!(dead.state.active, 2);
    dead.step(Vec3::default(), 208, true, false, waypoint, 1);
    assert_eq!(dead.state.active, 0);
    assert!(Enemy60::new(Missile {
        active: 1,
        ..Missile::default()
    })
    .is_none());
}

#[test]
fn raider_updates_linked_object_when_reaching_it() {
    let mut enemy = type_one_at(Vec3::default(), Basis::default(), 500);
    enemy.phase = 2;
    let linked = Missile {
        active: 1,
        phase: 1,
        ..Missile::default()
    };
    let mut raider = Raider60::new(enemy).unwrap();
    let result = raider
        .step(Vec3::default(), Some(linked), false, false, true, 1)
        .unwrap();
    assert_eq!(result.state.phase, 3);
    assert_eq!(result.state.speed, 0);
    assert_eq!(result.linked.unwrap().phase, 2);
    assert!(!result.removed);
    assert!(Raider60::new(Missile {
        active: 2,
        ..Missile::default()
    })
    .is_none());
}

#[test]
fn raider_motion_tracks_original_elapsed_time_for_both_types() {
    let observer = Vec3 {
        z: 100_000 * 65_536,
        ..Vec3::default()
    };
    for original in [
        type_one_at(Vec3::default(), Basis::default(), 500),
        type_four_at(Vec3::default(), Basis::default()),
    ] {
        let mut modern = Raider60::new(original).unwrap();
        let mut old = original;
        let mut phase = 0i128;
        for _ in 0..300 {
            phase += DOS_INTERVAL_NUMERATOR;
            let edge = phase >= DOS_INTERVAL_DENOMINATOR;
            if edge {
                phase -= DOS_INTERVAL_DENOMINATOR;
            }
            modern.step(observer, None, false, false, edge, 1).unwrap();
            if edge {
                old = step_raider_model(&old, observer, None, false, false, 1)
                    .unwrap()
                    .state;
            }
        }
        assert!(
            (modern.state.pos.z - old.pos.z).abs() < old.pos.z.abs() / 10,
            "raider {}: 60 Hz {:?}, DOS {:?}",
            original.active,
            modern.state.pos,
            old.pos
        );
    }
}

#[test]
fn guided_missile_advances_each_step_and_matches_original_time_scale() {
    let missile = Missile {
        active: 1,
        phase: 0,
        speed: 1600,
        speed_limit: 1600,
        acceleration: 100,
        turn_limit: 128,
        ..Missile::default()
    };
    let target = Target {
        active: 1,
        hp: 16,
        pos: Vec3 {
            z: 100_000 * 65_536,
            ..Vec3::default()
        },
        ..Target::default()
    };
    let mut target60 = target;
    let mut target_old = target;
    let mut modern = Missile60::new(missile).unwrap();
    let mut original = missile;
    let mut phase = 0i128;
    for _ in 0..300 {
        let before = modern.state.pos;
        assert!(!modern.step(&mut target60, Vec3::default()));
        assert_ne!(modern.state.pos, before);
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            let next = step_missile(&original, target_old, Vec3::default());
            original = next.state;
            target_old.hp = next.target_hp;
            target_old.phase = next.target_phase;
        }
    }
    let error = (modern.state.pos.z - original.pos.z).abs();
    assert!(
        error < original.pos.z.abs() / 20,
        "60 Hz {}, DOS {}",
        modern.state.pos.z,
        original.pos.z
    );
    assert_eq!(modern.state.active, 1);
}

#[test]
fn guided_missile_turns_toward_an_off_axis_target() {
    let missile = Missile {
        active: 1,
        speed: 1600,
        speed_limit: 1600,
        acceleration: 100,
        turn_limit: 128,
        ..Missile::default()
    };
    let mut target = Target {
        active: 1,
        hp: 16,
        pos: Vec3 {
            x: 50_000 * 65_536,
            z: 100_000 * 65_536,
            ..Vec3::default()
        },
        ..Target::default()
    };
    let mut missile = Missile60::new(missile).unwrap();
    for _ in 0..120 {
        missile.step(&mut target, Vec3::default());
    }
    assert!(
        missile.state.pos.x > 0,
        "missile did not steer right: {:?}",
        missile.state
    );
    assert!(missile.state.pos.z > 0);
    assert_eq!(target.hp, 16);
}

#[test]
fn guided_missile_applies_original_hit_and_time_scaled_explosion() {
    let missile = Missile {
        active: 1,
        speed: 1600,
        speed_limit: 1600,
        acceleration: 100,
        turn_limit: 128,
        ..Missile::default()
    };
    let mut target = Target {
        active: 1,
        hp: 16,
        ..Target::default()
    };
    let mut modern = Missile60::new(missile).unwrap();
    assert!(modern.step(&mut target, Vec3::default()));
    assert_eq!(
        (
            target.hp,
            target.phase,
            modern.state.phase,
            modern.state.visual_scale
        ),
        (0, -1, -1, 2)
    );
    for _ in 0..207 {
        modern.step(&mut target, Vec3::default());
    }
    assert_eq!(modern.state.active, 1);
    modern.step(&mut target, Vec3::default());
    assert_eq!(modern.state.active, 0);
    assert!(Missile60::new(Missile {
        roll_rate: 1,
        ..missile
    })
    .is_none());
}

#[test]
fn practice_combines_flight_firing_projectile_motion_and_target_damage() {
    let mut world = Practice60::default();
    world.targets[0] = Target {
        pos: Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        active: 1,
        hp: 1,
        ..Target::default()
    };
    let events = world.step(Input {
        fire: true,
        ..Input::default()
    });
    assert!(events.fired);
    assert_eq!(events.hits, 1);
    assert_eq!(events.destroyed, 1);
    assert_eq!(world.targets[0].phase, -1);
    assert_eq!(world.active_bullets(), 0);
    assert_eq!(
        world
            .step(Input {
                fire: true,
                ..Input::default()
            })
            .hits,
        0
    );
}

#[test]
fn practice_held_fire_damages_target_at_real_time_cadence() {
    let mut world = Practice60::default();
    world.targets[0] = Target {
        pos: Vec3 {
            z: 400 * 65_536,
            ..Vec3::default()
        },
        active: 1,
        hp: 3,
        ..Target::default()
    };
    let mut shots = 0;
    let mut hits = 0;
    for _ in 0..21 {
        let events = world.step(Input {
            fire: true,
            ..Input::default()
        });
        shots += usize::from(events.fired);
        hits += usize::from(events.hits);
    }
    assert_eq!(
        (shots, hits, world.targets[0].hp, world.targets[0].phase),
        (3, 3, 0, -1)
    );
}

#[test]
fn practice_launches_guided_missile_and_applies_damage() {
    let mut world = Practice60::default();
    let no_lock = world.step_with_missile(Input::default(), true);
    assert!(!no_lock.missile_launched);
    assert_eq!(world.missile_ammo, 16);
    world.targets[0] = Target {
        pos: Vec3 {
            z: 10_000 * 65_536,
            ..Vec3::default()
        },
        active: 1,
        hp: 16,
        ..Target::default()
    };
    let launch = world.step_with_missile(Input::default(), true);
    assert!(launch.missile_launched);
    assert_eq!(world.missile_ammo, 15);
    let mut hits = launch.missile_hits;
    for _ in 0..150 {
        hits += world.step(Input::default()).missile_hits;
    }
    assert_eq!(hits, 1);
    assert_eq!((world.targets[0].hp, world.targets[0].phase), (0, -1));
}

#[test]
fn practice_respects_the_original_four_missile_slots() {
    let mut world = Practice60::default();
    world.targets[0] = Target {
        pos: Vec3 {
            z: 100_000 * 65_536,
            ..Vec3::default()
        },
        active: 1,
        hp: 16,
        ..Target::default()
    };
    for _ in 0..4 {
        assert!(
            world
                .step_with_missile(Input::default(), true)
                .missile_launched
        );
    }
    assert!(
        !world
            .step_with_missile(Input::default(), true)
            .missile_launched
    );
    assert_eq!(world.missile_ammo, 12);
}

#[test]
fn player_bullets_hit_auxiliary_objects_in_original_priority_order() {
    let mut player = Practice60::default();
    let mut missiles = [None; netwars_spatial::MISSILE_CAPACITY];
    let mut linked = initial_linked_objects().map(Linked60::new);
    for object in &mut linked {
        object.state.active = 0;
    }
    player.step(Input {
        fire: true,
        ..Input::default()
    });
    let position = player.display_shots()[0].unwrap().0;
    missiles[0] = HostileMissile60::new(Missile {
        pos: position,
        active: 2,
        ..Missile::default()
    });
    linked[0].state.active = 1;
    linked[0].state.pos = position;
    let first = player.hit_auxiliary(&mut missiles, &mut linked);
    assert_eq!((first.missiles, first.linked), (1, 0));
    assert_eq!(missiles[0].unwrap().state.phase, -1);
    player.step(Input::default());
    player.step(Input {
        fire: true,
        ..Input::default()
    });
    let second = player.hit_auxiliary(&mut missiles, &mut linked);
    assert_eq!((second.missiles, second.linked), (0, 1));
    assert_eq!(linked[0].state.phase, -1);
    player.step(Input::default());
    player.step(Input {
        fire: true,
        ..Input::default()
    });
    let mut pickup = Pickup60::new(Missile {
        pos: player.display_shots()[0].unwrap().0,
        active: 1,
        ..Missile::default()
    });
    assert!(player.hit_pickup(&mut pickup));
    assert_eq!(pickup.state.active, -1);
}

#[test]
fn generated_rotation_matches_original_controller_for_same_angles() {
    let mut basis = Basis::default();
    for n in 0..500 {
        let pitch = (n * 7 % 25) as i16 - 12;
        let yaw = (n * 11 % 25) as i16 - 12;
        let before_ramp = |value: i16| value + value.signum() * 2;
        let flight = Flight {
            basis,
            pitch_rate: before_ramp(pitch),
            yaw_rate: before_ramp(yaw),
            ..Flight::default()
        };
        let original = step_pilot(&flight, CollisionState::default(), Input::default());
        let rotated = rotate_basis(basis, pitch, yaw);
        assert_eq!(rotated, original.state.basis, "rotation {n}");
        basis = rotated;
    }
}

#[test]
fn high_frequency_orientation_tracks_a_held_turn_in_wall_time() {
    let mut modern = Orientation60::default();
    let mut original = Flight::default();
    let mut collision = CollisionState::default();
    let mut phase = 0i128;
    for tick in 0..300 {
        let input = Input {
            pitch_down: tick < 180,
            yaw_right: tick < 180,
            ..Input::default()
        };
        modern.step(input);
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            let next = step_pilot(&original, collision, input);
            original = next.state;
            collision = next.collision;
        }
    }
    let a = modern.basis.forward;
    let b = original.basis.forward;
    let dot = i64::from(a.x) * i64::from(b.x)
        + i64::from(a.y) * i64::from(b.y)
        + i64::from(a.z) * i64::from(b.z);
    let norm_a =
        ((i64::from(a.x).pow(2) + i64::from(a.y).pow(2) + i64::from(a.z).pow(2)) as f64).sqrt();
    let norm_b =
        ((i64::from(b.x).pow(2) + i64::from(b.y).pow(2) + i64::from(b.z).pow(2)) as f64).sqrt();
    let alignment = dot as f64 / (norm_a * norm_b);
    assert!(
        alignment > 0.99,
        "direction cosine {alignment}, modern {a:?}, original {b:?}"
    );
    assert!((16_384.0 - norm_a).abs() < 1_000.0, "modern norm {norm_a}");
}

#[test]
fn prolonged_high_frequency_rotation_keeps_basis_usable() {
    let mut orientation = Orientation60::default();
    for tick in 0..36_000 {
        orientation.step(Input {
            pitch_down: tick % 1200 < 800,
            yaw_left: tick % 1500 < 1000,
            ..Input::default()
        });
    }
    let axes = [
        orientation.basis.forward,
        orientation.basis.right,
        orientation.basis.up,
    ];
    let dot = |a: netwars_spatial::Axis3, b: netwars_spatial::Axis3| {
        i64::from(a.x) * i64::from(b.x)
            + i64::from(a.y) * i64::from(b.y)
            + i64::from(a.z) * i64::from(b.z)
    };
    for axis in axes {
        let length = (dot(axis, axis) as f64).sqrt();
        assert!((length - 16_384.0).abs() < 1_000.0, "basis length {length}");
    }
    for (a, b) in [(axes[0], axes[1]), (axes[0], axes[2]), (axes[1], axes[2])] {
        assert!(
            dot(a, b).abs() < 16_384 * 16_384 / 20,
            "basis not perpendicular: {a:?}, {b:?}"
        );
    }
}

#[test]
fn projectile_moves_and_checks_collisions_at_high_frequency_until_original_lifetime() {
    let shot = Shot {
        vel: Vec3 {
            x: 1_000_000,
            y: -500_000,
            z: 750_000,
        },
        ..Shot::default()
    };
    let mut projectile = Projectile60::new(shot, 24);
    assert!(projectile.hits(shot.pos, 0));
    assert!(!projectile.hits(
        Vec3 {
            x: 1_000_000_000,
            ..shot.pos
        },
        0
    ));
    let mut count = 0;
    let mut previous = shot.pos;
    while let Some(position) = projectile.step() {
        assert_ne!(position, previous);
        previous = position;
        count += 1;
    }
    assert_eq!(count, 80);
    let elapsed_units = i128::from(count) * DOS_INTERVAL_NUMERATOR;
    let lifetime_units = 24 * DOS_INTERVAL_DENOMINATOR;
    assert!(
        elapsed_units >= lifetime_units && elapsed_units - lifetime_units < DOS_INTERVAL_NUMERATOR
    );
    let final_position = projectile.shot.pos;
    assert_eq!(projectile.step(), None);
    assert_eq!(projectile.shot.pos, final_position);
    assert_eq!(Projectile60::new(shot, 0).step(), None);
}

#[test]
fn gun_cadence_preserves_the_original_rate_without_accumulating_tick_rounding() {
    let mut gun = GunCadence60::default();
    let mut shots = 0i128;
    for tick in 0..12_000i128 {
        if gun.step(true) {
            let ideal_units = shots * 3 * DOS_INTERVAL_DENOMINATOR;
            let actual_units = tick * DOS_INTERVAL_NUMERATOR;
            assert!(
                actual_units >= ideal_units && actual_units - ideal_units < DOS_INTERVAL_NUMERATOR
            );
            shots += 1;
        }
    }
    assert!(shots > 1200);
    assert!(!gun.step(false));
    assert!(
        gun.step(true),
        "pressing again after release fires immediately"
    );
}

#[test]
fn high_frequency_projectile_detects_a_target_between_dos_positions() {
    let shot = Shot {
        vel: Vec3 {
            x: 600 * 65_536,
            ..Vec3::default()
        },
        ..Shot::default()
    };
    let target = Vec3 {
        x: 180 * 65_536,
        ..Vec3::default()
    };
    let old_tick_shot = Shot {
        pos: shot.vel,
        ..shot
    };
    assert!(!bullet_hit(&old_tick_shot, target));
    let mut projectile = Projectile60::new(shot, 24);
    projectile.step().unwrap();
    assert!(projectile.hits(target, 0));
}

#[test]
fn sixty_updates_integrate_one_second_with_the_exact_original_speed_scale() {
    let mut integrator = Motion60::default();
    let velocity = Vec3 {
        x: 10_000,
        y: -70_000,
        z: 4_000_000,
    };
    let mut position = Vec3::default();
    for _ in 0..60 {
        let before = position;
        position = integrator.step(position, velocity);
        assert_ne!(
            position, before,
            "position must advance on each 60 Hz update"
        );
    }
    let displacement =
        |v: i64| (i128::from(v) * DOS_INTERVAL_NUMERATOR * 60 / DOS_INTERVAL_DENOMINATOR) as i64;
    assert_eq!(
        position,
        Vec3 {
            x: displacement(velocity.x),
            y: displacement(velocity.y),
            z: displacement(velocity.z)
        }
    );
}

#[test]
fn varying_signed_speeds_preserve_every_fraction_and_wrapping_position() {
    let mut stepper = FractionalStepper::default();
    let mut position = i64::MAX - 10;
    let mut integrated = 0i128;
    let mut numerator = 0i128;
    let mut seed = 0x81c3_9a72_4512_bf09u64;
    for index in 0..20_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let velocity = match index % 17 {
            0 => i64::MAX,
            1 => i64::MIN,
            _ => (seed as i64) >> 15,
        };
        let next = stepper.advance(position, velocity);
        integrated += i128::from(next.wrapping_sub(position));
        numerator += i128::from(velocity) * DOS_INTERVAL_NUMERATOR;
        assert_eq!(
            integrated * DOS_INTERVAL_DENOMINATOR + stepper.remainder(),
            numerator
        );
        assert!(stepper.remainder().abs() < DOS_INTERVAL_DENOMINATOR);
        position = next;
    }
    stepper.reset();
    assert_eq!(stepper.remainder(), 0);
}

#[test]
fn keyboard_rates_advance_every_tick_and_preserve_the_original_time_scale() {
    let mut controls = ControlRates60::default();
    let positive = Input {
        pitch_down: true,
        yaw_right: true,
        ..Input::default()
    };
    let mut previous = (0, 0);
    for _ in 0..39 {
        let current = controls.step(positive);
        assert!(current.0 > previous.0 && current.1 > previous.1);
        assert!(current.0 < AXIS_RATE_LIMIT);
        previous = current;
    }
    assert_eq!(controls.step(positive), (AXIS_RATE_LIMIT, AXIS_RATE_LIMIT));
    let reversed = controls.step(Input {
        pitch_up: true,
        yaw_left: true,
        ..Input::default()
    });
    assert!(
        reversed.0 < 0 && reversed.1 < 0,
        "reversal resets the previous angular rate"
    );
    let neutral = controls.step(Input::default());
    assert_eq!(neutral, (0, 0));
    assert_eq!(AXIS_RATE_UNIT, 65_536);
}

#[test]
fn simultaneous_opposing_keys_keep_original_positive_priority() {
    let mut axis = AxisRate60::default();
    assert!(axis.step(true, true) > 0);
    assert!(axis.step(false, true) > 0);
}

#[test]
fn switching_from_mouse_to_keyboard_decelerates_without_a_rate_jump() {
    let mut controls = ControlRates60::default();
    let (pitch, yaw) = controls.step_mouse(Input::default(), 0, 0);
    assert!(pitch < -AXIS_RATE_LIMIT && yaw < -AXIS_RATE_LIMIT);
    let (next_pitch, next_yaw) = controls.step(Input::default());
    assert!(next_pitch > pitch && next_yaw > yaw);
    assert!(next_pitch < -AXIS_RATE_LIMIT && next_yaw < -AXIS_RATE_LIMIT);
}

#[test]
fn throttle_tracks_original_acceleration_limits_and_elapsed_time() {
    let mut controls = ControlRates60::default();
    let mut original = Flight::default();
    let mut phase = 0i128;
    for tick in 0..500 {
        let input = Input {
            accelerate: tick < 110,
            decelerate: (150..350).contains(&tick),
            ..Input::default()
        };
        controls.step(input);
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            original = step_pilot(&original, CollisionState::default(), input).state;
        }
        let difference =
            (controls.throttle() - i64::from(original.throttle) * AXIS_RATE_UNIT).abs();
        assert!(
            difference <= 8 * AXIS_RATE_UNIT,
            "throttle difference at {tick}: {difference}"
        );
    }
    assert_eq!(controls.throttle(), -112 * AXIS_RATE_UNIT);
}

#[test]
fn sixty_hz_free_flight_tracks_straight_original_flight() {
    let mut modern = Flight60::default();
    let mut original = Flight::default();
    let mut phase = 0i128;
    for tick in 0..300 {
        let input = Input {
            accelerate: tick < 100,
            ..Input::default()
        };
        modern.step(input);
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            original = step_pilot(&original, CollisionState::default(), input).state;
        }
    }
    let expected = original.pos.z;
    let actual = modern.state.pos.z;
    assert!(expected > 0 && actual > 0);
    assert!(
        (actual - expected).abs() < expected / 5,
        "distance: 60 Hz {actual}, DOS {expected}"
    );
    assert!(
        (modern.state.vel.z - original.vel.z).abs() < original.vel.z.abs() / 5,
        "velocity: 60 Hz {}, DOS {}",
        modern.state.vel.z,
        original.vel.z
    );
}

#[test]
fn free_flight_preserves_existing_normal_control_state_when_started() {
    let state = Flight {
        pitch_rate: 12,
        yaw_rate: -10,
        throttle: 80,
        pos: Vec3 {
            x: 10,
            y: 20,
            z: 30,
        },
        ..Flight::default()
    };
    let mut flight = Flight60::from_flight(state).unwrap();
    assert_eq!(flight.state, state);
    flight.step(Input::default());
    assert_eq!(flight.state.throttle, 80);
    assert!(flight.state.pitch_rate > 0 && flight.state.pitch_rate < 12);
    assert!(flight.state.yaw_rate < 0 && flight.state.yaw_rate > -10);
    assert!(Flight60::from_flight(Flight {
        throttle: 145,
        ..state
    })
    .is_none());
    assert!(Flight60::from_flight(Flight {
        pitch_rate: -25,
        ..state
    })
    .is_some());
    assert!(Flight60::from_flight(Flight {
        fire_gate: 1,
        ..state
    })
    .is_none());
}

#[test]
fn free_flight_fires_from_the_pre_integration_position_and_velocity() {
    let state = Flight {
        pos: Vec3 {
            x: 100,
            y: 200,
            z: 300,
        },
        vel: Vec3 {
            x: 400,
            y: -500,
            z: 600,
        },
        ..Flight::default()
    };
    let mut flight = Flight60::from_flight(state).unwrap();
    let original = step_pilot(
        &state,
        CollisionState::default(),
        Input {
            fire: true,
            ..Input::default()
        },
    );
    assert_eq!(
        flight.step(Input {
            fire: true,
            ..Input::default()
        }),
        original.shot
    );
    assert_ne!(flight.state.pos, state.pos);
    assert!(flight
        .step(Input {
            fire: true,
            ..Input::default()
        })
        .is_none());
    flight.step(Input::default());
    assert!(flight
        .step(Input {
            fire: true,
            ..Input::default()
        })
        .is_some());
}

#[test]
fn sixty_hz_free_flight_tracks_a_bounded_manoeuvre() {
    let mut modern = Flight60::default();
    let mut original = Flight::default();
    let mut phase = 0i128;
    for tick in 0..300 {
        let input = Input {
            accelerate: tick < 100,
            yaw_right: (60..120).contains(&tick),
            pitch_up: (120..160).contains(&tick),
            ..Input::default()
        };
        modern.step(input);
        phase += DOS_INTERVAL_NUMERATOR;
        if phase >= DOS_INTERVAL_DENOMINATOR {
            phase -= DOS_INTERVAL_DENOMINATOR;
            original = step_pilot(&original, CollisionState::default(), input).state;
        }
    }
    let a = modern.state.pos;
    let b = original.pos;
    let magnitude =
        |v: Vec3| ((v.x as f64).powi(2) + (v.y as f64).powi(2) + (v.z as f64).powi(2)).sqrt();
    let difference = Vec3 {
        x: a.x - b.x,
        y: a.y - b.y,
        z: a.z - b.z,
    };
    assert!(
        magnitude(difference) < 0.30 * magnitude(b),
        "position: 60 Hz {a:?}, DOS {b:?}"
    );
}

#[test]
fn sixty_hz_flight_changes_altitude_in_both_directions() {
    let fly = |up: bool| {
        let mut flight = Flight60::default();
        for _ in 0..180 {
            flight.step(Input {
                accelerate: true,
                pitch_up: up,
                pitch_down: !up,
                ..Input::default()
            });
        }
        flight.state.pos
    };
    let up = fly(true);
    let down = fly(false);
    assert_ne!(up.y, 0);
    assert_ne!(down.y, 0);
    assert_ne!(up.y.signum(), down.y.signum());
    assert_ne!(up.z, 0);
    assert_ne!(down.z, 0);
}

#[test]
fn held_and_released_turn_rates_track_original_dos_time() {
    let mut controls = ControlRates60::default();
    let mut original = Flight::default();
    let mut collision = CollisionState::default();
    let mut legacy_phase = 0i128;
    for tick in 0..300 {
        let input = Input {
            pitch_down: tick < 180,
            yaw_right: tick < 180,
            ..Input::default()
        };
        let (pitch, yaw) = controls.step(input);
        legacy_phase += DOS_INTERVAL_NUMERATOR;
        if legacy_phase >= DOS_INTERVAL_DENOMINATOR {
            legacy_phase -= DOS_INTERVAL_DENOMINATOR;
            let next = step_pilot(&original, collision, input);
            original = next.state;
            collision = next.collision;
        }
        let tolerance = 2 * AXIS_RATE_UNIT;
        assert!(
            (pitch - i64::from(original.pitch_rate) * AXIS_RATE_UNIT).abs() <= tolerance,
            "pitch at 60 Hz tick {tick}"
        );
        assert!(
            (yaw - i64::from(original.yaw_rate) * AXIS_RATE_UNIT).abs() <= tolerance,
            "yaw at 60 Hz tick {tick}"
        );
    }
    assert_eq!((original.pitch_rate, original.yaw_rate), (0, 0));
}

#[test]
#[ignore = "requires Lean 4.31; run modern/tools/check-time60.sh"]
fn generated_rust_matches_lean_ir_for_a_long_stateful_sequence() {
    use std::{
        io::Write,
        process::{Command, Stdio},
        thread,
    };
    let lean_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("lean");
    let mut child = Command::new("lean")
        .args(["--run", "Time60.lean", "replay"])
        .current_dir(lean_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stepper = FractionalStepper::default();
    let mut requests = String::new();
    let mut expected = Vec::new();
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for i in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let velocity = match i % 257 {
            0 => i64::MIN,
            1 => i64::MAX,
            _ => seed as i64,
        };
        requests.push_str(&format!("{velocity} {}\n", stepper.remainder()));
        let delta = stepper.advance(0, velocity);
        expected.push(format!("{delta} {}", stepper.remainder()));
    }
    let mut axis = AxisRate60::default();
    for i in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let negative = i % 17 < 5 || seed & 3 == 0;
        let positive = i % 23 < 7 || seed & 7 == 1;
        if i % 257 == 0 {
            axis.set_mouse_rate((seed % 101) as i16 - 50);
        }
        requests.push_str(&format!(
            "axis {} {} {} {}\n",
            axis.value(),
            axis.remainder(),
            u8::from(negative),
            u8::from(positive)
        ));
        let value = axis.step(negative, positive);
        expected.push(format!("{value} {}", axis.remainder()));
    }
    let mut gun = GunCadence60::default();
    for i in 0..4096 {
        let held = i % 127 < 100;
        requests.push_str(&format!("gun {} {}\n", gun.cooldown(), u8::from(held)));
        let fired = gun.step(held);
        expected.push(format!("{} {}", gun.cooldown(), u8::from(fired)));
    }
    let mut throttle = Throttle60::default();
    for i in 0..4096 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let accelerate = i % 137 < 69 || seed & 7 == 0;
        let decelerate = i % 183 < 91 || seed & 7 == 1;
        let (a, d) = throttle.carries();
        requests.push_str(&format!(
            "throttle {} {a} {d} {} {}\n",
            throttle.value(),
            u8::from(accelerate),
            u8::from(decelerate)
        ));
        let value = throttle.step(accelerate, decelerate);
        let (a, d) = throttle.carries();
        expected.push(format!("{value} {a} {d}"));
    }
    for duration in [0, 1, 24, 127, 65_535] {
        let mut countdown = Countdown60::from_dos_ticks(duration);
        for _ in 0..128 {
            requests.push_str(&format!("countdown {}\n", countdown.remaining()));
            countdown.step();
            expected.push(countdown.remaining().to_string());
        }
    }
    for i in 0..1024 {
        let mut values = [0i16; 6];
        for value in &mut values {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            *value = match i {
                0 => 0,
                1 => (seed % 3) as i16 - 1,
                2 => {
                    if seed & 1 == 0 {
                        i16::MIN
                    } else {
                        i16::MAX
                    }
                }
                _ => seed as i16,
            };
        }
        let forward = netwars_spatial::Axis3 {
            x: values[0],
            y: values[1],
            z: values[2],
        };
        let up = netwars_spatial::Axis3 {
            x: values[3],
            y: values[4],
            z: values[5],
        };
        requests.push_str(&format!(
            "basis {} {} {} {} {} {}\n",
            forward.x, forward.y, forward.z, up.x, up.y, up.z
        ));
        let b = normalise_basis(Basis {
            forward,
            up,
            ..Basis::default()
        });
        expected.push(format!(
            "{} {} {} {} {} {} {} {} {}",
            b.forward.x,
            b.forward.y,
            b.forward.z,
            b.right.x,
            b.right.y,
            b.right.z,
            b.up.x,
            b.up.y,
            b.up.z
        ));
    }
    let mut stdin = child.stdin.take().unwrap();
    let writer = thread::spawn(move || stdin.write_all(requests.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = String::from_utf8(output.stdout).unwrap();
    let actual: Vec<_> = output.lines().collect();
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(*actual, expected, "case {index}");
    }
}
