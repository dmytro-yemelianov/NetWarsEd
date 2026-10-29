use netwars_spatial::{Axis3, Basis, Flight, Missile, Target, Vec3};

fn xyz(v: Vec3) -> Vec<i64> {
    vec![v.x, v.y, v.z]
}
fn basis_words(b: Basis) -> Vec<i64> {
    [b.forward, b.right, b.up]
        .into_iter()
        .flat_map(|a| [i64::from(a.x), i64::from(a.y), i64::from(a.z)])
        .collect()
}
pub fn missile_words(m: Missile) -> Vec<i64> {
    let mut w = xyz(m.pos);
    w.extend(basis_words(m.basis));
    w.extend(
        [
            m.pitch_rate,
            m.roll_rate,
            m.yaw_rate,
            m.speed,
            m.turn_limit,
            m.speed_limit,
            m.acceleration,
            m.active,
            m.phase,
            m.visual_scale,
        ]
        .map(i64::from),
    );
    w
}
pub fn join(w: &[i64]) -> String {
    w.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn request(m: Missile, t: Target, observer: Vec3) -> String {
    let mut w = missile_words(m);
    w.extend(xyz(t.pos));
    w.extend([t.active, t.phase, t.hp].map(i64::from));
    w.extend(xyz(observer));
    format!("missile {}", join(&w))
}
pub fn response(o: netwars_spatial::MissileOutput) -> String {
    let mut w = missile_words(o.state);
    w.extend([
        i64::from(o.hit),
        i64::from(o.target_hp),
        i64::from(o.target_phase),
    ]);
    join(&w)
}
fn parse_i16(w: &[i64], i: usize) -> Result<i16, String> {
    i16::try_from(w[i]).map_err(|e| e.to_string())
}
fn vec(w: &[i64], i: usize) -> Vec3 {
    Vec3 {
        x: w[i],
        y: w[i + 1],
        z: w[i + 2],
    }
}
fn basis(w: &[i64], i: usize) -> Result<Basis, String> {
    let axis = |i: usize| -> Result<Axis3, String> {
        Ok(Axis3 {
            x: parse_i16(w, i)?,
            y: parse_i16(w, i + 1)?,
            z: parse_i16(w, i + 2)?,
        })
    };
    Ok(Basis {
        forward: axis(i)?,
        right: axis(i + 3)?,
        up: axis(i + 6)?,
    })
}
fn missile(w: &[i64]) -> Result<Missile, String> {
    Ok(Missile {
        pos: vec(w, 0),
        basis: basis(w, 3)?,
        pitch_rate: parse_i16(w, 12)?,
        roll_rate: parse_i16(w, 13)?,
        yaw_rate: parse_i16(w, 14)?,
        speed: parse_i16(w, 15)?,
        turn_limit: parse_i16(w, 16)?,
        speed_limit: parse_i16(w, 17)?,
        acceleration: parse_i16(w, 18)?,
        active: parse_i16(w, 19)?,
        phase: parse_i16(w, 20)?,
        visual_scale: parse_i16(w, 21)?,
        target: None,
    })
}
fn flight(w: &[i64]) -> Result<Flight, String> {
    Ok(Flight {
        pos: vec(w, 0),
        vel: vec(w, 3),
        basis: basis(w, 6)?,
        pitch_rate: parse_i16(w, 15)?,
        yaw_rate: parse_i16(w, 16)?,
        throttle: i32::try_from(w[17]).map_err(|e| e.to_string())?,
        fire_gate: parse_i16(w, 18)?,
    })
}
pub fn flight_words(s: Flight) -> Vec<i64> {
    let mut w = xyz(s.pos);
    w.extend(xyz(s.vel));
    w.extend(basis_words(s.basis));
    w.extend([
        i64::from(s.pitch_rate),
        i64::from(s.yaw_rate),
        i64::from(s.throttle),
        i64::from(s.fire_gate),
    ]);
    w
}
fn collision(w: &[i64]) -> Result<netwars_spatial::CollisionState, String> {
    Ok(netwars_spatial::CollisionState {
        immunity: parse_i16(w, 0)?,
        control_lock: parse_i16(w, 1)?,
        effect_ticks: parse_i16(w, 2)?,
        pitch: parse_i16(w, 3)?,
        roll: parse_i16(w, 4)?,
        yaw: parse_i16(w, 5)?,
        rng: u32::try_from(w[6]).map_err(|e| e.to_string())?,
    })
}
pub fn collision_words(c: netwars_spatial::CollisionState) -> Vec<i64> {
    vec![
        i64::from(c.immunity),
        i64::from(c.control_lock),
        i64::from(c.effect_ticks),
        i64::from(c.pitch),
        i64::from(c.roll),
        i64::from(c.yaw),
        i64::from(c.rng),
    ]
}
pub fn process(line: &str) -> Result<String, String> {
    let mut parts = line.split_whitespace();
    let command = parts.next().ok_or("missing command")?;
    let w: Vec<i64> = parts
        .map(|n| n.parse::<i64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    match command {
        "seed_rng" if w.len() == 1 => Ok(join(&[i64::from(netwars_spatial::seed_rng(w[0]))])),
        "circle_width" if w.len() == 1 => Ok(join(&[i64::from(
            netwars_spatial::circle_width_lookup(w[0]),
        )])),
        "polygon_slope" if w.len() == 4 && w[1] != w[3] => Ok(join(&[i64::from(
            netwars_spatial::polygon_edge_slope(w[0] as i16, w[1] as i16, w[2] as i16, w[3] as i16),
        )])),
        "line_boundary" if w.len() == 5 => Ok(join(&[i64::from(
            netwars_spatial::line_boundary_intersection(
                w[0] as i16,
                w[1] as i16,
                w[2] as i16,
                w[3] as i16,
                w[4] as i16,
            ),
        )])),
        "distant_marker" if w.len() == 2 => Ok(join(&[i64::from(
            netwars_spatial::distant_marker_visible(parse_i16(&w, 0)?, parse_i16(&w, 1)?),
        )])),
        "star_pixels" if w.len() == 3 => Ok(join(&[i64::from(netwars_spatial::star_pixel_mask(
            parse_i16(&w, 0)?,
            parse_i16(&w, 1)?,
            parse_i16(&w, 2)?,
        ))])),
        "menu_cycle" if w.len() == 2 => {
            let stage = parse_i16(&w, 0)?;
            if !(0..=1).contains(&stage) {
                return Err("invalid menu screen".into());
            }
            let (stage, ticks) = netwars_spatial::cycle_title_menu(stage, parse_i16(&w, 1)?);
            Ok(join(&[i64::from(stage), i64::from(ticks)]))
        }
        "level_select" if w.len() == 2 => {
            let result = netwars_spatial::select_level(parse_i16(&w, 0)?, parse_i16(&w, 1)?);
            Ok(join(&[i64::from(result.level), i64::from(result.action)]))
        }
        "initials_edit" if w.len() == 2 => {
            let length = parse_i16(&w, 0)?;
            if !(0..=3).contains(&length) {
                return Err("initials length outside 0..3".into());
            }
            let result = netwars_spatial::edit_initials(length, parse_i16(&w, 1)?);
            Ok(join(&[i64::from(result.length), i64::from(result.action)]))
        }
        "speaker_tick" if w.len() == 2 => {
            let result = netwars_spatial::speaker_tick(parse_i16(&w, 0)?, parse_i16(&w, 1)?);
            Ok(join(&[
                i64::from(result.remaining),
                i64::from(result.enabled),
                i64::from(result.divisor as i16),
            ]))
        }
        "hud_velocity" if w.len() == 19 => {
            let state = flight(&w)?;
            let velocity = netwars_spatial::hud_velocity(state.basis, state.vel);
            Ok(join(&[
                i64::from(velocity.x),
                i64::from(velocity.y),
                i64::from(velocity.z),
            ]))
        }
        "radar_blip" if w.len() == 5 => {
            let axis = Axis3 {
                x: parse_i16(&w, 0)?,
                y: parse_i16(&w, 1)?,
                z: parse_i16(&w, 2)?,
            };
            let result = netwars_spatial::radar_blip(axis, parse_i16(&w, 3)?, parse_i16(&w, 4)?);
            Ok(match result {
                Some(blip) => join(&[
                    1,
                    i64::from(blip.x),
                    i64::from(blip.base_y),
                    i64::from(blip.y),
                ]),
                None => join(&[0, 0, 0, 0]),
            })
        }
        "stage_intro" if w.len() == 19 => Ok(join(&flight_words(
            netwars_spatial::step_stage_intro(&flight(&w)?),
        ))),
        "interstage_model" if w.len() == 19 => {
            let mut value = flight(&w)?;
            value.basis = netwars_spatial::step_interstage_model(value.basis);
            Ok(join(&flight_words(value)))
        }
        "death_resolve" if w.len() == 4 => {
            use netwars_spatial::DeathAction;
            if ![0, 1].contains(&w[3]) {
                return Err("ack must be boolean".into());
            }
            let result = netwars_spatial::resolve_death(
                parse_i16(&w, 0)?,
                i32::try_from(w[1]).map_err(|e| e.to_string())?,
                i32::try_from(w[2]).map_err(|e| e.to_string())?,
                w[3] != 0,
            );
            let action = match result.action {
                DeathAction::Countdown => 0,
                DeathAction::Waiting => 1,
                DeathAction::HighScore => 2,
                DeathAction::Acknowledged => 3,
            };
            Ok(join(&[
                i64::from(result.countdown),
                i64::from(result.shields),
                action,
                i64::from(result.acknowledgement_pending),
            ]))
        }
        "score_insert" if w.len() == 11 => {
            let mut scores = [0i32; 10];
            for (i, slot) in scores.iter_mut().enumerate() {
                *slot = i32::try_from(w[i]).map_err(|e| e.to_string())?;
            }
            let out = netwars_spatial::insert_high_score(
                scores,
                i32::try_from(w[10]).map_err(|e| e.to_string())?,
            );
            let mut result: Vec<i64> = out.scores.into_iter().map(i64::from).collect();
            result.push(i64::from(out.inserted));
            Ok(join(&result))
        }
        "score_add" if w.len() == 2 => {
            let score = i32::try_from(w[0]).map_err(|e| e.to_string())?;
            let delta = i32::try_from(w[1]).map_err(|e| e.to_string())?;
            Ok(join(&[i64::from(netwars_spatial::add_score(score, delta))]))
        }
        "enemy_score" if w.len() == 2 => {
            let score = i32::try_from(w[0]).map_err(|e| e.to_string())?;
            let kind = parse_i16(&w, 1)?;
            if !(1..=4).contains(&kind) {
                return Err("enemy kind outside 1..4".into());
            }
            Ok(join(&[i64::from(netwars_spatial::score_enemy_kill(
                score, kind,
            ))]))
        }
        "finish_stage" if w.len() == 4 => {
            let out = netwars_spatial::finish_stage(
                parse_i16(&w, 0)?,
                parse_i16(&w, 1)?,
                i32::try_from(w[2]).map_err(|e| e.to_string())?,
                parse_i16(&w, 3)?,
            );
            Ok(join(&[
                i64::from(out.score),
                i64::from(out.shields),
                i64::from(out.bonus),
            ]))
        }
        "reset_enemy" if w.len() == 22 => Ok(join(&missile_words(
            netwars_spatial::reset_stage_enemy(&missile(&w)?),
        ))),
        "reset_linked" if w.len() == 26 => {
            Ok(join(&missile_words(netwars_spatial::reset_stage_linked(
                &missile(&w)?,
                vec(&w, 22),
                parse_i16(&w, 25)? != 0,
            ))))
        }
        "mouse_callback_y" if w.len() == 3 => {
            if w[1..].iter().any(|v| ![0, 1].contains(v)) {
                return Err("mouse flag must be boolean".into());
            }
            Ok(join(&[i64::from(netwars_spatial::mouse_callback_y(
                parse_i16(&w, 0)?,
                w[1] != 0,
                w[2] != 0,
            ))]))
        }
        "gun_charge" if w.len() == 1 => Ok(join(&[i64::from(
            netwars_spatial::consume_gun_charge(parse_i16(&w, 0)?),
        )])),
        "powered_gun" if w.len() == 3 => {
            let target = Target {
                hp: parse_i16(&w, 0)?,
                phase: parse_i16(&w, 1)?,
                ..Target::default()
            };
            let out = netwars_spatial::apply_powered_gun_hit(target, parse_i16(&w, 2)?);
            Ok(join(&[i64::from(out.hp), i64::from(out.phase)]))
        }
        "powered_pilot" | "mouse_powered_pilot"
            if w.len() == if command == "powered_pilot" { 34 } else { 36 } =>
        {
            let offset = if command == "powered_pilot" { 27 } else { 29 };
            if w[offset..].iter().any(|v| ![0, 1].contains(v)) {
                return Err("pilot flags must be boolean".into());
            }
            let input = netwars_spatial::Input {
                pitch_up: w[offset] != 0,
                pitch_down: w[offset + 1] != 0,
                yaw_left: w[offset + 2] != 0,
                yaw_right: w[offset + 3] != 0,
                roll_left: false,
                roll_right: false,
                accelerate: w[offset + 4] != 0,
                decelerate: w[offset + 5] != 0,
                fire: w[offset + 6] != 0,
            };
            let out = if command == "powered_pilot" {
                netwars_spatial::step_powered_pilot(
                    &flight(&w)?,
                    collision(&w[19..26])?,
                    input,
                    parse_i16(&w, 26)?,
                )
            } else {
                netwars_spatial::step_mouse_powered_pilot(
                    &flight(&w)?,
                    collision(&w[19..26])?,
                    input,
                    parse_i16(&w, 26)?,
                    parse_i16(&w, 27)?,
                    parse_i16(&w, 28)?,
                )
            };
            let mut words = flight_words(out.output.state);
            words.extend(collision_words(out.output.collision));
            words.extend([i64::from(out.boost), i64::from(out.output.shot.is_some())]);
            words.extend(out.output.shot.map_or_else(
                || vec![0; 6],
                |s| {
                    let mut v = xyz(s.pos);
                    v.extend(xyz(s.vel));
                    v
                },
            ));
            Ok(join(&words))
        }
        "pickup_spawn" if w.len() == 24 => {
            let result = netwars_spatial::spawn_pickup(
                &missile(&w)?,
                parse_i16(&w, 22)?,
                u32::try_from(w[23]).map_err(|e| e.to_string())?,
            );
            let mut words = missile_words(result.state);
            words.extend([
                i64::from(result.cycle),
                i64::from(result.rng),
                i64::from(result.spawned),
            ]);
            Ok(join(&words))
        }
        "pickup" if w.len() == 31 => {
            let resources = netwars_spatial::PickupResources {
                shields: parse_i16(&w, 27)?,
                ammo: parse_i16(&w, 28)?,
                boost: parse_i16(&w, 29)?,
                gun_power: parse_i16(&w, 30)?,
            };
            let out = netwars_spatial::step_pickup(
                &missile(&w)?,
                vec(&w, 22),
                parse_i16(&w, 25)?,
                parse_i16(&w, 26)? != 0,
                resources,
            );
            let mut words = missile_words(out.state);
            words.extend([
                i64::from(out.resources.shields),
                i64::from(out.resources.ammo),
                i64::from(out.resources.boost),
                i64::from(out.resources.gun_power),
                i64::from(out.collected),
            ]);
            Ok(join(&words))
        }
        "explosion_projection" if w.len() == 20 => {
            let observer = Flight {
                pos: vec(&w, 0),
                basis: basis(&w, 3)?,
                ..Flight::default()
            };
            let view = netwars_spatial::explosion_view(&observer, vec(&w, 12), parse_i16(&w, 15)?);
            let direction = Axis3 {
                x: parse_i16(&w, 17)?,
                y: parse_i16(&w, 18)?,
                z: parse_i16(&w, 19)?,
            };
            let index = parse_i16(&w, 16)?;
            let result = view
                .and_then(|v| netwars_spatial::explosion_fragment(&observer, &v, direction, index));
            Ok(match result {
                Some(p) => join(&[
                    1,
                    i64::from(p.color),
                    i64::from(p.x),
                    i64::from(p.y),
                    i64::from(p.depth),
                    i64::from(p.outer),
                ]),
                None => join(&[0; 6]),
            })
        }
        "projectile_projection" if w.len() == 16 => {
            let observer = Flight {
                pos: vec(&w, 0),
                basis: basis(&w, 3)?,
                ..Flight::default()
            };
            let primitive =
                netwars_spatial::projectile_primitive(&observer, vec(&w, 12), parse_i16(&w, 15)?);
            Ok(match primitive {
                Some(p) => join(&[
                    1,
                    i64::from(p.kind),
                    i64::from(p.color),
                    i64::from(p.x),
                    i64::from(p.y),
                    i64::from(p.depth),
                    i64::from(p.outer),
                    i64::from(p.inner),
                ]),
                None => join(&[0; 8]),
            })
        }
        "model_projection" if w.len() == 28 => {
            let observer = Flight {
                pos: vec(&w, 0),
                basis: basis(&w, 3)?,
                ..Flight::default()
            };
            let exponent = parse_i16(&w, 24)?;
            let view =
                netwars_spatial::model_view(&observer, vec(&w, 12), basis(&w, 15)?, exponent);
            let vertex = netwars_spatial::model_vertex(
                &view,
                Axis3 {
                    x: parse_i16(&w, 25)?,
                    y: parse_i16(&w, 26)?,
                    z: parse_i16(&w, 27)?,
                },
                exponent,
            );
            let (valid, x, y, depth, key) = match vertex {
                Some(v) => (1, v.x, v.y, v.depth, v.depth_key),
                None => (0, 0, 0, 0, 0),
            };
            Ok(join(&[
                i64::from(view.mode),
                i64::from(view.scale),
                i64::from(view.center.x),
                i64::from(view.center.y),
                i64::from(view.center.z),
                i64::from(view.center_screen.0),
                i64::from(view.center_screen.1),
                valid,
                i64::from(x),
                i64::from(y),
                i64::from(depth),
                i64::from(key),
            ]))
        }
        "face_winding" if w.len() == 6 => {
            let points = [
                (parse_i16(&w, 0)?, parse_i16(&w, 3)?),
                (parse_i16(&w, 1)?, parse_i16(&w, 4)?),
                (parse_i16(&w, 2)?, parse_i16(&w, 5)?),
            ];
            Ok(i32::from(netwars_spatial::face_visible(points)).to_string())
        }
        "star" if w.len() == 12 => {
            let star = Axis3 {
                x: parse_i16(&w, 9)?,
                y: parse_i16(&w, 10)?,
                z: parse_i16(&w, 11)?,
            };
            let projected = netwars_spatial::project_star(basis(&w, 0)?, star);
            let (x, y) = projected.unwrap_or((0, 0));
            Ok(join(&[
                i64::from(projected.is_some()),
                i64::from(x),
                i64::from(y),
            ]))
        }
        "mission_setup" if w.len() == 2 => {
            let s = netwars_spatial::setup_mission(parse_i16(&w, 0)?, parse_i16(&w, 1)?);
            let mut words = s.spawn.quotas.map(i64::from).to_vec();
            words.extend([
                i64::from(s.remaining),
                i64::from(s.slot_limit),
                i64::from(s.type_one_speed),
                i64::from(s.spawn.cursor),
                i64::from(s.spawn.direction),
            ]);
            Ok(join(&words))
        }
        "spawn_npc" if w.len() == 44 => {
            let spawn = netwars_spatial::SpawnState {
                quotas: [
                    parse_i16(&w, 34)?,
                    parse_i16(&w, 35)?,
                    parse_i16(&w, 36)?,
                    parse_i16(&w, 37)?,
                ],
                cursor: parse_i16(&w, 38)?,
                direction: parse_i16(&w, 39)?,
            };
            let observer = Flight {
                pos: vec(&w, 22),
                basis: basis(&w, 25)?,
                ..Flight::default()
            };
            let out = netwars_spatial::step_spawn(
                spawn,
                &missile(&w)?,
                parse_i16(&w, 42)?,
                &observer,
                parse_i16(&w, 41)? != 0,
                parse_i16(&w, 40)?,
                parse_i16(&w, 43)?,
            );
            let mut words = missile_words(out.enemy);
            words.extend(out.spawn.quotas.map(i64::from));
            words.extend([
                i64::from(out.spawn.cursor),
                i64::from(out.spawn.direction),
                i64::from(out.hp),
                i64::from(out.spawned),
            ]);
            Ok(join(&words))
        }
        "raider" | "raider_live" if w.len() == 49 => {
            let out = netwars_spatial::step_raider_model(
                &missile(&w)?,
                vec(&w, 22),
                Some(missile(&w[25..47])?),
                parse_i16(&w, 47)? != 0,
                parse_i16(&w, 48)? != 0,
                i16::from(command.ends_with("_live")),
            )
            .ok_or("missing object")?;
            let mut words = missile_words(out.state);
            words.extend(missile_words(out.linked.unwrap()));
            words.extend([
                i64::from(out.claimed),
                i64::from(out.removed),
                i64::from(out.missile_requested),
                i64::from(out.shot.is_some()),
            ]);
            if let Some(s) = out.shot {
                words.extend(xyz(s.pos));
                words.extend(basis_words(s.basis));
                words.extend(xyz(s.vel));
            } else {
                words.extend([0; 15]);
            }
            Ok(join(&words))
        }
        "hostile_missile" if w.len() == 26 => {
            let out = netwars_spatial::step_hostile_missile(
                &missile(&w)?,
                vec(&w, 22),
                parse_i16(&w, 25)?,
            );
            let mut words = missile_words(out.state);
            words.extend([i64::from(out.shields), i64::from(out.hit)]);
            Ok(join(&words))
        }
        "hostile_launch" if w.len() == 45 => {
            let out = netwars_spatial::launch_hostile_missile(
                &missile(&w)?,
                &missile(&w[22..44])?,
                parse_i16(&w, 44)? != 0,
            );
            let mut words = vec![i64::from(out.is_some())];
            words.extend(out.map_or_else(|| vec![0; 22], missile_words));
            Ok(join(&words))
        }
        "linked" | "linked_live" if w.len() == 50 => {
            let object = missile(&w)?;
            let owner = missile(&w[25..47])?;
            let result = netwars_spatial::step_linked_object_model(
                &object,
                vec(&w, 22),
                Some(&owner),
                vec(&w, 47),
                i16::from(command.ends_with("_live")),
            )
            .ok_or("missing linked owner")?;
            Ok(join(&missile_words(result)))
        }
        "guard" | "guard_live" if w.len() == 30 => {
            let o = netwars_spatial::step_guard_model(
                &missile(&w)?,
                vec(&w, 22),
                u16::try_from(w[25]).map_err(|e| e.to_string())?,
                parse_i16(&w, 26)? != 0,
                vec(&w, 27),
                i16::from(command.ends_with("_live")),
            );
            let mut words = missile_words(o.state);
            words.push(i64::from(o.shot.is_some()));
            if let Some(s) = o.shot {
                words.extend(xyz(s.pos));
                words.extend(basis_words(s.basis));
                words.extend(xyz(s.vel));
            } else {
                words.extend([0; 15]);
            }
            Ok(join(&words))
        }
        "impact" if w.len() == 29 => {
            let o =
                netwars_spatial::player_impact(&flight(&w)?, collision(&w[19..26])?, vec(&w, 26));
            let mut words = flight_words(o.state);
            words.extend(collision_words(o.collision));
            Ok(join(&words))
        }
        "death_countdown" if w.len() == 1 => {
            let out = netwars_spatial::step_death_countdown(parse_i16(&w, 0)?);
            Ok(join(&[i64::from(out.countdown), i64::from(out.ready)]))
        }
        "pilot" | "dead_pilot" | "mouse_dead_pilot"
            if w.len()
                == if command == "mouse_dead_pilot" {
                    35
                } else {
                    33
                } =>
        {
            let offset = if command == "mouse_dead_pilot" {
                28
            } else {
                26
            };
            if w[offset..].iter().any(|v| ![0, 1].contains(v)) {
                return Err("pilot flags must be boolean".into());
            }
            let input = netwars_spatial::Input {
                pitch_up: w[offset] != 0,
                pitch_down: w[offset + 1] != 0,
                yaw_left: w[offset + 2] != 0,
                yaw_right: w[offset + 3] != 0,
                roll_left: false,
                roll_right: false,
                accelerate: w[offset + 4] != 0,
                decelerate: w[offset + 5] != 0,
                fire: w[offset + 6] != 0,
            };
            let o = if command == "pilot" {
                netwars_spatial::step_pilot(&flight(&w)?, collision(&w[19..26])?, input)
            } else if command == "dead_pilot" {
                netwars_spatial::step_dead_pilot(&flight(&w)?, collision(&w[19..26])?, input)
            } else {
                netwars_spatial::step_mouse_dead_pilot(
                    &flight(&w)?,
                    collision(&w[19..26])?,
                    input,
                    parse_i16(&w, 26)?,
                    parse_i16(&w, 27)?,
                )
            };
            let mut words = flight_words(o.state);
            words.extend(collision_words(o.collision));
            words.push(i64::from(o.shot.is_some()));
            words.extend(o.shot.map_or_else(
                || vec![0; 6],
                |s| {
                    let mut v = xyz(s.pos);
                    v.extend(xyz(s.vel));
                    v
                },
            ));
            Ok(join(&words))
        }
        "ram" | "ram_live" if w.len() == 55 => {
            let player = flight(&w[22..41])?;
            let moved = netwars_spatial::step_fighter_model(
                &missile(&w)?,
                player.pos,
                u16::try_from(w[53]).map_err(|e| e.to_string())?,
                parse_i16(&w, 54)? != 0,
                i16::from(command.ends_with("_live")),
            );
            let o = netwars_spatial::resolve_ram_model(
                moved.state,
                parse_i16(&w, 51)?,
                &player,
                collision(&w[41..48])?,
                parse_i16(&w, 52)?,
                vec(&w, 48),
                i16::from(command.ends_with("_live")),
            );
            let mut words = missile_words(o.enemy);
            words.extend(flight_words(o.state));
            words.extend(collision_words(o.collision));
            words.extend([
                i64::from(o.enemy_hp),
                i64::from(o.shields),
                i64::from(o.hit),
                i64::from(moved.shot.is_some()),
            ]);
            if let Some(s) = moved.shot {
                words.extend(xyz(s.pos));
                words.extend(basis_words(s.basis));
                words.extend(xyz(s.vel));
            } else {
                words.extend([0; 15]);
            }
            Ok(join(&words))
        }
        "fighter" | "fighter_live" if w.len() == 27 => {
            let o = netwars_spatial::step_fighter_model(
                &missile(&w)?,
                vec(&w, 22),
                u16::try_from(w[25]).map_err(|e| e.to_string())?,
                parse_i16(&w, 26)? != 0,
                i16::from(command.ends_with("_live")),
            );
            let mut words = missile_words(o.state);
            words.push(i64::from(o.shot.is_some()));
            if let Some(shot) = o.shot {
                words.extend(xyz(shot.pos));
                words.extend(basis_words(shot.basis));
                words.extend(xyz(shot.vel));
            } else {
                words.extend([0; 15]);
            }
            Ok(join(&words))
        }
        "hostile" if w.len() == 17 => {
            let p = netwars_spatial::HostileShot {
                shot: netwars_spatial::Shot {
                    pos: vec(&w, 0),
                    basis: basis(&w, 3)?,
                    ..Default::default()
                },
                ttl: parse_i16(&w, 12)?,
            };
            let o = netwars_spatial::step_hostile(&p, vec(&w, 13), parse_i16(&w, 16)?);
            let mut words = xyz(o.state.shot.pos);
            words.extend(basis_words(o.state.shot.basis));
            words.extend([
                i64::from(o.state.ttl),
                i64::from(o.shields),
                i64::from(o.hit),
            ]);
            Ok(join(&words))
        }
        "missile" if w.len() == 31 => {
            let t = Target {
                pos: vec(&w, 22),
                active: parse_i16(&w, 25)?,
                phase: parse_i16(&w, 26)?,
                hp: parse_i16(&w, 27)?,
            };
            Ok(response(netwars_spatial::step_missile(
                &missile(&w)?,
                t,
                vec(&w, 28),
            )))
        }
        "launch" if w.len() == 38 => {
            let previous = missile(&w)?;
            let ship = Flight {
                pos: vec(&w, 22),
                basis: basis(&w, 25)?,
                ..Flight::default()
            };
            let o = netwars_spatial::launch_missile(
                &ship,
                &previous,
                parse_i16(&w, 34)?,
                parse_i16(&w, 35)? != 0,
                parse_i16(&w, 36)? != 0,
                if parse_i16(&w, 37)? != 0 {
                    Some(0)
                } else {
                    None
                },
            );
            let mut words = vec![i64::from(o.missile.is_some()), i64::from(o.ammo)];
            words.extend(o.missile.map_or_else(|| vec![0; 22], missile_words));
            Ok(join(&words))
        }
        "contact" if w.len() == 15 => {
            let ship = Flight {
                pos: vec(&w, 0),
                basis: basis(&w, 3)?,
                ..Flight::default()
            };
            let c = netwars_spatial::target_contact(&ship, vec(&w, 12));
            Ok(join(&[
                i64::from(c.right),
                i64::from(c.up),
                i64::from(c.forward),
                i64::from(c.scale),
                i64::from(c.lock),
            ]))
        }
        "bullet" | "bullet_live" if w.len() == 15 => {
            let shot = netwars_spatial::Shot {
                pos: vec(&w, 0),
                basis: basis(&w, 3)?,
                ..Default::default()
            };
            Ok(i64::from(netwars_spatial::bullet_hit_model(
                &shot,
                vec(&w, 12),
                i16::from(command.ends_with("_live")),
            ))
            .to_string())
        }
        _ => Err("invalid missile/contact/launch request length".into()),
    }
}
