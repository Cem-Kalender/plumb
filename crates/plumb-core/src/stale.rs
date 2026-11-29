//! Staleness (US3, FR-021–FR-023; data-model.md `StaleEntry`).
//!
//! A dependent is stale when the fingerprint of one of its *direct* hard dependencies differs
//! from the baseline lock, or the dependency was deleted (it is in the baseline but no longer
//! in the corpus). Staleness is not propagated. The baseline is the explicit `--baseline` lock
//! if given, otherwise the committed lock; with neither there is no baseline (exit 4).
//!
//! Status: `updated` when the dependent itself (the reference's source: a section, or the file
//! for a frontmatter reference) has a different fingerprint than in the baseline, or is not in
//! it; otherwise `acknowledged` when an acknowledgement for (dependent, dependency) records the
//! dependency's current fingerprint (FR-027), otherwise `unresolved`.
//!
//! A dependency that is new (not in the baseline) is never stale (FR-025d). Ambiguous
//! addresses are not graph nodes and are reported by validation, not here.
//!
//! 002: the status order is [`pair_status`] (FR-004): `updated`, then `acknowledged`, then
//! `escalated`, then `unresolved`. Only direct acknowledgements (without `origin`) apply to the
//! direct pairs computed here. After them, [`crate::passed_on`] adds the passed-on pairs (US3,
//! FR-020–FR-024) with `passed_on` set. The entry fields `question` and `caveat` are filled in
//! by the 002 stories. `requirements` is filled by [`pairs`], the one pipeline of stale, status
//! and the completion check (crate::requirements::fill_stale, FR-027): those of the origin for a
//! passed-on pair, else of the dependency. `change` (US2) is always present: every entry that
//! leaves the core passes through [`crate::text_change::fill`] after [`pairs`], which shows the
//! origin's texts for a passed-on pair.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::acks::Ack;
use crate::escalations::{Escalation, PairIndex};
use crate::graph::EdgeKind;
use crate::lockfile::Lock;
use crate::model::Address;
use crate::output::{NewText, OldText, RequirementEntry, TextChange, Unavailable};
use crate::schema::{RefClass, Schema};
use crate::text_change::{OldTexts, SnapshotSource};
use crate::{Corpus, InputError, Parsed};

/// data-model.md `StaleEntry.status`; `escalated` is new in 002 (additive, contracts/output-json.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum StaleStatus {
    Unresolved,
    Updated,
    Acknowledged,
    Escalated,
}

impl StaleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            StaleStatus::Unresolved => "unresolved",
            StaleStatus::Updated => "updated",
            StaleStatus::Acknowledged => "acknowledged",
            StaleStatus::Escalated => "escalated",
        }
    }
}

/// The status of a stale pair (002 FR-004), in this order of precedence: `updated` when the
/// dependent changed since the baseline (001 rule), else `acknowledged` when an acknowledgement
/// applies, else `escalated` when an escalation applies, else `unresolved`.
pub fn pair_status(dependent_updated: bool, acknowledged: bool, escalated: bool) -> StaleStatus {
    if dependent_updated {
        StaleStatus::Updated
    } else if acknowledged {
        StaleStatus::Acknowledged
    } else if escalated {
        StaleStatus::Escalated
    } else {
        StaleStatus::Unresolved
    }
}

/// data-model.md `PassedOn`: set for a passed-on pair (002 FR-020).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PassedOn {
    /// The acknowledged intermediate; `dependency` is what the dependent references (it, an
    /// enclosing section of it, or its file).
    pub reviewed: Address,
    /// The address whose change started the review chain.
    pub origin: Address,
    /// The origin's current fingerprint.
    pub origin_fp: String,
}

/// The value of `current_fp` for a deleted dependency.
pub const DELETED: &str = "deleted";

/// data-model.md `StaleEntry`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StaleEntry {
    pub dependent: Address,
    pub dependency: Address,
    /// The dependency's fingerprint in the baseline lock.
    pub baseline_fp: String,
    /// The dependency's fingerprint now, or `deleted`.
    pub current_fp: String,
    pub status: StaleStatus,
    /// 002: set for passed-on pairs (FR-020).
    pub passed_on: Option<PassedOn>,
    /// 002: the escalation's question when `escalated` (FR-008).
    pub question: Option<String>,
    /// 002: the acknowledgement's caveat when `acknowledged` (FR-039).
    pub caveat: Option<String>,
    /// 002: old and new text of the changed address (FR-016); always present.
    pub change: TextChange,
    /// 002: direct requirements of the changed address, with text (FR-027).
    pub requirements: Vec<RequirementEntry>,
}

impl StaleEntry {
    /// A direct pair with the 002 fields at their defaults.
    pub fn new(
        dependent: Address,
        dependency: Address,
        baseline_fp: String,
        current_fp: String,
        status: StaleStatus,
    ) -> StaleEntry {
        StaleEntry {
            dependent,
            dependency: dependency.clone(),
            baseline_fp,
            current_fp,
            status,
            passed_on: None,
            question: None,
            caveat: None,
            // Replaced by `text_change::fill` before the entry leaves the core.
            change: TextChange {
                address: dependency,
                old: OldText::Unavailable {
                    unavailable: Unavailable::NoSnapshot,
                    fix: String::new(),
                },
                new: NewText::Deleted { deleted: true },
            },
            requirements: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StaleCounts {
    pub unresolved: usize,
    pub updated: usize,
    pub acknowledged: usize,
    /// 002 (additive).
    pub escalated: usize,
}

/// The `result` object of `stale` (contracts/output-json.md). `baseline` is `null` when there
/// is no baseline (exit 4).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StaleResult {
    pub baseline: Option<&'static str>,
    pub entries: Vec<StaleEntry>,
    pub counts: StaleCounts,
    /// 002 (additive): where the old texts come from (FR-017).
    pub snapshot: SnapshotSource,
    /// 003 (additive, FR-026): always `declared-hard`: only declared hard references make a
    /// dependent stale; soft references never do.
    pub covers: &'static str,
}

/// A staleness run.
#[derive(Clone, Debug)]
pub struct Staleness {
    pub result: StaleResult,
    /// Neither an explicit baseline nor a committed lock exists (FR-023, exit 4).
    pub no_baseline: bool,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Staleness against the explicit baseline, or else the committed lock.
pub fn stale(corpus: &Corpus) -> Staleness {
    let parsed = corpus.parse();
    let (baseline, name) = match (&corpus.baseline, &corpus.lock) {
        (Some(b), _) => (Some(b), Some("explicit")),
        (None, Some(l)) => (Some(l), Some("committed")),
        (None, None) => (None, None),
    };
    let old = OldTexts::new(corpus, corpus.baseline.is_some());
    let entries = baseline.map_or_else(Vec::new, |b| {
        let mut entries = pairs(corpus, &parsed, b);
        crate::text_change::fill(&mut entries, corpus, &parsed, b, &old);
        entries
    });
    let mut counts = StaleCounts::default();
    for e in &entries {
        match e.status {
            StaleStatus::Unresolved => counts.unresolved += 1,
            StaleStatus::Updated => counts.updated += 1,
            StaleStatus::Acknowledged => counts.acknowledged += 1,
            StaleStatus::Escalated => counts.escalated += 1,
        }
    }
    let mut errors = corpus.input_errors.clone();
    if baseline.is_some() {
        errors.extend(old.errors.iter().cloned());
    }
    errors.sort();
    Staleness {
        result: StaleResult {
            baseline: name,
            entries,
            counts,
            snapshot: old.source,
            covers: "declared-hard",
        },
        no_baseline: baseline.is_none(),
        complete: errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors,
    }
}

/// Every stale pair of the corpus against `baseline` with its final status (direct and
/// passed-on, acknowledgements and escalations applied): [`stale_against`] with the corpus's
/// `plumb.acks` and `plumb.escalations`. What `stale`, the completion check, `lock`, `ack` and
/// `escalate` use. Each entry carries the direct requirements of its changed address
/// (crate::requirements::fill_stale, FR-027).
pub fn pairs(corpus: &Corpus, parsed: &Parsed, baseline: &Lock) -> Vec<StaleEntry> {
    let mut entries = stale_against(
        parsed,
        &corpus.schema,
        baseline,
        &crate::acks::entries(corpus),
        &crate::escalations::entries(corpus),
    );
    crate::requirements::fill_stale(corpus, parsed, &mut entries);
    entries
}

/// Current fingerprints of every graph node (unambiguous file and section addresses).
pub(crate) fn current_fingerprints(parsed: &Parsed) -> BTreeMap<Address, &str> {
    let mut fps = BTreeMap::new();
    for d in &parsed.documents {
        let Some(id) = &d.id else { continue };
        let file = Address::file(id);
        if parsed.graph.node(&file).is_none() {
            continue;
        }
        fps.insert(file, d.fingerprint.as_str());
        for s in &d.sections {
            crate::work::step(1);
            let a = Address::section(id, &s.anchor);
            if parsed.graph.node(&a).is_some() {
                fps.insert(a, s.fingerprint.as_str());
            }
        }
        // 006 US6 (FR-052): entries have their own fingerprints.
        for e in &d.entries {
            crate::work::step(1);
            let a = Address::entry(id, &e.key);
            if parsed.graph.node(&a).is_some() {
                fps.insert(a, e.fingerprint.as_str());
            }
        }
    }
    fps
}

/// Stale entries of the parsed corpus against `baseline`: the direct pairs, then the passed-on
/// pairs (002 FR-020), sorted by (dependent, dependency, origin) with direct pairs first
/// (contracts/output-json.md). Linear in references (plus ordered lookups), and linear per
/// origin for the passed-on pairs (FR-023). Every status comes from [`pair_status`]; escalations
/// of direct and passed-on pairs are matched by one [`PairIndex`].
pub fn stale_against(
    parsed: &Parsed,
    schema: &Schema,
    baseline: &Lock,
    acks: &[Ack],
    escalations: &[Escalation],
) -> Vec<StaleEntry> {
    // Active direct acknowledgements: (dependent, dependency) → acknowledged fingerprints, with
    // each entry's caveat (002 FR-039). Passed-on acknowledgements (with an origin) never apply
    // to a direct pair.
    type Acked<'a> = Vec<(&'a str, Option<&'a str>)>;
    let mut acked: BTreeMap<(&Address, &Address), Acked<'_>> = BTreeMap::new();
    for a in acks.iter().filter(|a| a.origin.is_none()) {
        crate::work::lookup(acked.len());
        acked
            .entry((&a.dependent, &a.dependency))
            .or_default()
            .push((a.fp.as_str(), a.caveat.as_deref()));
    }
    let escalated = PairIndex::new(escalations);
    let current = current_fingerprints(parsed);
    let mut out: BTreeMap<(Address, Address), StaleEntry> = BTreeMap::new();
    let mut add = |dependent: &Address, dependency: &Address, now: &str| {
        let Some(base) = baseline.nodes.get(dependency) else {
            return; // a new dependency is never stale (FR-025d)
        };
        if base.fp == now {
            return;
        }
        let dependent_now = current.get(dependent).copied();
        crate::work::lookup(acked.len());
        let applying = acked
            .get(&(dependent, dependency))
            .and_then(|fps| fps.iter().find(|(fp, _)| *fp == now));
        let is_acked = applying.is_some();
        let updated = !matches!(
            baseline.nodes.get(dependent),
            Some(b) if Some(b.fp.as_str()) == dependent_now
        );
        let question = escalated.question(dependent, dependency, now, None);
        let status = pair_status(updated, is_acked, question.is_some());
        out.entry((dependent.clone(), dependency.clone()))
            .or_insert_with(|| {
                let mut e = StaleEntry::new(
                    dependent.clone(),
                    dependency.clone(),
                    base.fp.clone(),
                    now.to_string(),
                    status,
                );
                if status == StaleStatus::Acknowledged {
                    e.caveat = applying.and_then(|(_, c)| c.map(str::to_string));
                }
                if status == StaleStatus::Escalated {
                    e.question = question.map(str::to_string);
                }
                e
            });
    };
    // Existing dependencies: the graph's hard reference edges.
    for (from, to, kind) in parsed.graph.edges() {
        crate::work::step(1);
        if let EdgeKind::Ref {
            class: RefClass::Hard,
            ..
        } = kind
            && let Some(now) = current.get(to)
        {
            add(from, to, now);
        }
    }
    // Deleted dependencies: hard references whose target is gone but was in the baseline.
    for d in &parsed.documents {
        for r in d.references() {
            crate::work::step(1);
            let hard = schema
                .ref_types
                .get(&r.ref_type)
                .is_some_and(|t| t.class == RefClass::Hard);
            let Some(target) = r.target_address() else {
                continue;
            };
            if !hard
                || current.contains_key(&target)
                || parsed.graph.is_ambiguous(&target)
                || parsed.graph.node(&r.source).is_none()
            {
                continue;
            }
            add(&r.source, &target, DELETED);
        }
    }
    let passed = crate::passed_on::passed_on(parsed, baseline, &current, &out, acks, &escalated);
    let mut entries: Vec<StaleEntry> = out.into_values().chain(passed).collect();
    fn key(e: &StaleEntry) -> (&Address, &Address, Option<&Address>) {
        (
            &e.dependent,
            &e.dependency,
            e.passed_on.as_ref().map(|p| &p.origin),
        )
    }
    entries.sort_by(|a, b| key(a).cmp(&key(b)));
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RelPath;

    /// FR-004: `updated`, then `acknowledged`, then `escalated`, then `unresolved`.
    #[test]
    fn status_precedence() {
        use StaleStatus::*;
        let table = [
            ((false, false, false), Unresolved),
            ((false, false, true), Escalated),
            ((false, true, false), Acknowledged),
            ((false, true, true), Acknowledged),
            ((true, false, false), Updated),
            ((true, false, true), Updated),
            ((true, true, false), Updated),
            ((true, true, true), Updated),
        ];
        for ((u, a, e), want) in table {
            assert_eq!(pair_status(u, a, e), want, "{u} {a} {e}");
        }
    }
    use crate::schema::parse_schema;

    /// `n` rules, each requiring the previous one's section; every section changes between the
    /// baseline and now, so every reference is examined and every dependent is stale.
    fn chain(n: usize, text: &str) -> Corpus {
        let mut c =
            Corpus::new(parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap());
        for i in 0..n {
            let refs = if i == 0 {
                String::new()
            } else {
                format!("<!-- plumb:requires rule-c{:06}#s -->\n", i - 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!("---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n---\n# C\n\n## S\n<!-- plumb:anchor s -->\n{refs}\n{text}\n"),
            );
        }
        c
    }

    /// Staleness work (fingerprint table, edges, references) is linear: 4× the corpus costs at
    /// most 6× the items counted.
    #[test]
    fn stale_work_is_linear() {
        let measure = |n: usize| {
            let base = crate::lockfile::render(&chain(n, "Old."));
            let (lock, errors) = crate::lockfile::read_lock(&base);
            assert!(errors.is_empty());
            let now = chain(n, "New.");
            let parsed = now.parse();
            crate::work::take();
            let entries = stale_against(&parsed, &now.schema, &lock, &[], &[]);
            let w = crate::work::take();
            assert_eq!(entries.len(), n - 1);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }
}
