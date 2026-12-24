//! Headless recording, replay verification and checkpoint tools for modern-ir.
use netwars_client::session::distinct_paths;
use netwars_client::{
    bot::BotController,
    engine::{GameEngine, TICK_DURATION_SECS},
};
use netwars_recording::{
    digest_hex, profile_digest_for, read_checkpoint, read_replay,
    replay::{Action, Player, MAX_RECORDS},
    save_checkpoint, save_replay, state_digest, Checkpoint,
};
use std::{error::Error, path::PathBuf};

const USAGE: &str = "usage:\n  netwars-match record <match.nwr> [--ticks N] [--load state.nws] [--snapshot state.nws]\n  netwars-match verify <match.nwr> [--snapshot final.nws]\n  netwars-match snapshot <match.nwr> <state.nws> [--at RECORD]\n  netwars-match inspect <state.nws>";

fn argument(message: &str) -> Box<dyn Error> {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        format!("{message}\n{USAGE}"),
    )
    .into()
}
fn next(args: &mut impl Iterator<Item = String>, label: &str) -> Result<String, Box<dyn Error>> {
    args.next().ok_or_else(|| argument(label))
}
fn summary(state: &netwars_ir::combat::State, ruleset: netwars_ir::combat::Ruleset) {
    println!(
        "tick={} alive_ships={} live_projectiles={} scores={:?}",
        state.tick,
        state.ships.iter().filter(|s| s.alive).count(),
        state.projectiles.iter().filter(|p| p.alive).count(),
        state.scores
    );
    println!("state_sha256={}", digest_hex(&state_digest(state)));
    println!(
        "profile_sha256={}",
        digest_hex(&profile_digest_for(ruleset))
    );
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let command = next(&mut args, "missing command")?;
    if matches!(command.as_str(), "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    match command.as_str() {
        "record" => {
            let output = PathBuf::from(next(&mut args, "missing replay path")?);
            let mut ticks = 10_000;
            let mut load = None;
            let mut snapshot = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--ticks" => {
                        ticks = next(&mut args, "missing tick count")?
                            .parse::<usize>()
                            .map_err(|_| argument("invalid tick count"))?;
                        if ticks > MAX_RECORDS {
                            return Err(argument("tick count exceeds recording limit"));
                        }
                    }
                    "--load" => {
                        load = Some(PathBuf::from(next(
                            &mut args,
                            "missing input snapshot path",
                        )?))
                    }
                    "--snapshot" => {
                        snapshot = Some(PathBuf::from(next(
                            &mut args,
                            "missing output snapshot path",
                        )?))
                    }
                    _ => return Err(argument("unknown record option")),
                }
            }
            if let Some(path) = &snapshot {
                distinct_paths(path, &output)?;
            }
            if let Some(path) = &load {
                distinct_paths(path, &output)?;
            }
            let mut engine = GameEngine::new(0, &[1, 2, 3]);
            if let Some(path) = load {
                engine.restore_checkpoint(read_checkpoint(path)?)?;
            }
            engine.start_recording()?;
            let player = BotController::new(0);
            for _ in 0..ticks {
                if engine.round_finished() {
                    break;
                }
                engine.update(
                    TICK_DURATION_SECS,
                    player.update_for(engine.ruleset(), &engine.state),
                )?;
            }
            let replay = engine.stop_recording().expect("recording was started");
            save_replay(&output, &replay)?;
            if let Some(path) = snapshot {
                save_checkpoint(path, &engine.checkpoint())?;
            }
            println!(
                "recorded actions={} steps={} file={}",
                replay.records().len(),
                replay
                    .records()
                    .iter()
                    .filter(|r| matches!(r.action, Action::Step(_)))
                    .count(),
                output.display()
            );
            summary(replay.final_state(), replay.ruleset());
        }
        "verify" => {
            let file = PathBuf::from(next(&mut args, "missing replay path")?);
            let snapshot = match args.next().as_deref() {
                None => None,
                Some("--snapshot") => Some(PathBuf::from(next(
                    &mut args,
                    "missing output snapshot path",
                )?)),
                _ => return Err(argument("unknown verify option")),
            };
            if args.next().is_some() {
                return Err(argument("trailing verify arguments"));
            }
            if let Some(path) = &snapshot {
                distinct_paths(path, &file)?;
            }
            let replay = read_replay(&file)?;
            let final_state = replay.verify()?;
            if let Some(path) = snapshot {
                save_checkpoint(
                    path,
                    &Checkpoint {
                        ruleset: replay.ruleset(),
                        state: final_state,
                    },
                )?;
            }
            println!(
                "verified actions={} file={}",
                replay.records().len(),
                file.display()
            );
            println!(
                "steps={} resets={} rejections={}",
                replay
                    .records()
                    .iter()
                    .filter(|r| matches!(r.outcome, netwars_recording::replay::Outcome::Step(_)))
                    .count(),
                replay
                    .records()
                    .iter()
                    .filter(|r| matches!(r.action, Action::Reset(_)))
                    .count(),
                replay
                    .records()
                    .iter()
                    .filter(|r| matches!(
                        r.outcome,
                        netwars_recording::replay::Outcome::Rejected(_)
                    ))
                    .count()
            );
            summary(&final_state, replay.ruleset());
        }
        "snapshot" => {
            let input = PathBuf::from(next(&mut args, "missing replay path")?);
            let output = PathBuf::from(next(&mut args, "missing snapshot path")?);
            distinct_paths(&input, &output)?;
            let at = match args.next().as_deref() {
                None => None,
                Some("--at") => Some(
                    next(&mut args, "missing record index")?
                        .parse::<usize>()
                        .map_err(|_| argument("invalid record index"))?,
                ),
                _ => return Err(argument("unknown snapshot option")),
            };
            if args.next().is_some() {
                return Err(argument("trailing snapshot arguments"));
            }
            let replay = read_replay(input)?;
            replay.verify()?;
            let mut player = Player::new(&replay);
            player.seek(at.unwrap_or(replay.records().len()))?;
            save_checkpoint(
                &output,
                &Checkpoint {
                    ruleset: replay.ruleset(),
                    state: *player.state(),
                },
            )?;
            println!(
                "checkpoint record={} file={}",
                player.cursor(),
                output.display()
            );
            summary(player.state(), replay.ruleset());
        }
        "inspect" => {
            let file = next(&mut args, "missing snapshot path")?;
            if args.next().is_some() {
                return Err(argument("trailing inspect arguments"));
            }
            let checkpoint = read_checkpoint(file)?;
            summary(&checkpoint.state, checkpoint.ruleset);
        }
        _ => return Err(argument("unknown command")),
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
