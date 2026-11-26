//! `plumb stale` and `plumb lock` through the CLI layer (T066): `--baseline`, exit 4 without a
//! baseline, `lock --check`, atomic lock writes and the exit codes of contracts/cli.md.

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

/// A temporary copy of `stale-basic/base`.
fn base() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("stale-basic/base"), dir.path());
    dir
}

fn apply(dir: &Path, change: &str) {
    copy_dir(
        &fixture_dir("stale-basic/changes")
            .join(change)
            .join("files"),
        dir,
    );
}

#[test]
fn no_baseline_exits_4_with_json() {
    let dir = base();
    let out = plumb(&["--format", "json", "stale"], dir.path());
    assert_eq!(out.code, 4, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["command"], "stale");
    assert_eq!(v["result"]["baseline"], serde_json::Value::Null);
    assert_eq!(v["errors"][0]["kind"], "no-baseline");
    let text = plumb(&["stale"], dir.path());
    assert_eq!(text.code, 4);
    assert_eq!(
        text.stdout.matches("no baseline").count(),
        1,
        "{}",
        text.stdout
    );
}

#[test]
fn lock_then_stale_then_check() {
    let dir = base();
    assert!(!dir.path().join("plumb.lock").exists());
    let out = plumb(&["lock"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let lock = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    assert!(lock.starts_with("{\"plumb_lock\":1}\n"));
    // No temporary files are left next to the lock (atomic write, R15).
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("plumb.lock"))
        .collect();
    assert_eq!(names, ["plumb.lock"]);

    assert_eq!(plumb(&["lock", "--check"], dir.path()).code, 0);
    assert_eq!(plumb(&["stale"], dir.path()).code, 0);

    apply(dir.path(), "content-change");
    let out = plumb(&["--format", "json", "stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["baseline"], "committed");
    assert_eq!(v["result"]["counts"]["unresolved"], 2);
    let check = plumb(&["--format", "json", "lock", "--check"], dir.path());
    assert_eq!(check.code, 1, "{}", check.stdout);
    let v: serde_json::Value = serde_json::from_str(&check.stdout).unwrap();
    assert_eq!(v["result"]["check"], "mismatch");
    assert_eq!(v["result"]["written"], false);

    // Refused: the lock is unchanged on disk.
    let out = plumb(&["lock"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains("proc-approval#step-1"),
        "{}",
        out.stdout
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap(),
        lock
    );
}

#[test]
fn explicit_baseline() {
    let dir = base();
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let target = dir.path().join("target-branch.lock");
    std::fs::copy(dir.path().join("plumb.lock"), &target).unwrap();
    // The change plus updates to both dependents; the new lock is written.
    apply(dir.path(), "dependent-updated");
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    // Against the committed (updated) lock nothing is stale; against the target branch's lock
    // the dependents are reported as updated, which does not fail.
    assert_eq!(plumb(&["stale"], dir.path()).code, 0);
    let out = plumb(
        &[
            "--format",
            "json",
            "stale",
            "--baseline",
            "target-branch.lock",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["baseline"], "explicit");
    assert_eq!(v["result"]["counts"]["updated"], 2);
    // A baseline path relative to the working directory, from a subdirectory.
    let out = plumb(
        &["stale", "--baseline", "../target-branch.lock"],
        &dir.path().join("rules"),
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

#[test]
fn unreadable_or_malformed_baseline_exits_5() {
    let dir = base();
    let out = plumb(
        &["--format", "json", "stale", "--baseline", "missing.lock"],
        dir.path(),
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "lock");
    std::fs::write(dir.path().join("bad.lock"), "not a lock\n").unwrap();
    assert_eq!(
        plumb(&["stale", "--baseline", "bad.lock"], dir.path()).code,
        5
    );
}

#[test]
fn lock_over_malformed_lock_refuses_with_5() {
    let dir = base();
    for text in ["", "{\"node\":\"x\"}\n", "<<<<<<< HEAD\n"] {
        std::fs::write(dir.path().join("plumb.lock"), text).unwrap();
        let out = plumb(&["lock"], dir.path());
        assert_eq!(out.code, 5, "{text:?}: {}", out.stdout);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap(),
            text
        );
        assert!(out.stdout.contains("delete plumb.lock"), "{}", out.stdout);
    }
    // Deleting it starts over: the first lock of a clean corpus is written.
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
}

#[test]
fn lock_check_without_lock_is_a_mismatch() {
    let dir = base();
    let out = plumb(&["lock", "--check"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(!dir.path().join("plumb.lock").exists());
}

/// Review follow-up (e): `impact --changed` on an unchanged file says so in text mode.
#[test]
fn impact_changed_on_an_unchanged_file() {
    let dir = base();
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let out = plumb(
        &["impact", "--changed", "rules/payment-terms.md"],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("has no content change since the baseline (committed lock)"),
        "{}",
        out.stdout
    );
}
