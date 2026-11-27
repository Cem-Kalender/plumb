//! The completion check (002 T019; FR-009, FR-010; data-model.md `Completion`; research R8):
//! the three outcomes on every `escalate-s5` variant, with the whole `Completion` JSON written
//! by hand. `change` (002 US2) holds rule-retention#period's old text from the committed
//! snapshot (7 years, rules/retention.md lines 9–15 of the invoicing lock) and its current text;
//! `requirements` (US4) are those of `rule-retention#period`: `reg-record-retention#article-2`
//! with its text.

mod common;

use common::{corpus_from_files, layered_files};
use plumb_core::completion::{Outcome, completion};
use plumb_core::lockfile::lock;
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

fn check(variant: Option<&str>) -> (Outcome, Value) {
    let corpus = corpus_from_files(&layered_files(
        "escalate-s5/base",
        variant.map(|v| format!("escalate-s5/{v}")).as_deref(),
    ));
    let c = completion(&corpus);
    // `lock` decides with the same rule (FR-009): it writes exactly on `complete`.
    let l = lock(&corpus);
    assert_eq!(
        l.result.written,
        c.outcome == Outcome::Complete,
        "{variant:?}"
    );
    assert_eq!(l.result.outcome(), c.outcome, "{variant:?}");
    (c.outcome, serde_json::to_value(&c).unwrap())
}

/// rule-retention#period with the retention period `years` (rules/retention.md lines 9–15).
fn period(years: &str) -> String {
    format!(
        "## Period\n<!-- plumb:anchor period -->\n<!-- plumb:requires reg-record-retention#article-2 -->\n\nWe keep every issued and received invoice, with its credit notes and payment records, for {years} years\nfrom the end of the financial year in which it was issued.\n\n"
    )
}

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
            "text": "## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n"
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

#[test]
fn unresolved_pair_blocks() {
    let (outcome, got) = check(None);
    assert_eq!(outcome, Outcome::Blocked);
    assert_eq!(
        got,
        json!({
            "outcome": "blocked",
            "unresolved": [pair("unresolved", FP, None)],
            "findings": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Scenario 2: every open item escalated → waiting on the user.
#[test]
fn escalated_pair_waits_on_the_user() {
    let (outcome, got) = check(Some("escalated"));
    assert_eq!(outcome, Outcome::WaitingOnUser);
    assert_eq!(
        got,
        json!({
            "outcome": "waiting-on-user",
            "unresolved": [],
            "findings": [],
            "escalated_pairs": [pair("escalated", FP, Some(Q_PAIR))],
            "escalated_findings": [],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Scenario 5: acknowledged after the user decided → complete.
#[test]
fn acknowledged_is_complete() {
    let (outcome, got) = check(Some("acked-after-escalation"));
    assert_eq!(outcome, Outcome::Complete);
    assert_eq!(
        got,
        json!({
            "outcome": "complete",
            "unresolved": [],
            "findings": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Scenario 6: the escalation is inert after the dependency changed again → blocked.
#[test]
fn dependency_changed_again_blocks() {
    let (outcome, got) = check(Some("dependency-changed-again"));
    assert_eq!(outcome, Outcome::Blocked);
    assert_eq!(
        got,
        json!({
            "outcome": "blocked",
            "unresolved": [pair("unresolved", FP_AGAIN, None)],
            "findings": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Scenario 9: the pair and the finding in the touched file both escalated → waiting.
#[test]
fn escalated_finding_waits_on_the_user() {
    let (outcome, got) = check(Some("finding-escalated"));
    assert_eq!(outcome, Outcome::WaitingOnUser);
    assert_eq!(
        got,
        json!({
            "outcome": "waiting-on-user",
            "unresolved": [],
            "findings": [],
            "escalated_pairs": [pair("escalated", FP, Some(Q_PAIR))],
            "escalated_findings": [min_finding("procedures/disputes.md", Some(Q_FINDING))],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Scenario 3: one item escalated, others open → blocked; the escalated finding is listed as
/// escalated, not as work.
#[test]
fn mixed_blocks() {
    let (outcome, got) = check(Some("blocked-mixed"));
    assert_eq!(outcome, Outcome::Blocked);
    assert_eq!(
        got,
        json!({
            "outcome": "blocked",
            "unresolved": [pair("unresolved", FP, None)],
            "findings": [min_finding("procedures/refunds.md", None)],
            "escalated_pairs": [],
            "escalated_findings": [min_finding("procedures/disputes.md", Some(Q_FINDING))],
            "new_caveats": [],
            "untouched_findings": 0
        })
    );
}

/// Research R8: an acknowledgement with a caveat made for the current change (its fp is not the
/// lock's) is a new caveat; complete.
#[test]
fn new_caveat_on_complete() {
    let (outcome, got) = check(Some("complete-caveat"));
    assert_eq!(outcome, Outcome::Complete);
    assert_eq!(
        got,
        json!({
            "outcome": "complete",
            "unresolved": [],
            "findings": [],
            "escalated_pairs": [],
            "escalated_findings": [],
            "new_caveats": [{
                "dependent": "proc-archiving#step-1",
                "dependency": "rule-retention#period",
                "fp": FP,
                "reason": REASON,
                "caveat": CAVEAT
            }],
            "untouched_findings": 0
        })
    );
}

/// R8: once the lock records the acknowledged fingerprint, the caveat is no longer new.
#[test]
fn caveat_is_not_new_after_lock() {
    let mut files = layered_files("escalate-s5/base", Some("escalate-s5/complete-caveat"));
    let corpus = corpus_from_files(&files);
    let text = lock(&corpus).text.expect("complete: lock written");
    files.insert("plumb.lock".into(), text);
    let c = completion(&corpus_from_files(&files));
    assert_eq!(c.outcome, Outcome::Complete);
    assert!(c.new_caveats.is_empty());
}

/// FR-009: `lock` lists escalated items in `refused_by.escalated` / `escalated_findings`.
#[test]
fn lock_refusal_lists_escalated_items() {
    let corpus = corpus_from_files(&layered_files(
        "escalate-s5/base",
        Some("escalate-s5/finding-escalated"),
    ));
    let run = lock(&corpus);
    assert!(!run.result.written && run.text.is_none());
    assert_eq!(
        serde_json::to_value(&run.result.refused_by).unwrap(),
        json!({
            "findings": [],
            "unresolved": [],
            "escalated": [pair("escalated", FP, Some(Q_PAIR))],
            "escalated_findings": [min_finding("procedures/disputes.md", Some(Q_FINDING))]
        })
    );
}
