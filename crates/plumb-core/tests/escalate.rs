//! Escalation (002 T018; spec US1 acceptance scenarios 1–10; FR-001–FR-007, FR-013; data-model.md
//! `Escalation`). Fixture: `tests/fixtures/escalate-s5/` (README there). Every expected status,
//! refusal code, entry and file text below is written by hand; the two fingerprints are the ones
//! the fixture README records.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, layered_files};
use plumb_core::Corpus;
use plumb_core::edit::escalate::{
    FindingRequest, PairRequest, escalate_finding, escalate_pair, normalize, prune,
    rename_in_escalations,
};
use plumb_core::escalations::{Escalation, FindingEscalation, FindingKey, PairEscalation};
use plumb_core::model::{Address, RelPath};
use plumb_core::stale::{StaleStatus, stale};

const BASE_FP: &str = "80523bdfeee83914e13edfbcf96ed2ae";
const FP: &str = "26106feedd8686021f00a3d291494085";
const FP_AGAIN: &str = "d076f26cbdb3f2ce8aaed25db9d31175";
const DEPENDENT: &str = "proc-archiving#step-1";
const DEPENDENCY: &str = "rule-retention#period";
const Q_PAIR: &str = "rule-retention#period now says 5 years but reg-record-retention#article-2 requires 7. Keep the colleague's change or revert it?";
const Q_FINDING: &str =
    "Which rule does the disputed-invoice procedure carry out? None exists yet.";
const HEADER: &str = "{\"plumb_escalations\":1}\n";

fn files(variant: Option<&str>) -> BTreeMap<String, String> {
    layered_files(
        "escalate-s5/base",
        variant.map(|v| format!("escalate-s5/{v}")).as_deref(),
    )
}

fn s5(variant: Option<&str>) -> Corpus {
    corpus_from_files(&files(variant))
}

fn addr(s: &str) -> Address {
    Address::parse(s).unwrap()
}

fn pair_line(fp: &str, question: &str) -> String {
    format!(
        "{{\"dependent\":\"{DEPENDENT}\",\"dependency\":\"{DEPENDENCY}\",\"fp\":\"{fp}\",\"question\":{}}}\n",
        serde_json::to_string(question).unwrap()
    )
}

fn finding_line() -> String {
    format!(
        "{{\"finding\":{{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"{Q_FINDING}\"}}\n"
    )
}

fn pair_entry(fp: &str, question: &str) -> Escalation {
    Escalation::Pair(PairEscalation {
        dependent: addr(DEPENDENT),
        dependency: addr(DEPENDENCY),
        fp: fp.into(),
        origin: None,
        origin_fp: None,
        question: question.into(),
    })
}

fn finding_entry() -> Escalation {
    Escalation::Finding(FindingEscalation {
        finding: FindingKey {
            path: RelPath::new("procedures/disputes.md").unwrap(),
            rule: "constraint.min".into(),
            value: "0".into(),
        },
        question: Q_FINDING.into(),
    })
}

/// (dependent, dependency, status, question) of every stale entry.
fn statuses(c: &Corpus) -> Vec<(String, String, StaleStatus, Option<String>)> {
    stale(c)
        .result
        .entries
        .into_iter()
        .map(|e| {
            (
                e.dependent.to_string(),
                e.dependency.to_string(),
                e.status,
                e.question,
            )
        })
        .collect()
}

fn pair_req<'a>(question: &'a str) -> PairRequest<'a> {
    PairRequest {
        dependent: DEPENDENT,
        dependency: DEPENDENCY,
        origin: None,
        question,
    }
}

fn refused_code(run: &plumb_core::edit::escalate::EscalateRun) -> &'static str {
    assert!(run.plan.is_empty(), "a refusal writes nothing");
    assert!(run.result.added.is_empty());
    run.result.refused.as_ref().expect("refused").code
}

/// Scenario 1: escalating the unresolved pair adds one entry (the dependency's current fp) and
/// the pair's status becomes `escalated` with the question.
#[test]
fn escalating_an_unresolved_pair() {
    let c = s5(None);
    assert_eq!(
        statuses(&c),
        [(
            DEPENDENT.into(),
            DEPENDENCY.into(),
            StaleStatus::Unresolved,
            None
        )]
    );
    let run = escalate_pair(&c, &pair_req(Q_PAIR));
    assert_eq!(run.result.refused, None);
    assert_eq!(run.result.added, [pair_entry(FP, Q_PAIR)]);
    assert_eq!(
        run.plan.escalations.as_deref(),
        Some(format!("{HEADER}{}", pair_line(FP, Q_PAIR)).as_str())
    );
    assert!(run.plan.files.is_empty() && run.plan.acks.is_none() && run.plan.lock.is_none());
    let after = run.plan.apply(&c);
    assert_eq!(
        statuses(&after),
        [(
            DEPENDENT.into(),
            DEPENDENCY.into(),
            StaleStatus::Escalated,
            Some(Q_PAIR.into())
        )]
    );
    let counts = stale(&after).result.counts;
    assert_eq!(
        (counts.unresolved, counts.escalated, counts.acknowledged),
        (0, 1, 0)
    );
    // The fixture variant is exactly this state.
    assert_eq!(
        files(Some("escalated"))["plumb.escalations"],
        run.plan.escalations.unwrap()
    );
}

/// FR-004: `updated`, then `acknowledged`, then `escalated`, then `unresolved`, with the same
/// escalation entry present in every case.
#[test]
fn status_precedence_with_an_escalation() {
    // Escalated only.
    assert_eq!(
        statuses(&s5(Some("escalated")))[0].2,
        StaleStatus::Escalated
    );
    // Acknowledged and escalated for the same version (e.g. after a merge): acknowledged; the
    // leftover escalation is inert (no question on the entry).
    let mut f = files(Some("escalated"));
    f.insert(
        "plumb.acks".into(),
        files(Some("acked-after-escalation"))["plumb.acks"].clone(),
    );
    assert_eq!(
        statuses(&corpus_from_files(&f)),
        [(
            DEPENDENT.into(),
            DEPENDENCY.into(),
            StaleStatus::Acknowledged,
            None
        )]
    );
    // The dependent updated: updated, whatever else exists.
    let mut f = files(Some("escalated"));
    let archiving = f["procedures/archiving.md"].replace(
        "set their retention to 7 years",
        "set their retention to 5 years",
    );
    f.insert("procedures/archiving.md".into(), archiving);
    assert_eq!(
        statuses(&corpus_from_files(&f)),
        [(
            DEPENDENT.into(),
            DEPENDENCY.into(),
            StaleStatus::Updated,
            None
        )]
    );
}

/// Scenario 7 and FR-002: refusals with stable codes, writing nothing.
#[test]
fn pair_refusals() {
    let c = s5(None);
    for q in ["", "   ", "\n\t"] {
        assert_eq!(refused_code(&escalate_pair(&c, &pair_req(q))), "question");
    }
    // Not stale: step 2 depends on #storage, which did not change.
    let run = escalate_pair(
        &c,
        &PairRequest {
            dependent: "proc-archiving#step-2",
            dependency: "rule-retention#storage",
            origin: None,
            question: "Q?",
        },
    );
    assert_eq!(refused_code(&run), "not-stale");
    // No lock: nothing can be stale.
    let mut f = files(None);
    f.remove("plumb.lock");
    assert_eq!(
        refused_code(&escalate_pair(&corpus_from_files(&f), &pair_req("Q?"))),
        "not-stale"
    );
    // Already escalated, acknowledged, updated: not unresolved.
    assert_eq!(
        refused_code(&escalate_pair(&s5(Some("escalated")), &pair_req("Q?"))),
        "not-unresolved"
    );
    assert_eq!(
        refused_code(&escalate_pair(
            &s5(Some("acked-after-escalation")),
            &pair_req("Q?")
        )),
        "not-unresolved"
    );
    let mut f = files(None);
    let archiving = f["procedures/archiving.md"].replace("7 years", "5 years");
    f.insert("procedures/archiving.md".into(), archiving);
    assert_eq!(
        refused_code(&escalate_pair(&corpus_from_files(&f), &pair_req("Q?"))),
        "not-unresolved"
    );
    // Deleted dependency: the `## Period` section is removed from the rule.
    let mut f = files(None);
    let retention = f["rules/retention.md"].clone();
    let start = retention.find("## Period").unwrap();
    let end = retention.find("## Storage").unwrap();
    f.insert(
        "rules/retention.md".into(),
        format!("{}{}", &retention[..start], &retention[end..]),
    );
    assert_eq!(
        refused_code(&escalate_pair(&corpus_from_files(&f), &pair_req("Q?"))),
        "deleted-dependency"
    );
    // A conflicting escalations file cannot be rewritten.
    let mut f = files(Some("escalated"));
    f.insert(
        "plumb.escalations".into(),
        format!(
            "{HEADER}{}{}",
            pair_line(BASE_FP, "A?"),
            pair_line(BASE_FP, "B?")
        ),
    );
    assert_eq!(
        refused_code(&escalate_pair(&corpus_from_files(&f), &pair_req("Q?"))),
        "conflict"
    );
}

/// The `passed-on-origins` fixture (002 US3): base locked, `v2` applied (both origins
/// changed), and `rule-i#s` acknowledged on each origin, so `proc-x#step-1` has two passed-on
/// pairs on `rule-i#s`, one per origin.
fn two_origins() -> Corpus {
    let mut files = layered_files("passed-on-origins/base", None);
    files.remove("README.md");
    let lock = plumb_core::lockfile::render(&corpus_from_files(&files));
    let v2 = layered_files("passed-on-origins/changes/v2/files", None);
    files.extend(v2);
    files.insert("plumb.lock".into(), lock);
    let mut c = corpus_from_files(&files);
    for origin in ["rule-o1#s", "rule-o2#s"] {
        let run = plumb_core::acks::ack(
            &c,
            &plumb_core::acks::AckRequest {
                dependent: "rule-i#s",
                dependency: origin,
                origin: None,
                reason: "Its own text still holds.",
                caveat: None,
            },
        );
        assert_eq!(run.result.refused, None);
        c = run.plan().apply(&c);
    }
    c
}

/// FR-022, `ambiguous-origin`: a passed-on pair is escalated with `--origin`; the entry records
/// the origin and the origin's current fingerprint (those of the passed-on pair), the pair
/// becomes `escalated` while the other origin's pair stays `unresolved`, and acknowledging the
/// escalated pair removes its escalation in the same write (FR-007).
#[test]
fn escalating_a_passed_on_pair() {
    let c = two_origins();
    let req = |origin: Option<&'static str>| PairRequest {
        dependent: "proc-x#step-1",
        dependency: "rule-i#s",
        origin,
        question: "Does the reminder state the new interest rate?",
    };
    assert_eq!(
        refused_code(&escalate_pair(&c, &req(None))),
        "ambiguous-origin"
    );
    assert_eq!(
        refused_code(&escalate_pair(&c, &req(Some("rule-o3#s")))),
        "not-stale"
    );
    let run = escalate_pair(&c, &req(Some("rule-o2#s")));
    assert_eq!(run.result.refused, None);
    let pair = stale(&c)
        .result
        .entries
        .into_iter()
        .find(|e| {
            e.passed_on
                .as_ref()
                .is_some_and(|p| p.origin == addr("rule-o2#s"))
        })
        .unwrap();
    let p = pair.passed_on.clone().unwrap();
    assert_eq!(p.reviewed, addr("rule-i#s"));
    let escalated = vec![Escalation::Pair(PairEscalation {
        dependent: addr("proc-x#step-1"),
        dependency: addr("rule-i#s"),
        fp: pair.current_fp.clone(),
        origin: Some(addr("rule-o2#s")),
        origin_fp: Some(p.origin_fp.clone()),
        question: "Does the reminder state the new interest rate?".into(),
    })];
    assert_eq!(run.result.added, escalated);
    let after = run.plan.apply(&c);
    let got: Vec<(String, StaleStatus, Option<String>)> = stale(&after)
        .result
        .entries
        .into_iter()
        .filter(|e| e.dependent == addr("proc-x#step-1"))
        .map(|e| {
            (
                e.passed_on.unwrap().origin.to_string(),
                e.status,
                e.question,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("rule-o1#s".into(), StaleStatus::Unresolved, None),
            (
                "rule-o2#s".into(),
                StaleStatus::Escalated,
                Some("Does the reminder state the new interest rate?".into())
            ),
        ]
    );
    // Already escalated for this version.
    assert_eq!(
        refused_code(&escalate_pair(&after, &req(Some("rule-o2#s")))),
        "not-unresolved"
    );
    // A direct escalation with the same (dependent, dependency, fp) never applies to it.
    let mut direct = after.clone();
    direct.set_escalations(&format!(
        "{HEADER}{{\"dependent\":\"proc-x#step-1\",\"dependency\":\"rule-i#s\",\"fp\":\"{}\",\"question\":\"Q?\"}}\n",
        pair.current_fp
    ));
    assert!(
        stale(&direct)
            .result
            .entries
            .iter()
            .all(|e| e.status != StaleStatus::Escalated)
    );
    // Acknowledging the escalated passed-on pair removes its escalation (FR-007).
    let run = plumb_core::acks::ack(
        &after,
        &plumb_core::acks::AckRequest {
            dependent: "proc-x#step-1",
            dependency: "rule-i#s",
            origin: Some("rule-o2#s"),
            reason: "The user decided: the reminder states no rate.",
            caveat: None,
        },
    );
    assert_eq!(run.result.refused, None);
    assert_eq!(run.result.removed_escalations, escalated);
    assert_eq!(run.escalations.as_deref(), Some(HEADER));
    assert_eq!(
        run.result.added[0].origin_fp.as_deref(),
        Some(p.origin_fp.as_str())
    );
}

/// Scenario 5 and FR-007: acknowledging the escalated pair removes its escalation entry in the
/// same write; the result reaches exactly the `acked-after-escalation` variant.
#[test]
fn ack_removes_the_matching_escalation() {
    let c = s5(Some("escalated"));
    let want = files(Some("acked-after-escalation"));
    let reason = "The user decided: archive records stay 7 years, stricter than the rule's minimum; step 1 stays as written.";
    let run = plumb_core::acks::ack(
        &c,
        &plumb_core::acks::AckRequest {
            dependent: DEPENDENT,
            dependency: DEPENDENCY,
            origin: None,
            reason,
            caveat: None,
        },
    );
    assert_eq!(run.result.refused, None);
    assert_eq!(run.result.removed_escalations, [pair_entry(FP, Q_PAIR)]);
    assert_eq!(run.text.as_deref(), Some(want["plumb.acks"].as_str()));
    assert_eq!(run.escalations.as_deref(), Some(HEADER));
    let plan = run.plan();
    let names: Vec<String> = plan.entries().iter().map(|e| e.path.to_string()).collect();
    assert_eq!(names, ["plumb.acks", "plumb.escalations"]);
    let after = plan.apply(&c);
    assert_eq!(statuses(&after)[0].2, StaleStatus::Acknowledged);
    // An ack of a pair without an escalation does not touch the escalations file.
    let run = plumb_core::acks::ack(
        &s5(None),
        &plumb_core::acks::AckRequest {
            dependent: DEPENDENT,
            dependency: DEPENDENCY,
            origin: None,
            reason,
            caveat: None,
        },
    );
    assert!(run.result.removed_escalations.is_empty());
    assert_eq!(run.escalations, None);
}

/// Scenario 6 and FR-003: the dependency changed again, so the escalation (recorded for the
/// 5-year version) no longer applies and the pair is unresolved; prune removes the entry.
#[test]
fn dependency_change_makes_the_escalation_inert() {
    let c = s5(Some("dependency-changed-again"));
    let s = stale(&c);
    assert_eq!(s.result.entries.len(), 1);
    let e = &s.result.entries[0];
    assert_eq!(
        (e.status, e.question.as_deref()),
        (StaleStatus::Unresolved, None)
    );
    assert_eq!(
        (e.baseline_fp.as_str(), e.current_fp.as_str()),
        (BASE_FP, FP_AGAIN)
    );
    // It can be escalated again for the new version.
    let run = escalate_pair(&c, &pair_req("Six years now?"));
    assert_eq!(run.result.added, [pair_entry(FP_AGAIN, "Six years now?")]);
    let run = prune(&c);
    assert_eq!(run.result.refused, None);
    assert_eq!(run.result.pruned, [pair_entry(FP, Q_PAIR)]);
    assert_eq!(run.plan.escalations.as_deref(), Some(HEADER));
}

/// Scenario 9 (FR-004a): escalating a finding in a touched file; refusals `no-finding`,
/// `untouched`, `already-escalated`, `question`.
#[test]
fn finding_escalation_and_refusals() {
    let mut f = files(Some("finding-escalated"));
    f.insert(
        "plumb.escalations".into(),
        format!("{HEADER}{}", pair_line(FP, Q_PAIR)),
    );
    let c = corpus_from_files(&f);
    let req = |value: &'static str, question: &'static str| FindingRequest {
        path: "procedures/disputes.md",
        rule: "constraint.min",
        value,
        question,
    };
    let run = escalate_finding(&c, &req("0", Q_FINDING));
    assert_eq!(run.result.refused, None);
    assert_eq!(run.result.added, [finding_entry()]);
    assert_eq!(
        run.plan.escalations.as_deref(),
        Some(format!("{HEADER}{}{}", pair_line(FP, Q_PAIR), finding_line()).as_str())
    );
    assert_eq!(
        run.plan.escalations.unwrap(),
        files(Some("finding-escalated"))["plumb.escalations"]
    );
    assert_eq!(
        refused_code(&escalate_finding(&c, &req("0", " "))),
        "question"
    );
    assert_eq!(
        refused_code(&escalate_finding(&c, &req("1", "Q?"))),
        "no-finding"
    );
    assert_eq!(
        refused_code(&escalate_finding(
            &c,
            &FindingRequest {
                rule: "constraint.max",
                ..req("0", "Q?")
            }
        )),
        "no-finding"
    );
    assert_eq!(
        refused_code(&escalate_finding(
            &s5(Some("finding-escalated")),
            &req("0", "Q?")
        )),
        "already-escalated"
    );
    // A finding in an untouched file: def-grace-period deleted, so the files that reference it
    // (unchanged since the lock) have `ref.deleted-target` findings that block nothing.
    let mut f = files(None);
    f.remove("definitions/grace-period.md");
    let c = corpus_from_files(&f);
    let run = escalate_finding(
        &c,
        &FindingRequest {
            path: "procedures/dunning.md",
            rule: "ref.deleted-target",
            value: "def-grace-period",
            question: "Q?",
        },
    );
    assert_eq!(refused_code(&run), "untouched");
}

/// FR-004b: an escalated finding is still a finding; validation shows the question and its
/// counts are unchanged.
#[test]
fn escalated_finding_stays_a_finding() {
    let with = plumb_core::validate::validate(&s5(Some("finding-escalated")));
    let mut f = files(Some("finding-escalated"));
    f.insert("plumb.escalations".into(), HEADER.into());
    let without = plumb_core::validate::validate(&corpus_from_files(&f));
    assert_eq!(with.result.counts, without.result.counts);
    assert_eq!(with.result.findings.len(), 1);
    let finding = &with.result.findings[0];
    assert_eq!(
        (
            finding.path.as_str(),
            finding.rule.as_str(),
            finding.value.as_str()
        ),
        ("procedures/disputes.md", "constraint.min", "0")
    );
    assert_eq!(finding.escalation_question.as_deref(), Some(Q_FINDING));
    assert_eq!(without.result.findings[0].escalation_question, None);
}

/// Conflicting finding escalations (same key, different questions) resolve like pairs: the
/// smallest question, whatever the file order.
#[test]
fn finding_conflict_takes_the_smallest_question() {
    let line = |q: &str| {
        format!(
            "{{\"finding\":{{\"path\":\"procedures/disputes.md\",\"rule\":\"constraint.min\",\"value\":\"0\"}},\"question\":\"{q}\"}}\n"
        )
    };
    for text in [
        format!("{HEADER}{}{}", line("B?"), line("A?")),
        format!("{HEADER}{}{}", line("A?"), line("B?")),
    ] {
        let mut f = files(Some("finding-escalated"));
        f.insert("plumb.escalations".into(), text);
        let v = plumb_core::validate::validate(&corpus_from_files(&f));
        let q: Vec<Option<&str>> = v
            .result
            .findings
            .iter()
            .filter(|f| f.rule.as_str() == "constraint.min")
            .map(|f| f.escalation_question.as_deref())
            .collect();
        assert_eq!(q, [Some("A?")]);
    }
}

/// Scenario 10: the escalation expires when its finding is gone, and a finding with a different
/// value is not covered.
#[test]
fn finding_escalation_expires() {
    // Fixed: disputes.md now carries out a rule; the finding is gone, prune removes the entry.
    let mut f = files(Some("finding-escalated"));
    let disputes = f["procedures/disputes.md"].replace(
        "<!-- plumb:anchor step-1 -->\n",
        "<!-- plumb:anchor step-1 -->\n<!-- plumb:requires rule-reminders -->\n",
    );
    f.insert("procedures/disputes.md".into(), disputes);
    let c = corpus_from_files(&f);
    assert!(
        plumb_core::validate::validate(&c)
            .result
            .findings
            .is_empty()
    );
    let run = prune(&c);
    assert_eq!(run.result.pruned, [finding_entry()]);
    // The pair escalation still applies and is kept.
    assert_eq!(
        run.plan.escalations.as_deref(),
        Some(format!("{HEADER}{}", pair_line(FP, Q_PAIR)).as_str())
    );
    // A different value: an escalation for an unknown target `rule-disputes` does not cover
    // the finding for `rule-dispute`.
    let mut f = files(Some("finding-escalated"));
    let disputes = f["procedures/disputes.md"].replace(
        "<!-- plumb:anchor step-1 -->\n",
        "<!-- plumb:anchor step-1 -->\n<!-- plumb:requires rule-dispute -->\n",
    );
    f.insert("procedures/disputes.md".into(), disputes);
    f.insert(
        "plumb.escalations".into(),
        format!(
            "{HEADER}{}{}{}",
            pair_line(FP, Q_PAIR),
            finding_line(),
            "{\"finding\":{\"path\":\"procedures/disputes.md\",\"rule\":\"ref.unknown-target\",\"value\":\"rule-disputes\"},\"question\":\"Q?\"}\n"
        ),
    );
    let findings = plumb_core::validate::validate(&corpus_from_files(&f))
        .result
        .findings;
    let keys: Vec<(&str, &str, Option<&str>)> = findings
        .iter()
        .map(|f| {
            (
                f.rule.as_str(),
                f.value.as_str(),
                f.escalation_question.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("constraint.min", "0", Some(Q_FINDING)),
            ("ref.unknown-target", "rule-dispute", None)
        ]
    );
}

/// FR-006: prune keeps every entry that applies and needs a lock; normalize restores the
/// canonical form after a union merge and refuses conflicts.
#[test]
fn prune_and_normalize() {
    let c = s5(Some("finding-escalated"));
    let run = prune(&c);
    assert_eq!(run.result.refused, None);
    assert!(run.result.pruned.is_empty());
    assert!(run.plan.is_empty());
    let mut f = files(Some("escalated"));
    f.remove("plumb.lock");
    assert_eq!(refused_code(&prune(&corpus_from_files(&f))), "no-lock");
    // An acknowledged pair's leftover escalation (after a merge) is inert and pruned.
    let mut f = files(Some("escalated"));
    f.insert(
        "plumb.acks".into(),
        files(Some("acked-after-escalation"))["plumb.acks"].clone(),
    );
    assert_eq!(
        prune(&corpus_from_files(&f)).result.pruned,
        [pair_entry(FP, Q_PAIR)]
    );
    // Scenario 8: two branches' union merge (unsorted, duplicated) → canonical.
    let mut f = files(Some("finding-escalated"));
    f.insert(
        "plumb.escalations".into(),
        format!(
            "{HEADER}{}{HEADER}{}{}",
            finding_line(),
            pair_line(FP, Q_PAIR),
            finding_line()
        ),
    );
    let run = normalize(&corpus_from_files(&f));
    assert!(run.result.normalized);
    assert_eq!(
        run.plan.escalations.as_deref(),
        Some(format!("{HEADER}{}{}", pair_line(FP, Q_PAIR), finding_line()).as_str())
    );
    // Already canonical: nothing to write.
    let run = normalize(&s5(Some("finding-escalated")));
    assert!(!run.result.normalized && run.plan.is_empty());
    // Conflict: same key, different questions.
    let mut f = files(None);
    f.insert(
        "plumb.escalations".into(),
        format!("{HEADER}{}{}", pair_line(FP, "A?"), pair_line(FP, "B?")),
    );
    assert_eq!(refused_code(&normalize(&corpus_from_files(&f))), "conflict");
}

/// FR-055 (T025, unit level): renamed dependents, dependencies and origins; a finding path
/// follows a moved file; a collision with a different question is an error.
#[test]
fn rename_rewrites_entries() {
    let text = format!(
        "{HEADER}{}{}",
        "{\"dependent\":\"proc-a#s\",\"dependency\":\"rule-b#x\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"origin\":\"rule-b\",\"origin_fp\":\"80523bdfeee83914e13edfbcf96ed2ae\",\"question\":\"Q1\"}\n",
        "{\"finding\":{\"path\":\"rules/b.md\",\"rule\":\"constraint.min\",\"value\":\"0\"},\"question\":\"Q2\"}\n"
    );
    let map = |a: &Address| {
        (a.doc_id() == "rule-b").then(|| match a.anchor() {
            None => addr("rule-c"),
            Some(x) => addr(&format!("rule-c#{x}")),
        })
    };
    let (from, to) = (
        RelPath::new("rules/b.md").unwrap(),
        RelPath::new("rules/c.md").unwrap(),
    );
    assert_eq!(
        rename_in_escalations(&text, &map, Some((&from, &to))).unwrap(),
        Some(format!(
            "{HEADER}{}{}",
            "{\"dependent\":\"proc-a#s\",\"dependency\":\"rule-c#x\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"origin\":\"rule-c\",\"origin_fp\":\"80523bdfeee83914e13edfbcf96ed2ae\",\"question\":\"Q1\"}\n",
            "{\"finding\":{\"path\":\"rules/c.md\",\"rule\":\"constraint.min\",\"value\":\"0\"},\"question\":\"Q2\"}\n"
        ))
    );
    // Without a move the finding path stays.
    let out = rename_in_escalations(&text, &map, None).unwrap().unwrap();
    assert!(out.contains("\"path\":\"rules/b.md\""), "{out}");
    assert_eq!(rename_in_escalations(&text, &|_| None, None).unwrap(), None);
    let clash = format!(
        "{HEADER}{}{}",
        "{\"dependent\":\"proc-a\",\"dependency\":\"rule-b\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"question\":\"Q1\"}\n",
        "{\"dependent\":\"proc-a\",\"dependency\":\"rule-c\",\"fp\":\"26106feedd8686021f00a3d291494085\",\"question\":\"Q2\"}\n"
    );
    assert!(rename_in_escalations(&clash, &map, None).is_err());
}
