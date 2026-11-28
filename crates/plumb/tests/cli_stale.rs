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
    ); // 003 FR-026: every stale result says what it covers, even without a baseline.
    assert_eq!(
        text.stdout.lines().last(),
        Some("Covers declared hard references only; soft references never make anything stale.")
    );
    assert_eq!(v["result"]["covers"], "declared-hard");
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

/// The invoicing corpus with eval S1's change (002 US3): rule-payment-terms#standard-term
/// 30 → 45 days.
fn s1() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    copy_dir(
        &fixture_dir("passed-on-s1/changes/standard-term-45/files"),
        dir.path(),
    );
    dir
}

/// Fingerprints of the committed lock ("base") and of a fresh lock of the current files
/// ("now"), so the hand-written goldens name fingerprints instead of spelling them.
fn s1_fps(dir: &Path) -> Vec<(String, String)> {
    let read = |p: &Path| plumb_core::lockfile::read_lock(&std::fs::read_to_string(p).unwrap()).0;
    let base = read(&dir.join("plumb.lock"));
    let fresh = tempfile::tempdir().unwrap();
    copy_dir(dir, fresh.path());
    std::fs::remove_file(fresh.path().join("plumb.lock")).unwrap();
    assert_eq!(plumb(&["lock"], fresh.path()).code, 0);
    let now = read(&fresh.path().join("plumb.lock"));
    let mut out = Vec::new();
    for a in [
        "rule-payment-terms#standard-term",
        "rule-reminders#first-reminder",
    ] {
        let addr = plumb_core::model::Address::parse(a).unwrap();
        out.push((base.nodes[&addr].fp.clone(), format!("<fp {a} base>")));
        out.push((now.nodes[&addr].fp.clone(), format!("<fp {a} now>")));
    }
    out
}

/// Replace every fingerprint string in `v` by its placeholder. An unchanged address has the
/// same fingerprint in base and now: `baseline_fp` takes the "base" name, other fields "now".
fn name_fps(v: &mut serde_json::Value, fps: &[(String, String)], field: &str) {
    match v {
        serde_json::Value::String(s) => {
            let suffix = if field == "baseline_fp" {
                "base>"
            } else {
                "now>"
            };
            let names: Vec<&String> = fps.iter().filter(|(f, _)| f == s).map(|(_, n)| n).collect();
            let pick = names.iter().find(|n| n.ends_with(suffix)).or(names.first());
            if let Some(n) = pick {
                *s = (*n).clone();
            }
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(|x| name_fps(x, fps, field)),
        serde_json::Value::Object(o) => o.iter_mut().for_each(|(k, x)| name_fps(x, fps, k)),
        _ => {}
    }
}

/// 002 US3 scenario 1 (eval S1) through the CLI, with hand-written goldens
/// (`tests/fixtures/passed-on-s1/expected-stale.{json,txt}`): acknowledging
/// rule-reminders#first-reminder passes review on to proc-dunning#step-1.
#[test]
fn passed_on_s1_goldens() {
    let dir = s1();
    let out = plumb(
        &[
            "ack",
            "rule-reminders#first-reminder",
            "--on",
            "rule-payment-terms#standard-term",
            "--reason",
            "States no day count of its own.",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let fps = s1_fps(dir.path());

    let out = plumb(&["--format", "json", "stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let mut got: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    name_fps(&mut got, &fps, "");
    let want: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("passed-on-s1/expected-stale.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(got, want, "{}", serde_json::to_string_pretty(&got).unwrap());
    let text = plumb(&["stale"], dir.path());
    assert_eq!(text.code, 1);
    assert_eq!(
        text.stdout,
        std::fs::read_to_string(fixture_dir("passed-on-s1/expected-stale.txt")).unwrap()
    );

    // lock is refused by the passed-on pair as by any unresolved pair (FR-021).
    let out = plumb(&["lock"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.lines().any(|l| l
            == "refused by unresolved: proc-dunning#step-1 depends on rule-reminders#first-reminder (reviewed because its dependency rule-payment-terms#standard-term changed)"),
        "{}",
        out.stdout
    );

    // Acknowledge the passed-on pair: the entry records origin and origin_fp (FR-022).
    let out = plumb(
        &[
            "--format",
            "json",
            "ack",
            "proc-dunning#step-1",
            "--on",
            "rule-reminders#first-reminder",
            "--reason",
            "Step 1 counts from the invoice date; checked against 45 + 7 days.",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let mut got: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    name_fps(&mut got, &fps, "");
    assert_eq!(
        got["result"]["added"],
        serde_json::json!([{
            "dependent": "proc-dunning#step-1",
            "dependency": "rule-reminders#first-reminder",
            "fp": "<fp rule-reminders#first-reminder now>",
            "origin": "rule-payment-terms#standard-term",
            "origin_fp": "<fp rule-payment-terms#standard-term now>",
            "reason": "Step 1 counts from the invoice date; checked against 45 + 7 days."
        }])
    );
    let acks = std::fs::read_to_string(dir.path().join("plumb.acks")).unwrap();
    assert!(acks.starts_with("{\"plumb_acks\":2}\n"), "{acks}");
    let out = plumb(&["--format", "json", "stale"], dir.path());
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["entries"][1]["status"], "acknowledged");
    assert_eq!(v["result"]["counts"]["acknowledged"], 2);
}

/// `ack --origin` through the CLI: an unknown origin is refused (exit 1); `--origin` with
/// `--prune` or `--normalize` is a usage error (exit 2).
#[test]
fn ack_origin_option() {
    let dir = s1();
    assert_eq!(
        plumb(
            &[
                "ack",
                "rule-reminders#first-reminder",
                "--on",
                "rule-payment-terms#standard-term",
                "--reason",
                "r",
            ],
            dir.path()
        )
        .code,
        0
    );
    let out = plumb(
        &[
            "ack",
            "proc-dunning#step-1",
            "--on",
            "rule-reminders#first-reminder",
            "--origin",
            "rule-late-interest#rate",
            "--reason",
            "r",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "plumb ack: refused (not-stale): `proc-dunning#step-1` has no passed-on review on `rule-reminders#first-reminder` from `rule-late-interest#rate`; its origins are `rule-payment-terms#standard-term`\n"
    );
    let out = plumb(
        &[
            "ack",
            "proc-dunning#step-1",
            "--on",
            "rule-reminders#first-reminder",
            "--origin",
            "rule-payment-terms#standard-term",
            "--reason",
            "r",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .starts_with("acknowledged: proc-dunning#step-1 on rule-reminders#first-reminder at ")
            && out
                .stdout
                .contains(" (passed on from rule-payment-terms#standard-term at "),
        "{}",
        out.stdout
    );
    for flag in ["--prune", "--normalize"] {
        let out = plumb(&["ack", flag, "--origin", "x"], dir.path());
        assert_eq!(out.code, 2, "{flag}: {}{}", out.stdout, out.stderr);
    }
}

// ---- 002 US2: old → new text (T036) ----

/// A temporary copy of `<fixture>/<sub>` with `changes/<change>/files` laid over it.
fn snapshot_corpus(fixture: &str, sub: &str, change: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(fixture).join(sub), dir.path());
    if let Some(c) = change {
        copy_dir(
            &fixture_dir(fixture).join("changes").join(c).join("files"),
            dir.path(),
        );
    }
    dir
}

const OLD_RATE: &str = "## Rate\n<!-- plumb:anchor rate -->\n\nOverdue amounts bear interest at 8% per year.\nInterest is calculated daily.\n\n";
const NEW_RATE: &str = "## Rate\n<!-- plumb:anchor rate -->\n\nOverdue amounts bear interest at 10% per year.\nInterest is calculated daily.\n\n";

/// The diff lines of the rate change, as `stale` prints them (two-space indent).
const RATE_DIFF: &str = "  rule-late-interest#rate: old → new text:
  @@ -2,5 +2,5 @@
   <!-- plumb:anchor rate -->
   
  -Overdue amounts bear interest at 8% per year.
  +Overdue amounts bear interest at 10% per year.
   Interest is calculated daily.
   
";

/// Story 2 scenario 1: the entry shows the rate's old text (8%) and new text (10%).
#[test]
fn stale_text_shows_the_diff() {
    let dir = snapshot_corpus("snapshot-basic", "base", Some("rate-10"));
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "unresolved: proc-dunning#step-2 depends on rule-late-interest#rate (changed since the baseline)\n{RATE_DIFF}plumb stale: 1 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: committed lock)\nCovers declared hard references only; soft references never make anything stale.\n"
        )
    );
}

/// The JSON carries both texts in full (FR-016), written by hand from the fixture files and
/// its lock (`baseline_fp`) and the lock of the changed file (`current_fp`).
#[test]
fn stale_json_carries_both_texts() {
    let dir = snapshot_corpus("snapshot-basic", "base", Some("rate-10"));
    let out = plumb(&["--format", "json", "stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "plumb_format": 1,
            "command": "stale",
            "complete": true,
            "result": {
                "baseline": "committed",
                "entries": [{
                    "dependent": "proc-dunning#step-2",
                    "dependency": "rule-late-interest#rate",
                    "baseline_fp": "999c83c85581c7833157c72429cfea21",
                    "current_fp": "25dec6c645d812751d86d4329cd188df",
                    "status": "unresolved",
                    "passed_on": null,
                    "question": null,
                    "caveat": null,
                    "change": {
                        "address": "rule-late-interest#rate",
                        "old": {"text": OLD_RATE},
                        "new": {"text": NEW_RATE}
                    },
                    "requirements": []
                }],
                "counts": {"unresolved": 1, "updated": 0, "acknowledged": 0, "escalated": 0},
                "snapshot": "committed",
                "covers": "declared-hard"
            },
            "errors": []
        })
    );
    // Key order of the change object (contracts/output-json.md).
    let i = |k: &str| out.stdout.find(&format!("\"{k}\": {{")).unwrap();
    assert!(i("change") < i("old") && i("old") < i("new"));
}

/// Story 2 scenario 5: a corpus locked by plumb 001 (no snapshot): same result and exit, the
/// old text is unavailable with the fix.
#[test]
fn stale_without_snapshot_keeps_the_result() {
    let dir = snapshot_corpus("snapshot-missing", "base", Some("rate-10"));
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "unresolved: proc-dunning#step-2 depends on rule-late-interest#rate (changed since the baseline)
  old text of rule-late-interest#rate unavailable (no-snapshot) — fix: no plumb.snapshot exists; run `plumb lock` once the current changes are resolved (it writes plumb.snapshot with plumb.lock); the new text is in `plumb stale --format json`
plumb stale: 1 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: committed lock)
Covers declared hard references only; soft references never make anything stale.
"
    );
    let v: serde_json::Value =
        serde_json::from_str(&plumb(&["--format", "json", "stale"], dir.path()).stdout).unwrap();
    assert_eq!(v["result"]["snapshot"], "none");
    assert_eq!(v["errors"], serde_json::json!([]));
    assert_eq!(v["result"]["entries"][0]["change"]["new"]["text"], NEW_RATE);
}

/// A snapshot from another lock never shows its text (it says 7%).
#[test]
fn stale_with_mismatched_snapshot() {
    let dir = snapshot_corpus("snapshot-mismatch", "base", Some("rate-10"));
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(!out.stdout.contains("7%"), "{}", out.stdout);
    assert!(
        out.stdout.contains(
            "  old text of rule-late-interest#rate unavailable (fingerprint-mismatch) — fix: the snapshot entry does not belong to the baseline lock"
        ),
        "{}",
        out.stdout
    );
}

/// A malformed snapshot is an input error for `stale` (exit 5); `lock` rewrites it.
#[test]
fn stale_with_malformed_snapshot_exits_5_and_lock_rewrites_it() {
    let dir = snapshot_corpus("snapshot-malformed", "base", None);
    std::fs::copy(
        fixture_dir("snapshot-malformed/snapshots/no-prefix.snapshot"),
        dir.path().join("plumb.snapshot"),
    )
    .unwrap();
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "error (input): plumb.snapshot:6: a line must start with `@ ` or `| ` (an empty text line is `|`); old texts are unavailable until plumb lock rewrites the snapshot
plumb stale: 0 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: committed lock) (incomplete: some input could not be processed)
Covers declared hard references only; soft references never make anything stale.
"
    );
    let out = plumb(&["lock"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.snapshot")).unwrap(),
        std::fs::read_to_string(fixture_dir("snapshot-basic/base/plumb.snapshot")).unwrap()
    );
    assert_eq!(plumb(&["stale"], dir.path()).code, 0);
}

/// Story 2 scenario 3: a deleted dependency shows its old text, all removed.
#[test]
fn stale_deleted_dependency_shows_the_old_text() {
    let dir = snapshot_corpus("snapshot-deleted-dependency", "base", Some("delete-rate"));
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "unresolved: proc-dunning#step-2 depends on rule-late-interest#rate (deleted since the baseline)
  rule-late-interest#rate: deleted; its old text:
  @@ -1,6 +0,0 @@
  -## Rate
  -<!-- plumb:anchor rate -->
  -
  -Overdue amounts bear interest at 8% per year.
  -Interest is calculated daily.
  -
plumb stale: 1 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: committed lock)
Covers declared hard references only; soft references never make anything stale.
"
    );
    let v: serde_json::Value =
        serde_json::from_str(&plumb(&["--format", "json", "stale"], dir.path()).stdout).unwrap();
    assert_eq!(
        v["result"]["entries"][0]["change"],
        serde_json::json!({
            "address": "rule-late-interest#rate",
            "old": {"text": OLD_RATE},
            "new": {"deleted": true}
        })
    );
}

/// Story 2 scenario 6 (FR-017): CI runs stale against the target branch's lock; the old text
/// comes from the snapshot next to it, or from `--baseline-snapshot`.
#[test]
fn baseline_snapshot_next_to_the_lock_or_explicit() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("snapshot-baseline"), dir.path());
    let pr = dir.path().join("pr");
    assert_eq!(plumb(&["stale"], &pr).code, 0, "the PR's own lock hides it");
    let want = format!(
        "unresolved: proc-dunning#step-2 depends on rule-late-interest#rate (changed since the baseline)\n{RATE_DIFF}plumb stale: 1 unresolved, 0 escalated, 0 updated, 0 acknowledged (baseline: explicit lock)\nCovers declared hard references only; soft references never make anything stale.\n"
    );
    let out = plumb(&["stale", "--baseline", "../baseline/plumb.lock"], &pr);
    assert_eq!((out.code, out.stdout.as_str()), (1, want.as_str()));
    let out = plumb(
        &[
            "stale",
            "--baseline",
            "../locks/target.lock",
            "--baseline-snapshot",
            "../snapshots/target.snapshot",
        ],
        &pr,
    );
    assert_eq!((out.code, out.stdout.as_str()), (1, want.as_str()));
    let v: serde_json::Value = serde_json::from_str(
        &plumb(
            &[
                "--format",
                "json",
                "stale",
                "--baseline",
                "../baseline/plumb.lock",
            ],
            &pr,
        )
        .stdout,
    )
    .unwrap();
    assert_eq!(v["result"]["snapshot"], "explicit");
    // No snapshot next to the lock: the committed one (the PR's, 10%) does not match the
    // baseline, so the old text is unavailable; the result is unchanged.
    let out = plumb(&["stale", "--baseline", "../locks/target.lock"], &pr);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("unavailable (fingerprint-mismatch) — fix: the snapshot entry does not belong to the baseline lock (its fingerprint differs); supply the plumb.snapshot written together with the baseline lock (in CI: the target branch's)"),
        "{}",
        out.stdout
    );
    // An explicit snapshot that does not exist is an input error; without --baseline the
    // option is a usage error.
    let out = plumb(
        &[
            "stale",
            "--baseline",
            "../locks/target.lock",
            "--baseline-snapshot",
            "../missing.snapshot",
        ],
        &pr,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("error (input): ../missing.snapshot: baseline snapshot not found"),
        "{}",
        out.stdout
    );
    // Q1: the error carries the working directory and the resolved path.
    let out = plumb(
        &[
            "--format",
            "json",
            "stale",
            "--baseline",
            "../locks/target.lock",
            "--baseline-snapshot",
            "../missing.snapshot",
        ],
        &pr,
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let e = &v["errors"][0];
    assert_eq!(e["path"], "../missing.snapshot");
    assert_eq!(e["cwd"], pr.display().to_string());
    assert_eq!(
        e["resolved"],
        dir.path().join("missing.snapshot").display().to_string()
    );
    assert!(
        e["message"].as_str().unwrap().starts_with(
            "baseline snapshot not found; pass --baseline-snapshot an existing snapshot file"
        ),
        "{e}"
    );
    let out = plumb(&["stale", "--baseline-snapshot", "x.snapshot"], &pr);
    assert_eq!(out.code, 2, "{}{}", out.stdout, out.stderr);
}

/// FR-014/FR-015: lock writes the snapshot next to the lock (atomically: no temporary files),
/// byte-identically on a second run; `lock --check` fails on a hand-edited snapshot.
#[test]
fn lock_writes_and_checks_the_snapshot() {
    let dir = snapshot_corpus("snapshot-missing", "base", None);
    assert!(!dir.path().join("plumb.snapshot").exists());
    let out = plumb(&["lock", "--check"], dir.path());
    assert_eq!(out.code, 1, "a missing snapshot is a mismatch");
    assert_eq!(
        out.stdout,
        "plumb lock --check: mismatch (plumb.lock: match, plumb.snapshot: mismatch); run plumb lock\n"
    );
    let v: serde_json::Value =
        serde_json::from_str(&plumb(&["--format", "json", "lock"], dir.path()).stdout).unwrap();
    assert_eq!(v["result"]["written"], true);
    assert_eq!(v["result"]["snapshot_written"], true);
    let want = std::fs::read_to_string(fixture_dir("snapshot-basic/base/plumb.snapshot")).unwrap();
    let first = std::fs::read_to_string(dir.path().join("plumb.snapshot")).unwrap();
    assert_eq!(first, want);
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with('.'))
        .collect();
    assert!(names.is_empty(), "temporary files left: {names:?}");
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.snapshot")).unwrap(),
        first
    );
    let out = plumb(&["--format", "json", "lock", "--check"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        (&v["result"]["check"], &v["result"]["snapshot_check"]),
        (&serde_json::json!("match"), &serde_json::json!("match"))
    );
    std::fs::write(dir.path().join("plumb.snapshot"), first.replace("8%", "9%")).unwrap();
    let out = plumb(&["lock", "--check"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "plumb lock --check: mismatch (plumb.lock: match, plumb.snapshot: mismatch); run plumb lock\n"
    );
}

/// The snapshot is never written through a symbolic link; the lock is not replaced either.
#[cfg(unix)]
#[test]
fn lock_refuses_a_symlinked_snapshot() {
    let dir = snapshot_corpus("snapshot-missing", "base", None);
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("elsewhere.snapshot");
    std::fs::write(&target, "untouched\n").unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join("plumb.snapshot")).unwrap();
    let lock = std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap();
    let out = plumb(&["--format", "json", "lock"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["written"], false);
    assert_eq!(v["result"]["snapshot_written"], false);
    assert_eq!(
        v["errors"][0]["path"], "plumb.snapshot",
        "the error names the link"
    );
    assert!(
        v["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("symbolic link"),
        "{}",
        out.stdout
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched\n");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("plumb.lock")).unwrap(),
        lock
    );
}
