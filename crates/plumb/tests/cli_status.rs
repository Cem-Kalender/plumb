//! `plumb status` through the CLI layer (002 T072; FR-035, FR-036, FR-039, FR-013;
//! contracts/cli.md, contracts/output-json.md `status`). Fixtures: `tests/fixtures/invoicing/`
//! and `tests/fixtures/escalate-s5/`. Every text output is written by hand: short, plain words,
//! no section text; the JSON carries the full stale entries (the same objects `plumb stale`
//! prints, with their old and new texts).

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const CAVEAT: &str = "reg-record-retention#article-2 still requires 7 years; rule-retention#period (5 years) needs a legal review.";

const LOCKED: &str = "Last lock: plumb.lock (everything below is compared with it).\n";
const RETENTION_CHANGED: &str =
    "Changed since the last lock (2):\n  rule-retention\n  rule-retention#period\n";
const REVIEW_ONE: &str = "Needs review (1), because something they depend on changed:\n  proc-archiving#step-1 depends on rule-retention#period, which changed\n";
const NO_REVIEW: &str = "Needs review: nothing.\n";
const NOT_WAITING: &str = "Waiting on the user: nothing.\n";
/// 003 FR-012: the mention counts line; `escalate-s5` names no item in its text, the invoicing
/// corpus has one unlinked mention (`proc-dunning#step-2` names
/// `rule-payment-terms#standard-term`), in an untouched file.
const NO_MENTIONS: &str =
    "Unlinked mentions: 0 in touched files, 0 in the corpus (plumb mentions --touched).\n";
const INVOICING_MENTIONS: &str =
    "Unlinked mentions: 0 in touched files, 1 in the corpus (plumb mentions --touched).\n";
const TEXTS: &str = "Old and new text of what changed: plumb stale\n";
const NEXT_REVIEW: &str = "Next step: Review the 1 unresolved dependent: update it, acknowledge it if it still holds, or escalate it to the user if only the user can decide.\nRun: plumb stale\n";
const NEXT_LOCK: &str = "Next step: Nothing is open, but the lock (plumb.lock and plumb.snapshot) is out of date. Record the current state.\nRun: plumb lock\n";
const NEXT_NONE: &str =
    "Next step: Nothing to do: nothing is open and the lock matches the knowledge base.\n";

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

fn s5(variant: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("escalate-s5/base"), dir.path());
    if let Some(v) = variant {
        copy_dir(&fixture_dir("escalate-s5").join(v), dir.path());
    }
    dir
}

fn invoicing() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// `plumb status` text; it exits 0 and writes nothing.
fn status_text(dir: &Path) -> String {
    let lock = std::fs::read(dir.join("plumb.lock")).ok();
    let acks = std::fs::read(dir.join("plumb.acks")).ok();
    let out = plumb(&["status"], dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stderr, "");
    assert_eq!(std::fs::read(dir.join("plumb.lock")).ok(), lock);
    assert_eq!(std::fs::read(dir.join("plumb.acks")).ok(), acks);
    out.stdout
}

#[test]
fn clean() {
    let dir = invoicing();
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}Changed since the last lock: nothing.\n{NO_REVIEW}{NOT_WAITING}{INVOICING_MENTIONS}{NEXT_NONE}"
        )
    );
}

#[test]
fn changed_and_unresolved() {
    let dir = s5(None);
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}{RETENTION_CHANGED}{REVIEW_ONE}{NOT_WAITING}{NO_MENTIONS}{TEXTS}{NEXT_REVIEW}"
        )
    );
}

/// US8 scenario 2: only escalated items → waiting on the user, repeating the questions.
#[test]
fn only_escalated() {
    let dir = s5(Some("escalated"));
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}{RETENTION_CHANGED}{NO_REVIEW}Waiting on the user (1):\n  proc-archiving#step-1 depends on rule-retention#period: {Q_PAIR}\n{NO_MENTIONS}{TEXTS}Next step: The knowledge base is waiting on the user's decision on 1 escalated item: (1) proc-archiving#step-1 on rule-retention#period: {Q_PAIR} Answer the question; the agent then updates, acknowledges or fixes the item.\n"
        )
    );
    let dir = s5(Some("finding-escalated"));
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}Changed since the last lock (4):\n  proc-disputes\n  proc-disputes#step-1\n  rule-retention\n  rule-retention#period\n{NO_REVIEW}Waiting on the user (2):\n  proc-archiving#step-1 depends on rule-retention#period: {Q_PAIR}\n  procedures/disputes.md:1: {Q_FINDING} (finding constraint.min [0])\n{NO_MENTIONS}{TEXTS}Next step: The knowledge base is waiting on the user's decision on 2 escalated items: (1) proc-archiving#step-1 on rule-retention#period: {Q_PAIR} (2) procedures/disputes.md: {Q_FINDING} (finding constraint.min [0]) Answer each question; the agent then updates, acknowledges or fixes each item.\n"
        )
    );
}

/// Findings in changed files: a count and the command that lists them; fixing them comes first.
#[test]
fn touched_findings() {
    let dir = s5(Some("blocked-mixed"));
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}Changed since the last lock (6):\n  proc-disputes\n  proc-disputes#step-1\n  proc-refunds\n  proc-refunds#step-1\n  rule-retention\n  rule-retention#period\n{REVIEW_ONE}Waiting on the user (1):\n  procedures/disputes.md:1: {Q_FINDING} (finding constraint.min [0])\nValidation findings in files changed since the last lock: 1. List them: plumb validate\n{NO_MENTIONS}{TEXTS}Next step: Fix the 1 validation finding in files changed since the last lock, or escalate it to the user if only the user can decide.\nRun: plumb validate\n"
        )
    );
}

/// No lock is a state, not an error (exit 0); the next step is the first lock.
#[test]
fn no_lock() {
    let dir = invoicing();
    std::fs::remove_file(dir.path().join("plumb.lock")).unwrap();
    assert_eq!(
        status_text(dir.path()),
        format!(
            "No lock yet: there is no plumb.lock, so there is nothing to compare changes with.\n{NO_REVIEW}{NOT_WAITING}Unlinked mentions: 1 in touched files, 1 in the corpus (plumb mentions --touched).\nNext step: Link or mark the 1 unlinked mention in touched files: declare the reference (plumb link) where the text depends on or refers to the named item, otherwise mark it as a plain mention. Mentions are advisory: they never block.\nRun: plumb mentions --touched\n"
        )
    );
    // 003 FR-012: without a lock every file is touched, so the unlinked mention is the next
    // step before the first lock; it never changes `check` (below).
    let v = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(v["result"]["baseline"], Value::Null);
    assert_eq!(v["result"]["next_step"]["kind"], "link-mentions");
    assert_eq!(v["result"]["mentions"], json!({"touched": 1, "corpus": 1}));
    // `check` agrees: nothing open.
    assert_eq!(plumb(&["check"], dir.path()).code, 0);
}

/// US8 scenario 3: nothing open, the lock out of date → `plumb lock`.
#[test]
fn lock_outdated() {
    let dir = s5(Some("acked-after-escalation"));
    assert_eq!(
        status_text(dir.path()),
        format!("{LOCKED}{RETENTION_CHANGED}{NO_REVIEW}{NOT_WAITING}{NO_MENTIONS}{NEXT_LOCK}")
    );
}

/// Inert escalations are mentioned with their cleanup (FR-013).
#[test]
fn inert_escalations() {
    let dir = s5(Some("dependency-changed-again"));
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}{RETENTION_CHANGED}{REVIEW_ONE}{NOT_WAITING}{NO_MENTIONS}Escalations that no longer apply (1); remove them with plumb escalate --prune:\n  proc-archiving#step-1 on rule-retention#period\n{TEXTS}{NEXT_REVIEW}"
        )
    );
    // `escalate --prune` removes exactly what status listed.
    let out = plumb(&["--format", "json", "escalate", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["pruned"],
        json_of(&plumb(
            &["--format", "json", "status"],
            s5(Some("dependency-changed-again")).path()
        ))["result"]["inert_escalations"]
    );
    assert!(!status_text(dir.path()).contains("no longer apply"));
}

/// Caveats are listed until `ack --prune` removes their acknowledgement (FR-039): also after
/// `plumb lock`.
#[test]
fn caveats_until_pruned() {
    let dir = s5(Some("complete-caveat"));
    let caveats = format!(
        "Caveats noted when acknowledging (1), shown until plumb ack --prune removes them:\n  proc-archiving#step-1 on rule-retention#period: {CAVEAT}\n"
    );
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}{RETENTION_CHANGED}{NO_REVIEW}{NOT_WAITING}{caveats}{NO_MENTIONS}{NEXT_LOCK}"
        )
    );
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}Changed since the last lock: nothing.\n{NO_REVIEW}{NOT_WAITING}{caveats}{NO_MENTIONS}{NEXT_NONE}"
        )
    );
}

/// Input errors: the overview is still printed, the errors before the next step, exit 5. The
/// malformed line is also an `acks.malformed` finding (in `plumb.acks`, which always counts as
/// changed), but the input error comes first.
#[test]
fn input_errors() {
    let dir = s5(None);
    std::fs::write(
        dir.path().join("plumb.acks"),
        "{\"plumb_acks\":1}\nnot json\n",
    )
    .unwrap();
    let out = plumb(&["status"], dir.path());
    assert_eq!(out.code, 5);
    assert_eq!(
        out.stdout,
        format!(
            "{LOCKED}{RETENTION_CHANGED}{REVIEW_ONE}{NOT_WAITING}Validation findings in files changed since the last lock: 1. List them: plumb validate\n{NO_MENTIONS}{TEXTS}error (acks): plumb.acks:2: not a JSON object\nNext step: Fix the input errors listed with this overview: plumb could not read part of the knowledge base, so the overview may be incomplete.\n"
        )
    );
    let v = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["next_step"]["kind"], "fix-error");
    assert_eq!(v["errors"][0]["kind"], "acks");
    // Schema errors: no overview, exit 3.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(plumb(&["status"], empty.path()).code, 3);
}

/// FR-035, FR-016: the text never prints section text; the JSON carries the full stale entries
/// (the objects `plumb stale` prints, with old and new text) and every report field in order.
#[test]
fn texts_only_in_json() {
    let dir = s5(Some("finding-escalated"));
    std::fs::copy(
        fixture_dir("escalate-s5/blocked-mixed/procedures/refunds.md"),
        dir.path().join("procedures/refunds.md"),
    )
    .unwrap();
    std::fs::write(
        dir.path().join("plumb.escalations"),
        "{\"plumb_escalations\":1}\n{\"finding\":{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"},\"question\":\"Which rule does the disputed-invoice procedure carry out? None exists yet.\"}\n",
    )
    .unwrap();
    let text = status_text(dir.path());
    for path in [
        "rules/retention.md",
        "procedures/archiving.md",
        "procedures/disputes.md",
        "procedures/refunds.md",
    ] {
        let source = std::fs::read_to_string(dir.path().join(path)).unwrap();
        let body = source.split("\n---\n").nth(1).unwrap();
        for line in body.lines().filter(|l| l.len() > 20) {
            assert!(
                !text.contains(line),
                "status text shows section text: {line}"
            );
        }
    }
    let v = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(v["command"], "status");
    let keys: Vec<&str> = v["result"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "baseline",
            "changed",
            "review",
            "escalated_pairs",
            "escalated_findings",
            "caveats",
            "inert_escalations",
            "touched_findings",
            "next_step",
            "mentions"
        ]
    );
    let stale = json_of(&plumb(&["--format", "json", "stale"], dir.path()));
    assert_eq!(v["result"]["review"], stale["result"]["entries"]);
    assert_eq!(v["result"]["review"][0]["status"], "unresolved");
    assert!(v["result"]["review"][0].get("change").is_some());
    assert_eq!(
        v["result"]["next_step"],
        json!({
            "kind": "fix-findings",
            "message": "Fix the 1 validation finding in files changed since the last lock, or escalate it to the user if only the user can decide.",
            "command": "plumb validate"
        })
    );
}

/// A deleted dependency: the address is marked deleted and the review line says so.
#[test]
fn deleted_dependency() {
    let dir = invoicing();
    std::fs::remove_file(dir.path().join("rules/reminders.md")).unwrap();
    let text = status_text(dir.path());
    assert!(
        text.starts_with(&format!(
            "{LOCKED}Changed since the last lock (3):\n  rule-reminders (deleted)\n  rule-reminders#first-reminder (deleted)\n"
        )),
        "{text}"
    );
    assert!(
        text.contains(
            "  proc-dunning#step-1 depends on rule-reminders#first-reminder, which was deleted\n"
        ),
        "{text}"
    );
}

/// 002 US9 scenario 3: `plumb ack … --caveat` → status lists the caveat for the user, and
/// `plumb check` lists it as new (complete).
#[test]
fn ack_with_caveat_reaches_status_and_check() {
    let dir = s5(None);
    let out = plumb(
        &[
            "ack",
            "proc-archiving#step-1",
            "--on",
            "rule-retention#period",
            "--reason",
            "Step 1 keeps 7 years, which meets both.",
            "--caveat",
            "Legal must confirm the 5-year rule.",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        status_text(dir.path()),
        format!(
            "{LOCKED}{RETENTION_CHANGED}{NO_REVIEW}{NOT_WAITING}Caveats noted when acknowledging (1), shown until plumb ack --prune removes them:\n  proc-archiving#step-1 on rule-retention#period: Legal must confirm the 5-year rule.\n{NO_MENTIONS}{NEXT_LOCK}"
        )
    );
    let out = plumb(&["check"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        "plumb: caveats of acknowledgements added since the last lock:\n- proc-archiving#step-1 on rule-retention#period: Legal must confirm the 5-year rule.\nplumb check: complete — nothing is open\n"
    );
}

/// The changed list in the text stays short: the first 20 addresses, then a count with the
/// command that lists all of them.
#[test]
fn changed_list_is_capped() {
    let dir = invoicing();
    for i in 1..=25 {
        std::fs::write(
            dir.path().join(format!("definitions/x{i:02}.md")),
            format!("---\nid: def-x{i:02}\ntype: definition\ntitle: X {i}\n---\n\n# X\n"),
        )
        .unwrap();
    }
    let text = status_text(dir.path());
    let shown: String = (1..=20).map(|i| format!("  def-x{i:02}\n")).collect();
    assert!(
        text.starts_with(&format!(
            "{LOCKED}Changed since the last lock (25):\n{shown}  … and 5 more: plumb status --format json\n{NO_REVIEW}"
        )),
        "{text}"
    );
    let v = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(v["result"]["changed"].as_array().unwrap().len(), 25);
}
