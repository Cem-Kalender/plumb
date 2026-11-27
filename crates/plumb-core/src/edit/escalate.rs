//! `plumb escalate` (002 FR-001–FR-007, FR-055; contracts/cli.md "New commands"): the edit plans
//! that add, prune and normalize `plumb.escalations`, and its rewrite for `rename-id`. The core
//! never writes; the CLI applies [`EscalateRun::plan`] with the shared atomic writer.
//!
//! Refusal codes (`result.refused.code`, stable): `question`, `not-stale`, `not-unresolved`,
//! `deleted-dependency`, `ambiguous-origin`, `no-finding`, `untouched`, `already-escalated`,
//! `no-lock`, `conflict`, `malformed`. A refusal writes nothing.

use std::collections::BTreeMap;

use serde::Serialize;

use super::EditPlan;
use crate::escalations::{
    Escalation, EscalationKey, FindingEscalation, FindingKey, PairEscalation, entries, finding_key,
    normalized, read_escalations, render_escalations, writable,
};
use crate::model::{Address, RelPath};
use crate::stale::{DELETED, PairChoice, StaleStatus, select_pair};
use crate::{Corpus, InputError};

/// Why an `escalate` operation was refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct EscalateRefusal {
    pub code: &'static str,
    pub message: String,
}

/// The `result` of `escalate` (002 contracts/output-json.md).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct EscalateResult {
    pub added: Vec<Escalation>,
    pub pruned: Vec<Escalation>,
    /// `plumb.escalations` was rewritten into canonical form (`--normalize`).
    pub normalized: bool,
    pub refused: Option<EscalateRefusal>,
}

/// An `escalate` run: the result, the plan (only `plumb.escalations`, only when it changes) and
/// the input state.
#[derive(Clone, Debug)]
pub struct EscalateRun {
    pub result: EscalateResult,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

fn run(corpus: &Corpus, result: EscalateResult, text: Option<String>) -> EscalateRun {
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    EscalateRun {
        complete: corpus.input_errors.is_empty(),
        result,
        plan: EditPlan {
            escalations: text,
            ..EditPlan::default()
        },
        errors,
    }
}

fn refuse(corpus: &Corpus, code: &'static str, message: String) -> EscalateRun {
    run(
        corpus,
        EscalateResult {
            refused: Some(EscalateRefusal { code, message }),
            ..EscalateResult::default()
        },
        None,
    )
}

/// The file must be rewritable canonically (no malformed lines, no conflicts) before any write.
fn check_writable(corpus: &Corpus) -> Result<(), Box<EscalateRun>> {
    match corpus.escalations.as_deref().map(writable) {
        Some(Err(e)) => Err(Box::new(refuse(corpus, e.code, e.message))),
        _ => Ok(()),
    }
}

fn question_missing(corpus: &Corpus, question: &str) -> Option<EscalateRun> {
    question.trim().is_empty().then(|| {
        refuse(
            corpus,
            "question",
            "a non-empty --question is required: ask the user exactly what they must decide".into(),
        )
    })
}

/// `entries` plus `new`, canonical.
fn with(corpus: &Corpus, new: &Escalation) -> String {
    let existing = entries(corpus);
    render_escalations(existing.iter().chain(std::iter::once(new)))
}

/// What to escalate: a stale pair (FR-001).
pub struct PairRequest<'a> {
    pub dependent: &'a str,
    pub dependency: &'a str,
    /// Selects a passed-on pair by its origin (FR-022).
    pub origin: Option<&'a str>,
    pub question: &'a str,
}

/// `plumb escalate <dependent> --on <dependency> [--origin <address>] --question <text>`
/// (FR-001–FR-003): refuse an empty question, a pair that is not currently `unresolved` against
/// the committed lock (no lock, not stale, acknowledged, updated, already escalated), a deleted
/// dependency, or several origins without `--origin`; otherwise add the entry with the
/// dependency's current fingerprint (and the origin's, for a passed-on pair).
pub fn escalate_pair(corpus: &Corpus, req: &PairRequest<'_>) -> EscalateRun {
    if let Some(r) = question_missing(corpus, req.question) {
        return r;
    }
    let parse = |s: &str| Address::parse(s);
    let (Some(dependent), Some(dependency)) = (parse(req.dependent), parse(req.dependency)) else {
        return refuse(
            corpus,
            "not-stale",
            "the dependent and the dependency must be addresses `<id>[#<anchor>]`".into(),
        );
    };
    let origin = match req.origin.map(parse) {
        None => None,
        Some(Some(o)) => Some(o),
        Some(None) => {
            return refuse(
                corpus,
                "not-stale",
                "--origin must be an address `<id>[#<anchor>]`".into(),
            );
        }
    };
    if let Err(r) = check_writable(corpus) {
        return *r;
    }
    let Some(lock) = &corpus.lock else {
        return refuse(
            corpus,
            "not-stale",
            "there is no plumb.lock, so nothing is stale; nothing to escalate (run plumb lock first)"
                .into(),
        );
    };
    let parsed = corpus.parse();
    let pairs = crate::stale::pairs(corpus, &parsed, lock);
    let entry = match select_pair(&pairs, &dependent, &dependency, origin.as_ref()) {
        PairChoice::Found(e) => e,
        PairChoice::NotStale => {
            return refuse(
                corpus,
                "not-stale",
                match &origin {
                    None => format!(
                        "`{dependent}` is not stale against `{dependency}`: either it does not hard-depend on it, or `{dependency}` has not changed since the last lock"
                    ),
                    Some(o) => format!(
                        "`{dependent}` has no stale pair on `{dependency}` with origin `{o}`"
                    ),
                },
            );
        }
        PairChoice::AmbiguousOrigin(origins) => {
            let list: Vec<&str> = origins.iter().map(|o| o.as_str()).collect();
            return refuse(
                corpus,
                "ambiguous-origin",
                format!(
                    "`{dependent}` is stale on `{dependency}` for several origins ({}); name one with --origin",
                    list.join(", ")
                ),
            );
        }
    };
    match entry.status {
        StaleStatus::Unresolved if entry.current_fp == DELETED => refuse(
            corpus,
            "deleted-dependency",
            format!(
                "`{dependency}` was deleted; update or remove the reference in `{dependent}` instead of escalating"
            ),
        ),
        StaleStatus::Unresolved => {
            let new = Escalation::Pair(PairEscalation {
                dependent,
                dependency,
                fp: entry.current_fp.clone(),
                origin: entry.passed_on.as_ref().map(|p| p.origin.clone()),
                origin_fp: entry.passed_on.as_ref().map(|p| p.origin_fp.clone()),
                question: req.question.to_string(),
            });
            let text = with(corpus, &new);
            run(
                corpus,
                EscalateResult {
                    added: vec![new],
                    ..EscalateResult::default()
                },
                Some(text),
            )
        }
        status => refuse(
            corpus,
            "not-unresolved",
            format!(
                "`{dependent}` on `{dependency}` is {}, not unresolved; only an unresolved pair can be escalated",
                match status {
                    StaleStatus::Escalated => "already escalated for this version",
                    StaleStatus::Acknowledged => "acknowledged for this version",
                    _ => "updated since the last lock",
                }
            ),
        ),
    }
}

/// What to escalate: a finding (FR-004a). `path` is corpus-relative.
pub struct FindingRequest<'a> {
    pub path: &'a str,
    pub rule: &'a str,
    pub value: &'a str,
    pub question: &'a str,
}

/// `plumb escalate --finding <path> --rule <rule> --value <value> --question <text>`
/// (FR-004a): refuse an empty question, a key with no current finding, a finding only in an
/// untouched file (it blocks nothing), or a key that is already escalated; otherwise add the
/// entry. Validation results never change (FR-004b).
pub fn escalate_finding(corpus: &Corpus, req: &FindingRequest<'_>) -> EscalateRun {
    if let Some(r) = question_missing(corpus, req.question) {
        return r;
    }
    let key = FindingKey {
        path: match RelPath::new(req.path) {
            Ok(p) => p,
            Err(_) => {
                return refuse(
                    corpus,
                    "no-finding",
                    format!("`{}` is not a corpus path", req.path),
                );
            }
        },
        rule: req.rule.to_string(),
        value: req.value.to_string(),
    };
    if let Err(r) = check_writable(corpus) {
        return *r;
    }
    let shown = format!("{} {} [{}]", key.path, key.rule, key.value);
    let c = crate::completion::completion(corpus);
    let touched = c
        .findings
        .iter()
        .chain(&c.escalated_findings)
        .any(|f| finding_key(f) == key);
    if !touched {
        let untouched = c.untouched.iter().any(|f| finding_key(f) == key);
        return if untouched {
            refuse(
                corpus,
                "untouched",
                format!(
                    "the finding {shown} is in a file you did not change since the last lock, so it does not block finishing; nothing to escalate (plumb validate and CI still report it)"
                ),
            )
        } else {
            refuse(
                corpus,
                "no-finding",
                format!(
                    "no current finding has path `{}`, rule `{}` and value `{}` (see plumb validate)",
                    key.path, key.rule, key.value
                ),
            )
        };
    }
    if entries(corpus)
        .iter()
        .any(|e| matches!(e, Escalation::Finding(f) if f.finding == key))
    {
        return refuse(
            corpus,
            "already-escalated",
            format!("the finding {shown} is already escalated"),
        );
    }
    let new = Escalation::Finding(FindingEscalation {
        finding: key,
        question: req.question.to_string(),
    });
    let text = with(corpus, &new);
    run(
        corpus,
        EscalateResult {
            added: vec![new],
            ..EscalateResult::default()
        },
        Some(text),
    )
}

/// `plumb escalate --prune` (FR-006): remove exactly the entries that no longer apply. A pair
/// entry applies while it escalates a pair against the committed lock (its fingerprints are
/// current and the pair is neither updated nor acknowledged); a finding entry applies while a
/// finding with its key exists (anywhere, so validation output never changes). Removing an
/// entry that does not apply never changes a staleness or validation result. Refused without a
/// lock (`no-lock`).
pub fn prune(corpus: &Corpus) -> EscalateRun {
    if let Err(r) = check_writable(corpus) {
        return *r;
    }
    let Some(lock) = &corpus.lock else {
        return refuse(
            corpus,
            "no-lock",
            "there is no plumb.lock to compare escalations with; run plumb lock first".into(),
        );
    };
    let parsed = corpus.parse();
    let pairs = crate::stale::pairs(corpus, &parsed, lock);
    let mut applying: BTreeMap<EscalationKey<'_>, ()> = BTreeMap::new();
    for e in pairs.iter().filter(|e| e.status == StaleStatus::Escalated) {
        crate::work::lookup(applying.len());
        applying.insert(crate::escalations::pair_key(e), ());
    }
    let findings = crate::validate::validate_parsed(corpus, &parsed)
        .result
        .findings;
    let mut existing: BTreeMap<FindingKey, ()> = BTreeMap::new();
    for f in &findings {
        crate::work::lookup(existing.len());
        existing.insert(finding_key(f), ());
    }
    let (mut kept, mut pruned) = (Vec::new(), Vec::new());
    for e in entries(corpus) {
        crate::work::lookup(applying.len() + existing.len());
        let applies = match &e {
            Escalation::Pair(_) => applying.contains_key(&e.key()),
            Escalation::Finding(f) => existing.contains_key(&f.finding),
        };
        if applies {
            kept.push(e);
        } else {
            pruned.push(e);
        }
    }
    pruned.sort();
    pruned.dedup();
    let text = (!pruned.is_empty()).then(|| render_escalations(&kept));
    run(
        corpus,
        EscalateResult {
            pruned,
            ..EscalateResult::default()
        },
        text,
    )
}

/// `plumb escalate --normalize` (FR-006): rewrite `plumb.escalations` canonically. Refused on
/// conflicts or malformed lines; `normalized` is false (and nothing is written) when it is
/// already canonical or absent.
pub fn normalize(corpus: &Corpus) -> EscalateRun {
    let Some(text) = corpus.escalations.as_deref() else {
        return run(corpus, EscalateResult::default(), None);
    };
    match normalized(text) {
        Err(e) => refuse(corpus, e.code, e.message),
        Ok(canonical) => {
            let changed = canonical != text;
            run(
                corpus,
                EscalateResult {
                    normalized: changed,
                    ..EscalateResult::default()
                },
                changed.then_some(canonical),
            )
        }
    }
}

/// `text` with every `dependent`, `dependency` and `origin` that `map` renames rewritten, and
/// every finding path equal to `moved.0` set to `moved.1` (a file that moved with its ID), in
/// canonical form; `Ok(None)` when no entry changes (FR-055). Malformed lines, conflicts, and a
/// rename that would make two entries conflict are errors: rename-id then writes nothing.
pub fn rename_in_escalations(
    text: &str,
    map: &dyn Fn(&Address) -> Option<Address>,
    moved: Option<(&RelPath, &RelPath)>,
) -> Result<Option<String>, String> {
    if let Err(e) = writable(text) {
        return Err(format!("{} (escalations.{})", e.message, e.code));
    }
    let mut changed = false;
    let renamed: Vec<Escalation> = read_escalations(text)
        .0
        .into_iter()
        .map(|(_, mut e)| {
            match &mut e {
                Escalation::Pair(p) => {
                    for x in [&mut p.dependent, &mut p.dependency]
                        .into_iter()
                        .chain(p.origin.as_mut())
                    {
                        if let Some(new) = map(x) {
                            *x = new;
                            changed = true;
                        }
                    }
                }
                Escalation::Finding(f) => {
                    if let Some((from, to)) = moved
                        && &f.finding.path == from
                    {
                        f.finding.path = to.clone();
                        changed = true;
                    }
                }
            }
            e
        })
        .collect();
    if !changed {
        return Ok(None);
    }
    let mut by_key: BTreeMap<EscalationKey<'_>, &str> = BTreeMap::new();
    for e in &renamed {
        match by_key.insert(e.key(), e.question()) {
            Some(other) if other != e.question() => {
                return Err(
                    "the rename would leave two escalations of the same item with different questions (escalations.conflict)"
                        .to_string(),
                );
            }
            _ => {}
        }
    }
    Ok(Some(render_escalations(&renamed)))
}
