//! `plumb status` in the core (002 T072; FR-035, FR-036, FR-039, FR-013; data-model.md
//! `StatusReport`, `StatusReport.next_step`, `StatusReport.caveats`): the whole report in every
//! state, written by hand. The fingerprints are those of the `escalate-s5` fixture README; the
//! next step follows the FR-036 order (fix-error, fix-findings, review, wait-on-user, 003's
//! link-mentions, lock, none). `mentions` (003 FR-012) counts the unlinked mentions in touched
//! files and in the corpus: the invoicing corpus has one, `proc-dunning#step-2` naming
//! `rule-payment-terms#standard-term`; `escalate-s5` names no item in its text. `change` (US2) holds the period's old text from the committed snapshot and
//! its current text; `requirements` (US4) are the changed period's direct requirement.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, layered_files};
use plumb_core::status::{NextStepKind, status};
use serde_json::{Value, json};

const BASE_FP: &str = "80523bdfeee83914e13edfbcf96ed2ae";
const FP: &str = "26106feedd8686021f00a3d291494085";
const FP_AGAIN: &str = "d076f26cbdb3f2ce8aaed25db9d31175";
const Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const REASON: &str = "The user decided: archive records stay 7 years, stricter than the rule's minimum; step 1 stays as written.";
const CAVEAT: &str = "reg-record-retention#article-2 still requires 7 years; rule-retention#period (5 years) needs a legal review.";
const MIN_MESSAGE: &str = "constraint \"Every procedure carries out at least one rule.\": a procedure needs at least 1 `requires` reference to a rule, found 0";
const MIN_FIX: &str = "add `requires` references to a rule (plumb link)";

/// The current text of `reg-record-retention#article-2`, the changed period's direct requirement
/// (002 US4): from its heading to the end of the section.
const ARTICLE_2: &str = "## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n";
const REVIEW_ONE: &str = "Review the 1 unresolved dependent: update it, acknowledge it if it still holds, or escalate it to the user if only the user can decide.";
const LOCK_OUTDATED: &str = "Nothing is open, but the lock (plumb.lock and plumb.snapshot) is out of date. Record the current state.";
const NOTHING: &str = "Nothing to do: nothing is open and the lock matches the knowledge base.";

fn s5(variant: Option<&str>) -> BTreeMap<String, String> {
    layered_files(
        "escalate-s5/base",
        variant.map(|v| format!("escalate-s5/{v}")).as_deref(),
    )
}

fn report(files: &BTreeMap<String, String>) -> Value {
    let run = status(&corpus_from_files(files));
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    serde_json::to_value(&run.result).unwrap()
}

/// rule-retention#period with the retention period `years` (rules/retention.md lines 9–15),
/// from its heading to the end of the section.
fn period(years: &str) -> String {
    format!(
        "## Period\n<!-- plumb:anchor period -->\n<!-- plumb:requires reg-record-retention#article-2 -->\n\nWe keep every issued and received invoice, with its credit notes and payment records, for {years} years\nfrom the end of the financial year in which it was issued.\n\n"
    )
}

/// The stale pair, with (002 US2) the period's old text from the committed snapshot (7 years)
/// and its current text (5, or 6 after the second change).
fn pair(status: &str, current_fp: &str, question: Option<&str>) -> Value {
    let now = if current_fp == FP_AGAIN { "6" } else { "5" };
    json!({
        "dependent": "proc-archiving#step-1",
        "dependency": "rule-retention#period",
        "baseline_fp": BASE_FP,
        "current_fp": current_fp,
        "status": status,
        "passed_on": null,
        "question": question,
        "caveat": null,
        "change": {
            "address": "rule-retention#period",
            "old": {"text": period("7")},
            "new": {"text": period(now)}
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
            "text": ARTICLE_2
        }]
    })
}

fn min_finding(path: &str, question: Option<&str>) -> Value {
    json!({
        "rule": "constraint.min",
        "path": path,
        "line": 1,
        "value": "0",
        "message": MIN_MESSAGE,
        "fix": MIN_FIX,
        "related": [],
        "escalation_question": question
    })
}

fn changed(addresses: &[&str]) -> Value {
    addresses
        .iter()
        .map(|a| json!({"address": a, "deleted": false}))
        .collect()
}

fn step(kind: &str, message: &str, command: Option<&str>) -> Value {
    json!({"kind": kind, "message": message, "command": command})
}

const RETENTION: [&str; 2] = ["rule-retention", "rule-retention#period"];

/// Clean: the invoicing corpus matches its lock; nothing open → `none`.
#[test]
fn clean() {
    assert_eq!(
        report(&layered_files("invoicing", None)),
        json!({
            "baseline": "committed",
            "changed": [],
            "review": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step("none", NOTHING, None),
            "mentions": {"touched": 0, "corpus": 1, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// The lock is current only when `plumb.snapshot` is too (what `plumb lock --check` compares,
/// 002 US2): without it, nothing open → `lock`.
#[test]
fn snapshot_missing_is_lock_outdated() {
    let mut files = layered_files("invoicing", None);
    files.remove("plumb.snapshot");
    let r = report(&files);
    assert_eq!(r["changed"], json!([]));
    assert_eq!(
        r["next_step"],
        step("lock", LOCK_OUTDATED, Some("plumb lock"))
    );
}

/// Changed with an unresolved pair → `review`.
#[test]
fn changed_and_unresolved() {
    assert_eq!(
        report(&s5(None)),
        json!({
            "baseline": "committed",
            "changed": changed(&RETENTION),
            "review": [pair("unresolved", FP, None)],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step("review", REVIEW_ONE, Some("plumb stale")),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// Only escalated items open → `wait-on-user`, repeating the questions (US8 scenario 2).
#[test]
fn only_escalated() {
    assert_eq!(
        report(&s5(Some("escalated"))),
        json!({
            "baseline": "committed",
            "changed": changed(&RETENTION),
            "review": [],
            "escalated_pairs": [pair("escalated", FP, Some(Q_PAIR))],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step(
                "wait-on-user",
                &format!("The knowledge base is waiting on the user's decision on 1 escalated item: (1) proc-archiving#step-1 on rule-retention#period: {Q_PAIR} Answer the question; the agent then updates, acknowledges or fixes the item."),
                None
            ),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
    assert_eq!(
        report(&s5(Some("finding-escalated"))),
        json!({
            "baseline": "committed",
            "changed": changed(&["proc-disputes", "proc-disputes#step-1", "rule-retention", "rule-retention#period"]),
            "review": [],
            "escalated_pairs": [pair("escalated", FP, Some(Q_PAIR))],
            "escalated_findings": [min_finding("procedures/disputes.md", Some(Q_FINDING))],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step(
                "wait-on-user",
                &format!("The knowledge base is waiting on the user's decision on 2 escalated items: (1) proc-archiving#step-1 on rule-retention#period: {Q_PAIR} (2) procedures/disputes.md: {Q_FINDING} (finding constraint.min [0]) Answer each question; the agent then updates, acknowledges or fixes each item."),
                None
            ),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// A finding in a changed file that is not escalated comes first → `fix-findings`, although a
/// pair is unresolved too.
#[test]
fn touched_findings_first() {
    assert_eq!(
        report(&s5(Some("blocked-mixed"))),
        json!({
            "baseline": "committed",
            "changed": changed(&[
                "proc-disputes", "proc-disputes#step-1", "proc-refunds", "proc-refunds#step-1",
                "rule-retention", "rule-retention#period"
            ]),
            "review": [pair("unresolved", FP, None)],
            "escalated_pairs": [],
            "escalated_findings": [min_finding("procedures/disputes.md", Some(Q_FINDING))],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [min_finding("procedures/refunds.md", None)],
            "next_step": step(
                "fix-findings",
                "Fix the 1 validation finding in files changed since the last lock, or escalate it to the user if only the user can decide.",
                Some("plumb validate")
            ),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// No lock: a state, not an error. Nothing to compare with, so nothing is listed as changed;
/// with nothing open the next step is the first lock.
#[test]
fn no_lock() {
    let mut files = layered_files("invoicing", None);
    files.remove("plumb.lock");
    assert_eq!(
        report(&files),
        json!({
            "baseline": null,
            "changed": [],
            "review": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step(
                "lock",
                "Nothing is open, but there is no lock yet. Record the current state, so later changes can be checked against it.",
                Some("plumb lock")
            ),
            "mentions": {"touched": 1, "corpus": 1, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
    // 003 FR-012 (lead decision): without a lock every file is touched, so the unlinked
    // mention in `proc-dunning#step-2` counts as touched, but only the counts show it: the next
    // step stays the first lock. Declared, it is linked and the counts are zero.
    let dunning = "procedures/dunning.md";
    let text = files[dunning].replace(
        "<!-- plumb:requires rule-payment-terms#grace-period -->",
        "<!-- plumb:requires rule-payment-terms#grace-period -->\n<!-- plumb:requires rule-payment-terms#standard-term -->",
    );
    files.insert(dunning.into(), text);
    let r = report(&files);
    assert_eq!(
        r["mentions"],
        json!({"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}})
    );
    assert_eq!(
        r["next_step"],
        step(
            "lock",
            "Nothing is open, but there is no lock yet. Record the current state, so later changes can be checked against it.",
            Some("plumb lock")
        )
    );
    // Without a lock every file counts as changed, so findings come first; inert escalations
    // need a lock (`escalate --prune` refuses without one).
    let mut files = s5(Some("blocked-mixed"));
    files.remove("plumb.lock");
    let r = report(&files);
    assert_eq!(r["baseline"], Value::Null);
    assert_eq!(r["changed"], json!([]));
    assert_eq!(r["review"], json!([]));
    assert_eq!(
        r["touched_findings"],
        json!([min_finding("procedures/refunds.md", None)])
    );
    assert_eq!(r["inert_escalations"], json!([]));
    assert_eq!(
        r["next_step"],
        step(
            "fix-findings",
            "Fix the 1 validation finding (there is no lock yet, so every file counts as changed), or escalate it to the user if only the user can decide.",
            Some("plumb validate")
        )
    );
}

/// Nothing open but the lock is out of date → `lock` (US8 scenario 3).
#[test]
fn lock_outdated() {
    assert_eq!(
        report(&s5(Some("acked-after-escalation"))),
        json!({
            "baseline": "committed",
            "changed": changed(&RETENTION),
            "review": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [],
            "touched_findings": [],
            "next_step": step("lock", LOCK_OUTDATED, Some("plumb lock")),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
}

/// An escalation recorded for an older version of the dependency no longer applies (FR-013):
/// listed, not counted as escalated; the pair is unresolved again.
#[test]
fn inert_escalations() {
    assert_eq!(
        report(&s5(Some("dependency-changed-again"))),
        json!({
            "baseline": "committed",
            "changed": changed(&RETENTION),
            "review": [pair("unresolved", FP_AGAIN, None)],
            "escalated_pairs": [],
            "escalated_findings": [],
            "caveats": [],
            "inert_escalations": [{
                "dependent": "proc-archiving#step-1",
                "dependency": "rule-retention#period",
                "fp": FP,
                "question": Q_PAIR
            }],
            "touched_findings": [],
            "next_step": step("review", REVIEW_ONE, Some("plumb stale")),
            "mentions": {"touched": 0, "corpus": 0, "undefined": {"touched": 0, "corpus": 0}}
        })
    );
    // A finding escalation whose finding is gone is inert too; one whose finding exists is not.
    let mut files = s5(Some("finding-escalated"));
    let escalations = files["plumb.escalations"].clone();
    files.insert(
        "plumb.escalations".into(),
        format!(
            "{escalations}{{\"finding\":{{\"path\":\"procedures/gone.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"Gone?\"}}\n"
        ),
    );
    assert_eq!(
        report(&files)["inert_escalations"],
        json!([{
            "finding": {"path": "procedures/gone.md", "rule": "constraint.min", "value": "0"},
            "question": "Gone?"
        }])
    );
}

/// What `plumb lock` writes on `complete`: `plumb.lock` and (002 US2) `plumb.snapshot`.
fn lock_files(files: &mut BTreeMap<String, String>) {
    let run = plumb_core::lockfile::lock(&corpus_from_files(files));
    files.insert(
        "plumb.lock".into(),
        run.text.expect("complete: lock written"),
    );
    files.insert(
        "plumb.snapshot".into(),
        run.snapshot.expect("written with the lock"),
    );
}

/// Every caveat in `plumb.acks` is listed (FR-039), also after the lock records it, until
/// `ack --prune` removes its acknowledgement.
#[test]
fn caveats_until_pruned() {
    let caveat = json!({
        "dependent": "proc-archiving#step-1",
        "dependency": "rule-retention#period",
        "fp": FP,
        "reason": REASON,
        "caveat": CAVEAT
    });
    let mut files = s5(Some("complete-caveat"));
    let r = report(&files);
    assert_eq!(r["caveats"], json!([caveat]));
    assert_eq!(
        r["next_step"],
        step("lock", LOCK_OUTDATED, Some("plumb lock"))
    );
    // Locked: no longer new for the stop hook, still listed by status.
    lock_files(&mut files);
    let r = report(&files);
    assert_eq!(r["changed"], json!([]));
    assert_eq!(r["caveats"], json!([caveat]));
    assert_eq!(r["next_step"], step("none", NOTHING, None));
    // `ack --prune` keeps it while the lock records the acknowledged version.
    assert!(
        plumb_core::acks::prune(&corpus_from_files(&files))
            .result
            .pruned
            .is_empty()
    );
    // Later the rule changes again and the procedure is updated with it, then locked: now the
    // acknowledgement no longer applies, `ack --prune` removes it, and its caveat goes with it.
    for (path, from, to) in [
        ("rules/retention.md", "for 5 years", "for 6 years"),
        ("procedures/archiving.md", "to 7 years", "to 6 years"),
    ] {
        let text = files[path].replace(from, to);
        assert_ne!(text, files[path]);
        files.insert(path.into(), text);
    }
    assert_eq!(report(&files)["caveats"], json!([caveat]));
    lock_files(&mut files);
    assert_eq!(report(&files)["caveats"], json!([caveat]));
    let pruned = plumb_core::acks::prune(&corpus_from_files(&files));
    assert_eq!(pruned.result.pruned.len(), 1);
    files.insert("plumb.acks".into(), pruned.text.expect("pruned"));
    assert_eq!(report(&files)["caveats"], json!([]));
}

/// Input errors (a malformed `plumb.acks` line) → `fix-error` first; the run reports them.
#[test]
fn input_error_first() {
    let mut files = s5(None);
    files.insert("plumb.acks".into(), "{\"plumb_acks\":1}\nnot json\n".into());
    let run = status(&corpus_from_files(&files));
    assert!(!run.errors.is_empty());
    assert!(!run.complete);
    assert_eq!(run.result.next_step.kind, NextStepKind::FixError);
    assert_eq!(
        serde_json::to_value(&run.result.next_step).unwrap(),
        step(
            "fix-error",
            "Fix the input errors listed with this overview: plumb could not read part of the knowledge base, so the overview may be incomplete.",
            None
        )
    );
}

/// US8 scenario 1: one changed section, two unresolved pairs and one escalated pair → status
/// lists them, and the next step is "review the 2 unresolved dependents".
#[test]
fn scenario_one() {
    let mut files = layered_files("invoicing", None);
    let edit = |files: &mut BTreeMap<String, String>, path: &str, from: &str, to: &str| {
        let text = files[path].replace(from, to);
        assert_ne!(text, files[path]);
        files.insert(path.into(), text);
    };
    edit(
        &mut files,
        "rules/payment-terms.md",
        "within 30 days",
        "within 45 days",
    );
    // One dependent updated, so it is not open.
    edit(
        &mut files,
        "procedures/customer-onboarding.md",
        "within 30 days",
        "within 45 days",
    );
    // The fingerprint to escalate at is an input, read from the corpus.
    let fp = plumb_core::stale::stale(&corpus_from_files(&files))
        .result
        .entries[0]
        .current_fp
        .clone();
    files.insert(
        "plumb.escalations".into(),
        format!(
            "{{\"plumb_escalations\":1}}\n{{\"dependent\":\"proc-invoice-approval#step-2\",\"dependency\":\"rule-payment-terms#standard-term\",\"fp\":\"{fp}\",\"question\":\"Do approvals change with the 45-day term?\"}}\n"
        ),
    );
    let r = report(&files);
    assert_eq!(
        r["changed"],
        changed(&[
            "proc-customer-onboarding",
            "proc-customer-onboarding#terms",
            "rule-payment-terms",
            "rule-payment-terms#standard-term"
        ])
    );
    let pairs = |key: &str| -> Vec<(String, String)> {
        r[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["dependent"].as_str().unwrap().to_string(),
                    e["question"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect()
    };
    assert_eq!(
        pairs("review"),
        [
            ("proc-invoice-approval#step-1".to_string(), String::new()),
            ("rule-reminders#first-reminder".to_string(), String::new())
        ]
    );
    assert_eq!(
        pairs("escalated_pairs"),
        [(
            "proc-invoice-approval#step-2".to_string(),
            "Do approvals change with the 45-day term?".to_string()
        )]
    );
    assert_eq!(
        r["next_step"],
        step(
            "review",
            "Review the 2 unresolved dependents: for each one, update it, acknowledge it if it still holds, or escalate it to the user if only the user can decide.",
            Some("plumb stale")
        )
    );
}

/// A deleted address is marked; the overview stays sorted by address.
#[test]
fn deleted_address_is_marked() {
    let mut files = layered_files("invoicing", None);
    files.remove("procedures/dunning.md");
    let r = report(&files);
    let deleted: Vec<&str> = r["changed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["deleted"] == true)
        .map(|c| c["address"].as_str().unwrap())
        .collect();
    assert!(deleted.contains(&"proc-dunning"), "{r}");
    assert!(
        r["changed"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["deleted"] == true),
        "only the deleted file's addresses changed: {r}"
    );
}

/// 003 FR-012: an unlinked mention in a touched file is the next step only when nothing else is
/// open, and before `lock`; a finding in a touched file comes first. `procedures/credit-note.md`
/// gains "See proc-dunning." (an unlinked mention; nothing depends on the changed step).
#[test]
fn link_mentions_before_lock_after_findings() {
    let mut files = layered_files("invoicing", None);
    let p = "procedures/credit-note.md";
    let text = files[p].replace(
        "needs no new approval.\n",
        "needs no new approval.\n\nSee proc-dunning.\n",
    );
    files.insert(p.into(), text);
    let r = report(&files);
    assert_eq!(
        r["mentions"],
        json!({"touched": 1, "corpus": 2, "undefined": {"touched": 0, "corpus": 0}})
    );
    assert_eq!(
        r["next_step"],
        step(
            "link-mentions",
            "Link or mark the 1 unlinked mention in touched files: declare the reference (plumb link) where the text depends on or refers to the named item, otherwise mark it as a plain mention. Mentions are advisory: they never block.",
            Some("plumb mentions --touched")
        )
    );
    assert_eq!(
        r["changed"],
        changed(&["proc-credit-note", "proc-credit-note#step-2"])
    );
    // A finding in the touched file comes first.
    let text = files[p].replace(
        "<!-- plumb:anchor step-2 -->\n",
        "<!-- plumb:anchor step-2 -->\n<!-- plumb:requires rule-nope -->\n",
    );
    files.insert(p.into(), text);
    let r = report(&files);
    assert_eq!(r["next_step"]["kind"], "fix-findings");
    assert_eq!(
        r["mentions"],
        json!({"touched": 1, "corpus": 2, "undefined": {"touched": 0, "corpus": 0}})
    );
}
