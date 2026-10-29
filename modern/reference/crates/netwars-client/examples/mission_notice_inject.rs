//! Controlled pickup and ram cases for the DOS notice oracle.
use netwars_client::spatial::{FlightScene, PilotInput};
use netwars_spatial::{fighter_at, Basis, Enemy, Input, Target, Vec3};

fn main() {
    let kind = std::env::args().nth(1).unwrap().parse::<i16>().unwrap();
    let mut scene = FlightScene::mission();
    if kind <= 4 || kind == 6 {
        scene.pickup = Enemy {
            active: if kind == 6 { 3 } else { kind },
            ..Enemy::default()
        };
    }
    if kind >= 5 {
        let mut enemy = fighter_at(Vec3::default(), Basis::default());
        enemy.speed = 0;
        scene.enemies[0] = enemy;
        scene.targets[0] = Target {
            active: 2,
            hp: 2,
            ..Target::default()
        };
        scene.mission.as_mut().unwrap().spawn.quotas[0] = 7;
    }
    for tick in 0..56 {
        scene.tick_with_controls(PilotInput {
            flight: Input::default(),
            missile: kind == 6 && tick == 0,
        });
        let notice = scene.trace_mission_notice();
        let mut out = vec![usize::from(notice.is_some()).to_string()];
        if let Some(text) = notice {
            out.extend([
                "0".to_owned(),
                "-80".to_owned(),
                "10".to_owned(),
                "1".to_owned(),
                text.len().to_string(),
            ]);
            out.extend(text.bytes().map(|b| b.to_string()));
        }
        println!("{}", out.join(" "));
    }
}
