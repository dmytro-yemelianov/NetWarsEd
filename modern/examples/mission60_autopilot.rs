//! Exercise an adaptive 60 Hz test pilot through an experimental stage.
#[path = "../tests/support/autopilot60.rs"]
mod autopilot60;
use netwars_modern::mission60::{Mission60, StageStatus60};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let ticks: u64 = args
        .first()
        .cloned()
        .unwrap_or_else(|| "12000".into())
        .parse()
        .unwrap();
    let mut mission = Mission60::new(0);
    let mut fired = 0u64;
    let mut kills = 0u64;
    let mut missiles = 0u64;
    let idle = args.iter().any(|arg| arg == "--idle");
    let levels: u32 = args
        .iter()
        .position(|arg| arg == "--levels")
        .and_then(|index| args.get(index + 1))
        .map_or(1, |value| value.parse().unwrap());
    let mut completed = 0u32;
    let mut total_updates = 0u64;
    for _ in 0..ticks {
        let (flight, missile) = if idle {
            (netwars_spatial::Input::default(), false)
        } else {
            autopilot60::controls(&mission)
        };
        if idle && mission.status() == StageStatus60::PlayerDestroyed {
            mission.acknowledge_death();
        }
        let event = mission.step(flight, missile, None);
        total_updates += 1;
        fired += u64::from(event.player.fired);
        kills += u64::from(event.player.destroyed);
        missiles += u64::from(event.player.missile_launched);
        if !idle && mission.status() == StageStatus60::Cleared {
            completed += 1;
            if completed < levels {
                assert!(mission.continue_stage());
                continue;
            }
        }
        if mission.game_over || (!idle && mission.status() != StageStatus60::Playing) {
            break;
        }
    }
    println!("updates={} stage={} completed={} status={:?} game_over={} shields={} remaining={} linked={} score={} fired={} missiles={} kills={}",
        total_updates, mission.stage, completed, mission.status(), mission.game_over, mission.combat.shields, mission.spawn.mission.remaining,
        mission.combat.linked_remaining, mission.score, fired, missiles, kills);
}
