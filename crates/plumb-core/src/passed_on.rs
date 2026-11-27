//! Passed-on review (002 US3, FR-020–FR-024; research R5; data-model.md `PassedOn`).
//!
//! When a pair (I, D) is `acknowledged` — I was reviewed against a changed dependency D and its
//! own text still holds — the review is passed on: every hard dependent X of I forms a passed-on
//! pair with origin D. "Hard dependent of I" is 001/FR-015's scope: the source of a hard
//! reference whose target is I, a section enclosing I, or I's file. The pair's `dependency` is
//! the address X declares; I is recorded as `passed_on.reviewed`.
//!
//! A passed-on pair has the statuses of FR-004: `updated` when X itself changed since the
//! baseline, else `acknowledged` when an acknowledgement with the same (dependent, dependency,
//! origin) records the dependency's and the origin's current fingerprints (FR-022), else
//! `escalated` when such an escalation applies, else `unresolved`. Only an `acknowledged`
//! passed-on pair passes review on again, with the same origin (FR-021).
//!
//! Computation: a worklist over (intermediate, origin), seeded with every acknowledged direct
//! pair in (dependent, dependency) order. A visited set of (intermediate, origin) and a scanned
//! set of (target, origin) make it terminate around cycles and keep it linear in the graph per
//! origin (FR-023): every node's incoming references are scanned at most once per origin. A pair
//! is identified by (dependent, dependency, origin) and reported once; when several
//! intermediates reach the same dependency (sections of one file, say), `reviewed` is the first
//! in worklist order, which is deterministic because the seeds and the graph's edge lists are
//! sorted. No passed-on pair is created for a (dependent, dependency) that is directly stale
//! (FR-023): the direct pair already requires review.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use petgraph::graph::NodeIndex;

use crate::Parsed;
use crate::acks::Ack;
use crate::escalations::Escalation;
use crate::graph::EdgeKind;
use crate::lockfile::Lock;
use crate::model::Address;
use crate::schema::RefClass;
use crate::stale::{PassedOn, StaleEntry, StaleStatus, pair_status};

/// (dependent, dependency, origin) of a passed-on acknowledgement or escalation.
type OriginKey<'a> = (&'a Address, &'a Address, &'a Address);

/// The passed-on pairs, given the direct pairs (keyed by (dependent, dependency)) with their
/// statuses. Unsorted; [`crate::stale::stale_against`] sorts the merged list.
pub(crate) fn passed_on(
    parsed: &Parsed,
    baseline: &Lock,
    current: &BTreeMap<Address, &str>,
    direct: &BTreeMap<(Address, Address), StaleEntry>,
    acks: &[Ack],
    escalations: &[Escalation],
) -> Vec<StaleEntry> {
    // Passed-on acknowledgements and escalations: (dependent, dependency, origin) →
    // (fp, origin_fp) recorded, with an acknowledgement's caveat (FR-039). Entries without an
    // origin never apply to a passed-on pair.
    type Acked<'a> = Vec<(&'a str, &'a str, Option<&'a str>)>;
    let mut acked: BTreeMap<OriginKey<'_>, Acked<'_>> = BTreeMap::new();
    for a in acks {
        if let (Some(o), Some(ofp)) = (&a.origin, &a.origin_fp) {
            crate::work::lookup(acked.len());
            acked
                .entry((&a.dependent, &a.dependency, o))
                .or_default()
                .push((&a.fp, ofp, a.caveat.as_deref()));
        }
    }
    let mut escalated: BTreeMap<OriginKey<'_>, Vec<(&str, &str, &str)>> = BTreeMap::new();
    for e in escalations {
        if let Escalation::Pair(p) = e
            && let (Some(o), Some(ofp)) = (&p.origin, &p.origin_fp)
        {
            crate::work::lookup(escalated.len());
            escalated
                .entry((&p.dependent, &p.dependency, o))
                .or_default()
                .push((&p.fp, ofp, &p.question));
        }
    }

    let graph = &parsed.graph;
    let mut queue: VecDeque<(Address, Address)> = VecDeque::new();
    let mut visited: BTreeSet<(Address, Address)> = BTreeSet::new();
    for e in direct.values() {
        crate::work::step(1);
        if e.status == StaleStatus::Acknowledged {
            let item = (e.dependent.clone(), e.dependency.clone());
            if visited.insert(item.clone()) {
                queue.push_back(item);
            }
        }
    }
    let mut scanned: BTreeSet<(NodeIndex, Address)> = BTreeSet::new();
    let mut out: BTreeMap<(Address, Address, Address), StaleEntry> = BTreeMap::new();
    while let Some((reviewed, origin)) = queue.pop_front() {
        crate::work::step(1);
        let (Some(&origin_fp), Some(start)) = (current.get(&origin), graph.node(&reviewed)) else {
            continue;
        };
        // The intermediate, then its enclosing sections, then its file. A target already
        // scanned for this origin had its containers scanned too, so the climb stops there.
        let mut target = Some(start);
        while let Some(t) = target {
            target = None;
            crate::work::lookup(scanned.len());
            if !scanned.insert((t, origin.clone())) {
                break;
            }
            for (source, kind) in graph.incoming(t) {
                crate::work::step(1);
                match kind {
                    EdgeKind::Contains => target = Some(source),
                    EdgeKind::Ref {
                        class: RefClass::Hard,
                        ..
                    } => {
                        let dependent = graph.address(source);
                        let dependency = graph.address(t);
                        crate::work::lookup(direct.len());
                        if direct.contains_key(&(dependent.clone(), dependency.clone())) {
                            continue;
                        }
                        let key = (dependent.clone(), dependency.clone(), origin.clone());
                        crate::work::lookup(out.len());
                        if out.contains_key(&key) {
                            continue;
                        }
                        let Some(&now) = current.get(dependency) else {
                            continue;
                        };
                        let updated = !matches!(
                            baseline.nodes.get(dependent),
                            Some(b) if Some(b.fp.as_str()) == current.get(dependent).copied()
                        );
                        crate::work::lookup(acked.len());
                        let applying = acked.get(&(dependent, dependency, &origin)).and_then(|v| {
                            v.iter()
                                .find(|(fp, ofp, _)| *fp == now && *ofp == origin_fp)
                        });
                        let is_acked = applying.is_some();
                        crate::work::lookup(escalated.len());
                        let question =
                            escalated
                                .get(&(dependent, dependency, &origin))
                                .and_then(|v| {
                                    v.iter()
                                        .filter(|(fp, ofp, _)| *fp == now && *ofp == origin_fp)
                                        .map(|(_, _, q)| *q)
                                        .min()
                                });
                        let status = pair_status(updated, is_acked, question.is_some());
                        if status == StaleStatus::Acknowledged {
                            let next = (dependent.clone(), origin.clone());
                            crate::work::lookup(visited.len());
                            if visited.insert(next.clone()) {
                                queue.push_back(next);
                            }
                        }
                        let baseline_fp = baseline
                            .nodes
                            .get(dependency)
                            .map_or(now, |b| b.fp.as_str());
                        let mut entry = StaleEntry::new(
                            dependent.clone(),
                            dependency.clone(),
                            baseline_fp.to_string(),
                            now.to_string(),
                            status,
                        );
                        entry.passed_on = Some(PassedOn {
                            reviewed: reviewed.clone(),
                            origin: origin.clone(),
                            origin_fp: origin_fp.to_string(),
                        });
                        if status == StaleStatus::Escalated {
                            entry.question = question.map(str::to_string);
                        }
                        if status == StaleStatus::Acknowledged {
                            entry.caveat = applying.and_then(|(_, _, c)| c.map(str::to_string));
                        }
                        out.insert(key, entry);
                    }
                    EdgeKind::Ref { .. } => {}
                }
            }
        }
    }
    out.into_values().collect()
}

/// Why a stale pair could not be selected for `ack` or `escalate`: (refusal code, message).
pub type SelectRefusal = (&'static str, String);

/// Select the stale pair (dependent, dependency) for `ack` or `escalate`, among the entries of
/// [`crate::stale::stale_against`] (FR-022, contracts/cli.md). With `origin`, only the passed-on
/// pair with that origin; without it, the direct pair, or the only passed-on pair. Refusal codes:
/// `not-stale` (no such pair) and `ambiguous-origin` (several passed-on pairs, no origin given).
pub fn select<'a>(
    entries: &'a [StaleEntry],
    dependent: &Address,
    dependency: &Address,
    origin: Option<&Address>,
) -> Result<&'a StaleEntry, SelectRefusal> {
    let matching: Vec<&StaleEntry> = entries
        .iter()
        .filter(|e| &e.dependent == dependent && &e.dependency == dependency)
        .collect();
    let origins = || {
        matching
            .iter()
            .filter_map(|e| e.passed_on.as_ref().map(|p| format!("`{}`", p.origin)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if let Some(origin) = origin {
        return matching
            .iter()
            .find(|e| e.passed_on.as_ref().is_some_and(|p| &p.origin == origin))
            .copied()
            .ok_or_else(|| {
                let known = if matching.iter().any(|e| e.passed_on.is_some()) {
                    format!("; its origins are {}", origins())
                } else {
                    String::new()
                };
                (
                    "not-stale",
                    format!(
                        "`{dependent}` has no passed-on review on `{dependency}` from `{origin}`{known}"
                    ),
                )
            });
    }
    match matching.as_slice() {
        [] => Err((
            "not-stale",
            format!(
                "`{dependent}` is not stale against `{dependency}`: either it does not hard-depend on it, or `{dependency}` has not changed since the last lock"
            ),
        )),
        [one] => Ok(one),
        _ => Err((
            "ambiguous-origin",
            format!(
                "`{dependent}` is stale on `{dependency}` for several origins ({}); name one with --origin <address>",
                origins()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use crate::Corpus;
    use crate::acks::Ack;
    use crate::model::{Address, RelPath};
    use crate::schema::parse_schema;
    use crate::stale::{StaleStatus, stale_against};

    /// `n` rules in a chain, rule `i` requiring rule `i-1`'s section; rule 0's text is `text`.
    fn chain(n: usize, text: &str) -> Corpus {
        let mut c =
            Corpus::new(parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap());
        for i in 0..n {
            let (refs, body) = if i == 0 {
                (String::new(), text)
            } else {
                (
                    format!("<!-- plumb:requires rule-c{:06}#s -->\n", i - 1),
                    "Same.",
                )
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!("---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n---\n# C\n\n## S\n<!-- plumb:anchor s -->\n{refs}\n{body}\n"),
            );
        }
        c
    }

    fn section(i: usize) -> Address {
        Address::parse(&format!("rule-c{i:06}#s")).unwrap()
    }

    /// FR-023 (T046): the head of an `n`-chain changes and every link is acknowledged (the
    /// first directly, the others as passed-on pairs with the head as origin), so review is
    /// passed down the whole chain. 4× the chain costs less than 6× the counted work.
    #[test]
    fn passed_on_work_is_linear() {
        let measure = |n: usize| {
            let base = crate::lockfile::render(&chain(n, "Old."));
            let (lock, errors) = crate::lockfile::read_lock(&base);
            assert!(errors.is_empty());
            let now = chain(n, "New.");
            let (current, _) = crate::lockfile::read_lock(&crate::lockfile::render(&now));
            let fp = |a: &Address| current.nodes[a].fp.clone();
            let origin = section(0);
            let acks: Vec<Ack> = (1..n)
                .map(|i| Ack {
                    dependent: section(i),
                    dependency: section(i - 1),
                    fp: fp(&section(i - 1)),
                    origin: (i > 1).then(|| origin.clone()),
                    origin_fp: (i > 1).then(|| fp(&origin)),
                    reason: "Holds.".into(),
                    caveat: None,
                })
                .collect();
            let parsed = now.parse();
            crate::work::take();
            let entries = stale_against(&parsed, &now.schema, &lock, &acks, &[]);
            let w = crate::work::take();
            assert_eq!(entries.len(), n - 1);
            assert!(
                entries
                    .iter()
                    .all(|e| e.status == StaleStatus::Acknowledged)
            );
            assert_eq!(
                entries.iter().filter(|e| e.passed_on.is_some()).count(),
                n - 2
            );
            w
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large < small * 6, "{small} → {large}");
    }
}
