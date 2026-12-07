//! 010 US3 (spec FR-031, FR-033): the exclusion rule and the mention, vocabulary,
//! neighbourhood and schema signal families, built once per call ([`Signals::build`]) and
//! evaluated per subject.
//!
//! **Node-level evidence names a segment by its address.** A family whose evidence is a node
//! (a mention's target, a reference's source or target, a document's type) gives it to the
//! segment whose address is that node: the anchored section's segment, the head segment for a
//! document, and for an entry (006 US6) the segment of the section or document that owns it.
//! An unanchored heading's segment has no node of its own, so only evidence located in its
//! text (its words, the mentions and the keys and terms it cites) reaches it.
//!
//! - **mention**: an occurrence (any 003–008 mention, any status) located in the subject range
//!   whose target names a candidate segment, or located in a candidate segment whose target is
//!   the subject or a node inside it; score = the number of occurrences.
//! - **vocabulary**: keys (006: the numbering and the folded key) and terms (001: the normalized
//!   term) that a segment cites (a key or term mention located in it) or defines (a key's
//!   defining block in it; a document's declared terms in its head segment); a candidate's
//!   score is Σ ln(N / segments citing or defining it) over the items both sides have.
//! - **neighbourhood**: at node level, targets that both the subject range and the candidate
//!   reference (coupling, weight ln(N / the target's number of distinct sources)) and sources
//!   that reference both (co-citation, weight ln(N / the source's number of distinct targets));
//!   a candidate's score is the sum over the shared addresses, in address order.
//! - **schema**: a `min` constraint (001) from the subject document's type to the candidate
//!   document's type or back that is unmet (the constrained side, the `from` document, has
//!   fewer references matching the selector to documents of the other type than `min`): 2 per
//!   such constraint; a met constraint is no evidence (it names no missing document). Given to
//!   the candidate document's head segment.
//!
//! Every family sums its per-item weights in a fixed order (sorted items) with
//! [`crate::detln::ln`], so scores are the same bits on every platform.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use plumb_core::graph::EdgeKind;
use plumb_core::mentions::{Mention, MentionKind};
use plumb_core::model::Address;
use plumb_core::numbering::{KeyIndex, compile, fold_key};
use plumb_core::schema::{ConstraintKind, Selector};
use plumb_core::validate::constraints::counted_references;
use plumb_core::validate::terms::normalize_term;
use plumb_core::{Corpus, Parsed};

use crate::detln::ln;
use crate::segments::Segment;

/// A mention occurrence located in a segment.
#[derive(Clone, Debug)]
pub struct Occurrence {
    /// The segment the occurrence is in.
    pub seg: u32,
    /// The mentioned item.
    pub target: Address,
    /// The smallest segment holding the mentioned item (FR-033), if any.
    pub target_seg: Option<u32>,
    /// The reason text: `<kind> "<text>" at <path>:<line>`.
    pub reason: String,
    /// The mention's kind and matched text (010 US4 `signals.mentions`).
    pub kind: MentionKind,
    pub text: String,
}

/// A `min` constraint between two document types.
#[derive(Clone, Debug)]
pub struct MinConstraint {
    pub from: String,
    pub to: String,
    pub min: u32,
    /// The selector as written (`implements`, `class:hard`).
    pub selector: String,
    /// Per document of type `from` (by index into `Parsed.documents`): its matching references.
    pub counts: BTreeMap<usize, u32>,
}

/// Everything the families need, built once per call.
#[derive(Debug, Default)]
pub struct Signals {
    /// Every mention occurrence in a segment, in (path, line, column) order.
    pub occurrences: Vec<Occurrence>,
    /// Segment → its occurrences (indices into `occurrences`).
    pub occ_by_seg: Vec<Vec<usize>>,
    /// Document ID of the mentioned item → its occurrences.
    pub occ_by_target_doc: BTreeMap<String, Vec<usize>>,
    /// Vocabulary item → its display text (the key as defined, the term as declared).
    pub item_names: Vec<String>,
    /// Vocabulary item → whether it is a key (else a term).
    pub item_is_key: Vec<bool>,
    /// Item → the segments citing or defining it, ascending.
    pub item_segs: Vec<Vec<u32>>,
    /// Segment → its items, ascending.
    pub seg_items: Vec<Vec<u32>>,
    /// Reference source node → its distinct target nodes (graph reference edges, each end as
    /// its segment node, FR-031), each with the smallest segments holding the raw targets.
    pub out_refs: BTreeMap<Address, BTreeMap<Address, BTreeSet<u32>>>,
    /// Reference target node → its distinct source nodes, each with the smallest segments
    /// holding the declaration lines.
    pub in_refs: BTreeMap<Address, BTreeMap<Address, BTreeSet<u32>>>,
    /// The `min` constraints of the schema, in schema order.
    pub constraints: Vec<MinConstraint>,
    /// Declared document type → its usable documents (indices), ascending.
    pub docs_by_type: BTreeMap<String, Vec<usize>>,
    /// 010 D2: each address of a `related` not-a-link record (as its segment node, FR-031) →
    /// the other addresses it is recorded as not related to.
    pub notlinked: BTreeMap<Address, BTreeSet<Address>>,
}

/// 010 FR-031, FR-033: the one mapping from a graph node to the smallest segment holding it: a
/// segment's address is that segment; any other node (an entry, a section nested inside a
/// segment) is held by the last segment starting at or before it. Evidence lands on that
/// segment; exclusion uses its node ([`SegmentNodes::node`]).
pub struct SegmentNodes<'a> {
    parsed: &'a Parsed,
    segs: &'a [Segment],
    /// Segment address → segment.
    by_address: BTreeMap<Address, u32>,
    /// Document ID → document index.
    doc_of: BTreeMap<&'a str, usize>,
    /// Document index → its segments.
    doc_segs: BTreeMap<usize, Range<usize>>,
    /// Path → its segments.
    path_segs: BTreeMap<&'a str, Range<usize>>,
}

impl<'a> SegmentNodes<'a> {
    pub fn new(parsed: &'a Parsed, segs: &'a [Segment]) -> SegmentNodes<'a> {
        let mut by_address = BTreeMap::new();
        let mut doc_segs: BTreeMap<usize, Range<usize>> = BTreeMap::new();
        for (i, s) in segs.iter().enumerate() {
            if let Some(a) = &s.address {
                by_address.insert(a.clone(), i as u32);
            }
            doc_segs.entry(s.doc).or_insert(i..i).end = i + 1;
        }
        let doc_of = doc_segs
            .keys()
            .filter_map(|&d| parsed.documents[d].id.as_ref().map(|id| (id.as_str(), d)))
            .collect();
        let path_segs = doc_segs
            .values()
            .map(|r| (segs[r.start].path.as_str(), r.clone()))
            .collect();
        SegmentNodes {
            parsed,
            segs,
            by_address,
            doc_of,
            doc_segs,
            path_segs,
        }
    }

    /// FR-033: the smallest segment holding line `line` of `path` (an occurrence or a
    /// declaration: a mention, a reference marker; a line of the frontmatter is the head
    /// segment's), if `path` has segments.
    pub fn at(&self, path: &str, line: u32) -> Option<u32> {
        let r = self.path_segs.get(path)?;
        let k = self.segs[r.clone()].partition_point(|x| x.lines.0 <= line);
        Some((r.start + k.max(1) - 1) as u32)
    }

    /// The segment holding node `a`, if `a` is a node of a document with segments.
    pub fn segment(&self, a: &Address) -> Option<u32> {
        if let Some(&i) = self.by_address.get(a) {
            return Some(i);
        }
        let &d = self.doc_of.get(a.doc_id())?;
        let doc = &self.parsed.documents[d];
        let at = match (a.entry_key(), a.anchor()) {
            (Some(k), _) => doc.entry(k)?.range.start,
            (None, Some(anchor)) => {
                doc.sections
                    .iter()
                    .find(|x| x.anchor.as_str() == anchor)?
                    .range
                    .start
            }
            (None, None) => return None,
        };
        let r = self.doc_segs.get(&d)?;
        self.segs[r.clone()]
            .iter()
            .rposition(|x| x.range.start <= at)
            .map(|k| (r.start + k) as u32)
    }

    /// The node of the segment holding `a` (`a` itself when no segment holds it).
    pub fn node(&self, a: &Address) -> Address {
        self.segment(a)
            .map_or_else(|| a.clone(), |i| self.segs[i as usize].node().clone())
    }
}

/// The node-to-segment map: every addressed segment by its address, and every other node of
/// the graph by the segment holding it ([`SegmentNodes`]).
pub fn node_segments(parsed: &Parsed, segs: &[Segment]) -> BTreeMap<Address, u32> {
    let nodes = SegmentNodes::new(parsed, segs);
    parsed
        .graph
        .addresses()
        .filter_map(|a| nodes.segment(a).map(|i| (a.clone(), i)))
        .collect()
}

impl Signals {
    /// `mentions`: every mention of the corpus ([`plumb_core::mentions::all`]), computed by the
    /// caller (alongside the segments).
    pub fn build(
        corpus: &Corpus,
        parsed: &Parsed,
        segs: &[Segment],
        mentions: &[Mention],
        related_pairs: &[(String, String)],
    ) -> Signals {
        let nodes = SegmentNodes::new(parsed, segs);
        let mut s = Signals {
            occ_by_seg: vec![Vec::new(); segs.len()],
            seg_items: vec![Vec::new(); segs.len()],
            ..Signals::default()
        };

        // Mentions (every status), and the key and term citations among them.
        let mut items: BTreeMap<String, (String, BTreeSet<u32>)> = BTreeMap::new();
        let numberings = compile(&corpus.schema);
        let keys = KeyIndex::build(&numberings, &parsed.documents, |di| {
            corpus
                .files()
                .get(&parsed.documents[di].path)
                .map(String::as_str)
        });
        // Declared terms in their documents' head segments, first, so a term is named as its
        // first declaration (in path order) declares it.
        for seg in segs.iter().enumerate().filter(|(_, x)| x.level == 0) {
            for t in &parsed.documents[seg.1.doc].terms {
                items
                    .entry(term_item(&t.term))
                    .or_insert_with(|| (t.term.clone(), BTreeSet::new()))
                    .1
                    .insert(seg.0 as u32);
            }
        }
        for m in mentions {
            let Some(seg) = nodes.at(m.path.as_str(), m.line) else {
                continue;
            };
            let i = s.occurrences.len();
            s.occurrences.push(Occurrence {
                seg,
                target: m.target.clone(),
                target_seg: nodes.segment(&m.target),
                reason: format!(
                    "{} \"{}\" at {}:{}",
                    m.kind.as_str(),
                    m.text,
                    m.path,
                    m.line
                ),
                kind: m.kind,
                text: m.text.clone(),
            });
            s.occ_by_seg[seg as usize].push(i);
            s.occ_by_target_doc
                .entry(s.occurrences[i].target.doc_id().to_string())
                .or_default()
                .push(i);
            for item in cited_items(m, &numberings, &keys) {
                items
                    .entry(item.0)
                    .or_insert_with(|| (item.1, BTreeSet::new()))
                    .1
                    .insert(seg);
            }
        }
        // Key definitions in their blocks' segments.
        for ((numbering, folded), defs) in &keys.defs {
            for d in defs {
                let doc = &parsed.documents[d.doc];
                let Some(seg) = nodes.at(doc.path.as_str(), d.line) else {
                    continue;
                };
                items
                    .entry(key_item(numbering, folded))
                    .or_insert_with(|| (defs[0].key.clone(), BTreeSet::new()))
                    .1
                    .insert(seg);
            }
        }
        for (i, (item, (name, at))) in items.into_iter().enumerate() {
            s.item_names.push(name);
            s.item_is_key.push(item.starts_with("k\u{0}"));
            for &seg in &at {
                s.seg_items[seg as usize].push(i as u32);
            }
            s.item_segs.push(at.into_iter().collect());
        }

        // References (graph edges of reference kind, ambiguous identities left out), each end
        // as its segment node, with the smallest segment holding the other raw end: the source
        // end's is the segment holding the declaration line (FR-033, [`SegmentNodes::at`]), the
        // target end's the segment holding the target node.
        for (from, to, kind) in parsed.graph.edges() {
            if let EdgeKind::Ref { loc, .. } = kind {
                let (from_seg, to_seg) = (nodes.at(loc.path.as_str(), loc.line), nodes.segment(to));
                let (from, to) = (nodes.node(from), nodes.node(to));
                let out = s
                    .out_refs
                    .entry(from.clone())
                    .or_default()
                    .entry(to.clone())
                    .or_default();
                out.extend(to_seg);
                let inn = s.in_refs.entry(to).or_default().entry(from).or_default();
                inn.extend(from_seg);
            }
        }

        // Schema: `min` constraints and the counts of the constrained documents.
        let counted = counted_references(&parsed.documents, &corpus.schema, &parsed.graph);
        let index_of: BTreeMap<&plumb_core::model::RelPath, usize> = parsed
            .documents
            .iter()
            .enumerate()
            .map(|(i, d)| (&d.path, i))
            .collect();
        for c in &corpus.schema.constraints {
            let ConstraintKind::Min(min) = c.kind else {
                continue;
            };
            let mut counts = BTreeMap::new();
            for cr in &counted {
                if cr.doc_type != Some(c.from.as_str()) {
                    continue;
                }
                let n = cr
                    .refs
                    .iter()
                    .filter(|(r, tt)| {
                        *tt == Some(c.to.as_str())
                            && match &c.selector {
                                Selector::RefType(name) => &r.ref_type == name,
                                Selector::Class(class) => r.class(&corpus.schema) == Some(*class),
                            }
                    })
                    .count();
                counts.insert(index_of[&cr.doc.path], n as u32);
            }
            s.constraints.push(MinConstraint {
                from: c.from.clone(),
                to: c.to.clone(),
                min,
                selector: match &c.selector {
                    Selector::RefType(name) => name.clone(),
                    Selector::Class(class) => format!("class:{}", class.as_str()),
                },
                counts,
            });
        }
        for seg in segs.iter().filter(|x| x.level == 0) {
            if let Some(t) = seg
                .doc_type
                .as_deref()
                .filter(|t| corpus.schema.doc_types.contains_key(*t))
            {
                s.docs_by_type
                    .entry(t.to_string())
                    .or_default()
                    .push(seg.doc);
            }
        }

        // 010 D2: `related` not-a-link records, both directions.
        for (a, b) in related_pairs {
            if let (Some(a), Some(b)) = (Address::parse(a), Address::parse(b)) {
                let (a, b) = (nodes.node(&a), nodes.node(&b));
                s.notlinked.entry(a.clone()).or_default().insert(b.clone());
                s.notlinked.entry(b).or_default().insert(a);
            }
        }
        s
    }
}

fn key_item(numbering: &str, folded: &str) -> String {
    format!("k\u{0}{numbering}\u{0}{folded}")
}

fn term_item(term: &str) -> String {
    format!("t\u{0}{}", normalize_term(term))
}

/// The vocabulary items a mention cites: for a key mention, each numbering (in name order)
/// that defines the folded text; for a term mention, the normalized term. (item, display).
fn cited_items(
    m: &Mention,
    numberings: &[plumb_core::numbering::CompiledNumbering<'_>],
    keys: &KeyIndex,
) -> Vec<(String, String)> {
    match m.kind {
        MentionKind::Key => {
            let mut v = Vec::new();
            for n in numberings {
                let folded = fold_key(&m.text, n.numbering.case);
                let defs = keys.get(&n.numbering.name, &folded);
                if let Some(d) = defs.first() {
                    v.push((key_item(&n.numbering.name, &folded), d.key.clone()));
                }
            }
            v
        }
        MentionKind::Term => vec![(term_item(&m.text), normalize_term(&m.text))],
        _ => Vec::new(),
    }
}

/// One family's evidence for one candidate segment: its score and reasons.
pub type Evidence = BTreeMap<u32, (f64, Vec<String>)>;

/// Sum per-item weights in item order: `parts` (item, weight) → (score, reasons by weight
/// descending, then item).
pub fn summed(mut parts: Vec<(String, f64)>) -> (f64, Vec<String>) {
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    // Merge the same item (an address shared by coupling and co-citation).
    let mut merged: Vec<(String, f64)> = Vec::with_capacity(parts.len());
    for (k, w) in parts {
        match merged.last_mut() {
            Some(last) if last.0 == k => last.1 += w,
            _ => merged.push((k, w)),
        }
    }
    let mut score = 0.0;
    for (_, w) in &merged {
        score += w;
    }
    merged.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    (score, merged.into_iter().map(|(k, _)| k).collect())
}

/// What the families know about one subject.
pub struct SubjectView<'a> {
    /// The subject range's segments.
    pub segs: &'a [u32],
    /// The subject and every node inside it.
    pub inside: &'a BTreeSet<Address>,
    /// The subject's document (index into `Parsed.documents`) and its ID.
    pub doc: usize,
    pub doc_id: &'a str,
    /// The subject document's declared type.
    pub doc_type: Option<&'a str>,
}

impl Signals {
    /// The mention family.
    pub fn mention(&self, subject: &SubjectView<'_>, candidate: &dyn Fn(u32) -> bool) -> Evidence {
        let mut hits: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for &s in subject.segs {
            for &o in &self.occ_by_seg[s as usize] {
                if let Some(c) = self.occurrences[o].target_seg
                    && candidate(c)
                {
                    hits.entry(c).or_default().push(o);
                }
            }
        }
        for &o in self
            .occ_by_target_doc
            .get(subject.doc_id)
            .map_or(&[][..], Vec::as_slice)
        {
            let occ = &self.occurrences[o];
            if subject.inside.contains(&occ.target) && candidate(occ.seg) {
                hits.entry(occ.seg).or_default().push(o);
            }
        }
        hits.into_iter()
            .map(|(c, mut os)| {
                os.sort_unstable();
                os.dedup();
                let reasons = os
                    .iter()
                    .map(|&o| self.occurrences[o].reason.clone())
                    .collect();
                (c, (os.len() as f64, reasons))
            })
            .collect()
    }

    /// The vocabulary family (`n` segments).
    pub fn vocabulary(
        &self,
        subject: &SubjectView<'_>,
        n: usize,
        candidate: &dyn Fn(u32) -> bool,
    ) -> Evidence {
        let mut items: BTreeSet<u32> = BTreeSet::new();
        for &s in subject.segs {
            items.extend(self.seg_items[s as usize].iter().copied());
        }
        let mut parts: BTreeMap<u32, Vec<(String, f64)>> = BTreeMap::new();
        for i in items {
            let at = &self.item_segs[i as usize];
            let w = ln(n as f64 / at.len() as f64);
            for &c in at {
                if candidate(c) {
                    parts
                        .entry(c)
                        .or_default()
                        .push((self.item_names[i as usize].clone(), w));
                }
            }
        }
        parts.into_iter().map(|(c, p)| (c, summed(p))).collect()
    }

    /// The neighbourhood family (`n` segments): shared nodes, the evidence on the smallest
    /// segments holding the candidate's raw reference ends.
    pub fn neighbourhood(
        &self,
        subject: &SubjectView<'_>,
        n: usize,
        candidate: &dyn Fn(u32) -> bool,
    ) -> Evidence {
        let empty = BTreeMap::new();
        let mut targets: BTreeSet<&Address> = BTreeSet::new();
        let mut sources: BTreeSet<&Address> = BTreeSet::new();
        for x in subject.inside {
            targets.extend(self.out_refs.get(x).unwrap_or(&empty).keys());
            sources.extend(self.in_refs.get(x).unwrap_or(&empty).keys());
        }
        let mut parts: BTreeMap<u32, Vec<(String, f64)>> = BTreeMap::new();
        let mut add = |shared: &Address, ends: &BTreeMap<Address, BTreeSet<u32>>| {
            let w = ln(n as f64 / ends.len() as f64);
            let segs: BTreeSet<u32> = ends.values().flatten().copied().collect();
            for c in segs.into_iter().filter(|&c| candidate(c)) {
                parts.entry(c).or_default().push((shared.to_string(), w));
            }
        };
        // Coupling: the candidate references a target the subject range references.
        for t in targets {
            add(t, self.in_refs.get(t).unwrap_or(&empty));
        }
        // Co-citation: a source references the candidate and the subject range.
        for x in sources {
            add(x, self.out_refs.get(x).unwrap_or(&empty));
        }
        parts.into_iter().map(|(c, p)| (c, summed(p))).collect()
    }

    /// The schema family: to the head segment (`head[doc]`) of each other document of a type a
    /// `min` constraint relates to the subject's type.
    pub fn schema(
        &self,
        subject: &SubjectView<'_>,
        docs: &[plumb_core::parse::Document],
        head: &BTreeMap<usize, u32>,
        candidate: &dyn Fn(u32) -> bool,
    ) -> Evidence {
        let Some(ts) = subject.doc_type else {
            return Evidence::new();
        };
        let id = |d: usize| {
            docs[d]
                .id
                .as_ref()
                .map_or(String::new(), ToString::to_string)
        };
        let mut parts: BTreeMap<u32, Vec<(String, f64)>> = BTreeMap::new();
        for (ci, c) in self.constraints.iter().enumerate() {
            // Once per constraint and candidate, whatever the direction (FR-033): the first
            // unmet direction, the subject as the constrained side first.
            let mut once: BTreeMap<u32, String> = BTreeMap::new();
            let sides: [(bool, &str); 2] = [(c.from == ts, &c.to), (c.to == ts, &c.from)];
            for (k, (applies, other)) in sides.into_iter().enumerate() {
                if !applies {
                    continue;
                }
                for &d in self.docs_by_type.get(other).map_or(&[][..], Vec::as_slice) {
                    let Some(&h) = head.get(&d) else { continue };
                    if d == subject.doc || !candidate(h) || once.contains_key(&h) {
                        continue;
                    }
                    // The constrained side: the `from` document.
                    let constrained = if k == 0 { subject.doc } else { d };
                    let found = c.counts.get(&constrained).copied().unwrap_or(0);
                    // FR-033: only an unmet constraint (a coverage gap) is evidence.
                    if found >= c.min {
                        continue;
                    }
                    once.insert(
                        h,
                        format!(
                            "{} → {} min {} {}: {} has {found}",
                            c.from,
                            c.to,
                            c.min,
                            c.selector,
                            id(constrained)
                        ),
                    );
                }
            }
            for (h, reason) in once {
                // The constraint's index keeps two equal reasons apart in the sum.
                parts
                    .entry(h)
                    .or_default()
                    .push((format!("{ci:08}\u{0}{reason}"), 2.0));
            }
        }
        parts
            .into_iter()
            .map(|(c, p)| {
                let (score, reasons) = summed(p);
                let reasons = reasons
                    .into_iter()
                    .map(|r| {
                        r.split_once('\u{0}')
                            .map_or(r.clone(), |(_, x)| x.to_string())
                    })
                    .collect();
                (c, (score, reasons))
            })
            .collect()
    }
}
