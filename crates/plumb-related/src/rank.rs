//! 010 research R5, R12 (spec FR-030, FR-031, FR-034, FR-035, FR-037): candidates, exclusion,
//! reciprocal-rank fusion, tie-breaks, and the pairs of `--all`; 011 US1 (FR-001–FR-003):
//! mentions exclude, they never score.
//!
//! - **Candidates** (FR-030): the segments of documents with a usable ID outside the subject
//!   range; for a document subject not its own document's segments, for a section subject not
//!   the segments inside it nor the segments whose address encloses it (its document's head
//!   segment, its enclosing anchored sections' segments).
//! - **Excluded** (FR-031): a candidate whose node (its address, else its `within`) or a node
//!   enclosing it is connected by a declared reference, in either direction, with the subject,
//!   a node enclosing it or a node inside it; or named with one of those by a `related`
//!   not-a-link record, in either order; or (011 FR-001) by an `unlinked` or `marked` mention
//!   (its mentioning item and its target), in either orientation. Only candidates with evidence
//!   in some family are counted (`excluded.linked`, else `excluded.notlinked`, else
//!   `excluded.mentioned`): the entries the rule kept out of the list.
//! - **Rank** (FR-034, 011 FR-003): each family ranks its candidates by score (descending), then
//!   path, then line; a candidate's score is Σ over the families with evidence, in the fixed
//!   order lexical, vocabulary, neighbourhood, schema, of `1 / (60 + rank)`. The list is
//!   sorted by score (exact values, descending), then path, then line, cut to `--limit`
//!   (`omitted` counts the rest). Printed scores have exactly 6 decimals.
//! - **Pairs** (FR-037, research R12): every document with a usable ID is a subject (its whole
//!   list, no limit); each unordered pair of documents is listed once, as its highest-scoring
//!   entry (ties: the entry whose subject path sorts first, then the earlier entry of that
//!   list); pairs sorted by score, then the lower end's (path, line), then the higher end's,
//!   the subject end's line counting as 1; cut to `--limit` (default 50).

use std::collections::{BTreeMap, BTreeSet};

use plumb_core::mentions::MentionStatus;
use plumb_core::model::{Address, RelPath};
use plumb_core::{Corpus, InputError, Parsed};
use rayon::prelude::*;
use serde::Serialize;

use crate::index::{Index, lexical, reasons as lexical_reasons};
use crate::segments::{Segment, segments};
use crate::signals::{Evidence, Signals, SubjectView, node_segments};

/// FR-034: the reciprocal-rank fusion constant.
pub const FUSION_K: f64 = 60.0;
/// FR-034: the default `--limit` of `plumb related <subject>`.
pub const DEFAULT_LIMIT: usize = 20;
/// FR-037: the default `--limit` of `plumb related --all`.
pub const DEFAULT_ALL_LIMIT: usize = 50;

/// The refusal of an argument that names no subject (FR-030, FR-061).
pub const NO_SUBJECT: &str = "related.no-subject";

/// The `link` command form of `link_hint`.
pub const LINK_HINT: &str = "plumb link <source> <reference type> <target>";

/// data-model.md `RelatedResult` (contracts/json.md `related`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedResult {
    /// The subject: its address and file (absent on refusal).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<RelatedSubject>,
    /// The reading list, best first.
    pub entries: Vec<RelatedEntry>,
    /// Candidates with evidence kept out of the list (FR-031).
    pub excluded: Excluded,
    /// Entries beyond `--limit`.
    pub omitted: usize,
    /// The command forms that act on an entry.
    pub link_hint: LinkHint,
    /// Why there is no list (`related.no-subject`); absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<RelatedRefusal>,
}

/// data-model.md `RelatedResult.subject`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedSubject {
    pub address: String,
    pub path: RelPath,
}

/// The `related.no-subject` refusal: the rule, the argument as given and what to do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedRefusal {
    pub rule: String,
    pub value: String,
    pub hint: String,
}

/// data-model.md `RelatedResult.excluded`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Excluded {
    /// Connected by a declared reference.
    pub linked: usize,
    /// Named by a `related` not-a-link record.
    pub notlinked: usize,
    /// Named by an `unlinked` or `marked` mention: a pair left to `plumb mentions` (0.1.9).
    pub mentioned: usize,
}

/// data-model.md `RelatedResult.link_hint`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct LinkHint {
    pub link: String,
    pub notlink: String,
}

/// The segment fields of an entry (data-model.md `Segment` without `prose` and `signals`); a
/// `plumb sections` segment adds those two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Candidate {
    pub path: RelPath,
    /// The document ID.
    pub id: String,
    /// The document type as written (`null` when absent).
    #[serde(rename = "type")]
    #[cfg_attr(feature = "json-schema", schemars(required, extend("type" = ["string", "null"])))]
    pub doc_type: Option<String>,
    /// The segment's address; `null` for an unanchored heading (then `within` and
    /// `anchor_command` are given).
    #[cfg_attr(feature = "json-schema", schemars(required, extend("type" = ["string", "null"])))]
    pub address: Option<String>,
    /// The innermost anchored section or document containing an unanchored heading.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    /// 0 for a head segment, else the heading level.
    pub level: u8,
    /// The heading text; `null` for a head segment.
    #[cfg_attr(feature = "json-schema", schemars(required, extend("type" = ["string", "null"])))]
    pub heading: Option<String>,
    /// The heading texts from the document down.
    pub heading_path: Vec<String>,
    /// First and last line.
    pub lines: [u32; 2],
    /// The `plumb anchor` command that gives an unanchored heading its address (absent when
    /// `anchor_name_required`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor_command: Option<String>,
    /// `true` when the unanchored heading has no derived name (a non-ASCII letter or digit, or
    /// none): run `plumb anchor --anchor <name>` with a chosen name. Absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub anchor_name_required: bool,
    /// With `anchor_name_required`: the command with `--anchor <name>` (text output only).
    #[serde(skip)]
    #[cfg_attr(feature = "json-schema", schemars(skip))]
    pub anchor_hint: Option<String>,
    /// 012 FR-045: `true` when the segment is in a generated file (`[corpus] generated`): plumb
    /// never writes there, so it has no `anchor_command`; change the generator's source instead.
    /// Absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generated: bool,
}

/// data-model.md `RelatedEntry`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedEntry {
    #[serde(flatten)]
    pub candidate: Candidate,
    /// Σ 1/(60 + rank) over the families with evidence, 6 decimals.
    pub score: String,
    pub families: Families,
}

/// The families with evidence, each with its score, rank and reasons.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Families {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lexical: Option<Family>,
    /// Never produced since 0.1.9 (mentions exclude a pair, they do not score it); kept so
    /// format 1 stays additive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mention: Option<Family>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vocabulary: Option<Family>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neighbourhood: Option<Family>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<Family>,
}

impl Families {
    /// The families with evidence, in the fixed order, with their names.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &Family)> {
        [
            ("lexical", &self.lexical),
            ("mention", &self.mention),
            ("vocabulary", &self.vocabulary),
            ("neighbourhood", &self.neighbourhood),
            ("schema", &self.schema),
        ]
        .into_iter()
        .filter_map(|(n, f)| f.as_ref().map(|f| (n, f)))
    }

    /// The ranked families in the fixed order (011 FR-003: no `mention`).
    fn slot(&mut self, family: usize) -> &mut Option<Family> {
        match family {
            0 => &mut self.lexical,
            1 => &mut self.vocabulary,
            2 => &mut self.neighbourhood,
            _ => &mut self.schema,
        }
    }
}

/// One family's evidence for an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Family {
    /// The family's own score, 6 decimals.
    pub score: String,
    /// The entry's rank in this family (1 = strongest).
    pub rank: usize,
    /// `lexical`: shared words (at most 5); `vocabulary`: keys and terms; `neighbourhood`:
    /// shared addresses; `schema`: the constraint and the count; `mention` (never produced
    /// since 0.1.9): kind, text and place of each occurrence.
    pub reasons: Vec<String>,
}

/// data-model.md `RelatedAllResult` (`plumb related --all`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedAllResult {
    /// Always `true`.
    pub all: bool,
    pub pairs: Vec<RelatedPair>,
    /// Excluded (subject, segment) entries summed over all subjects.
    pub excluded: Excluded,
    /// Pairs beyond `--limit`.
    pub omitted: usize,
    pub link_hint: LinkHint,
}

/// data-model.md `RelatedPair`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RelatedPair {
    /// The winning entry's score, 6 decimals.
    pub score: String,
    /// The document that was the subject of the winning entry.
    pub subject: PairSubject,
    /// The other end: a segment.
    pub candidate: Candidate,
    /// The winning entry's families.
    pub families: Families,
}

/// data-model.md `RelatedPair.subject`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PairSubject {
    pub path: RelPath,
    pub id: String,
    #[serde(rename = "type")]
    #[cfg_attr(feature = "json-schema", schemars(required, extend("type" = ["string", "null"])))]
    pub doc_type: Option<String>,
    /// The document ID.
    pub address: String,
    pub lines: [u32; 2],
}

/// The `result` of `plumb related`: one subject's list, or `--all`'s pairs (one schema,
/// `schemas/related.schema.json`, two shapes).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum RelatedOutput {
    One(RelatedResult),
    All(RelatedAllResult),
}

/// A run: the result, whether all input was read (`plumb.notlinks` without malformed lines),
/// and input errors (exit 5; nothing is computed then).
#[derive(Clone, Debug)]
pub struct Run<T> {
    pub result: T,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Everything built once per call (research R6, R12).
pub struct Context<'c> {
    pub parsed: &'c Parsed,
    pub segs: Vec<Segment>,
    pub index: Index,
    pub signals: Signals,
    /// Node → the segment named by it ([`node_segments`]).
    pub node_seg: BTreeMap<Address, u32>,
    /// Document → its head segment.
    pub head: BTreeMap<usize, u32>,
    /// Document → its segments (a range of indices).
    pub doc_segs: BTreeMap<usize, std::ops::Range<u32>>,
    /// Segment → its node and the nodes enclosing it.
    pub chains: Vec<Vec<Address>>,
    /// Document ID → every graph node of the document.
    pub doc_nodes: BTreeMap<String, Vec<Address>>,
    /// Node → the nodes connected with it by a reference, in either direction.
    pub adjacent: BTreeMap<Address, BTreeSet<Address>>,
    /// Document ID → document index (documents with segments).
    pub doc_by_id: BTreeMap<String, usize>,
}

/// FR-031: the one exclusion predicate for a subject s and one kind of pair X–Y (references,
/// `related` records or, 011 FR-001, unlinked and marked mentions), all as segment nodes.
/// `ends` holds every Y paired with an X in a containment relation with s; `near` holds those
/// and every node enclosing one of them. A node n (with `chain`: n and the nodes enclosing it)
/// is excluded when some Y is in a containment relation with n: Y = n or Y encloses n (Y in
/// `chain`), or n encloses Y (n in `near`).
pub struct Exclusion {
    ends: BTreeSet<Address>,
    near: BTreeSet<Address>,
}

impl Exclusion {
    /// `chain`: a node first, then the nodes enclosing it.
    pub fn excludes(&self, chain: &[Address]) -> bool {
        chain.first().is_some_and(|n| self.near.contains(n))
            || chain.iter().any(|a| self.ends.contains(a))
    }
}

impl<'c> Context<'c> {
    pub fn build(corpus: &Corpus, parsed: &'c Parsed) -> Context<'c> {
        // Independent parts in parallel (each deterministic on its own).
        let ((segs, index), (mentions, _)) = rayon::join(
            || {
                let segs = segments(corpus, parsed);
                let index = Index::build(&segs);
                (segs, index)
            },
            || plumb_core::mentions::all(corpus, parsed),
        );
        let related = plumb_core::notlinks::related_pairs(corpus);
        // 011 FR-002: a dismissed mention is no evidence (no exclusion, no vocabulary citation).
        let mut mentions = mentions;
        mentions.retain(|m| m.status != MentionStatus::Dismissed);
        let signals = Signals::build(corpus, parsed, &segs, &mentions, &related);
        let node_seg = node_segments(parsed, &segs);
        let mut head = BTreeMap::new();
        let mut doc_segs: BTreeMap<usize, std::ops::Range<u32>> = BTreeMap::new();
        for (i, s) in segs.iter().enumerate() {
            let i = i as u32;
            if s.level == 0 {
                head.insert(s.doc, i);
            }
            doc_segs.entry(s.doc).or_insert(i..i).end = i + 1;
        }
        let chains = segs
            .iter()
            .map(|s| {
                let node = s.node().clone();
                let mut v = parsed.documents[s.doc].containers(&node);
                v.insert(0, node);
                v
            })
            .collect();
        let mut doc_nodes: BTreeMap<String, Vec<Address>> = BTreeMap::new();
        for a in parsed.graph.addresses() {
            doc_nodes
                .entry(a.doc_id().to_string())
                .or_default()
                .push(a.clone());
        }
        let mut adjacent: BTreeMap<Address, BTreeSet<Address>> = BTreeMap::new();
        for (from, to) in signals
            .out_refs
            .iter()
            .flat_map(|(f, ts)| ts.keys().map(move |t| (f, t)))
        {
            adjacent.entry(from.clone()).or_default().insert(to.clone());
            adjacent.entry(to.clone()).or_default().insert(from.clone());
        }
        let doc_by_id = head
            .keys()
            .filter_map(|&d| parsed.documents[d].id.as_ref().map(|i| (i.to_string(), d)))
            .collect();
        Context {
            parsed,
            segs,
            index,
            signals,
            node_seg,
            head,
            doc_segs,
            chains,
            doc_nodes,
            adjacent,
            doc_by_id,
        }
    }

    /// `a` and the nodes enclosing it.
    fn chain(&self, a: &Address) -> Vec<Address> {
        let mut v = vec![a.clone()];
        if let Some(&d) = self.doc_by_id.get(a.doc_id()) {
            v.extend(self.parsed.documents[d].containers(a));
        }
        v
    }

    /// FR-031: the subject's three exclusions (references, then `related` records, then 011
    /// FR-001 unlinked and marked mentions). `around`: the nodes in a containment relation
    /// with the subject.
    fn exclusions(&self, around: &BTreeSet<Address>) -> [Exclusion; 3] {
        [
            &self.adjacent,
            &self.signals.notlinked,
            &self.signals.mentioned,
        ]
        .map(|pairs| {
            let ends: BTreeSet<Address> = around
                .iter()
                .flat_map(|x| pairs.get(x).into_iter().flatten())
                .cloned()
                .collect();
            let near = ends.iter().flat_map(|y| self.chain(y)).collect();
            Exclusion { ends, near }
        })
    }

    /// The nodes in a containment relation with `subject`: itself, the nodes enclosing it and
    /// the nodes inside it.
    fn around(&self, subject: &SubjectSpec) -> (BTreeSet<Address>, BTreeSet<Address>) {
        let doc = &self.parsed.documents[subject.doc];
        let nodes = self
            .doc_nodes
            .get(subject.address.doc_id())
            .into_iter()
            .flatten();
        // The subject and the nodes inside it.
        let inside: BTreeSet<Address> = match subject.address.anchor() {
            None => nodes.cloned().collect(),
            Some(_) => nodes
                .filter(|a| **a == subject.address || doc.containers(a).contains(&subject.address))
                .cloned()
                .collect(),
        };
        let mut around = inside.clone();
        around.extend(doc.containers(&subject.address));
        (inside, around)
    }

    /// FR-030: resolve a subject argument (document ID, section address or corpus file path
    /// of a document with a usable ID).
    pub fn subject(&self, arg: &str) -> Result<SubjectSpec, Box<RelatedRefusal>> {
        let docs = &self.parsed.documents;
        let usable_doc = |di: usize| self.head.contains_key(&di);
        if let Ok(p) = RelPath::new(arg)
            && let Some(di) = docs.iter().position(|d| d.path == p)
        {
            if usable_doc(di) {
                let id = docs[di].id.as_ref().expect("usable");
                return Ok(SubjectSpec {
                    address: Address::file(id),
                    doc: di,
                });
            }
            return Err(refusal(
                arg,
                format!(
                    "{arg} has no usable ID (missing, malformed or declared twice), so it has no segments; give it a unique `id` first (see plumb validate)"
                ),
            ));
        }
        if let Some(a) = Address::parse(arg).filter(|a| !a.is_entry())
            && self.parsed.graph.node(&a).is_some()
            && let Some(di) = docs
                .iter()
                .position(|d| d.id.as_ref().is_some_and(|i| i.as_str() == a.doc_id()))
            && usable_doc(di)
        {
            return Ok(SubjectSpec {
                address: a,
                doc: di,
            });
        }
        let ids: Vec<&str> = self
            .head
            .keys()
            .filter_map(|&di| docs[di].id.as_ref().map(|i| i.as_str()))
            .collect();
        let hint = match plumb_core::hints::closest(arg, ids.iter().copied()) {
            Some(c) => format!(
                "`{arg}` names no document or section with a usable ID; did you mean `{c}`? Pass a document ID, a section address `<id>#<anchor>` or a corpus file path"
            ),
            None => format!(
                "`{arg}` names no document or section with a usable ID; pass a document ID, a section address `<id>#<anchor>` or a corpus file path"
            ),
        };
        Err(refusal(arg, hint))
    }

    /// The ranked list of one subject, uncut, and its excluded counts.
    pub fn rank(&self, subject: &SubjectSpec) -> (Vec<Ranked>, Excluded) {
        let (list, excluded, _) = self.rank_with_exclusions(subject);
        (list, excluded)
    }

    /// [`Context::rank`] plus the subject's three exclusions ([`Context::exclusions`]), so
    /// `--all` reuses them for its document-pair rule instead of computing them again.
    fn rank_with_exclusions(
        &self,
        subject: &SubjectSpec,
    ) -> (Vec<Ranked>, Excluded, [Exclusion; 3]) {
        let doc = &self.parsed.documents[subject.doc];
        let id = doc.id.as_ref().expect("usable").as_str();
        let own = self.doc_segs[&subject.doc].clone();
        // The subject range's segments and the segments enclosing it.
        let (range_segs, enclosing): (Vec<u32>, BTreeSet<u32>) = match subject.address.anchor() {
            None => (own.clone().collect(), BTreeSet::new()),
            Some(a) => {
                let sec = doc
                    .sections
                    .iter()
                    .find(|s| s.anchor.as_str() == a)
                    .expect("a section node has a section");
                let inside: Vec<u32> = own
                    .clone()
                    .filter(|&i| sec.range.contains(&self.segs[i as usize].range.start))
                    .collect();
                let around: BTreeSet<u32> = doc
                    .containers(&subject.address)
                    .iter()
                    .filter_map(|c| self.node_seg.get(c).copied())
                    .collect();
                (inside, around)
            }
        };
        let (inside, around) = self.around(subject);
        let [linked, notlinked, mentioned] = self.exclusions(&around);
        let is_candidate = |c: u32| {
            let s = &self.segs[c as usize];
            if s.doc != subject.doc {
                return true;
            }
            subject.address.anchor().is_some()
                && !range_segs.contains(&c)
                && !enclosing.contains(&c)
        };
        let view = SubjectView {
            segs: &range_segs,
            inside: &inside,
            doc: subject.doc,
            doc_id: id,
            doc_type: doc
                .doc_type
                .as_deref()
                .filter(|t| self.signals.docs_by_type.contains_key(*t)),
        };
        let n = self.segs.len();
        let query = self.index.query(range_segs.iter().map(|&s| s as usize));
        let lex: Evidence = lexical(&self.index, &query, is_candidate)
            .into_iter()
            .map(|(c, (score, shared))| (c, (score, lexical_reasons(&self.index, &shared))))
            .collect();
        let families: [Evidence; 4] = [
            lex,
            self.signals.vocabulary(&view, n, &is_candidate),
            self.signals.neighbourhood(&view, n, &is_candidate),
            self.signals
                .schema(&view, &self.parsed.documents, &self.head, &is_candidate),
        ];
        // FR-031: exclusion, counted over the candidates with evidence.
        let with_evidence: BTreeSet<u32> =
            families.iter().flat_map(|f| f.keys().copied()).collect();
        let mut excluded = Excluded::default();
        let mut out_of_list: BTreeSet<u32> = BTreeSet::new();
        for &c in &with_evidence {
            let chain = &self.chains[c as usize];
            if linked.excludes(chain) {
                excluded.linked += 1;
                out_of_list.insert(c);
            } else if notlinked.excludes(chain) {
                excluded.notlinked += 1;
                out_of_list.insert(c);
            } else if mentioned.excludes(chain) {
                excluded.mentioned += 1;
                out_of_list.insert(c);
            }
        }
        // FR-034: per-family ranks, then the fusion in the fixed family order.
        let mut by_seg: BTreeMap<u32, [Option<Slot>; 4]> = BTreeMap::new();
        for (fi, fam) in families.into_iter().enumerate() {
            let mut v: Vec<(u32, f64, Vec<String>)> = fam
                .into_iter()
                .filter(|(c, _)| !out_of_list.contains(c))
                .map(|(c, (score, reasons))| (c, score, reasons))
                .collect();
            v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for (rank, (c, score, reasons)) in v.into_iter().enumerate() {
                by_seg.entry(c).or_default()[fi] = Some((score, rank + 1, reasons));
            }
        }
        let mut list: Vec<Ranked> = by_seg
            .into_iter()
            .map(|(seg, fams)| {
                let mut score = 0.0;
                let mut families = Families::default();
                for (fi, f) in fams.into_iter().enumerate() {
                    if let Some((s, rank, reasons)) = f {
                        score += 1.0 / (FUSION_K + rank as f64);
                        *families.slot(fi) = Some(Family {
                            score: fixed(s),
                            rank,
                            reasons,
                        });
                    }
                }
                Ranked {
                    seg,
                    score,
                    families,
                }
            })
            .collect();
        list.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.seg.cmp(&b.seg)));
        (list, excluded, [linked, notlinked, mentioned])
    }

    /// An entry's segment fields.
    pub fn candidate(&self, seg: u32) -> Candidate {
        Candidate::of(&self.segs[seg as usize])
    }
}

impl Candidate {
    /// The segment fields of `s` (`plumb related` entries, `plumb sections` segments).
    pub fn of(s: &Segment) -> Candidate {
        Candidate {
            path: s.path.clone(),
            id: s.id.clone(),
            doc_type: s.doc_type.clone(),
            address: s.address.as_ref().map(ToString::to_string),
            within: s.within.as_ref().map(ToString::to_string),
            level: s.level,
            heading: s.heading.clone(),
            heading_path: s.heading_path.clone(),
            lines: [s.lines.0, s.lines.1],
            anchor_command: s.anchor_command.clone(),
            anchor_name_required: s.anchor_name_required,
            anchor_hint: s.anchor_hint.clone(),
            generated: s.generated,
        }
    }
}

/// One family's evidence for an entry: its score, rank and reasons.
type Slot = (f64, usize, Vec<String>);

/// A resolved subject: its address and document.
#[derive(Clone, Debug)]
pub struct SubjectSpec {
    pub address: Address,
    pub doc: usize,
}

/// One ranked candidate: its segment, exact score and families.
#[derive(Clone, Debug)]
pub struct Ranked {
    pub seg: u32,
    pub score: f64,
    pub families: Families,
}

fn refusal(value: &str, hint: String) -> Box<RelatedRefusal> {
    Box::new(RelatedRefusal {
        rule: NO_SUBJECT.to_string(),
        value: value.to_string(),
        hint,
    })
}

/// A score with exactly 6 decimals (Rust's float formatting is exact and platform-independent).
pub fn fixed(x: f64) -> String {
    let s = format!("{x:.6}");
    if s == "-0.000000" {
        "0.000000".to_string()
    } else {
        s
    }
}

/// The `notlink --related` command form of `link_hint` for `subject`.
pub fn notlink_hint(subject: &str) -> String {
    format!("plumb notlink {subject} <candidate> --related --reason <why>")
}

pub(crate) fn early<T: Default>(corpus: &Corpus) -> Option<Run<T>> {
    (!corpus.input_errors.is_empty()).then(|| Run {
        result: T::default(),
        complete: false,
        errors: corpus.input_errors.clone(),
    })
}

/// `plumb related <subject> [--limit n]` (FR-030–FR-035).
pub fn related(corpus: &Corpus, subject: &str, limit: Option<usize>) -> Run<RelatedResult> {
    if let Some(r) = early(corpus) {
        return r;
    }
    let parsed = corpus.parse();
    let ctx = Context::build(corpus, &parsed);
    let (_, complete) = plumb_core::notlinks::advisory_state(corpus);
    let spec = match ctx.subject(subject) {
        Ok(s) => s,
        Err(r) => {
            return Run {
                result: RelatedResult {
                    link_hint: LinkHint {
                        link: LINK_HINT.to_string(),
                        notlink: notlink_hint("<subject>"),
                    },
                    refused: Some(*r),
                    ..RelatedResult::default()
                },
                complete,
                errors: Vec::new(),
            };
        }
    };
    let (list, excluded) = ctx.rank(&spec);
    let limit = limit.unwrap_or(DEFAULT_LIMIT);
    let omitted = list.len().saturating_sub(limit);
    let entries = list
        .into_iter()
        .take(limit)
        .map(|r| RelatedEntry {
            candidate: ctx.candidate(r.seg),
            score: fixed(r.score),
            families: r.families,
        })
        .collect();
    Run {
        result: RelatedResult {
            subject: Some(RelatedSubject {
                address: spec.address.to_string(),
                path: parsed.documents[spec.doc].path.clone(),
            }),
            entries,
            excluded,
            omitted,
            link_hint: LinkHint {
                link: LINK_HINT.to_string(),
                notlink: notlink_hint(spec.address.as_str()),
            },
            refused: None,
        },
        complete,
        errors: Vec::new(),
    }
}

/// `plumb related --all [--limit n]` (FR-037, research R12).
pub fn related_all(corpus: &Corpus, limit: Option<usize>) -> Run<RelatedAllResult> {
    let hint = LinkHint {
        link: LINK_HINT.to_string(),
        notlink: notlink_hint("<subject>"),
    };
    if let Some(mut r) = early::<RelatedAllResult>(corpus) {
        r.result.all = true;
        r.result.link_hint = hint;
        return r;
    }
    let parsed = corpus.parse();
    let ctx = Context::build(corpus, &parsed);
    let (_, complete) = plumb_core::notlinks::advisory_state(corpus);
    // Every document with a usable ID, in path order (head segments are in path order).
    let subjects: Vec<SubjectSpec> = ctx
        .segs
        .iter()
        .filter(|s| s.level == 0)
        .map(|s| SubjectSpec {
            address: s.address.clone().expect("a head segment has an address"),
            doc: s.doc,
        })
        .collect();
    // Each document's rank in path order (the tie-breaks compare paths).
    let mut by_path: Vec<usize> = (0..parsed.documents.len()).collect();
    by_path.sort_by(|a, b| parsed.documents[*a].path.cmp(&parsed.documents[*b].path));
    let mut path_rank = vec![0usize; by_path.len()];
    for (r, d) in by_path.into_iter().enumerate() {
        path_rank[d] = r;
    }
    // Per subject (in parallel, each on its own): its list, reduced to its best entry per other
    // document (the first in list order: score, then path, then line).
    let lists: Vec<(Vec<Ranked>, Excluded)> = subjects
        .par_iter()
        .map(|s| {
            let (list, ex, exclusions) = ctx.rank_with_exclusions(s);
            // FR-037: a document pair linked, recorded not related or (011 FR-001) mentioned
            // anywhere is never listed (FR-031 with the two files: every node of a document is
            // inside its file).
            let mut seen: BTreeSet<usize> = BTreeSet::new();
            let best: Vec<Ranked> = list
                .into_iter()
                .filter(|r| seen.insert(ctx.segs[r.seg as usize].doc))
                .filter(|r| {
                    let file = [ctx.chains[r.seg as usize].last().expect("a file").clone()];
                    !exclusions.iter().any(|x| x.excludes(&file))
                })
                .collect();
            (best, ex)
        })
        .collect();
    let mut excluded = Excluded::default();
    // (unordered document pair, subject index, entry).
    let mut all: Vec<((usize, usize), usize, Ranked)> = Vec::new();
    for (si, (list, ex)) in lists.into_iter().enumerate() {
        excluded.linked += ex.linked;
        excluded.notlinked += ex.notlinked;
        excluded.mentioned += ex.mentioned;
        let a = subjects[si].doc;
        for r in list {
            let b = ctx.segs[r.seg as usize].doc;
            all.push(((a.min(b), a.max(b)), si, r));
        }
    }
    // One entry per pair: the highest score; ties: the subject path sorting first (a total
    // order: a pair has one entry per subject).
    all.par_sort_unstable_by(|(ka, sa, a), (kb, sb, b)| {
        ka.cmp(kb)
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| path_rank[subjects[*sa].doc].cmp(&path_rank[subjects[*sb].doc]))
    });
    all.dedup_by(|later, kept| later.0 == kept.0);
    // Sort key: score (descending), then the lower end's (path, line), then the higher end's;
    // the subject end's line is 1. Distinct pairs have distinct ends: a total order.
    let end = |si: usize, r: &Ranked| {
        let subject = (path_rank[subjects[si].doc], 1u32);
        let s = &ctx.segs[r.seg as usize];
        let cand = (path_rank[s.doc], s.lines.0);
        (subject.min(cand), subject.max(cand))
    };
    let order = |(_, sa, a): &((usize, usize), usize, Ranked),
                 (_, sb, b): &((usize, usize), usize, Ranked)| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| end(*sa, a).cmp(&end(*sb, b)))
    };
    let limit = limit.unwrap_or(DEFAULT_ALL_LIMIT);
    let total = all.len();
    if limit < total {
        all.select_nth_unstable_by(limit, order);
        all.truncate(limit);
    }
    all.sort_unstable_by(order);
    let pairs: Vec<(usize, Ranked)> = all.into_iter().map(|(_, si, r)| (si, r)).collect();
    let omitted = total - pairs.len();
    let pairs = pairs
        .into_iter()
        .map(|(si, r)| {
            let h = &ctx.segs[ctx.head[&subjects[si].doc] as usize];
            let last = ctx.doc_segs[&h.doc].end - 1;
            RelatedPair {
                score: fixed(r.score),
                subject: PairSubject {
                    path: h.path.clone(),
                    id: h.id.clone(),
                    doc_type: h.doc_type.clone(),
                    address: h.id.clone(),
                    lines: [1, ctx.segs[last as usize].lines.1],
                },
                candidate: ctx.candidate(r.seg),
                families: r.families,
            }
        })
        .collect();
    Run {
        result: RelatedAllResult {
            all: true,
            pairs,
            excluded,
            omitted,
            link_hint: hint,
        },
        complete,
        errors: Vec::new(),
    }
}
