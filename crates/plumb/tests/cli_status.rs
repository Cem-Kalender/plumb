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
            "No lock yet: there is no plumb.lock, so there is nothing to compare changes with.\n{NO_REVIEW}{NOT_WAITING}Unlinked mentions: 1 in touched files, 1 in the corpus (plumb mentions --touched).\nNext step: Nothing is open, but there is no lock yet. Record the current state, so later changes can be checked against it.\nRun: plumb lock\n"
        )
    );
    // 003 FR-012 (lead decision): without a lock the unlinked mention is counted (every file
    // is touched) but never the next step; it never changes `check` (below).
    let v = json_of(&plumb(&["--format", "json", "status"], dir.path()));
    assert_eq!(v["result"]["baseline"], Value::Null);
    assert_eq!(v["result"]["next_step"]["kind"], "lock");
    assert_eq!(
        v["result"]["mentions"],
        json!({"touched": 1, "corpus": 1, "undefined": {"touched": 0, "corpus": 0}})
    );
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

// ---- 009: the `decide-schema` next step (spec FR-015, US1-4, US1-5) ------------------------

/// `draft-schema/base/` (locked when `lock`), with `drafts/plumb.toml` in place.
fn with_drafts(lock: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("draft-schema/base"), dir.path());
    if lock {
        assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    }
    std::fs::copy(
        fixture_dir("draft-schema/drafts/plumb.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    dir
}

const DRAFT_FIX: &str = "decide, edit the table, then delete its draft line";
const DECIDE_4: &str = "Decide the 4 draft entries in plumb.toml (schema.draft): for each one, answer its question, edit the table, then delete the draft line.";

#[test]
fn draft_entries_give_decide_schema() {
    let dir = with_drafts(true);
    let out = plumb(&["status"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "{LOCKED}Changed since the last lock: nothing.\n{NO_REVIEW}{NOT_WAITING}Validation findings in files changed since the last lock: 4. List them: plumb validate\n{NO_MENTIONS}Next step: {DECIDE_4}\nRun: plumb validate\n"
        )
    );
    let out = plumb(&["status", "--format", "json"], dir.path());
    assert_eq!(out.code, 0);
    let f = |line: u32, value: &str, message: &str| {
        json!({
            "rule": "schema.draft", "path": "plumb.toml", "line": line, "value": value,
            "message": message, "fix": DRAFT_FIX, "related": [], "escalation_question": null
        })
    };
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "baseline": "committed",
            "changed": [],
            "review": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [
                f(6, "corpus", "Confirm the scope of the knowledge base."),
                f(29, "doc_types.rule", "Say when a document is a rule."),
                f(34, "doc_types.rule.fields.title", "Say what the title records."),
                f(75, "ref_types.see-also", "Keep see-also or remove it."),
            ],
            "next_step": {"kind": "decide-schema", "message": DECIDE_4, "command": "plumb validate"},
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// US1-5: the count drops by one per removed draft line; without draft entries the next step is
/// what it was before.
#[test]
fn decide_schema_counts_open_entries() {
    let dir = with_drafts(true);
    let path = dir.path().join("plumb.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replacen("draft = \"Say what the title records.\"\n", "", 1),
    )
    .unwrap();
    let step = |dir: &Path| {
        json_of(&plumb(&["status", "--format", "json"], dir))["result"]["next_step"].clone()
    };
    assert_eq!(
        step(dir.path()),
        json!({
            "kind": "decide-schema",
            "message": "Decide the 3 draft entries in plumb.toml (schema.draft): for each one, answer its question, edit the table, then delete the draft line.",
            "command": "plumb validate"
        })
    );
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replacen(
            "draft = \"Confirm the scope of the knowledge base.\"\n",
            "",
            1,
        )
        .replacen("draft = \"Keep see-also or remove it.\"\n", "", 1),
    )
    .unwrap();
    assert_eq!(
        step(dir.path()),
        json!({
            "kind": "decide-schema",
            "message": "Decide the 1 draft entry in plumb.toml (schema.draft): answer its question, edit the table, then delete the draft line.",
            "command": "plumb validate"
        })
    );
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        text.replacen("draft = \"Say when a document is a rule.\"\n", "", 1),
    )
    .unwrap();
    assert_eq!(step(dir.path())["kind"], "none");
}

/// FR-015: `decide-schema` comes after `fix-error` and before `fix-findings`; an escalated draft
/// entry is not counted and waits on the user.
#[test]
fn decide_schema_order() {
    // Draft entries and other findings (no lock: every file is touched): decide-schema.
    let dir = with_drafts(false);
    std::fs::write(
        dir.path().join("rules/untitled.md"),
        "---\nid: rule-untitled\ntype: rule\n---\n# Untitled\n",
    )
    .unwrap();
    let r = json_of(&plumb(&["status", "--format", "json"], dir.path()));
    assert_eq!(r["result"]["next_step"]["kind"], "decide-schema");
    assert_eq!(r["result"]["touched_findings"].as_array().unwrap().len(), 5);

    // An input error comes first.
    std::fs::write(dir.path().join("rules/bad.md"), b"---\nid: x\n---\n\xff\n").unwrap();
    let out = plumb(&["status", "--format", "json"], dir.path());
    assert_eq!(out.code, 5);
    assert_eq!(json_of(&out)["result"]["next_step"]["kind"], "fix-error");

    // An escalated draft entry is not counted: with it alone, wait-on-user.
    let dir = with_drafts(true);
    let path = dir.path().join("plumb.toml");
    let mut text = std::fs::read_to_string(&path).unwrap();
    for line in [
        "draft = \"Confirm the scope of the knowledge base.\"\n",
        "draft = \"Say what the title records.\"\n",
        "draft = \"Keep see-also or remove it.\"\n",
    ] {
        text = text.replacen(line, "", 1);
    }
    std::fs::write(&path, text).unwrap();
    let out = plumb(
        &[
            "escalate",
            "--finding",
            "plumb.toml",
            "--rule",
            "schema.draft",
            "--value",
            "doc_types.rule",
            "--question",
            "Which documents are rules?",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = plumb(&["status"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!(
            "{LOCKED}Changed since the last lock: nothing.\n{NO_REVIEW}Waiting on the user (1):\n  plumb.toml:28: Which documents are rules? (finding schema.draft [doc_types.rule])\n{NO_MENTIONS}Next step: The knowledge base is waiting on the user's decision on 1 escalated item: (1) plumb.toml: Which documents are rules? (finding schema.draft [doc_types.rule]) Answer the question; the agent then updates, acknowledges or fixes the item.\n"
        )
    );
}

// ---- 009: the `adopt` next step (spec FR-015, US2-4) -----------------------------------------

const ADOPT_HOW: &str = "run one `plumb adopt <type> <pattern>` per document type, instruction files first. A pattern is relative to the corpus root and selects files of that type only, for example `plumb adopt <type> 'docs/new.md'` for one file or `plumb adopt <type> 'docs/*.md'` for a folder.";

/// `draft-schema/base/`, locked when `lock` (no draft entries).
fn decided(lock: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("draft-schema/base"), dir.path());
    if lock {
        assert_eq!(plumb(&["lock"], dir.path()).code, 0);
    }
    dir
}

/// After a lock, the files touched since then that have no ID (no frontmatter, no `id`): the
/// number of files and their parent directories with counts, in byte order.
#[test]
fn files_without_an_id_give_adopt() {
    let dir = decided(true);
    std::fs::write(dir.path().join("rules/new.md"), "# New rule\n").unwrap();
    std::fs::write(
        dir.path().join("rules/second.md"),
        "---\ntitle: Second\n---\n# Second\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("regulations/law.md"), "# Law\n").unwrap();
    let message = format!(
        "Give the 3 files without an ID their frontmatter: {ADOPT_HOW} Folders: regulations (1), rules (2)."
    );
    let out = plumb(&["status"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .ends_with(&format!("Next step: {message}\nRun: plumb validate\n")),
        "{}",
        out.stdout
    );
    let v = json_of(&plumb(&["status", "--format", "json"], dir.path()));
    assert_eq!(
        v["result"]["next_step"],
        json!({"kind": "adopt", "message": message, "command": "plumb validate"})
    );
}

/// FR-015: an empty-string `id` counts as no ID.
#[test]
fn an_empty_id_gives_adopt() {
    let dir = decided(false);
    std::fs::write(
        dir.path().join("rules/empty.md"),
        "---\nid: \"\"\ntype: rule\ntitle: Empty\n---\n# Empty\n",
    )
    .unwrap();
    let v = json_of(&plumb(&["status", "--format", "json"], dir.path()));
    assert_eq!(
        v["result"]["next_step"],
        json!({
            "kind": "adopt",
            "message": format!("Give the 1 file without an ID its frontmatter: {ADOPT_HOW} Folders: rules (1)."),
            "command": "plumb validate"
        })
    );
}

/// FR-015: at most 10 folders, then "and N more"; files in the root are `.`.
#[test]
fn adopt_lists_at_most_ten_folders() {
    let dir = decided(false);
    for i in 1..=11 {
        let p = dir.path().join(format!("f{i:02}/x.md"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "# X\n").unwrap();
    }
    std::fs::write(dir.path().join("top.md"), "# Top\n").unwrap();
    let v = json_of(&plumb(&["status", "--format", "json"], dir.path()));
    assert_eq!(
        v["result"]["next_step"]["message"],
        format!(
            "Give the 12 files without an ID their frontmatter: {ADOPT_HOW} Folders: . (1), f01 (1), f02 (1), f03 (1), f04 (1), f05 (1), f06 (1), f07 (1), f08 (1), f09 (1), and 2 more."
        )
    );
}

/// FR-015 order: draft entries come first; an escalated draft entry is not counted, so files
/// without an ID give `adopt` (not `wait-on-user`).
#[test]
fn adopt_order_after_drafts() {
    let dir = with_drafts(false);
    std::fs::write(dir.path().join("rules/new.md"), "# New\n").unwrap();
    let step = |d: &Path| {
        json_of(&plumb(&["status", "--format", "json"], d))["result"]["next_step"]["kind"].clone()
    };
    assert_eq!(step(dir.path()), "decide-schema");

    let dir = with_drafts(true);
    let path = dir.path().join("plumb.toml");
    let mut text = std::fs::read_to_string(&path).unwrap();
    for line in [
        "draft = \"Confirm the scope of the knowledge base.\"\n",
        "draft = \"Say what the title records.\"\n",
        "draft = \"Keep see-also or remove it.\"\n",
    ] {
        text = text.replacen(line, "", 1);
    }
    std::fs::write(&path, text).unwrap();
    let out = plumb(
        &[
            "escalate",
            "--finding",
            "plumb.toml",
            "--rule",
            "schema.draft",
            "--value",
            "doc_types.rule",
            "--question",
            "Which documents are rules?",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    std::fs::write(dir.path().join("rules/new.md"), "# New\n").unwrap();
    assert_eq!(step(dir.path()), "adopt");
}
