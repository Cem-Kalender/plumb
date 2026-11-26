//! `plumb ack` through the CLI layer (T082): exit codes, atomic writes, refusal to write
//! through a symbolic link, `--prune` and `--normalize`.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

fn copy_dir(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

const REASON: &str = "Step 1 has no number.";

/// ack-expiry: base locked, then v2 applied (step-1 stale on #limits).
fn stale_corpus() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("ack-expiry/base"), dir.path());
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    copy_dir(&fixture_dir("ack-expiry/v2"), dir.path());
    dir
}

fn ack_step1(dir: &Path, reason: &str) -> common::Output {
    plumb(
        &[
            "--format",
            "json",
            "ack",
            "proc-approval#step-1",
            "--on",
            "rule-payment-terms#limits",
            "--reason",
            reason,
        ],
        dir,
    )
}

#[test]
fn ack_then_stale_passes() {
    let dir = stale_corpus();
    assert_eq!(plumb(&["stale"], dir.path()).code, 1);
    let out = ack_step1(dir.path(), REASON);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["added"].as_array().unwrap().len(), 1);
    assert_eq!(v["result"]["normalized"], false);
    let acks = std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap();
    assert!(acks.starts_with("{\"plumb_acks\":1}\n"));
    assert_eq!(acks.lines().count(), 2);
    // No temporary file is left behind.
    let leftovers: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("plumb.acks") && n != "plumb.acks")
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    assert_eq!(plumb(&["stale"], dir.path()).code, 0);
    // Knowledge files are never modified by ack (FR-029): validate is clean and lock works.
    assert_eq!(plumb(&["validate"], dir.path()).code, 0);
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap(),
        acks
    );
}

#[test]
fn refusals_exit_1_and_write_nothing() {
    let dir = stale_corpus();
    let out = ack_step1(dir.path(), "   ");
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["refused"]["code"], "reason");
    let out = plumb(
        &[
            "ack",
            "proc-approval#step-2",
            "--on",
            "rule-payment-terms#scope",
            "--reason",
            "x",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(!dir.path().join("plumb.acks").exists());
}

#[test]
fn usage_errors_exit_2() {
    let dir = stale_corpus();
    for args in [
        vec!["ack", "proc-approval#step-1"],
        vec![
            "ack",
            "proc-approval#step-1",
            "--on",
            "rule-payment-terms#limits",
        ],
        vec!["ack", "--prune", "--normalize"],
        vec!["ack", "proc-approval#step-1", "--prune"],
        vec!["ack"],
    ] {
        let out = plumb(&args, dir.path());
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
    }
}

#[cfg(unix)]
#[test]
fn refuses_to_write_through_a_symlink() {
    let dir = stale_corpus();
    let elsewhere = dir.path().join("notes.txt");
    std::fs::write(&elsewhere, "{\"plumb_acks\":1}\n").unwrap();
    std::os::unix::fs::symlink("notes.txt", dir.path().join("plumb.acks")).unwrap();
    let out = ack_step1(dir.path(), REASON);
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert_eq!(
        std::fs::read_to_string(&elsewhere).unwrap(),
        "{\"plumb_acks\":1}\n"
    );
    assert!(
        std::fs::symlink_metadata(dir.path().join("plumb.acks"))
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

#[test]
fn prune_and_normalize() {
    let dir = stale_corpus();
    assert_eq!(ack_step1(dir.path(), REASON).code, 0);
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let before = plumb(&["--format", "json", "stale"], dir.path()).stdout;
    let out = plumb(&["--format", "json", "ack", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["pruned"].as_array().unwrap().len(), 0);
    assert_eq!(
        plumb(&["--format", "json", "stale"], dir.path()).stdout,
        before
    );

    // A union-merged file: validate reports it, normalize fixes it.
    let u = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("acks-union-merge/unsorted"), u.path());
    std::fs::remove_file(u.path().join("expected.json")).unwrap();
    let want = std::fs::read_to_string(u.path().join("expected-normalized.acks")).unwrap();
    std::fs::remove_file(u.path().join("expected-normalized.acks")).unwrap();
    assert_eq!(plumb(&["validate"], u.path()).code, 1);
    let out = plumb(&["--format", "json", "ack", "--normalize"], u.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["normalized"], true);
    assert_eq!(
        std::fs::read_to_string(u.path().join("plumb.acks")).unwrap(),
        want
    );
    assert_eq!(plumb(&["validate"], u.path()).code, 0);
}

#[test]
fn malformed_acks_exit_5() {
    let u = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("acks-union-merge/malformed"), u.path());
    std::fs::remove_file(u.path().join("expected.json")).unwrap();
    let out = plumb(&["--format", "json", "validate"], u.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let out = plumb(&["ack", "--normalize"], u.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    let conflict = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("acks-union-merge/conflict"), conflict.path());
    assert_eq!(plumb(&["ack", "--normalize"], conflict.path()).code, 1);
}
