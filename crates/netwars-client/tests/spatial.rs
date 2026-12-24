use netwars_client::{
    draw::{DrawCommand, Point3D, RenderBuffer, Viewport},
    spatial::{
        radar_contact, relative_point, BiosPhase, FlightScene, PilotInput, WeaponControls,
        DISPLAY_STEP,
    },
};
use netwars_spatial::{Basis, Input, Vec3};

#[test]
fn primary_gun_can_destroy_a_target_and_impact_slots_are_reused() {
    let mut scene = FlightScene::practice();
    for _ in 0..150 {
        scene.tick(Input {
            fire: true,
            ..Input::default()
        });
    }
    assert_eq!((scene.targets[0].hp, scene.targets[0].phase), (0, -1));
    assert_eq!(scene.missile_ammo, 16);
    for _ in 0..40 {
        scene.tick(Input::default());
    }
    assert!(scene
        .bullets
        .iter()
        .all(|b| b.remaining == 0 && b.impact_remaining == 0));
}

#[test]
fn mouse_weapon_queue_drives_one_missile_per_click_and_destroys_a_practice_target() {
    let mut scene = FlightScene::practice();
    scene.tick(Input::default()); // Acquire the centered target, as in the DOS update order.
    let mut controls = WeaponControls::default();
    controls.sample(true, true, true, true);
    let mut input = |_| {
        let (fire, missile) = controls.next_tick();
        PilotInput {
            flight: Input {
                fire,
                ..Input::default()
            },
            missile,
        }
    };
    assert_eq!(
        scene
            .frame_with_controls(DISPLAY_STEP / 2.0, &mut input)
            .unwrap(),
        0
    );
    assert_eq!(scene.missile_ammo, 16);
    assert_eq!(
        scene
            .frame_with_controls(DISPLAY_STEP / 2.0, &mut input)
            .unwrap(),
        1
    );
    assert_eq!(scene.missile_ammo, 15);
    assert!(scene.bullets.iter().any(|b| b.remaining > 0));
    scene
        .frame_with_controls(DISPLAY_STEP * 4.0, &mut input)
        .unwrap();
    assert_eq!(
        scene.missile_ammo, 15,
        "holding RMB must not repeat launches"
    );
    scene.tick_with_controls(PilotInput {
        missile: true,
        ..PilotInput::default()
    });
    assert_eq!(scene.missile_ammo, 14);
    for _ in 0..90 {
        scene.tick(Input::default());
    }
    assert_eq!((scene.targets[0].hp, scene.targets[0].phase), (0, -1));
    assert!(scene.missiles.iter().all(|m| m.active == 0));
}

#[test]
fn mouse_weapon_edges_survive_frames_without_a_tick_and_pause_discards_them() {
    let mut controls = WeaponControls::default();
    controls.sample(true, true, true, true);
    controls.sample(false, false, false, false);
    assert_eq!(controls.next_tick(), (true, true));
    assert_eq!(controls.next_tick(), (false, false));
    controls.sample(true, true, true, true);
    assert_eq!(controls.next_tick(), (true, true));
    assert_eq!(controls.next_tick(), (true, false));
    controls.sample(true, false, true, false);
    controls.suspend();
    controls.sample(true, false, true, false);
    assert_eq!(controls.next_tick(), (false, false));
    controls.sample(false, false, false, false);
    controls.sample(true, true, true, true);
    assert_eq!(controls.next_tick(), (true, true));
}

#[test]
fn distinct_mouse_missile_clicks_before_a_tick_are_queued() {
    let mut controls = WeaponControls::default();
    controls.sample(false, false, true, true);
    controls.sample(false, false, false, false);
    controls.sample(false, false, true, true);
    assert_eq!(controls.next_tick(), (false, true));
    assert_eq!(controls.next_tick(), (false, true));
    assert_eq!(controls.next_tick(), (false, false));
    controls.sample(false, false, false, false);
    controls.sample(false, false, true, true);
    controls.suspend();
    assert_eq!(controls.next_tick(), (false, false));
}

#[test]
fn intro_acknowledgement_does_not_block_the_other_weapon() {
    let mut controls = WeaponControls::default();
    controls.suspend();
    // Enter is held to acknowledge the intro; LMB is already released.
    controls.sample(false, false, true, false);
    controls.sample(true, true, true, false);
    assert_eq!(controls.next_tick(), (true, false));
    controls.sample(false, false, false, false);
    controls.sample(false, false, true, true);
    assert_eq!(controls.next_tick(), (false, true));
}

#[test]
fn frame_clock_and_rendering_preserve_real_vertical_flight() {
    let mut scene = FlightScene::practice();
    let mut reference = FlightScene::practice();
    let input = Input {
        pitch_down: true,
        accelerate: true,
        fire: true,
        ..Input::default()
    };
    let mut updates = 0;
    for _ in 0..90 {
        updates += scene.frame(DISPLAY_STEP, input).unwrap();
    }
    for _ in 0..updates {
        reference.tick(input);
    }
    assert_eq!(updates, 90);
    assert_eq!(scene.state, reference.state);
    assert_eq!(scene.bullets, reference.bullets);
    assert_ne!(scene.state.pos.y, 0);
    assert_ne!(scene.state.basis.up, Basis::default().up);
    let before = scene.state;
    let mut buffer = RenderBuffer::new();
    scene.render(&Viewport::new(1024.0, 768.0), &mut buffer);
    assert_eq!(before, scene.state, "presentation cannot mutate simulation");
    assert!(buffer.line_count() > 15);
    for command in buffer.commands {
        if let DrawCommand::Line(line) = command {
            assert!([line.start.x, line.start.y, line.end.x, line.end.y]
                .iter()
                .all(|n| n.is_finite()));
        }
    }
    assert!(scene.frame(f64::NAN, input).is_err());
    assert_eq!(before, scene.state);
}

#[test]
fn bios_clock_drops_missed_interrupts_instead_of_replaying_old_updates() {
    let mut scene = FlightScene::practice();
    assert_eq!(
        scene.frame(DISPLAY_STEP * 10.5, Input::default()).unwrap(),
        1
    );
    assert_eq!(scene.ticks, 1);
    assert_eq!(
        scene.frame(DISPLAY_STEP * 0.4, Input::default()).unwrap(),
        0
    );
    assert_eq!(
        scene.frame(DISPLAY_STEP * 0.2, Input::default()).unwrap(),
        1
    );
    assert_eq!(scene.ticks, 2);
}

#[test]
fn bios_clock_matches_retained_dos_timer_wait_schedules() {
    for (case, line) in include_str!("fixtures/dos-timer-wait-v206.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .enumerate()
    {
        let (durations, results) = line.split_once('\t').expect("timer fixture row");
        let mut scene = FlightScene::practice();
        let durations: Vec<u32> = durations
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let results: Vec<usize> = results
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(durations.len(), results.len());
        for (frame, (units, expected)) in durations.into_iter().zip(results).enumerate() {
            let actual = scene
                .frame(DISPLAY_STEP * f64::from(units) / 16.0, Input::default())
                .unwrap();
            assert_eq!(actual, expected, "case {case}, frame {frame}");
        }
    }
}

#[test]
fn mission_entry_preserves_bios_phase_and_updates_immediately() {
    let mut cases = 0;
    for (case, line) in include_str!("fixtures/dos-timer-entry-v206.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .enumerate()
    {
        let (durations, expected) = line.split_once('\t').unwrap();
        let durations: Vec<u32> = durations
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        let expected: Vec<usize> = expected
            .split_whitespace()
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(durations.len(), expected.len());
        let mut phase = BiosPhase::default();
        phase
            .advance(DISPLAY_STEP * f64::from(durations[0]) / 16.0)
            .unwrap();
        let mut scene = FlightScene::mission();
        scene
            .start_after_intro(phase.phase(), PilotInput::default())
            .unwrap();
        assert_eq!(
            scene.ticks as usize, expected[0],
            "case {case} first update"
        );
        for (frame, (&duration, &result)) in durations[1..].iter().zip(&expected[1..]).enumerate() {
            let dt = DISPLAY_STEP * f64::from(duration) / 16.0;
            phase.advance(dt).unwrap();
            assert_eq!(
                scene
                    .frame_with_controls(dt, |_| PilotInput::default())
                    .unwrap(),
                result,
                "case {case} frame {frame}"
            );
        }
        cases += 1;
    }
    assert_eq!(cases, 112);
}

#[test]
fn timer_phase_rejects_invalid_input_without_changing_simulation() {
    let mut phase = BiosPhase::default();
    phase.advance(DISPLAY_STEP / 3.0).unwrap();
    let before = phase.phase();
    for invalid in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(phase.advance(invalid).is_err());
        assert_eq!(phase.phase(), before);
    }
    let mut scene = FlightScene::mission();
    for invalid in [f64::NAN, f64::INFINITY, -1.0, DISPLAY_STEP] {
        assert!(scene
            .start_after_intro(invalid, PilotInput::default())
            .is_err());
        assert_eq!(scene.ticks, 0);
    }
}

#[test]
fn resuming_after_pause_uses_the_live_bios_phase() {
    let mut phase = BiosPhase::default();
    phase.advance(DISPLAY_STEP / 4.0).unwrap();
    let mut scene = FlightScene::mission();
    scene
        .start_after_intro(phase.phase(), PilotInput::default())
        .unwrap();
    phase.advance(DISPLAY_STEP * 2.5).unwrap();
    scene.sync_timer_phase(phase.phase()).unwrap();
    assert_eq!(
        scene.frame(DISPLAY_STEP * 0.2, Input::default()).unwrap(),
        0
    );
    assert_eq!(
        scene.frame(DISPLAY_STEP * 0.05, Input::default()).unwrap(),
        1
    );
    assert_eq!(scene.ticks, 2);
}

#[test]
fn bios_clock_does_not_round_a_materially_early_frame_up() {
    let mut scene = FlightScene::practice();
    assert_eq!(
        scene.frame(DISPLAY_STEP * (1.0 - 1e-9), Input::default()),
        Ok(0)
    );
    assert_eq!(scene.frame(DISPLAY_STEP * 2e-9, Input::default()), Ok(1));
}

#[test]
fn mission_stars_depend_on_attitude_not_player_position() {
    use netwars_client::draw::Color;
    use netwars_spatial::Axis3;
    let mut scene = FlightScene::mission();
    for object in &mut scene.linked_objects {
        object.active = 0;
    }
    let vp = Viewport::new(640.0, 350.0);
    let stars = |scene: &FlightScene| {
        let mut buffer = RenderBuffer::new();
        scene.render(&vp, &mut buffer);
        buffer
            .commands
            .into_iter()
            .filter(
                |command| matches!(command, DrawCommand::Polygon { color, .. } if *color == Color::WHITE),
            )
            .collect::<Vec<_>>()
    };
    let original = stars(&scene);
    assert!(!original.is_empty());
    scene.state.pos = Vec3 {
        x: 5000 * 65536,
        y: -1000 * 65536,
        z: 9000 * 65536,
    };
    assert_eq!(stars(&scene), original);
    scene.state.basis.forward = Axis3 {
        x: 16384,
        y: 0,
        z: 0,
    };
    scene.state.basis.right = Axis3 {
        x: 0,
        y: 0,
        z: -16384,
    };
    assert_ne!(stars(&scene), original);
}

#[test]
fn contacts_with_identical_horizontal_position_keep_opposite_height() {
    let high = radar_contact(
        Vec3::default(),
        Basis::default(),
        Vec3 {
            x: 65536,
            y: 10 * 65536,
            z: 20 * 65536,
        },
    );
    let low = radar_contact(
        Vec3::default(),
        Basis::default(),
        Vec3 {
            x: 65536,
            y: -10 * 65536,
            z: 20 * 65536,
        },
    );
    assert_eq!((high.x, high.z), (low.x, low.z));
    assert_eq!(high.y, 10.0);
    assert_eq!(low.y, -10.0);
    assert_eq!(
        relative_point(
            Vec3 {
                x: i64::MAX - 65536,
                y: i64::MAX,
                z: i64::MAX
            },
            Vec3 {
                x: i64::MAX,
                y: i64::MAX,
                z: i64::MAX
            }
        ),
        Point3D::new(0.0, 1.0, 0.0)
    );
}

#[test]
fn camera_tracks_inverted_ship_in_its_actual_basis() {
    let mut scene = FlightScene::practice();
    for _ in 0..48 {
        scene.tick(Input {
            pitch_down: true,
            ..Input::default()
        });
    }
    assert!(
        scene.state.basis.up.y < 0,
        "test must reach inverted attitude"
    );
    let camera = scene.camera();
    assert!(camera.up.z < 0.0);
    let pos = scene.state.pos;
    let mut rendered = RenderBuffer::new();
    scene.render(&Viewport::new(800.0, 600.0), &mut rendered);
    assert_eq!(scene.state.pos, pos);
}

#[test]
fn mission_camera_projects_world_in_the_same_direction_as_dos_stars() {
    use netwars_client::draw::Point3D;
    use netwars_spatial::{project_star, STAR_DIRECTIONS};

    let mut scene = FlightScene::mission();
    for _ in 0..8 {
        let camera = scene.camera();
        assert_eq!(camera.eye, Point3D::new(0.0, 0.0, 0.0));
        let viewport = Viewport::new(640.0, 350.0);
        for star in STAR_DIRECTIONS {
            if let Some((x, y)) = project_star(scene.state.basis, star) {
                let world = Point3D::new(f32::from(star.z), -f32::from(star.x), f32::from(star.y));
                let camera_point = camera.world_to_camera(world);
                let point = camera.camera_to_screen(camera_point, &viewport);
                assert!((point.x - (320.0 + f32::from(x))).abs() < 2.0);
                assert!((point.y - (175.0 + f32::from(y))).abs() < 2.0);
            }
        }
        for _ in 0..12 {
            scene.stage_intro_frame();
        }
    }
}

#[test]
fn combat_enemies_move_and_their_shots_reduce_player_shields() {
    use netwars_client::spatial::{BattleStatus, EncounterMode};
    let mut scene = FlightScene::default();
    assert_eq!(scene.mode(), EncounterMode::Combat);
    let initial = scene.targets;
    let mut seen_shot = false;
    for _ in 0..100 {
        scene.tick(Input::default());
        seen_shot |= scene.hostile_shots.iter().any(|s| s.ttl > 0);
        for (target, body) in scene.targets.iter().zip(scene.enemies.iter()) {
            assert_eq!(
                (target.pos, target.active, target.phase),
                (body.pos, body.active, body.phase)
            );
        }
        if scene.battle_status() != BattleStatus::Playing {
            break;
        }
    }
    assert_ne!(scene.targets[0].pos, initial[0].pos);
    assert!(seen_shot);
    assert!(scene.shields < netwars_spatial::INITIAL_SHIELDS);
}

#[test]
fn defeat_freezes_the_scene_and_restart_preserves_mode_and_clears_weapons() {
    use netwars_client::spatial::{BattleStatus, EncounterMode};
    use netwars_spatial::{HostileShot, Shot};
    let mut scene = FlightScene::default();
    scene.shields = 1;
    scene.hostile_shots[0] = HostileShot {
        shot: Shot {
            pos: Vec3 {
                x: 0,
                y: 0,
                z: -1024 * 65536,
            },
            ..Shot::default()
        },
        ttl: 24,
    };
    scene.tick(Input::default());
    assert_eq!(
        (scene.shields, scene.battle_status()),
        (0, BattleStatus::Defeat)
    );
    let before = (scene.state, scene.ticks, scene.missile_ammo);
    scene
        .frame(
            DISPLAY_STEP * 10.0,
            Input {
                fire: true,
                ..Input::default()
            },
        )
        .unwrap();
    assert_eq!((scene.state, scene.ticks, scene.missile_ammo), before);
    scene.radar_range = 12000.0;
    scene.restart();
    assert_eq!(
        (scene.mode(), scene.shields, scene.battle_status()),
        (EncounterMode::Combat, 32, BattleStatus::Playing)
    );
    assert_eq!(scene.radar_range, 12000.0);
    assert!(scene.hostile_shots.iter().all(|s| s.ttl == 0));
    assert!(scene.missiles.iter().all(|m| m.active == 0));
}

#[test]
fn mission_death_keeps_turning_and_world_updates_until_and_after_prompt() {
    use netwars_client::spatial::BattleStatus;
    use netwars_spatial::{HostileShot, Shot};
    let mut scene = FlightScene::mission();
    scene.shields = 1;
    scene.hostile_shots[0] = HostileShot {
        shot: Shot {
            pos: Vec3 {
                x: 0,
                y: 0,
                z: -1024 * 65536,
            },
            ..Shot::default()
        },
        ttl: 24,
    };
    scene.tick(Input::default());
    assert_eq!(scene.shields, 0);
    assert_eq!(scene.death_countdown, Some(63));
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    let before = scene.state;
    scene.tick_with_controls(PilotInput {
        flight: Input {
            pitch_down: true,
            accelerate: true,
            fire: true,
            ..Input::default()
        },
        missile: true,
    });
    assert_ne!(scene.state.basis, before.basis);
    assert_eq!(
        (
            scene.state.pos,
            scene.state.vel,
            scene.state.throttle,
            scene.state.fire_gate
        ),
        (before.pos, before.vel, before.throttle, before.fire_gate)
    );
    assert_eq!(scene.missile_ammo, 16);
    assert!(scene.bullets.iter().all(|p| p.remaining == 0));
    for _ in 0..62 {
        scene.tick(Input::default());
    }
    assert_eq!(scene.death_countdown, Some(0));
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    assert_eq!(
        scene.enemies[0].active, 1,
        "spawner still runs during death countdown"
    );
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Defeat);
    let ticks = scene.ticks;
    scene.tick(Input::default());
    assert_eq!(scene.ticks, ticks + 1, "world continues while prompt waits");
    scene.restart();
    assert_eq!(
        (scene.shields, scene.death_countdown, scene.battle_status()),
        (32, None, BattleStatus::Playing)
    );
}

#[test]
fn mission_pickup_spawns_at_128_and_updates_in_the_same_tick() {
    use netwars_spatial::spawn_pickup;
    let mut scene = FlightScene::mission();
    scene.ticks = 127;
    let expected = spawn_pickup(&scene.pickup, scene.pickup_cycle, scene.collision.rng);
    scene.tick(Input::default());
    assert_eq!(
        (scene.pickup.active, scene.pickup.pos),
        (expected.state.active, expected.state.pos)
    );
    assert_eq!(scene.pickup_cycle, 1);
    assert_eq!(scene.collision.rng, expected.rng);
    assert_ne!(
        scene.pickup.basis, expected.state.basis,
        "pickup rotates on its spawn tick"
    );
}

#[test]
fn shield_pickup_can_revive_a_destroyed_pilot_before_the_prompt() {
    let mut scene = FlightScene::mission();
    scene.shields = 0;
    scene.death_countdown = Some(20);
    scene.pickup.active = 1;
    scene.pickup.pos = scene.state.pos;
    scene.tick(Input::default());
    assert_eq!(scene.pickup.active, 0);
    assert_eq!(scene.shields, 8);
    assert_eq!(scene.death_countdown, None);
    assert_eq!(scene.collision.effect_ticks, 31);
}

#[test]
fn gun_damage_uses_current_charge_after_a_new_shot_consumes_it() {
    use netwars_client::spatial::Bullet;
    use netwars_spatial::{fighter_at, Shot, Target};
    for (fire, expected_hp, expected_charge) in [(false, 2, 1), (true, 3, 0)] {
        let mut scene = FlightScene::mission();
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: 4500 * 65536,
        };
        scene.enemies[0] = fighter_at(pos, Basis::default());
        scene.targets[0] = Target {
            pos,
            active: 2,
            phase: 0,
            hp: 4,
        };
        scene.bullets[0] = Bullet {
            shot: Shot {
                pos,
                ..Shot::default()
            },
            remaining: 1,
            impact_remaining: 0,
        };
        scene.gun_power = 1;
        scene.tick(Input {
            fire,
            ..Input::default()
        });
        assert_eq!(scene.targets[0].hp, expected_hp);
        assert_eq!(scene.gun_power, expected_charge);
    }
}

#[test]
fn full_gun_pool_does_not_consume_a_power_charge() {
    use netwars_client::spatial::Bullet;
    use netwars_spatial::Shot;
    let mut scene = FlightScene::mission();
    scene.gun_power = 3;
    for bullet in &mut scene.bullets {
        *bullet = Bullet {
            shot: Shot {
                pos: Vec3 {
                    x: 50000 * 65536,
                    y: 0,
                    z: 0,
                },
                ..Shot::default()
            },
            remaining: 1,
            impact_remaining: 0,
        };
    }
    scene.tick(Input {
        fire: true,
        ..Input::default()
    });
    assert_eq!(scene.gun_power, 3);
    assert!(scene.bullets.iter().all(|b| b.remaining == 0));
}

#[test]
fn player_gun_can_destroy_a_pickup_before_its_update() {
    use netwars_client::spatial::Bullet;
    use netwars_spatial::Shot;
    let mut scene = FlightScene::mission();
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    scene.pickup.active = 2;
    scene.pickup.pos = pos;
    scene.bullets[0] = Bullet {
        shot: Shot {
            pos,
            ..Shot::default()
        },
        remaining: 1,
        impact_remaining: 0,
    };
    scene.tick(Input::default());
    assert_eq!((scene.pickup.active, scene.pickup.visual_scale), (-1, 1));
    assert_eq!(scene.bullets[0].impact_remaining, 8);
}

#[test]
fn mission_pickup_renders_geometry_without_a_prototype_label() {
    let mut scene = FlightScene::mission();
    let mut baseline = RenderBuffer::new();
    scene.render(&Viewport::new(1024.0, 768.0), &mut baseline);
    scene.pickup.active = 3;
    scene.pickup.pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    let mut buffer = RenderBuffer::new();
    scene.render(&Viewport::new(1024.0, 768.0), &mut buffer);
    assert!(!buffer
        .commands
        .iter()
        .any(|command| matches!(command, DrawCommand::Text { text, .. } if text == "BOOST")));
    assert!(buffer.commands.len() > baseline.commands.len());
}

#[test]
fn mission_enemy_renders_without_prototype_health_label() {
    use netwars_spatial::{fighter_at, Target};
    let mut scene = FlightScene::mission();
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    scene.enemies[0] = fighter_at(pos, Basis::default());
    scene.targets[0] = Target {
        pos,
        active: 2,
        phase: 0,
        hp: 2,
    };
    let mut buffer = RenderBuffer::new();
    scene.render(&Viewport::new(1024.0, 768.0), &mut buffer);
    assert!(!buffer
        .commands
        .iter()
        .any(|cmd| matches!(cmd, DrawCommand::Text { text, .. } if text == "FIGHTER 1 / 2")));
}

#[test]
fn victory_waits_for_enemy_explosions_and_lingering_hostile_shots() {
    use netwars_client::spatial::BattleStatus;
    let mut scene = FlightScene::default();
    for i in 0..8 {
        scene.targets[i].phase = -1;
        scene.targets[i].hp = 0;
        scene.enemies[i].phase = -1;
        scene.enemies[i].visual_scale = 1;
    }
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    for _ in 0..70 {
        scene.tick(Input::default());
    }
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
    assert!(scene.enemies.iter().all(|e| e.active == 0));

    // Even after the last wreck retires, its projectiles can still hit.
    scene.hostile_shots[0] = netwars_spatial::HostileShot {
        shot: netwars_spatial::Shot {
            pos: Vec3 {
                x: 5000 * 65536,
                y: 0,
                z: 0,
            },
            ..netwars_spatial::Shot::default()
        },
        ttl: 24,
    };
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    for _ in 0..23 {
        scene.tick(Input::default());
    }
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
}

#[test]
fn cached_acquisition_can_launch_unguided_once_after_missile_kills_last_lock() {
    use netwars_spatial::{launch_missile, Flight, Missile};
    let mut scene = FlightScene::practice();
    for target in &mut scene.targets[1..] {
        target.active = 0;
    }
    scene.targets[0].hp = 16;
    scene.tick(Input::default());
    let ship = Flight {
        pos: scene.targets[0].pos,
        ..Flight::default()
    };
    scene.missiles[0] = launch_missile(&ship, &Missile::default(), 16, true, true, Some(0))
        .missile
        .unwrap();
    scene.tick(Input::default());
    assert_eq!(scene.targets[0].phase, -1);
    scene.tick_with_controls(PilotInput {
        missile: true,
        ..PilotInput::default()
    });
    assert_eq!(scene.missile_ammo, 15);
    assert!(scene
        .missiles
        .iter()
        .any(|m| m.active == 1 && m.phase == 1 && m.target.is_none()));
    scene.tick_with_controls(PilotInput {
        missile: true,
        ..PilotInput::default()
    });
    assert_eq!(
        scene.missile_ammo, 15,
        "the next acquisition phase must clear the stale gate"
    );
}

#[test]
fn first_ram_damages_both_and_immunity_protects_against_the_next_enemy_in_slot_order() {
    use netwars_spatial::{fighter_at, CollisionState, Fighter, Target, IMPACT_VELOCITIES};
    let mut scene = FlightScene::default();
    scene.enemies = [Fighter::default(); 8];
    scene.targets = [Target::default(); 8];
    for i in 0..2 {
        let mut body = fighter_at(Vec3::default(), Basis::default());
        body.speed = 0;
        scene.enemies[i] = body;
        scene.targets[i] = Target {
            active: 2,
            hp: if i == 0 { 1 } else { 2 },
            ..Target::default()
        };
    }
    scene.tick(Input::default());
    assert_eq!(scene.shields, 31);
    assert_eq!(
        (
            scene.targets[0].hp,
            scene.enemies[0].phase,
            scene.enemies[0].visual_scale
        ),
        (0, -1, 1)
    );
    assert_eq!((scene.targets[1].hp, scene.enemies[1].phase), (2, 0));
    assert_eq!(
        (
            scene.collision.immunity,
            scene.collision.control_lock,
            scene.collision.effect_ticks
        ),
        (8, 48, 47)
    );
    assert_eq!(scene.state.vel, IMPACT_VELOCITIES[0]);
    let basis = scene.state.basis;
    scene.tick(Input::default());
    assert_ne!(
        scene.state.basis, basis,
        "the next controller update must apply tumble"
    );
    assert_eq!(scene.state.pos.z, IMPACT_VELOCITIES[0].z);
    assert_eq!(scene.shields, 31);
    let mut buffer = RenderBuffer::new();
    scene.render(&Viewport::new(1024.0, 768.0), &mut buffer);
    assert!(buffer
        .commands
        .iter()
        .any(|c| matches!(c,DrawCommand::Text {text,..} if text=="IMPACT / RECOVERING CONTROL")));
    scene.restart();
    assert_eq!(scene.collision, CollisionState::default());
    assert_eq!(scene.shields, 32);
}

#[test]
fn tumble_does_not_disable_requested_mouse_gun_or_missile_actions() {
    let mut scene = FlightScene::practice();
    scene.tick(Input::default());
    scene.collision.control_lock = 48;
    scene.tick_with_controls(PilotInput {
        flight: Input {
            fire: true,
            ..Input::default()
        },
        missile: true,
    });
    assert_eq!(scene.missile_ammo, 15);
    assert!(scene.bullets.iter().any(|b| b.remaining > 0));
    assert!(scene.missiles.iter().any(|m| m.active > 0));
}

#[test]
fn lethal_enemy_ram_keeps_original_post_damage_acquisition_for_one_unguided_launch() {
    use netwars_spatial::{fighter_at, Fighter, Target};
    let mut scene = FlightScene::default();
    scene.enemies = [Fighter::default(); 8];
    scene.targets = [Target::default(); 8];
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 10 * 65536,
    };
    let mut enemy = fighter_at(pos, Basis::default());
    enemy.speed = 0;
    enemy.turn_limit = 0;
    scene.enemies[0] = enemy;
    scene.targets[0] = Target {
        pos,
        active: 2,
        hp: 1,
        ..Target::default()
    };
    scene.tick(Input::default());
    assert_eq!(scene.targets[0].phase, -1);
    scene.tick_with_controls(PilotInput {
        missile: true,
        ..PilotInput::default()
    });
    assert_eq!(scene.missile_ammo, 15);
    assert!(scene
        .missiles
        .iter()
        .any(|m| m.active == 1 && m.phase == 1 && m.target.is_none()));
}

#[test]
fn default_encounter_has_all_four_types_and_original_hp() {
    let mut scene = FlightScene::default();
    assert_eq!(scene.enemies.map(|e| e.active), [1, 2, 3, 4, 0, 0, 0, 0]);
    assert_eq!(scene.targets.map(|t| t.hp), [2, 2, 4, 8, 0, 0, 0, 0]);
    assert_eq!(scene.linked_objects.map(|e| e.active), [1; 6]);
    assert_eq!(scene.linked_remaining, 6);
    let before = scene.enemies[2];
    scene.tick(Input::default());
    assert_ne!(scene.enemies[2].pos.x, before.pos.x);
    assert_ne!(scene.enemies[2].pos.y, before.pos.y);
    assert_ne!(scene.enemies[2].pos.z, before.pos.z);
    assert_eq!(scene.targets[2].pos, scene.enemies[2].pos);
    scene.guard_waypoint = Vec3 { x: 1, y: 2, z: 3 };
    scene.restart();
    assert_eq!(scene.guard_waypoint, Vec3::default());
    assert_eq!(scene.enemies.map(|e| e.active), [1, 2, 3, 4, 0, 0, 0, 0]);
}

#[test]
fn raider_claims_the_first_available_linked_object() {
    use netwars_spatial::{Enemy, Target};
    let mut scene = FlightScene::default();
    let mut carrier = scene.enemies[0];
    carrier.phase = 1;
    carrier.visual_scale = 0;
    scene.enemies = [Enemy::default(); 8];
    scene.targets = [Target::default(); 8];
    scene.enemies[0] = carrier;
    scene.targets[0] = Target {
        pos: carrier.pos,
        active: 1,
        hp: 2,
        ..Target::default()
    };
    scene.linked_objects[0].phase = 3;
    scene.linked_objects[1].active = 0;
    scene.tick(Input::default());
    assert_eq!(scene.enemies[0].target, Some(2));
    assert_eq!(scene.enemies[0].phase, 2);
    assert_eq!(scene.linked_objects[2].target, Some(0));
    assert_eq!(scene.linked_objects[2].phase, 1);
}

#[test]
fn type_four_destroys_its_linked_object_before_its_update() {
    use netwars_spatial::{Enemy, Target};
    let mut scene = FlightScene::default();
    let mut raider = scene.enemies[3];
    raider.phase = 3;
    raider.target = Some(0);
    raider.speed = 0;
    scene.enemies = [Enemy::default(); 8];
    scene.targets = [Target::default(); 8];
    scene.enemies[0] = raider;
    scene.targets[0] = Target {
        pos: raider.pos,
        active: 4,
        hp: 8,
        ..Target::default()
    };
    scene.linked_objects[0].pos = raider.pos;
    scene.linked_objects[0].target = Some(0);
    scene.linked_objects[0].phase = 1;
    scene.tick(Input::default());
    assert_eq!(scene.enemies[0].phase, 4);
    assert_eq!(scene.linked_objects[0].phase, -1);
    assert_eq!(scene.linked_objects[0].visual_scale, 1);
    assert_eq!(scene.linked_remaining, 5);
}

#[test]
fn new_hostile_missile_moves_in_the_same_update_from_the_old_enemy_position() {
    use netwars_spatial::{Enemy, Target};
    let mut scene = FlightScene::default();
    let mut carrier = scene.enemies[0];
    carrier.visual_scale = 2;
    scene.enemies = [Enemy::default(); 8];
    scene.targets = [Target::default(); 8];
    scene.enemies[0] = carrier;
    scene.targets[0] = Target {
        pos: carrier.pos,
        active: 1,
        hp: 2,
        ..Target::default()
    };
    scene.tick(Input::default());
    assert_eq!(scene.hostile_missiles[0].active, 1);
    assert_eq!(scene.hostile_missiles[0].pos.z, (4500 - 400) * 65536);
    assert_eq!(scene.enemies[0].pos.z, (4500 - 125) * 65536);
}

#[test]
fn preview_victory_waits_for_hostile_missile_explosion() {
    use netwars_client::spatial::BattleStatus;
    let mut scene = FlightScene::default();
    for enemy in &mut scene.enemies {
        enemy.active = 0;
    }
    scene.hostile_missiles[0].active = 1;
    scene.hostile_missiles[0].phase = -1;
    scene.hostile_missiles[0].visual_scale = 63;
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
}

#[test]
fn player_gun_checks_hostile_missiles_before_linked_objects() {
    use netwars_client::spatial::Bullet;
    use netwars_spatial::Shot;
    let mut scene = FlightScene::default();
    scene.bullets[0] = Bullet {
        shot: Shot::default(),
        remaining: 1,
        impact_remaining: 0,
    };
    scene.hostile_missiles[0].active = 1;
    scene.hostile_missiles[0].pos = Vec3::default();
    scene.linked_objects[0].pos = Vec3::default();
    scene.tick(Input::default());
    assert_eq!(scene.hostile_missiles[0].phase, -1);
    assert_eq!(scene.linked_objects[0].phase, 0);
    assert_eq!(scene.linked_remaining, 6);
    assert_eq!(scene.bullets[0].impact_remaining, 8);
}

#[test]
fn first_mission_uses_original_quota_spawn_cadence_and_same_tick_npc_update() {
    use netwars_client::spatial::BattleStatus;
    use netwars_spatial::step_spawn;
    let mut scene = FlightScene::mission();
    let initial = scene.mission.unwrap();
    assert_eq!(initial.spawn.quotas, [8, 0, 0, 0]);
    assert_eq!(
        (
            initial.remaining,
            initial.slot_limit,
            initial.type_one_speed
        ),
        (8, 4, 500)
    );
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    for _ in 0..63 {
        scene.tick(Input::default());
    }
    assert!(scene.enemies.iter().all(|e| e.active == 0));
    let spawn = step_spawn(
        initial.spawn,
        &scene.enemies[0],
        0,
        &scene.state,
        true,
        6,
        500,
    );
    assert_eq!(spawn.enemy.pos.x, 16384 * 65536);
    let next =
        netwars_spatial::step_raider_model(&spawn.enemy, scene.state.pos, None, true, true, 1)
            .unwrap()
            .state;
    scene.tick(Input::default());
    assert_eq!(scene.enemies[0], next);
    assert_eq!(scene.mission.unwrap().spawn.quotas, [7, 0, 0, 0]);
    assert_eq!(scene.mission.unwrap().remaining, 8);
    assert_eq!(scene.targets[0].hp, 2);
}

#[test]
fn mission_counts_retired_or_escaped_npcs_and_wins_at_zero() {
    use netwars_client::spatial::BattleStatus;
    use netwars_spatial::{type_one_at, Target};
    let mut scene = FlightScene::mission();
    scene.mission.as_mut().unwrap().remaining = 2;
    let mut dead = type_one_at(
        Vec3 {
            x: 10000 * 65536,
            y: 0,
            z: 0,
        },
        Basis::default(),
        500,
    );
    dead.phase = -1;
    dead.visual_scale = 64;
    scene.enemies[0] = dead;
    scene.targets[0] = Target {
        pos: dead.pos,
        active: 1,
        phase: -1,
        hp: 0,
    };
    scene.tick(Input::default());
    assert_eq!(scene.mission.unwrap().remaining, 1);
    assert_eq!(scene.battle_status(), BattleStatus::Playing);
    let mut carrier = type_one_at(
        Vec3 {
            x: 10000 * 65536,
            y: 0,
            z: 0,
        },
        Basis::default(),
        500,
    );
    carrier.phase = 4;
    carrier.visual_scale = -1;
    carrier.target = Some(0);
    scene.enemies[0] = carrier;
    scene.targets[0] = Target {
        pos: carrier.pos,
        active: 1,
        phase: 4,
        hp: 2,
    };
    scene.linked_objects[0].phase = 2;
    scene.linked_objects[0].target = Some(0);
    scene.tick(Input::default());
    assert_eq!(scene.mission.unwrap().remaining, 0);
    assert_eq!(scene.linked_remaining, 5);
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
}

#[test]
fn mission_score_tracks_player_kills_and_intercepted_missiles() {
    use netwars_client::spatial::Bullet;
    use netwars_spatial::{fighter_at, Shot, Target};
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    let mut scene = FlightScene::mission();
    scene.enemies[0] = fighter_at(pos, Basis::default());
    scene.targets[0] = Target {
        pos,
        active: 2,
        phase: 0,
        hp: 1,
    };
    scene.bullets[0] = Bullet {
        shot: Shot {
            pos,
            ..Shot::default()
        },
        remaining: 1,
        impact_remaining: 0,
    };
    scene.tick(Input::default());
    assert_eq!(scene.score, 150);
    scene.hostile_missiles[0].active = 1;
    scene.hostile_missiles[0].pos = Vec3::default();
    scene.bullets[1] = Bullet {
        shot: Shot::default(),
        remaining: 1,
        impact_remaining: 0,
    };
    scene.tick(Input::default());
    assert_eq!(scene.score, 175);
}

#[test]
fn missile_kills_award_the_original_type_score() {
    use netwars_spatial::{fighter_at, Missile, Target};
    let pos = Vec3 {
        x: 0,
        y: 0,
        z: 4500 * 65536,
    };
    let mut scene = FlightScene::mission();
    scene.enemies[0] = fighter_at(pos, Basis::default());
    scene.targets[0] = Target {
        pos,
        active: 2,
        phase: 0,
        hp: 2,
    };
    scene.missiles[0] = Missile {
        pos,
        active: 1,
        phase: 0,
        target: Some(0),
        ..Missile::default()
    };
    scene.tick(Input::default());
    assert_eq!(scene.targets[0].phase, -1);
    assert_eq!(scene.score, 150);
}

#[test]
fn mission_completion_awards_bonus_and_continues_with_persistent_resources() {
    use netwars_client::spatial::{BattleStatus, Bullet};
    use netwars_spatial::{type_one_at, HostileShot, Shot, Target};
    let mut scene = FlightScene::mission();
    scene.mission.as_mut().unwrap().remaining = 1;
    scene.linked_objects[0].active = 0;
    scene.linked_remaining = 5;
    scene.shields = 24;
    scene.score = 100;
    let mut dead = type_one_at(
        Vec3 {
            x: 10000 * 65536,
            y: 0,
            z: 0,
        },
        Basis::default(),
        500,
    );
    dead.phase = -1;
    dead.visual_scale = 64;
    scene.enemies[0] = dead;
    scene.targets[0] = Target {
        pos: dead.pos,
        active: 1,
        phase: -1,
        hp: 0,
    };
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Victory);
    assert_eq!(
        (scene.score, scene.stage_bonus, scene.shields),
        (5100, 5000, 32)
    );
    assert_eq!(
        (scene.state.pos, scene.state.vel),
        (Vec3::default(), Vec3::default())
    );
    scene.missile_ammo = 7;
    scene.boost = 30;
    scene.gun_power = 15;
    scene.collision.rng = 12345;
    scene.enemies[0].yaw_rate = 17;
    scene.bullets[0] = Bullet {
        shot: Shot::default(),
        remaining: 10,
        impact_remaining: 0,
    };
    scene.hostile_shots[0] = HostileShot {
        shot: Shot::default(),
        ttl: 10,
    };
    scene.missiles[0].active = 1;
    scene.hostile_missiles[0].active = 1;
    scene.pickup.active = 2;
    scene.pickup_cycle = 3;
    scene.collision.effect_ticks = 9;
    assert!(scene.continue_mission());
    assert_eq!(scene.collision.effect_ticks, 0);
    assert_eq!(
        (
            scene.stage,
            scene.score,
            scene.shields,
            scene.missile_ammo,
            scene.boost,
            scene.gun_power
        ),
        (1, 5100, 32, 7, 30, 15)
    );
    assert_eq!(scene.mission.unwrap().spawn.quotas, [8, 2, 0, 0]);
    assert_eq!(scene.mission.unwrap().remaining, 10);
    assert_eq!(
        (scene.linked_remaining, scene.linked_objects[0].active),
        (5, 0)
    );
    assert_eq!(
        (scene.enemies[0].active, scene.enemies[0].yaw_rate),
        (0, 17)
    );
    assert_eq!(
        (scene.bullets[0].remaining, scene.hostile_shots[0].ttl),
        (10, 10)
    );
    assert_eq!(
        (scene.missiles[0].active, scene.hostile_missiles[0].active),
        (0, 0)
    );
    assert_eq!(
        (scene.pickup.active, scene.pickup_cycle, scene.collision.rng),
        (0, 3, 12345)
    );
    assert_eq!(
        (scene.ticks, scene.battle_status()),
        (0, BattleStatus::Playing)
    );
    assert!(!scene.continue_mission());
}

#[test]
fn every_fourth_stage_restores_all_six_objects() {
    let mut scene = FlightScene::mission();
    scene.stage = 3;
    scene.mission.as_mut().unwrap().remaining = 0;
    scene.linked_remaining = 0;
    for object in &mut scene.linked_objects {
        object.active = 0;
    }
    assert!(scene.continue_mission());
    assert_eq!(scene.stage, 4);
    assert_eq!(scene.linked_remaining, 6);
    assert_eq!(scene.linked_objects.map(|object| object.active), [1; 6]);
    assert_eq!(scene.mission.unwrap().spawn.quotas, [8, 8, 6, 2]);
    assert_eq!(scene.mission.unwrap().remaining, 24);
}

#[test]
fn mission_spawner_respects_slot_limit_and_reuses_first_free_slot() {
    use netwars_spatial::{fighter_at, Target};
    let mut scene = FlightScene::mission();
    let pos = Vec3 {
        x: 10000 * 65536,
        y: 0,
        z: 10000 * 65536,
    };
    for i in 0..4 {
        let mut enemy = fighter_at(pos, Basis::default());
        enemy.phase = -1;
        enemy.visual_scale = 0;
        scene.enemies[i] = enemy;
        scene.targets[i] = Target {
            pos,
            active: 2,
            phase: -1,
            hp: 0,
        };
    }
    scene.ticks = 63;
    scene.tick(Input::default());
    assert_eq!(scene.mission.unwrap().spawn.quotas, [8, 0, 0, 0]);
    scene.enemies[1].active = 0;
    scene.targets[1].active = 0;
    scene.ticks = 127;
    scene.tick(Input::default());
    assert_eq!(scene.enemies[1].active, 1);
    assert_eq!(scene.mission.unwrap().spawn.quotas, [7, 0, 0, 0]);
    assert_eq!(scene.enemies[4].active, 0);
}

#[test]
fn guards_share_slot_order_and_cannot_reuse_projectiles_until_expiry_update_finishes() {
    use netwars_spatial::{guard_at, Axis3, Target};
    let mut scene = FlightScene::default();
    let facing = Basis {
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
    for i in 0..4 {
        let pos = Vec3 {
            x: 0,
            y: 0,
            z: (4500 + i as i64 * 100) * 65536,
        };
        let mut g = guard_at(pos, facing);
        g.phase = 1;
        g.speed = 0;
        scene.enemies[i] = g;
        scene.targets[i] = Target {
            pos,
            active: 3,
            hp: 4,
            ..Target::default()
        };
    }
    for shot in &mut scene.hostile_shots[..7] {
        shot.ttl = 1;
        shot.shot.pos = Vec3 {
            x: 50000 * 65536,
            y: 50000 * 65536,
            z: 0,
        };
    }
    scene.tick(Input::default()); // Odd: one slot was free during the NPC scan.
    assert!(scene.hostile_shots[..7].iter().all(|s| s.ttl == 0));
    assert_eq!(scene.hostile_shots[7].ttl, 23);
    assert_eq!(scene.hostile_shots[7].shot.pos.z, (4500 - 1024) * 65536);
    scene.tick(Input::default()); // Even: no guard fire.
    assert_eq!(scene.hostile_shots.iter().filter(|s| s.ttl > 0).count(), 1);
    scene.tick(Input::default()); // Next odd update: all four guards can fire.
    assert!(scene.hostile_shots[..4].iter().all(|s| s.ttl == 23));
    assert_eq!(scene.hostile_shots.iter().filter(|s| s.ttl > 0).count(), 5);
}

#[test]
fn mission_missile_notice_and_dead_countdown_follow_dos_order() {
    let mut scene = FlightScene::mission();
    scene.tick_with_controls(PilotInput {
        missile: true,
        ..PilotInput::default()
    });
    assert_eq!(
        scene.collision.effect_ticks, 15,
        "no-lock notice is decremented in the same update"
    );
    scene.shields = 0;
    scene.tick(Input::default());
    assert_eq!(
        scene.collision.effect_ticks, 15,
        "the DOS dead-player path skips this display countdown"
    );
}

#[test]
fn mission_intro_rotates_attitude_without_advancing_the_mission() {
    let mut scene = FlightScene::mission();
    let original = scene.state;
    let setup = scene.mission.unwrap();
    let linked = scene.linked_objects;
    for _ in 0..9 {
        scene.stage_intro_frame();
    }
    assert_ne!(scene.state.basis, original.basis);
    assert_eq!(
        (scene.state.pos, scene.state.vel),
        (original.pos, original.vel)
    );
    assert_eq!(
        (scene.ticks, scene.shields, scene.mission.unwrap()),
        (0, 32, setup)
    );
    assert_eq!(scene.linked_objects, linked);
    let mut preview = FlightScene::practice();
    let state = preview.state;
    preview.stage_intro_frame();
    assert_eq!(preview.state, state);
}

#[test]
fn mission_death_discards_early_acknowledgement_and_waits_at_score_tie() {
    use netwars_client::spatial::BattleStatus;
    let mut scene = FlightScene::mission();
    scene.shields = 0;
    scene.score = 1000;
    scene.death_countdown = Some(1);
    scene.acknowledge_death();
    scene.tick(Input::default());
    assert_eq!(scene.death_countdown, Some(0));
    assert!(!scene.game_over);
    scene.tick(Input::default());
    assert_eq!(scene.battle_status(), BattleStatus::Defeat);
    assert!(
        !scene.game_over,
        "a tied score waits for a fresh acknowledgement"
    );
    let before = scene.ticks;
    scene.acknowledge_death();
    scene.tick(Input::default());
    assert_eq!(
        (scene.game_over, scene.new_high_score, scene.shields),
        (true, false, 32)
    );
    assert_eq!(scene.high_scores[0], 1000);
    scene.tick(Input::default());
    assert_eq!(
        scene.ticks,
        before + 1,
        "ended game does not update its world"
    );
}

#[test]
fn mission_high_score_exits_automatically_and_survives_restart() {
    use netwars_client::spatial::BattleStatus;
    let mut scene = FlightScene::mission();
    scene.shields = 0;
    scene.score = 1001;
    scene.death_countdown = Some(0);
    scene.tick(Input::default());
    assert_eq!(
        (scene.game_over, scene.new_high_score, scene.shields),
        (true, true, 32)
    );
    assert_eq!(scene.battle_status(), BattleStatus::Defeat);
    assert_eq!(scene.high_scores[0], 1001);
    assert_eq!(scene.high_scores[1], 2000);
    scene.restart();
    assert_eq!(scene.high_scores[0], 1001);
    assert_eq!(
        (scene.game_over, scene.shields, scene.score),
        (false, 32, 0)
    );
    scene.shields = 0;
    scene.score = 1001;
    scene.death_countdown = Some(0);
    scene.tick(Input::default());
    assert!(!scene.game_over, "the new cutoff is a strict comparison");
}

#[test]
fn mission_seed_is_deterministic_for_a_timestamp_and_survives_restart() {
    let mut scene = FlightScene::mission_with_timestamp(0x1234_5678);
    assert_eq!(scene.collision.rng, 0x5678);
    scene.collision.rng = 0xfedc_ba98;
    scene.collision.control_lock = 7;
    scene.restart_at_level(3);
    assert_eq!(scene.collision.rng, 0xfedc_ba98);
    assert_eq!(scene.collision.control_lock, 0);
    assert_eq!(scene.stage, 3);
    scene.restart();
    assert_eq!(scene.collision.rng, 0xfedc_ba98);
}

#[test]
fn mission_high_score_initials_survive_a_new_session() {
    use netwars_client::{
        postgame::{PostGame, PostGameAction},
        scores::{ScoreBoard, ScoreStore},
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("scores.dat");
    let (mut store, loaded) = ScoreStore::open(path.clone()).unwrap();
    assert!(loaded.is_none());
    let mut scene = FlightScene::mission();
    scene.shields = 0;
    scene.score = 1001;
    scene.death_countdown = Some(0);
    scene.tick(Input::default());
    let mut post = PostGame::new(scene.high_score_slot);
    for byte in b"NET" {
        post.key(i16::from(*byte));
    }
    if let PostGameAction::InitialsCommitted { slot, name } = post.key(13) {
        assert!(scene.commit_high_score(slot, name));
    } else {
        panic!("expected initials commit");
    }
    assert_eq!(scene.score, 0);
    store
        .save(&ScoreBoard {
            scores: scene.high_scores,
            names: scene.high_score_names,
        })
        .unwrap();
    let (_, saved) = ScoreStore::open(path).unwrap();
    let saved = saved.unwrap();
    assert_eq!(saved.scores[0], 1001);
    assert_eq!(&saved.names[0], b"NET\0");
}
