//! Adaptive test pilot based on the independent reference mission controller.
use netwars_modern::mission60::Mission60;
use netwars_spatial::{fighter_contact_model, Axis3, Input};

fn dot(axis: Axis3, vector: [f64; 3]) -> f64 {
    (f64::from(axis.x) * vector[0] + f64::from(axis.y) * vector[1] + f64::from(axis.z) * vector[2])
        / 16384.0
}

fn turn(error: f64, rate: i16) -> (bool, bool) {
    let desired = (error * 70.0).clamp(-24.0, 24.0);
    (
        desired < f64::from(rate) - 1.0,
        desired > f64::from(rate) + 1.0,
    )
}

pub fn controls(mission: &Mission60) -> (Input, bool) {
    let mut input = Input::default();
    let ship = &mission.combat.player.flight.state;
    let target = (0..8)
        .filter_map(|i| {
            let enemy = mission.combat.actor_state(i)?;
            if enemy.active <= 0 || enemy.phase == -1 || mission.combat.player.targets[i].hp <= 0 {
                return None;
            }
            let d = [
                enemy.pos.x.wrapping_sub(ship.pos.x) as f64 / 65536.0,
                enemy.pos.y.wrapping_sub(ship.pos.y) as f64 / 65536.0,
                enemy.pos.z.wrapping_sub(ship.pos.z) as f64 / 65536.0,
            ];
            let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            Some((i, enemy, d, distance))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3));
    let Some((index, enemy, mut d, distance)) = target else {
        return (input, false);
    };
    let time = (distance / 1024.0).clamp(0.0, 20.0);
    for (component, axis) in d.iter_mut().zip([
        enemy.basis.forward.x,
        enemy.basis.forward.y,
        enemy.basis.forward.z,
    ]) {
        *component += f64::from(axis) * f64::from(enemy.speed) * time / 65536.0;
    }
    let right = dot(ship.basis.right, d);
    let up = dot(ship.basis.up, d);
    let forward = dot(ship.basis.forward, d);
    let yaw = right.atan2(forward);
    let pitch = up.atan2((forward * forward + right * right).sqrt());
    (input.yaw_left, input.yaw_right) = turn(yaw, ship.yaw_rate);
    (input.pitch_up, input.pitch_down) = turn(pitch, ship.pitch_rate);
    input.fire = forward > 0.0 && yaw.abs() < 0.12 && pitch.abs() < 0.12;
    let missile = !mission.combat.player.tracks_target(index)
        && mission.combat.player.missile_ammo > 0
        && fighter_contact_model(ship, &enemy, 1).lock;
    (input, missile)
}
