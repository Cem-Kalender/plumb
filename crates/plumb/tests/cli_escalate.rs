//! `plumb escalate`, and escalations in `plumb stale`, `plumb lock`, `plumb validate` and
//! `plumb ack`, through the CLI layer (002 T020; contracts/cli.md, contracts/output-json.md).
//! Fixture: `tests/fixtures/escalate-s5/` (base plus variant overlays). Every expected JSON
//! value, text line and exit code is written by hand; the fingerprints are the ones the fixture
//! README records.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const BASE_FP: &str = "80523bdfeee83914e13edfbcf96ed2ae";
const FP: &str = "26106feedd8686021f00a3d291494085";
const Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const MIN_MESSAGE: &str = "constraint \"Every procedure carries out at least one rule.\": a procedure needs at least 1 `requires` reference to a rule, found 0";
const MIN_FIX: &str = "add `requires` references to a rule (plumb link)";
const HEADER: &str = "{\"plumb_escalations\":1}\n";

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

/// A temporary copy of `escalate-s5/base` with the variant laid over it.
fn s5(variant: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("escalate-s5/base"), dir.path());
    if let Some(v) = variant {
        copy_dir(&fixture_dir("escalate-s5").join(v), dir.path());
    }
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

/// rule-retention#period with the retention period `years` (rules/retention.md lines 9–15);
/// the old text comes from the committed snapshot (002 US2).
fn period(years: &str) -> String {
    format!(
        "## Period\n<!-- plumb:anchor period -->\n<!-- plumb:requires reg-record-retention#article-2 -->\n\nWe keep every issued and received invoice, with its credit notes and payment records, for {years} years\nfrom the end of the financial year in which it was issued.\n\n"
    )
}

/// The diff lines `stale` prints under the pair (002 US2): line 5 of the section, 7 → 5.
const PERIOD_DIFF: &str = "  rule-retention#period: old → new text:\n  @@ -3,5 +3,5 @@\n   <!-- plumb:requires reg-record-retention#article-2 -->\n   \n  -We keep every issued and received invoice, with its credit notes and payment records, for 7 years\n  +We keep every issued and received invoice, with its credit notes and payment records, for 5 years\n   from the end of the financial year in which it was issued.\n   \n";

const REQUIREMENT_LINE: &str = r"reg-record-retention#article-2 (hard) via rules/retention.md:11 (rule-retention#period requires) — text: ## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n";

fn pair_json(status: &str, question: Option<&str>) -> Value {
    json!({
        "dependent": "proc-archiving#step-1",
        "dependency": "rule-retention#period",
        "baseline_fp": BASE_FP,
        "current_fp": FP,
        "status": status,
        "passed_on": null,
        "question": question,
        "caveat": null,
        "change": {
            "address": "rule-retention#period",
            "old": {"text": period("7")},
            "new": {"text": period("5")}
        },
        "requirements": [{
            "address": "reg-record-retention#article-2",
            "distance": 1,
            "class": "hard",
            "via": [{
                "from": "rule-retention#period",
                "type": "requires",
                "path": "rules/retention.md",
                "line": 11
            }],
            "text": "## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n"
        }]
    })
}

fn pair_line() -> String {
    format!(
        "{{\"dependent\":\"proc-archiving#step-1\",\"dependency\":\"rule-retention#period\",\"fp\":\"{FP}\",\"question\":{}}}\n",
        serde_json::to_string(Q_PAIR).unwrap()
    )
}

fn finding_line() -> String {
    format!(
        "{{\"finding\":{{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"{Q_FINDING}\"}}\n"
    )
}

fn escalate_pair(dir: &Path, question: &str) -> common::Output {
    plumb(
        &[
            "--format",
            "json",
            "escalate",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--question",
            question,
        ],
        dir,
    )
}

#[test]
fn escalate_pair_json_and_file() {
    let dir = s5(None);
    let out = escalate_pair(dir.path(), Q_PAIR);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "escalate",
            "complete": true,
            "result": {
                "added": [{
                    "dependent": "proc-archiving#step-1",
                    "dependency": "rule-retention#period",
                    "fp": FP,
                    "question": Q_PAIR
                }],
                "pruned": [],
                "normalized": false,
                "refused": null
            },
            "errors": []
        })
    );
    assert_eq!(
        read(dir.path(), "plumb.escalations").unwrap(),
        format!("{HEADER}{}", pair_line())
    );
    // No temporary file is left behind (shared atomic writer).
    let names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("plumb.escalations"))
        .collect();
    assert_eq!(names, ["plumb.escalations"]);
}

#[test]
fn escalate_text_output() {
    let dir = s5(None);
    let out = plumb(
        &[
            "escalate",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--question",
            "Keep 5\nor 7?",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!(
            "escalated: proc-archiving#step-1 on rule-retention#period at {FP} — question: Keep 5\\nor 7?\nplumb escalate: 1 added, 0 pruned\n"
        )
    );
    let out = plumb(
        &[
            "escalate",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--question",
            "again?",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "plumb escalate: refused (not-unresolved): `proc-archiving#step-1` on `rule-retention#period` is already escalated for this version, not unresolved; only an unresolved pair can be escalated\n"
    );
}

/// Refusals exit 1, write nothing and carry their code (contracts/cli.md).
#[test]
fn refusals_exit_1_and_write_nothing() {
    let dir = s5(None);
    let out = escalate_pair(dir.path(), "  ");
    assert_eq!(out.code, 1);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "added": [],
            "pruned": [],
            "normalized": false,
            "refused": {
                "code": "question",
                "message": "a non-empty --question is required: ask the user exactly what they must decide"
            }
        })
    );
    assert_eq!(read(dir.path(), "plumb.escalations"), None);
    let out = plumb(
        &[
            "--format",
            "json",
            "escalate",
            "proc-archiving#step-2",
            "--on",
            "rule-retention#storage",
            "--question",
            "Q?",
        ],
        dir.path(),
    );
    assert_eq!(
        (out.code, json_of(&out)["result"]["refused"]["code"].clone()),
        (1, json!("not-stale"))
    );
    let out = plumb(
        &[
            "--format",
            "json",
            "escalate",
            "--finding",
            "procedures/archiving.md",
            "--rule",
            "constraint.min",
            "--value",
            "0",
            "--question",
            "Q?",
        ],
        dir.path(),
    );
    assert_eq!(
        (out.code, json_of(&out)["result"]["refused"]["code"].clone()),
        (1, json!("no-finding"))
    );
    assert_eq!(read(dir.path(), "plumb.escalations"), None);
}

/// Wrong combinations of arguments are usage errors (exit 2) and write nothing.
#[test]
fn usage_errors() {
    let dir = s5(None);
    for args in [
        vec!["escalate"],
        vec![
            "escalate",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
        ],
        vec!["escalate", "--prune", "--normalize"],
        vec!["escalate", "--prune", "--question", "Q?"],
        vec![
            "escalate",
            "proc-archiving#step-1",
            "--finding",
            "procedures/archiving.md",
            "--rule",
            "constraint.min",
            "--value",
            "0",
            "--question",
            "Q?",
        ],
        vec![
            "escalate",
            "--finding",
            "procedures/archiving.md",
            "--question",
            "Q?",
        ],
    ] {
        let out = plumb(&args, dir.path());
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
        assert!(out.stderr.starts_with("plumb escalate: "), "{}", out.stderr);
    }
    let out = plumb(&["ack", "--prune", "--origin", "rule-x"], dir.path());
    assert_eq!(out.code, 2, "{}", out.stderr);
    assert_eq!(read(dir.path(), "plumb.escalations"), None);
}

/// Scenario 4: `plumb stale` reports `escalated` with the question and exits 6 (FR-008).
#[test]
fn stale_reports_escalated_with_exit_6() {
    let dir = s5(Some("escalated"));
    let out = plumb(&["--format", "json", "stale"], dir.path());
    assert_eq!(out.code, 6, "{}", out.stdout);
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "stale",
            "complete": true,
            "result": {
                "baseline": "committed",
                "entries": [pair_json("escalated", Some(Q_PAIR))],
                "counts": {"unresolved": 0, "updated": 0, "acknowledged": 0, "escalated": 1},
                "snapshot": "committed",
                "covers": "declared-hard"
            },
            "errors": []
        })
    );
    let out = plumb(&["stale"], dir.path());
    assert_eq!(out.code, 6);
    assert_eq!(
        out.stdout,
        format!(
            "escalated: proc-archiving#step-1 depends on rule-retention#period (changed since the baseline) — question: {Q_PAIR}\n{PERIOD_DIFF}  direct 1 {REQUIREMENT_LINE}\nplumb stale: 0 unresolved, 1 escalated, 0 updated, 0 acknowledged (baseline: committed lock)\nCovers declared hard references only; soft references never make anything stale.\n"
        )
    );
    // Unresolved wins over escalated: exit 1 (the escalation is inert after another change).
    let dir = s5(Some("dependency-changed-again"));
    assert_eq!(plumb(&["stale"], dir.path()).code, 1);
    // With an explicit baseline (CI against the target branch's lock): the same.
    let dir = s5(Some("escalated"));
    std::fs::copy(
        fixture_dir("escalate-s5/base/plumb.lock"),
        dir.path().join("target.lock"),
    )
    .unwrap();
    let out = plumb(&["stale", "--baseline", "target.lock"], dir.path());
    assert_eq!(out.code, 6, "{}", out.stdout);
}

/// Scenario 4 and 9, FR-009: `plumb lock` refuses and lists each escalated item with its
/// question.
#[test]
fn lock_refuses_with_escalated_items() {
    let dir = s5(Some("finding-escalated"));
    let before = read(dir.path(), "plumb.lock");
    let out = plumb(&["--format", "json", "lock"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let finding = json!({
        "rule": "constraint.min",
        "path": "procedures/disputes.md",
        "line": 1,
        "value": "0",
        "message": MIN_MESSAGE,
        "fix": MIN_FIX,
        "related": [],
        "escalation_question": Q_FINDING
    });
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "written": false,
            "check": null,
            "refused_by": {
                "findings": [],
                "unresolved": [],
                "escalated": [pair_json("escalated", Some(Q_PAIR))],
                "escalated_findings": [finding]
            },
            "untouched_findings": 0,
            "untouched": [],
            "snapshot_written": false,
            "snapshot_check": null
        })
    );
    assert_eq!(read(dir.path(), "plumb.lock"), before, "nothing written");
    let out = plumb(&["lock"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        format!(
            "refused by escalated: proc-archiving#step-1 depends on rule-retention#period (changed since the baseline) — question: {Q_PAIR}\nrefused by escalated finding in a touched file: procedures/disputes.md:1: constraint.min: {MIN_MESSAGE} [0] — fix: {MIN_FIX} — escalated, question: {Q_FINDING}\nplumb lock: refused (0 unresolved, 1 escalated, 0 findings in touched files, 1 escalated finding)\n"
        )
    );
}

/// FR-004b: validate still reports the escalated finding, with its question, and fails.
#[test]
fn validate_shows_the_question() {
    let dir = s5(Some("finding-escalated"));
    let out = plumb(&["validate"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        format!(
            "procedures/disputes.md:1: constraint.min: {MIN_MESSAGE} [0] — fix: {MIN_FIX} — escalated, question: {Q_FINDING}\nplumb validate: 1 finding in 21 files\n"
        )
    );
    let v = json_of(&plumb(&["--format", "json", "validate"], dir.path()));
    assert_eq!(v["result"]["findings"][0]["escalation_question"], Q_FINDING);
    assert_eq!(v["result"]["counts"], json!({"constraint.min": 1}));
}

/// `--finding <path>` relative to `--cwd` (contracts/cli.md).
#[test]
fn escalate_finding_relative_to_cwd() {
    let dir = s5(Some("finding-escalated"));
    std::fs::write(
        dir.path().join("plumb.escalations"),
        format!("{HEADER}{}", pair_line()),
    )
    .unwrap();
    let sub = dir.path().join("procedures");
    let out = plumb(
        &[
            "--format",
            "json",
            "escalate",
            "--finding",
            "disputes.md",
            "--rule",
            "constraint.min",
            "--value",
            "0",
            "--question",
            Q_FINDING,
        ],
        &sub,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["added"],
        json!([{
            "finding": {"path": "procedures/disputes.md", "rule": "constraint.min", "value": "0"},
            "question": Q_FINDING
        }])
    );
    assert_eq!(
        read(dir.path(), "plumb.escalations").unwrap(),
        format!("{HEADER}{}{}", pair_line(), finding_line())
    );
    // Now waiting on the user: lock still refuses, stale exits 6.
    assert_eq!(plumb(&["lock"], dir.path()).code, 1);
    assert_eq!(plumb(&["stale"], dir.path()).code, 6);
}

/// Scenario 5, FR-007: acknowledging the escalated pair writes `plumb.acks` and removes the
/// escalation from `plumb.escalations` in the same run; then lock succeeds.
#[test]
fn ack_removes_the_escalation_then_lock_succeeds() {
    let dir = s5(Some("escalated"));
    let reason = "The user decided: archive records stay 7 years, stricter than the rule's minimum; step 1 stays as written.";
    let out = plumb(
        &[
            "--format",
            "json",
            "ack",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--reason",
            reason,
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "added": [{
                "dependent": "proc-archiving#step-1",
                "dependency": "rule-retention#period",
                "fp": FP,
                "reason": reason
            }],
            "pruned": [],
            "normalized": false,
            "refused": null,
            "removed_escalations": [{
                "dependent": "proc-archiving#step-1",
                "dependency": "rule-retention#period",
                "fp": FP,
                "question": Q_PAIR
            }]
        })
    );
    let want = |name: &str| {
        std::fs::read_to_string(fixture_dir("escalate-s5/acked-after-escalation").join(name))
            .unwrap()
    };
    assert_eq!(read(dir.path(), "plumb.acks").unwrap(), want("plumb.acks"));
    assert_eq!(
        read(dir.path(), "plumb.escalations").unwrap(),
        want("plumb.escalations")
    );
    assert_eq!(plumb(&["stale"], dir.path()).code, 0);
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
}

/// The ack text output names the removed escalation.
#[test]
fn ack_text_names_the_removed_escalation() {
    let dir = s5(Some("escalated"));
    let out = plumb(
        &[
            "ack",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--reason",
            "r",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!(
            "acknowledged: proc-archiving#step-1 on rule-retention#period at {FP} — r\nescalation removed: proc-archiving#step-1 on rule-retention#period at {FP} — question: {Q_PAIR}\nplumb ack: 1 added, 0 pruned\n"
        )
    );
}

/// FR-006: `--prune` (inert entries) and `--normalize` (union merge) through the CLI.
#[test]
fn prune_and_normalize() {
    let dir = s5(Some("dependency-changed-again"));
    let out = plumb(&["--format", "json", "escalate", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "added": [],
            "pruned": [{
                "dependent": "proc-archiving#step-1",
                "dependency": "rule-retention#period",
                "fp": FP,
                "question": Q_PAIR
            }],
            "normalized": false,
            "refused": null
        })
    );
    assert_eq!(read(dir.path(), "plumb.escalations").unwrap(), HEADER);

    let dir = s5(Some("finding-escalated"));
    std::fs::write(
        dir.path().join("plumb.escalations"),
        format!(
            "{}{HEADER}{}{}",
            finding_line(),
            pair_line(),
            finding_line()
        ),
    )
    .unwrap();
    let v = json_of(&plumb(&["--format", "json", "validate"], dir.path()));
    assert_eq!(v["result"]["counts"]["escalations.not-canonical"], 1);
    let out = plumb(&["escalate", "--normalize"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        "plumb escalate: 0 added, 0 pruned, plumb.escalations normalized\n"
    );
    assert_eq!(
        read(dir.path(), "plumb.escalations").unwrap(),
        format!("{HEADER}{}{}", pair_line(), finding_line())
    );
    // Without a lock, prune is refused.
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    let out = plumb(&["--format", "json", "escalate", "--prune"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(json_of(&out)["result"]["refused"]["code"], "no-lock");
}

/// plumb never writes `plumb.escalations` through a symbolic link (FR-005; Q4).
#[cfg(unix)]
#[test]
fn never_writes_through_a_symlink() {
    let dir = s5(None);
    let target = dir.path().join("elsewhere.txt");
    std::fs::write(&target, HEADER).unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join("plumb.escalations")).unwrap();
    let out = escalate_pair(dir.path(), Q_PAIR);
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["result"]["added"], json!([]));
    assert_eq!(v["errors"][0]["path"], "plumb.escalations");
    assert_eq!(
        v["errors"][0]["message"],
        "`plumb.escalations` is a symbolic link; plumb does not write through links"
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), HEADER);
    assert!(
        dir.path()
            .join("plumb.escalations")
            .symlink_metadata()
            .unwrap()
            .file_type()
            .is_symlink()
    );
}
