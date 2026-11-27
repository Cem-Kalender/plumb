//! `plumb.escalations` (002 FR-001–FR-013; data-model.md `Escalation`; contracts/files.md;
//! research R3): the entry types, reading, canonical writing, normalization and the checks
//! behind the `escalations.*` findings.
//!
//! The file works exactly like `plumb.acks`: the header `{"plumb_escalations":1}` first and
//! once, then one entry per line. Pair entries have the keys `dependent`, `dependency`, `fp`,
//! `origin`?, `origin_fp`?, `question` in that order; finding entries `finding` (`path`, `rule`,
//! `value`), `question`. Canonical order: pair entries by (dependent, dependency, fp, origin,
//! origin_fp) with an absent origin first, then finding entries by (path, rule, value); exact
//! duplicates removed. Two entries with the same key and different questions conflict. Questions
//! are non-empty after trimming and stored as written.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::acks::{Malformed, is_hash};
use crate::model::{Address, RelPath};
use crate::stale::StaleEntry;
use crate::validate::finding::{Finding, RuleCode};
use crate::{Corpus, InputError, InputErrorKind};

/// The escalations file name (relative to the corpus root).
pub const ESCALATIONS_FILE: &str = "plumb.escalations";
const HEADER: &str = "{\"plumb_escalations\":1}";

/// A pair escalation (data-model.md `Escalation`, kind `Pair`). Field order is the key order of
/// the file and of JSON output; the derived order is the canonical sort.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PairEscalation {
    pub dependent: Address,
    pub dependency: Address,
    /// The dependency's fingerprint when escalated (32 lowercase hex chars).
    pub fp: String,
    /// Passed-on pairs only: the address whose change started the review chain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Address>,
    /// The origin's fingerprint when escalated; present exactly when `origin` is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_fp: Option<String>,
    /// Non-empty after trimming; stored as written.
    pub question: String,
}

/// The finding an escalation names: (path, rule, value).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct FindingKey {
    pub path: RelPath,
    /// A finding rule code (contracts/findings.md).
    pub rule: String,
    pub value: String,
}

/// A finding escalation (data-model.md `Escalation`, kind `Finding`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct FindingEscalation {
    pub finding: FindingKey,
    /// Non-empty after trimming; stored as written.
    pub question: String,
}

/// data-model.md `Escalation`. Pairs sort before findings. Serialized as the file line's object.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum Escalation {
    Pair(PairEscalation),
    Finding(FindingEscalation),
}

/// The key of an escalation: two entries with the same key and different questions conflict.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EscalationKey<'a> {
    Pair(
        &'a Address,
        &'a Address,
        &'a str,
        Option<&'a Address>,
        Option<&'a str>,
    ),
    Finding(&'a FindingKey),
}

fn json(v: &str) -> String {
    serde_json::to_string(v).expect("strings serialize")
}

impl PairEscalation {
    /// The escalation of a stale pair (select it with [`crate::passed_on::select`]): the
    /// dependency's current fingerprint and, for a passed-on pair, its origin and the origin's
    /// current fingerprint (FR-002, FR-022).
    pub fn for_entry(entry: &crate::stale::StaleEntry, question: &str) -> PairEscalation {
        let (origin, origin_fp) = entry
            .passed_on
            .as_ref()
            .map(|p| (p.origin.clone(), p.origin_fp.clone()))
            .unzip();
        PairEscalation {
            dependent: entry.dependent.clone(),
            dependency: entry.dependency.clone(),
            fp: entry.current_fp.clone(),
            origin,
            origin_fp,
            question: question.to_string(),
        }
    }
}

impl Escalation {
    pub fn key(&self) -> EscalationKey<'_> {
        match self {
            Escalation::Pair(p) => EscalationKey::Pair(
                &p.dependent,
                &p.dependency,
                &p.fp,
                p.origin.as_ref(),
                p.origin_fp.as_deref(),
            ),
            Escalation::Finding(f) => EscalationKey::Finding(&f.finding),
        }
    }

    pub fn question(&self) -> &str {
        match self {
            Escalation::Pair(p) => &p.question,
            Escalation::Finding(f) => &f.question,
        }
    }

    /// The entry's line: keys in the fixed order, absent keys omitted, no insignificant
    /// whitespace.
    pub fn line(&self) -> String {
        match self {
            Escalation::Pair(p) => {
                let mut out = format!(
                    "{{\"dependent\":{},\"dependency\":{},\"fp\":{}",
                    json(p.dependent.as_str()),
                    json(p.dependency.as_str()),
                    json(&p.fp)
                );
                if let Some(o) = &p.origin {
                    out.push_str(&format!(",\"origin\":{}", json(o.as_str())));
                }
                if let Some(o) = &p.origin_fp {
                    out.push_str(&format!(",\"origin_fp\":{}", json(o)));
                }
                out.push_str(&format!(",\"question\":{}}}", json(&p.question)));
                out
            }
            Escalation::Finding(f) => format!(
                "{{\"finding\":{{\"path\":{},\"rule\":{},\"value\":{}}},\"question\":{}}}",
                json(f.finding.path.as_str()),
                json(&f.finding.rule),
                json(&f.finding.value),
                json(&f.question)
            ),
        }
    }
}

const PAIR_KEYS: [&str; 6] = [
    "dependent",
    "dependency",
    "fp",
    "origin",
    "origin_fp",
    "question",
];

fn question(obj: &Map<String, Value>) -> Result<String, String> {
    match obj.get("question") {
        Some(Value::String(q)) if !q.trim().is_empty() => Ok(q.clone()),
        _ => Err("`question` must be non-empty text".into()),
    }
}

fn parse_pair(obj: &Map<String, Value>) -> Result<Escalation, String> {
    if let Some(k) = obj.keys().find(|k| !PAIR_KEYS.contains(&k.as_str())) {
        return Err(format!(
            "unknown key `{k}`; a pair entry has the keys {}",
            PAIR_KEYS.join(", ")
        ));
    }
    if ["dependent", "dependency", "fp", "question"]
        .iter()
        .any(|k| !obj.contains_key(*k))
    {
        return Err(
            "a pair entry has the keys dependent, dependency, fp and question, and optionally origin and origin_fp"
                .into(),
        );
    }
    let field = |k: &str| obj.get(k).and_then(Value::as_str);
    let (Some(dependent), Some(dependency)) = (
        field("dependent").and_then(Address::parse),
        field("dependency").and_then(Address::parse),
    ) else {
        return Err("`dependent` and `dependency` must be addresses".into());
    };
    let Some(fp) = field("fp").filter(|f| is_hash(f)) else {
        return Err("`fp` must be 32 lowercase hex characters".into());
    };
    if obj.contains_key("origin") != obj.contains_key("origin_fp") {
        return Err("`origin` and `origin_fp` must both be present or both be absent".into());
    }
    let (origin, origin_fp) = if obj.contains_key("origin") {
        let Some(origin) = field("origin").and_then(Address::parse) else {
            return Err("`origin` must be an address".into());
        };
        let Some(origin_fp) = field("origin_fp").filter(|f| is_hash(f)) else {
            return Err("`origin_fp` must be 32 lowercase hex characters".into());
        };
        (Some(origin), Some(origin_fp.to_string()))
    } else {
        (None, None)
    };
    Ok(Escalation::Pair(PairEscalation {
        dependent,
        dependency,
        fp: fp.to_string(),
        origin,
        origin_fp,
        question: question(obj)?,
    }))
}

fn parse_finding(obj: &Map<String, Value>) -> Result<Escalation, String> {
    if let Some(k) = obj
        .keys()
        .find(|k| !["finding", "question"].contains(&k.as_str()))
    {
        return Err(format!(
            "unknown key `{k}`; a finding entry has the keys finding, question"
        ));
    }
    let malformed_key =
        || "`finding` must be an object with exactly the keys path, rule, value".to_string();
    let Some(Value::Object(f)) = obj.get("finding") else {
        return Err(malformed_key());
    };
    let field = |k: &str| f.get(k).and_then(Value::as_str);
    let (true, Some(path), Some(rule), Some(value)) =
        (f.len() == 3, field("path"), field("rule"), field("value"))
    else {
        return Err(malformed_key());
    };
    let Ok(path) = RelPath::new(path) else {
        return Err("`path` must be a corpus-relative path".into());
    };
    if RuleCode::from_str_code(rule).is_none() {
        return Err("`rule` must be a finding rule code".into());
    }
    Ok(Escalation::Finding(FindingEscalation {
        finding: FindingKey {
            path,
            rule: rule.to_string(),
            value: value.to_string(),
        },
        question: question(obj)?,
    }))
}

/// One line: `Ok(None)` for the header, `Ok(Some(entry))` for an entry.
fn parse_line(raw: &str) -> Result<Option<Escalation>, String> {
    let obj: Map<String, Value> = match serde_json::from_str(raw) {
        Ok(Value::Object(o)) => o,
        _ => return Err("not a JSON object".into()),
    };
    if obj.contains_key("plumb_escalations") {
        return if obj.len() == 1 && obj["plumb_escalations"] == 1 {
            Ok(None)
        } else {
            Err(format!("unsupported header; expected {HEADER}"))
        };
    }
    if obj.contains_key("finding") {
        parse_finding(&obj).map(Some)
    } else {
        parse_pair(&obj).map(Some)
    }
}

/// Read `plumb.escalations`: the valid entries with their 1-based lines (in file order), and the
/// malformed lines (in line order). Blank lines are ignored.
pub fn read_escalations(text: &str) -> (Vec<(u32, Escalation)>, Vec<Malformed>) {
    let mut entries = Vec::new();
    let mut malformed = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = (i + 1) as u32;
        if raw.trim().is_empty() {
            continue;
        }
        match parse_line(raw) {
            Ok(Some(e)) => entries.push((line, e)),
            Ok(None) => {}
            Err(message) => malformed.push(Malformed {
                line,
                text: raw.to_string(),
                message,
            }),
        }
    }
    (entries, malformed)
}

/// The canonical text of `entries`: header, sorted (pairs, then findings), exact duplicates
/// removed. Conflicting entries (same key, different question) are all kept, so callers that
/// write must refuse conflicts first.
pub fn render_escalations<'a>(entries: impl IntoIterator<Item = &'a Escalation>) -> String {
    let mut v: Vec<&Escalation> = entries.into_iter().collect();
    v.sort();
    v.dedup();
    let mut out = format!("{HEADER}\n");
    for e in v {
        out.push_str(&e.line());
        out.push('\n');
    }
    out
}

/// Problems that keep `plumb.escalations` from its canonical form (validation, normalize).
#[derive(Clone, Debug, Default)]
pub struct EscalationsCheck {
    /// The first line that differs from the canonical form, if the (valid) lines are not
    /// canonical: unsorted, duplicated, header missing, misplaced or repeated.
    pub not_canonical: Option<u32>,
    /// Groups of lines (≥ 2) whose entries share a key but have different questions.
    pub conflicts: Vec<Vec<u32>>,
    pub malformed: Vec<Malformed>,
}

/// Check `text` against the canonical form. Malformed lines are reported on their own and left
/// out of the comparison; entries with the same key are compared by key only (file order kept).
pub fn check_escalations(text: &str) -> EscalationsCheck {
    let (entries, malformed) = read_escalations(text);
    let malformed_lines: BTreeSet<u32> = malformed.iter().map(|m| m.line).collect();
    let actual: Vec<(u32, &str)> = text
        .lines()
        .enumerate()
        .map(|(i, l)| ((i + 1) as u32, l))
        .filter(|(n, l)| !l.trim().is_empty() && !malformed_lines.contains(n))
        .collect();
    let mut sorted: Vec<&Escalation> = entries.iter().map(|(_, e)| e).collect();
    sorted.sort_by(|a, b| a.key().cmp(&b.key()));
    sorted.dedup();
    let mut canonical = vec![HEADER.to_string()];
    canonical.extend(sorted.iter().map(|e| e.line()));
    let not_canonical = actual
        .iter()
        .zip(canonical.iter().map(Some).chain(std::iter::repeat(None)))
        .find(|((_, a), c)| Some(&a.to_string()) != *c)
        .map(|((n, _), _)| *n)
        .or_else(|| {
            (actual.len() < canonical.len()).then(|| actual.last().map_or(1, |(n, _)| n + 1))
        });
    let mut by_key: BTreeMap<EscalationKey<'_>, Vec<(u32, &Escalation)>> = BTreeMap::new();
    for (line, e) in &entries {
        crate::work::lookup(by_key.len());
        by_key.entry(e.key()).or_default().push((*line, e));
    }
    let conflicts = by_key
        .into_values()
        .filter(|group| {
            group
                .iter()
                .any(|(_, e)| e.question() != group[0].1.question())
        })
        .map(|group| group.into_iter().map(|(l, _)| l).collect())
        .collect();
    EscalationsCheck {
        not_canonical,
        conflicts,
        malformed,
    }
}

/// Why `plumb.escalations` cannot be rewritten canonically. `code` is `malformed` or `conflict`
/// (contracts/cli.md escalate refusal codes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotWritable {
    pub code: &'static str,
    pub message: String,
}

/// Before any write: the file must be readable as a whole and free of conflicts, since the
/// canonical rewrite would drop malformed lines or keep conflicting ones.
pub fn writable(text: &str) -> Result<(), NotWritable> {
    let c = check_escalations(text);
    if let Some(m) = c.malformed.first() {
        return Err(NotWritable {
            code: "malformed",
            message: format!(
                "plumb.escalations line {} is malformed ({}); fix it by hand first",
                m.line, m.message
            ),
        });
    }
    if let Some(group) = c.conflicts.first() {
        let lines: Vec<String> = group.iter().map(ToString::to_string).collect();
        return Err(NotWritable {
            code: "conflict",
            message: format!(
                "plumb.escalations lines {} escalate the same item with different questions; delete one of them by hand, then run plumb escalate --normalize",
                lines.join(", ")
            ),
        });
    }
    Ok(())
}

/// The canonical form of `text` (FR-006 `escalate --normalize`). Refused on malformed lines or
/// conflicts.
pub fn normalized(text: &str) -> Result<String, NotWritable> {
    writable(text)?;
    let entries = read_escalations(text).0;
    Ok(render_escalations(entries.iter().map(|(_, e)| e)))
}

/// The input errors for malformed lines of `plumb.escalations` (exit 5, `complete: false`).
pub fn input_errors(text: &str) -> Vec<InputError> {
    read_escalations(text)
        .1
        .into_iter()
        .map(|m| InputError {
            path: ESCALATIONS_FILE.into(),
            kind: InputErrorKind::Escalations,
            line: Some(m.line),
            message: m.message,
        })
        .collect()
}

/// The valid escalations of the corpus (malformed lines are ignored).
pub fn entries(corpus: &Corpus) -> Vec<Escalation> {
    corpus
        .escalations
        .as_deref()
        .map(|t| read_escalations(t).0.into_iter().map(|(_, e)| e).collect())
        .unwrap_or_default()
}

/// The pair escalations, indexed by their full key (dependent, dependency, fp, origin,
/// origin_fp) → question: the one place where an escalation is matched to a stale pair, direct
/// or passed-on (002 FR-002–FR-004, FR-022). Conflicting entries (same key, different questions;
/// `escalations.conflict`) keep the smallest question, so the result never depends on file order.
#[derive(Debug, Default)]
pub struct PairIndex<'a> {
    map: BTreeMap<EscalationKey<'a>, &'a str>,
}

impl<'a> PairIndex<'a> {
    pub fn new(escalations: &'a [Escalation]) -> PairIndex<'a> {
        let mut map: BTreeMap<EscalationKey<'a>, &'a str> = BTreeMap::new();
        for e in escalations {
            if let Escalation::Pair(p) = e {
                crate::work::lookup(map.len());
                let q = map.entry(e.key()).or_insert(p.question.as_str());
                if p.question.as_str() < *q {
                    *q = p.question.as_str();
                }
            }
        }
        PairIndex { map }
    }

    /// The question of the escalation of (dependent, dependency) at the dependency's current
    /// fingerprint `fp` and, for a passed-on pair, at (origin, origin's current fingerprint).
    /// A direct escalation (no origin) never matches a passed-on pair and vice versa; a deleted
    /// dependency (`fp` = `deleted`) never matches a recorded fingerprint.
    pub fn question(
        &self,
        dependent: &Address,
        dependency: &Address,
        fp: &str,
        origin: Option<(&Address, &str)>,
    ) -> Option<&'a str> {
        crate::work::lookup(self.map.len());
        self.map
            .get(&EscalationKey::Pair(
                dependent,
                dependency,
                fp,
                origin.map(|o| o.0),
                origin.map(|o| o.1),
            ))
            .copied()
    }
}

/// The key an escalation of `entry` has: its dependency's current fingerprint and, for a
/// passed-on pair, the origin and the origin's current fingerprint (FR-003, FR-022).
pub fn pair_key(entry: &StaleEntry) -> EscalationKey<'_> {
    EscalationKey::Pair(
        &entry.dependent,
        &entry.dependency,
        &entry.current_fp,
        entry.passed_on.as_ref().map(|p| &p.origin),
        entry.passed_on.as_ref().map(|p| p.origin_fp.as_str()),
    )
}

/// The valid finding escalations, keyed (path, rule, value) → question. Conflicting entries
/// (same key, different questions; `escalations.conflict`) keep the smallest question, as
/// [`PairIndex`] does, so the result never depends on file order.
pub fn finding_index(escalations: &[Escalation]) -> BTreeMap<&FindingKey, &str> {
    let mut index: BTreeMap<&FindingKey, &str> = BTreeMap::new();
    for e in escalations {
        if let Escalation::Finding(f) = e {
            crate::work::lookup(index.len());
            let q = index.entry(&f.finding).or_insert(f.question.as_str());
            if f.question.as_str() < *q {
                *q = f.question.as_str();
            }
        }
    }
    index
}

/// Which escalations still apply (FR-006, FR-013): a pair entry while it escalates a pair
/// against the committed lock (`escalated_pairs` of the completion check: its fingerprints are
/// current and the pair is neither updated nor acknowledged); a finding entry while a finding
/// with its key exists anywhere (touched or not). Every other entry is inert: `plumb status`
/// lists it and `plumb escalate --prune` removes it, both through this one rule.
#[derive(Debug, Default)]
pub struct Applying<'a> {
    pairs: BTreeSet<EscalationKey<'a>>,
    findings: BTreeSet<FindingKey>,
}

impl<'a> Applying<'a> {
    /// `escalated_pairs`: the pairs whose status is `escalated`; `findings`: every finding of
    /// the corpus.
    pub fn new<'f>(
        escalated_pairs: &'a [StaleEntry],
        findings: impl IntoIterator<Item = &'f Finding>,
    ) -> Applying<'a> {
        let mut out = Applying::default();
        for e in escalated_pairs {
            crate::work::lookup(out.pairs.len());
            out.pairs.insert(pair_key(e));
        }
        for f in findings {
            crate::work::lookup(out.findings.len());
            out.findings.insert(finding_key(f));
        }
        out
    }

    /// Whether `e` still applies.
    pub fn applies(&self, e: &Escalation) -> bool {
        crate::work::lookup(self.pairs.len() + self.findings.len());
        match e {
            Escalation::Pair(_) => self.pairs.contains(&e.key()),
            Escalation::Finding(f) => self.findings.contains(&f.finding),
        }
    }
}

/// The key of a finding: (path, rule code, value) (FR-004a).
pub fn finding_key(f: &Finding) -> FindingKey {
    FindingKey {
        path: f.path.clone(),
        rule: f.rule.as_str().to_string(),
        value: f.value.clone(),
    }
}

/// Set `escalation_question` on every finding with an escalation for its key (FR-004b). The
/// findings themselves, their order and their counts never change.
pub fn annotate_findings(findings: &mut [Finding], escalations: &[Escalation]) {
    let index = finding_index(escalations);
    if index.is_empty() {
        return;
    }
    for f in findings.iter_mut() {
        crate::work::lookup(index.len());
        f.escalation_question = index.get(&finding_key(f)).map(|q| (*q).to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FP: &str = "26106feedd8686021f00a3d291494085";

    fn addr(s: &str) -> Address {
        Address::parse(s).unwrap()
    }

    /// Matching escalations (index build plus one lookup per pair) is linear: 4× the pairs and
    /// escalations cost at most 6× the counted work. Annotating findings likewise.
    #[test]
    fn pair_matching_work_is_linear() {
        let measure = |n: usize| {
            let escalations: Vec<Escalation> = (0..n)
                .map(|i| {
                    Escalation::Pair(PairEscalation {
                        dependent: addr(&format!("proc-{i:06}")),
                        dependency: addr("rule-b"),
                        fp: FP.into(),
                        origin: None,
                        origin_fp: None,
                        question: "Q?".into(),
                    })
                })
                .collect();
            let dependents: Vec<Address> = (0..n).map(|i| addr(&format!("proc-{i:06}"))).collect();
            let b = addr("rule-b");
            crate::work::take();
            let index = PairIndex::new(&escalations);
            assert!(
                dependents
                    .iter()
                    .all(|d| index.question(d, &b, FP, None) == Some("Q?"))
            );
            crate::work::take()
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }

    #[test]
    fn annotate_work_is_linear() {
        let measure = |n: usize| {
            let path = RelPath::new("a.md").unwrap();
            let mut findings: Vec<Finding> = (0..n)
                .map(|i| {
                    crate::validate::finding::Issue::new(
                        RuleCode::RefUnknownTarget,
                        1,
                        format!("rule-{i:06}"),
                        "m",
                        "f",
                    )
                    .at(&path)
                })
                .collect();
            let escalations: Vec<Escalation> = (0..n)
                .map(|i| {
                    Escalation::Finding(FindingEscalation {
                        finding: FindingKey {
                            path: path.clone(),
                            rule: "ref.unknown-target".into(),
                            value: format!("rule-{i:06}"),
                        },
                        question: "Q?".into(),
                    })
                })
                .collect();
            crate::work::take();
            annotate_findings(&mut findings, &escalations);
            let w = crate::work::take();
            assert!(findings.iter().all(|f| f.escalation_question.is_some()));
            w
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }
}
