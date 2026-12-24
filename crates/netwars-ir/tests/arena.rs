use netwars_ir::combat::*;

fn speed_squared(v: Vec2) -> i128 {
    i128::from(v.x).pow(2) + i128::from(v.y).pow(2)
}

#[test]
fn speed_limit_is_radial_for_every_heading_and_extreme_components() {
    for heading in 0..=u16::MAX {
        let angle = f64::from(heading) * std::f64::consts::TAU / 65536.0;
        let x = (angle.cos() * 2_000_000.0) as i32;
        let y = (angle.sin() * 2_000_000.0) as i32;
        let v = Vec2 {
            x: cap_component(x, y, MAX_SPEED),
            y: cap_component(y, x, MAX_SPEED),
        };
        assert!(speed_squared(v) <= i128::from(MAX_SPEED).pow(2));
        assert_eq!(v.x, -cap_component(-x, -y, MAX_SPEED));
        assert_eq!(v.y, -cap_component(-y, -x, MAX_SPEED));
        // Rounding loses at most three raw units from the radius.
        assert!(speed_squared(v) >= i128::from(MAX_SPEED - 3).pow(2));
    }
    for x in [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX] {
        for y in [i32::MIN, -1, 0, 1, i32::MAX] {
            let v = Vec2 {
                x: cap_component(x, y, MAX_SPEED),
                y: cap_component(y, x, MAX_SPEED),
            };
            assert!(speed_squared(v) <= i128::from(MAX_SPEED).pow(2));
            assert_eq!(cap_component(x, y, 0), 0);
        }
    }
}

#[test]
fn acceleration_coasting_and_braking_remain_bounded_and_stop_exactly() {
    for heading in [0, 8192, 16384, 32768, 49152, 65535] {
        let mut s = State::default();
        spawn_ship(&mut s, 0, Vec2::default(), heading).unwrap();
        let mut input = JointInput::default();
        input.ships[0].thrust = MAX_THRUST;
        for _ in 0..3000 {
            step(&mut s, &input).unwrap();
            assert!(speed_squared(s.ships[0].vel) <= i128::from(MAX_SPEED).pow(2));
            assert!((-ARENA_HALF..ARENA_HALF).contains(&s.ships[0].pos.x));
            assert!((-ARENA_HALF..ARENA_HALF).contains(&s.ships[0].pos.y));
        }
        let velocity = s.ships[0].vel;
        input.ships[0].thrust = 0;
        for _ in 0..100 {
            step(&mut s, &input).unwrap();
        }
        assert_eq!(s.ships[0].vel, velocity);
        // Brake has priority over full thrust, independent of ship heading.
        input.ships[0].thrust = MAX_THRUST;
        input.ships[0].brake = true;
        input.ships[0].turn = MAX_TURN;
        for _ in 0..200 {
            step(&mut s, &input).unwrap();
        }
        assert_eq!(s.ships[0].vel, Vec2::default());
    }
    assert_eq!(damp(-1, BRAKE_RETENTION), 0);
    assert_eq!(damp(1, BRAKE_RETENTION), 0);
}

#[test]
fn coordinates_and_projectiles_wrap_at_both_edges() {
    assert_eq!(wrap_coordinate(ARENA_HALF), -ARENA_HALF);
    assert_eq!(wrap_coordinate(-ARENA_HALF - 1), ARENA_HALF - 1);
    for n in [i32::MIN, i32::MAX, 0, ARENA_HALF, -ARENA_HALF] {
        let mut s = State::default();
        spawn_ship(&mut s, 0, Vec2 { x: n, y: n }, 0).unwrap();
        assert_eq!(s.ships[0].pos.x, wrap_coordinate(n));
        assert!((-ARENA_HALF..ARENA_HALF).contains(&wrap_coordinate(n)));
    }
    let mut s = State::default();
    let owner = spawn_ship(
        &mut s,
        0,
        Vec2 {
            x: ARENA_HALF - 65536,
            y: 0,
        },
        0,
    )
    .unwrap();
    s.ships[0].vel.x = 2 * 65536;
    s.projectiles[0] = Projectile {
        alive: true,
        generation: 1,
        ttl: 10,
        owner,
        pos: Vec2 {
            x: -ARENA_HALF + 65536,
            y: 0,
        },
        vel: Vec2 {
            x: -2 * 65536,
            y: 0,
        },
    };
    step(&mut s, &JointInput::default()).unwrap();
    assert_eq!(s.ships[0].pos.x, -ARENA_HALF + 65536);
    assert_eq!(s.projectiles[0].pos.x, ARENA_HALF - 65536);
    assert_eq!(
        relative_axis(-ARENA_HALF + 65536, ARENA_HALF - 65536),
        2 * 65536
    );
}

#[test]
fn seam_contact_has_the_same_inclusive_radius_and_slot_order() {
    for distance in [126, 127] {
        let mut s = State::default();
        let owner = spawn_ship(&mut s, 0, Vec2::default(), 0).unwrap();
        for slot in [1, 2] {
            spawn_ship(
                &mut s,
                slot,
                Vec2 {
                    x: -ARENA_HALF + 63 * 65536,
                    y: 0,
                },
                0,
            )
            .unwrap();
        }
        s.ships[1].hp = 1;
        s.projectiles[0] = Projectile {
            alive: true,
            generation: 1,
            ttl: 10,
            owner,
            pos: Vec2 {
                x: ARENA_HALF - (distance - 63) * 65536,
                y: 0,
            },
            ..Projectile::default()
        };
        let events = step(&mut s, &JointInput::default()).unwrap();
        assert_eq!(s.ships[1].alive, distance > 126);
        assert_eq!(s.ships[2].hp, INITIAL_HP);
        assert_eq!(s.scores[0], i32::from(distance == 126));
        assert_eq!(events.len(), if distance == 126 { 3 } else { 0 });
    }
}
