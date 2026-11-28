//! `plumb ack` through the CLI layer (T082): exit codes, atomic writes, refusal to write
//! through a symbolic link, `--prune` and `--normalize`; 002 T077: `--caveat` (FR-039).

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
/// The old → new text `stale` shows under the pair (002 US2): ack-expiry's limits section
/// (heading, anchor, empty line, sentence, empty line), 30 → 45 days on its line 4.
const LIMITS_DIFF: &str = "  rule-payment-terms#limits: old → new text:\n  @@ -2,4 +2,4 @@\n   <!-- plumb:anchor limits -->\n   \n  -Invoices are paid within 30 days.\n  +Invoices are paid within 45 days.\n   \n";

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

const CAVEAT: &str = "The 45-day limit is longer than finance expects; worth a review.";

/// The current fingerprint of `rule-payment-terms#limits`, as `stale` reports it.
fn limits_fp(dir: &Path) -> String {
    let out = plumb(&["--format", "json", "stale"], dir);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let e = &v["result"]["entries"][0];
    assert_eq!(e["dependency"], "rule-payment-terms#limits");
    e["current_fp"].as_str().unwrap().to_string()
}

fn ack_step1_with_caveat(dir: &Path, caveat: &str, json: bool) -> common::Output {
    let mut args = vec![];
    if json {
        args.extend(["--format", "json"]);
    }
    args.extend([
        "ack",
        "proc-approval#step-1",
        "--on",
        "rule-payment-terms#limits",
        "--reason",
        REASON,
        "--caveat",
        caveat,
    ]);
    plumb(&args, dir)
}

/// 002 FR-039: an empty or whitespace-only caveat is refused (exit 1) and nothing is written;
/// `--caveat` without an acknowledgement to add is a usage error.
#[test]
fn empty_caveat_is_refused() {
    let dir = stale_corpus();
    for caveat in ["", "  \t "] {
        let out = ack_step1_with_caveat(dir.path(), caveat, true);
        assert_eq!(out.code, 1, "{caveat:?}: {}", out.stdout);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["result"]["refused"]["code"], "caveat");
        assert_eq!(v["result"]["added"], serde_json::json!([]));
        assert!(!dir.path().join("plumb.acks").exists());
    }
    let out = ack_step1_with_caveat(dir.path(), "", false);
    assert_eq!(
        out.stdout,
        "plumb ack: refused (caveat): a --caveat must not be empty: leave it out, or say what the user should know\n"
    );
    for args in [
        vec!["ack", "--prune", "--caveat", "x"],
        vec!["ack", "--normalize", "--caveat", "x"],
    ] {
        let out = plumb(&args, dir.path());
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
    }
}

/// 002 FR-039: the caveat is stored (version 2 file), shown by ack and stale, changes no status,
/// stays through `lock` and `ack --prune` while the acknowledgement applies, and goes with it.
#[test]
fn caveat_is_stored_and_shown_until_pruned() {
    let dir = stale_corpus();
    let fp = limits_fp(dir.path());
    let out = ack_step1_with_caveat(dir.path(), CAVEAT, false);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let ack_line = format!(
        "proc-approval#step-1 on rule-payment-terms#limits at {fp} — {REASON} — caveat: {CAVEAT}"
    );
    assert_eq!(
        out.stdout,
        format!("acknowledged: {ack_line}\nplumb ack: 1 added, 0 pruned\n")
    );
    let stored = format!(
        "{{\"plumb_acks\":2}}\n{{\"dependent\":\"proc-approval#step-1\",\"dependency\":\"rule-payment-terms#limits\",\"fp\":\"{fp}\",\"reason\":\"{REASON}\",\"caveat\":\"{CAVEAT}\"}}\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap(),
        stored
    );
    // The file is canonical: validate is clean.
    assert_eq!(plumb(&["validate"], dir.path()).code, 0);

    // stale: acknowledged (a caveat changes no status), with the caveat.
    let out = common::assert_deterministic(&["stale"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "acknowledged: proc-approval#step-1 depends on rule-payment-terms#limits (changed since the baseline) — caveat: {CAVEAT}\n\
             {LIMITS_DIFF}\
             plumb stale: 0 unresolved, 0 escalated, 0 updated, 1 acknowledged (baseline: committed lock)\nCovers declared hard references only; soft references never make anything stale.\n"
        )
    );
    let out = common::assert_deterministic(&["--format", "json", "stale"], dir.path());
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["entries"][0]["status"], "acknowledged");
    assert_eq!(v["result"]["entries"][0]["caveat"], CAVEAT);

    // lock keeps it; prune keeps it while it applies.
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let out = plumb(&["ack", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stdout, "plumb ack: 0 added, 0 pruned\n");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap(),
        stored
    );

    // v3 changes #limits again; step 1 is updated, so the lock goes through and the
    // acknowledgement no longer matches it: prune removes it, caveat included.
    copy_dir(&fixture_dir("ack-expiry/v3"), dir.path());
    let p = dir.path().join("procedures/approval.md");
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains("within the payment limit."));
    std::fs::write(
        &p,
        text.replace(
            "within the payment limit.",
            "within the 60-day payment limit.",
        ),
    )
    .unwrap();
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    let out = plumb(&["ack", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!("pruned: {ack_line}\nplumb ack: 0 added, 1 pruned\n")
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap(),
        "{\"plumb_acks\":1}\n"
    );
}
