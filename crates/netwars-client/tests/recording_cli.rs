use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_netwars-match"))
        .args(args)
        .output()
        .unwrap()
}
fn success(args: &[&str]) -> Output {
    let output = cli(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn record_verify_checkpoint_and_resume_work_through_the_real_cli() {
    let dir = tempfile::tempdir().unwrap();
    let replay = dir.path().join("match with spaces.nwr");
    let snapshot = dir.path().join("midfight.nws");
    let resumed = dir.path().join("resumed.nwr");
    let final_snapshot = dir.path().join("final.nws");
    let replay = replay.to_str().unwrap();
    let snapshot = snapshot.to_str().unwrap();
    let resumed = resumed.to_str().unwrap();
    let final_snapshot = final_snapshot.to_str().unwrap();
    let output = success(&["record", replay, "--ticks", "150"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("recorded actions=150"));
    success(&["verify", replay]);
    success(&["snapshot", replay, snapshot, "--at", "73"]);
    let output = success(&["inspect", snapshot]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("tick=73 "));
    success(&[
        "record",
        resumed,
        "--ticks",
        "77",
        "--load",
        snapshot,
        "--snapshot",
        final_snapshot,
    ]);
    success(&["verify", resumed]);
    let a = netwars_recording::read_replay(replay).unwrap();
    let b = netwars_recording::read_replay(resumed).unwrap();
    assert_eq!(a.final_state(), b.final_state());
    assert_eq!(
        netwars_recording::read_snapshot(final_snapshot).unwrap(),
        *a.final_state()
    );
}

#[test]
fn cli_reports_corrupt_files_and_bad_arguments_without_replacing_input() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("corrupt.nwr");
    let path = path.to_str().unwrap();
    success(&["record", path, "--ticks", "1"]);
    let original = std::fs::read(path).unwrap();
    assert!(!cli(&["verify", path, "--snapshot", path]).status.success());
    assert!(!cli(&["snapshot", path, path]).status.success());
    let alias = dir.path().join("./corrupt.nwr");
    assert!(
        !cli(&["verify", path, "--snapshot", alias.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!cli(&["record", path, "--ticks", "-1"]).status.success());
    assert_eq!(std::fs::read(path).unwrap(), original);
    let mut bad = original;
    bad[100] ^= 1;
    std::fs::write(path, bad).unwrap();
    let output = cli(&["verify", path]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("checksum mismatch"));
}
