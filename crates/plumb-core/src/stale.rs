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

use std::collections::BTreeMap;

use serde::Serialize;

use crate::acks::Ack;
use crate::graph::EdgeKind;
use crate::lockfile::Lock;
use crate::model::Address;
use crate::schema::{RefClass, Schema};
use crate::{Corpus, InputError, Parsed};

/// data-model.md `StaleEntry.status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum StaleStatus {
    Unresolved,
    Updated,
    Acknowledged,
}

impl StaleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            StaleStatus::Unresolved => "unresolved",
            StaleStatus::Updated => "updated",
            StaleStatus::Acknowledged => "acknowledged",
        }
    }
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
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StaleCounts {
    pub unresolved: usize,
    pub updated: usize,
    pub acknowledged: usize,
}

/// The `result` object of `stale` (contracts/output-json.md). `baseline` is `null` when there
/// is no baseline (exit 4).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct StaleResult {
    pub baseline: Option<&'static str>,
    pub entries: Vec<StaleEntry>,
    pub counts: StaleCounts,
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
    let entries = baseline.map_or_else(Vec::new, |b| {
        stale_against(&parsed, &corpus.schema, b, &crate::acks::entries(corpus))
    });
    let mut counts = StaleCounts::default();
    for e in &entries {
        match e.status {
            StaleStatus::Unresolved => counts.unresolved += 1,
            StaleStatus::Updated => counts.updated += 1,
            StaleStatus::Acknowledged => counts.acknowledged += 1,
        }
    }
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    Staleness {
        result: StaleResult {
            baseline: name,
            entries,
            counts,
        },
        no_baseline: baseline.is_none(),
        complete: corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors,
    }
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
    }
    fps
}

/// Stale entries of the parsed corpus against `baseline`, sorted by (dependent, dependency).
/// Linear in references (plus ordered lookups).
pub fn stale_against(
    parsed: &Parsed,
    schema: &Schema,
    baseline: &Lock,
    acks: &[Ack],
) -> Vec<StaleEntry> {
    // Active acknowledgements: (dependent, dependency) → acknowledged fingerprints.
    let mut acked: BTreeMap<(&Address, &Address), Vec<&str>> = BTreeMap::new();
    for a in acks {
        crate::work::lookup(acked.len());
        acked
            .entry((&a.dependent, &a.dependency))
            .or_default()
            .push(a.fp.as_str());
    }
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
        let is_acked = acked
            .get(&(dependent, dependency))
            .is_some_and(|fps| fps.contains(&now));
        let status = match baseline.nodes.get(dependent) {
            Some(b) if Some(b.fp.as_str()) == dependent_now => {
                if is_acked {
                    StaleStatus::Acknowledged
                } else {
                    StaleStatus::Unresolved
                }
            }
            _ => StaleStatus::Updated,
        };
        out.entry((dependent.clone(), dependency.clone()))
            .or_insert_with(|| StaleEntry {
                dependent: dependent.clone(),
                dependency: dependency.clone(),
                baseline_fp: base.fp.clone(),
                current_fp: now.to_string(),
                status,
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
    out.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RelPath;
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
            let entries = stale_against(&parsed, &now.schema, &lock, &[]);
            let w = crate::work::take();
            assert_eq!(entries.len(), n - 1);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }
}
