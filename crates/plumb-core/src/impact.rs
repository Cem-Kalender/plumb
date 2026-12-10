//! Impact (US2): the dependents to review after a change (FR-014–FR-018b, research R7).
//!
//! - **Target** (FR-014): a corpus path, a document ID or `<id>#<anchor>`. A file target (ID or
//!   path) means the whole file changed: the file and all its sections. A section target means
//!   that section changed.
//! - **Changed items** (FR-015): the target, plus everything that contains it — its enclosing
//!   sections and its file. They are listed in `changed` and never as dependents.
//! - **Distances** (FR-017): a 0-1 BFS over the reversed propagation graph. A hard reference
//!   costs 1 and containment costs 0, since a change to a section is a change to its containers.
//!   Neighbours are visited in address order (the sorted graph helpers).
//! - **Entries** (FR-017): every affected address, other than a changed item, that is the source
//!   of a hard reference to an affected address. Its distance is the number of hard references on
//!   the shortest path from the changed items. `via` lists every reference on a shortest path to
//!   it: its own references to an address one closer, and, through containment, those of its
//!   sections at the same distance.
//! - **Soft** (FR-016): with `--soft`, the direct soft referrers of the changed items, not
//!   followed onward. An address that is already a hard dependent is listed once, as hard.
//! - **Cycles** (FR-018): every cycle component that contains an affected address, in the
//!   FR-018b form.
//!
//! Every step is linear in the size of the graph (up to the logarithmic factor of sorted
//! neighbour lists).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{CycleComponent, EdgeKind, Graph, RefFilter};
use crate::hints::NearIndex;
use crate::model::{Address, Location};
use crate::parse::{Document, RawScalar};
use crate::schema::RefClass;
use crate::validate::finding::RuleCode;
use crate::{Corpus, InputError, Parsed};

/// What to compute impact for.
pub struct ImpactRequest<'a> {
    /// A corpus-relative path, a document ID or `<id>#<anchor>`.
    pub target: &'a str,
    /// Include the direct soft referrers of the changed items (FR-016).
    pub soft: bool,
}

/// One dependent (data-model.md `ImpactEntry`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ImpactEntry {
    pub address: Address,
    /// Number of hard references on the shortest path from the changed items (≥ 1).
    pub distance: u32,
    /// `hard` or `soft`.
    pub class: &'static str,
    /// The references through which the entry was reached, sorted by (path, line).
    pub via: Vec<Location>,
    /// 012 FR-053 (additive): the replacements of this item when it is superseded (a
    /// `replaces = true` reference to it or to a node containing it), sorted; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by: Vec<Address>,
}

/// Why a target was refused: unknown, ambiguous, deleted, malformed, or a file without a usable
/// ID. Shaped like a finding without a location (the target is not in a file).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct TargetError {
    pub rule: RuleCode,
    /// The target as given.
    pub value: String,
    pub message: String,
    pub fix: String,
    /// A target that would be accepted (R14, local rule): omitted when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// The `result` object of `impact` (contracts/output-json.md). The first five fields are the
/// format-1 contract; the rest are additive.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ImpactResult {
    /// The changed items: the target, its enclosing sections and its file (and, for a file
    /// target, all its sections), in byte order.
    pub changed: Vec<Address>,
    /// Dependents at distance 1, sorted by address.
    pub direct: Vec<ImpactEntry>,
    /// Dependents at distance ≥ 2, sorted by (distance, address).
    pub transitive: Vec<ImpactEntry>,
    /// Direct soft referrers of the changed items (only with `--soft`), sorted by address.
    pub soft: Vec<ImpactEntry>,
    /// Cycle components containing an affected address, sorted by smallest member.
    pub cycles: Vec<CycleComponent>,
    /// The target as given.
    pub target: String,
    /// Whether soft referrers were requested (an empty `soft` list is then meaningful).
    pub soft_requested: bool,
    /// Validation findings in the corpus. References with findings are not in the graph, so a
    /// non-zero count means dependents may be missing: run `plumb validate`.
    pub validation_findings: usize,
    /// 002 (additive, FR-038): the number of declared documents, sections and references that
    /// are missing from the graph (so dependents may be missing), counted from what parsing
    /// declared and the graph holds, not from findings. Only this drives the text warning.
    pub graph_findings: usize,
    /// Set when the target was refused; the lists are then empty.
    pub refused: Option<TargetError>,
    /// `impact --changed` only (additive): what the changed items were compared with —
    /// `committed` or `explicit` lock, or `none` for the post-edit adapter's no-lock fallback
    /// (every section of the file counts as changed). Absent for a plain `impact`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_against: Option<&'static str>,
    /// 002 (additive, FR-037): `true` for a plain `impact`, whose `changed` list holds the
    /// queried items (the target and its containers), not items known to have changed; `false`
    /// with `--changed`.
    pub queried: bool,
    /// 003 (additive, FR-011): unlinked mentions, in other documents, of the queried (or
    /// changed) items and of every listed dependent, sorted by (path, line, column, target).
    /// Advisory: computed after the result is final, never part of the dependents.
    pub mentions: Vec<crate::mentions::Mention>,
    /// 003 (additive, FR-026): always `declared`: only declared references are followed;
    /// text that names an item without a reference is in `mentions`, never a dependent.
    pub covers: &'static str,
    /// 006 (additive, FR-025 (b)): the problems of `plumb.notlinks` (absent when none). A
    /// malformed line sets `complete: false`; the exit code is unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
    /// 012 FR-053 (additive): the replacements of the queried target (a plain `impact`) or of the
    /// file (`--changed`) when it is superseded, sorted; omitted when empty or refused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by: Vec<Address>,
}

/// 012 FR-053: `superseded_by` of the result (the target node `target`, when resolved) and of
/// every listed entry. Run after the result is final; changes nothing without superseded nodes.
fn fill_superseded(parsed: &Parsed, target: Option<NodeIndex>, r: &mut ImpactResult) {
    let sup = &parsed.superseded;
    if sup.is_empty() {
        return;
    }
    let g = &parsed.graph;
    r.superseded_by = target.map_or_else(Vec::new, |n| sup.of_node(g, n));
    for e in r
        .direct
        .iter_mut()
        .chain(r.transitive.iter_mut())
        .chain(r.soft.iter_mut())
    {
        e.superseded_by = sup.of(g, &e.address);
    }
}

/// FR-011: the unlinked mentions of `r`'s changed items and listed dependents (advisory; run
/// after the result is final).
pub fn mentions_of(
    corpus: &Corpus,
    parsed: &Parsed,
    r: &ImpactResult,
) -> Vec<crate::mentions::Mention> {
    let targets: BTreeSet<Address> = r
        .changed
        .iter()
        .chain(r.direct.iter().map(|e| &e.address))
        .chain(r.transitive.iter().map(|e| &e.address))
        .chain(r.soft.iter().map(|e| &e.address))
        .cloned()
        .collect();
    crate::mentions::unlinked_of(corpus, parsed, &targets)
}

/// FR-038: the number of declarations that did not make it into the graph, so impact may miss
/// dependents. Decided by construction, from what parsing declared and what the graph holds,
/// not from which rules fired:
///
/// - a document: a corpus file that starts a frontmatter block but has no file node (no usable
///   ID, or an ID declared twice), and a corpus file whose content or path is not valid
///   UTF-8 (`file.encoding`). Files that cannot be opened or have an invalid corpus path are
///   not counted: nothing is known about what they declare (they are input errors, exit 5);
/// - a section: a heading's anchor (its first anchor marker) that is not a section node (a
///   rejected anchor, an anchor declared twice, or a file without a node);
/// - a reference: a declared reference (frontmatter `refs` item or reference marker) that is
///   not an edge, matched one by one on (location, type, target), so references sharing a line
///   are told apart; including references without a source address;
/// - an anchor or reference declaration the parser ignored (`Document::ignored_declarations`).
///
/// Problems that leave the graph as it is (fields, types, constraints, cycles, a malformed
/// marker that declares nothing, an extra anchor marker, a duplicate key outside `refs`) count
/// nothing. Linear in the parsed corpus (plus ordered lookups).
pub(crate) fn dropped_declarations(corpus: &Corpus, parsed: &Parsed) -> usize {
    let graph = &parsed.graph;
    // Reference edges as a multiset keyed by (location, type, target): several references can
    // share a line (a flow-style `refs` list), so a location alone does not identify one.
    let mut edges: BTreeMap<(&Location, &str, &str), usize> = BTreeMap::new();
    for (_, to, kind) in graph.edges() {
        crate::work::step(1);
        if let EdgeKind::Ref { loc, ref_type, .. } = kind {
            crate::work::lookup(edges.len());
            *edges
                .entry((loc, ref_type.as_str(), to.as_str()))
                .or_default() += 1;
        }
    }
    let mut dropped = corpus
        .input_errors
        .iter()
        .filter(|e| e.kind == crate::InputErrorKind::Encoding)
        .count();
    for d in &parsed.documents {
        crate::work::step(1);
        let file = d.id.as_ref().map(Address::file);
        let has_node = file.as_ref().is_some_and(|f| graph.node(f).is_some());
        if d.frontmatter_block && !has_node {
            dropped += 1;
        }
        for s in &d.sections {
            crate::work::step(1);
            let node =
                d.id.as_ref()
                    .and_then(|id| graph.node(&Address::section(id, &s.anchor)));
            if node.is_none() {
                dropped += 1;
            }
        }
        for e in &d.entries {
            crate::work::step(1);
            let node =
                d.id.as_ref()
                    .and_then(|id| graph.node(&Address::entry(id, &e.key)));
            if node.is_none() {
                dropped += 1;
            }
        }
        dropped += d.rejected_anchors.len();
        for r in d.references() {
            crate::work::lookup(edges.len());
            // `Address::parse` keeps a valid target's text as it is, so the text is the key.
            let edge = edges
                .get_mut(&(&r.loc, r.ref_type.as_str(), r.target.as_str()))
                .filter(|n| **n > 0);
            match edge {
                Some(n) => *n -= 1,
                None => dropped += 1,
            }
        }
        dropped += d.unsourced_refs.len();
        dropped += d.ignored_declarations.len();
    }
    dropped
}

/// An impact run: the result, whether all input was processed, and the input errors.
#[derive(Clone, Debug)]
pub struct Impact {
    pub result: ImpactResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Compute the impact of a change to `req.target`.
pub fn impact(corpus: &Corpus, req: &ImpactRequest<'_>) -> Impact {
    let parsed = corpus.parse();
    let validation = crate::validate::validate_parsed(corpus, &parsed);
    let mut result = ImpactResult {
        changed: Vec::new(),
        direct: Vec::new(),
        transitive: Vec::new(),
        soft: Vec::new(),
        cycles: Vec::new(),
        target: req.target.to_string(),
        soft_requested: req.soft,
        validation_findings: validation.result.findings.len(),
        graph_findings: dropped_declarations(corpus, &parsed),
        refused: None,
        changed_against: None,
        queried: true,
        mentions: Vec::new(),
        covers: "declared",
        notlinks_problems: Vec::new(),
        superseded_by: Vec::new(),
    };
    match resolve(corpus, &parsed, req.target) {
        Err(e) => result.refused = Some(e),
        Ok(seeds) => {
            compute(
                &parsed.graph,
                &validation.result.cycles,
                &seeds,
                req.soft,
                &RefFilter::hard(&corpus.schema),
                &mut result,
            );
            // The first seed is the target itself (`resolve`).
            fill_superseded(&parsed, seeds.first().copied(), &mut result);
        }
    }
    // 003: advisory, after the result is final (Principle V).
    result.mentions = mentions_of(corpus, &parsed, &result);
    let (problems, notlinks_ok) = crate::notlinks::advisory_state(corpus);
    result.notlinks_problems = problems;
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    Impact {
        result,
        complete: validation.complete && notlinks_ok,
        errors,
    }
}

/// What `impact --changed` computes impact for.
pub struct ChangedRequest<'a> {
    /// A corpus-relative path or a document ID (a whole file).
    pub target: &'a str,
    pub soft: bool,
    /// Without a baseline, count every section of the file as changed (the post-edit adapter's
    /// no-lock fallback) instead of reporting "no baseline".
    pub fallback: bool,
}

/// An `impact --changed` run.
#[derive(Clone, Debug)]
pub struct ImpactChanged {
    pub result: ImpactResult,
    /// No explicit baseline and no committed lock, and no fallback requested (CLI exit 4).
    pub no_baseline: bool,
    /// The validation findings in the target file (the post-edit adapter shows them first).
    pub file_findings: Vec<crate::validate::finding::Finding>,
    /// 002 FR-028: the direct requirements of the changed items, with text (the post-edit
    /// adapter shows them after the dependents). Not part of the `impact` JSON result.
    pub requirements: Vec<crate::output::RequirementEntry>,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// `impact --changed <file>` (T088): the changed items are the file and those of its sections
/// whose fingerprint differs from the baseline (the explicit baseline, else the committed lock),
/// or that the baseline does not have (a new file or anchor counts entirely). A section change
/// always changes its file's fingerprint, and its enclosing sections', so the set is closed under
/// FR-015. Nothing changed (formatting or markers only) → no changed items and no dependents.
pub fn impact_changed(corpus: &Corpus, req: &ChangedRequest<'_>) -> ImpactChanged {
    let parsed = corpus.parse();
    let mut run = impact_changed_parsed(corpus, &parsed, req);
    // 003: advisory, after the result is final (Principle V). The post-edit hook, which calls
    // `impact_changed_parsed`, shows its own mention block instead.
    run.result.mentions = mentions_of(corpus, &parsed, &run.result);
    // 006 FR-025 (b): the advisory list may miss dismissals.
    let (problems, notlinks_ok) = crate::notlinks::advisory_state(corpus);
    run.result.notlinks_problems = problems;
    run.complete &= notlinks_ok;
    run
}

/// [`impact_changed`] on an already parsed corpus (the post-edit hook shares the parse with
/// the old → new texts, 002 US2).
pub fn impact_changed_parsed(
    corpus: &Corpus,
    parsed: &Parsed,
    req: &ChangedRequest<'_>,
) -> ImpactChanged {
    let validation = crate::validate::validate_parsed(corpus, parsed);
    let (baseline, against) = match (&corpus.baseline, &corpus.lock) {
        (Some(b), _) => (Some(b), "explicit"),
        (None, Some(l)) => (Some(l), "committed"),
        (None, None) => (None, "none"),
    };
    let no_baseline = baseline.is_none() && !req.fallback;
    let mut result = ImpactResult {
        changed: Vec::new(),
        direct: Vec::new(),
        transitive: Vec::new(),
        soft: Vec::new(),
        cycles: Vec::new(),
        target: req.target.to_string(),
        soft_requested: req.soft,
        validation_findings: validation.result.findings.len(),
        graph_findings: dropped_declarations(corpus, parsed),
        refused: None,
        changed_against: (!no_baseline).then_some(against),
        queried: false,
        mentions: Vec::new(),
        covers: "declared",
        notlinks_problems: Vec::new(),
        superseded_by: Vec::new(),
    };
    let mut file_findings = Vec::new();
    let part = Address::parse(req.target).filter(|a| !a.is_file());
    let resolved = if let Some(part) = part {
        Err(refuse(
            RuleCode::RefMalformed,
            req.target,
            format!(
                "`--changed` takes a whole file, but `{}` is {}",
                req.target,
                if part.is_entry() {
                    "an entry"
                } else {
                    "a section"
                }
            ),
            "pass the file's corpus-relative path or its ID",
        ))
    } else {
        resolve(corpus, parsed, req.target)
    };
    match resolved {
        Err(e) => result.refused = Some(e),
        Ok(seeds) => {
            let file_node = seeds.first().copied();
            if let Some(file) = seeds.first().map(|n| parsed.graph.address(*n))
                && let Some(doc) = parsed
                    .documents
                    .iter()
                    .find(|d| d.id.as_ref().map(|i| i.as_str()) == Some(file.doc_id()))
            {
                file_findings = validation
                    .result
                    .findings
                    .iter()
                    .filter(|f| f.path == doc.path)
                    .cloned()
                    .collect();
            }
            if !no_baseline {
                let current = crate::stale::current_fingerprints(parsed);
                let changed: Vec<NodeIndex> = seeds
                    .into_iter()
                    .filter(|n| {
                        crate::work::step(1);
                        let a = parsed.graph.address(*n);
                        match baseline.and_then(|b| b.nodes.get(a)) {
                            None => true,
                            Some(node) => current.get(a).copied() != Some(node.fp.as_str()),
                        }
                    })
                    .collect();
                compute(
                    &parsed.graph,
                    &validation.result.cycles,
                    &changed,
                    req.soft,
                    &RefFilter::hard(&corpus.schema),
                    &mut result,
                );
            }
            fill_superseded(parsed, file_node, &mut result);
        }
    }
    let requirements = crate::requirements::of_changed(corpus, parsed, &result.changed);
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    ImpactChanged {
        result,
        no_baseline,
        file_findings,
        requirements,
        complete: validation.complete,
        errors,
    }
}

fn refuse(rule: RuleCode, target: &str, message: String, fix: &str) -> TargetError {
    TargetError {
        rule,
        value: target.to_string(),
        message,
        fix: fix.to_string(),
        suggestion: None,
    }
}

const FIX_TARGET: &str =
    "pass a document ID, `<id>#<anchor>`, or the corpus-relative path of a knowledge file";

/// The file node and all section nodes of `doc` (a file target: the whole file changed).
fn file_seeds(g: &Graph, doc: &Document, file: &Address) -> Vec<NodeIndex> {
    let mut seeds: Vec<NodeIndex> = g.node(file).into_iter().collect();
    if let Some(id) = &doc.id {
        for s in &doc.sections {
            crate::work::step(1);
            if let Some(n) = g.node(&Address::section(id, &s.anchor)) {
                seeds.push(n);
            }
        }
        // 006 US6: the file's entries changed with it.
        for e in &doc.entries {
            crate::work::step(1);
            if let Some(n) = g.node(&Address::entry(id, &e.key)) {
                seeds.push(n);
            }
        }
    }
    seeds
}

/// Resolve the target to its seed nodes, or refuse it with a reason and, where possible, an
/// acceptable suggestion (an existing, unambiguous address).
pub(crate) fn resolve(
    corpus: &Corpus,
    parsed: &Parsed,
    target: &str,
) -> Result<Vec<NodeIndex>, TargetError> {
    let g = &parsed.graph;
    let docs = &parsed.documents;
    // 1. A corpus path.
    if let Some(doc) = docs.iter().find(|d| d.path.as_str() == target) {
        return match &doc.id {
            None => {
                let (rule, what) = match &doc.raw_id {
                    RawScalar::Absent | RawScalar::Null => (RuleCode::IdMissing, "has no `id`"),
                    _ => (RuleCode::IdFormat, "has an `id` that is not a valid ID"),
                };
                Err(refuse(
                    rule,
                    target,
                    format!("`{target}` {what}, so it has no address in the graph"),
                    "fix the file's `id` (see `plumb validate`), then run impact again",
                ))
            }
            Some(id) => {
                let file = Address::file(id);
                if g.is_ambiguous(&file) {
                    Err(ambiguous(target, &file))
                } else {
                    Ok(file_seeds(g, doc, &file))
                }
            }
        };
    }
    // 2. An address.
    let Some(addr) = Address::parse(target) else {
        let (rule, message) = if target.contains('/') || target.ends_with(".md") {
            (
                RuleCode::RefUnknownTarget,
                format!("no knowledge file at `{target}` in the corpus"),
            )
        } else {
            (
                RuleCode::RefMalformed,
                format!("`{target}` is neither a corpus path nor an address `<id>[#<anchor>]`"),
            )
        };
        let mut e = refuse(rule, target, message, FIX_TARGET);
        if rule == RuleCode::RefUnknownTarget {
            // The closest knowledge file that resolves.
            let paths = docs
                .iter()
                .filter(|d| {
                    d.id.as_ref()
                        .is_some_and(|id| !g.is_ambiguous(&Address::file(id)))
                })
                .map(|d| d.path.as_str().to_string());
            e.suggestion = NearIndex::new(paths)
                .near(target)
                .first()
                .map(|s| s.to_string());
        }
        return Err(e);
    };
    if let Some(n) = g.node(&addr) {
        if addr.is_file() {
            let doc = docs
                .iter()
                .find(|d| d.id.as_ref().map(|i| i.as_str()) == Some(addr.doc_id()))
                .expect("a file node comes from a document");
            return Ok(file_seeds(g, doc, &addr));
        }
        return Ok(vec![n]);
    }
    if g.is_ambiguous(&addr) {
        return Err(ambiguous(target, &addr));
    }
    if let Some(node) = corpus.lock.as_ref().and_then(|l| l.nodes.get(&addr)) {
        return Err(refuse(
            RuleCode::RefDeletedTarget,
            target,
            format!(
                "`{target}` no longer exists; it was at `{}` at the last lock",
                node.path
            ),
            "pass the address it was moved or renamed to",
        ));
    }
    // 006 US6 (FR-054): an entry address of an existing document without that entry.
    if let Some((message, fix, container)) =
        crate::numbering::unknown_entry(&corpus.schema, docs, &addr)
    {
        let mut e = refuse(RuleCode::RefUnknownTarget, target, message, &fix);
        e.suggestion = container.map(|c| c.to_string());
        return Err(e);
    }
    let file = Address::parse(addr.doc_id()).expect("the ID part of an address is an address");
    if let (Some(anchor), Some(_)) = (addr.anchor(), g.node(&file)) {
        // The file exists; the anchor does not. Suggest the closest anchor of that file.
        let prefix = format!("{}#", addr.doc_id());
        let anchors = g
            .addresses()
            .filter_map(|a| a.as_str().strip_prefix(&prefix).map(str::to_string));
        let mut e = refuse(
            RuleCode::RefUnknownAnchor,
            target,
            format!("`{}` has no section with anchor `{anchor}`", addr.doc_id()),
            FIX_TARGET,
        );
        e.suggestion = NearIndex::new(anchors)
            .near(anchor)
            .first()
            .map(|a| format!("{prefix}{a}"));
        return Err(e);
    }
    // Unknown document: suggest the closest ID that resolves, keeping the anchor if it exists.
    let ids = g
        .addresses()
        .filter(|a| a.is_file())
        .map(|a| a.as_str().to_string());
    let mut e = refuse(
        RuleCode::RefUnknownTarget,
        target,
        format!("no document has the ID `{}`", addr.doc_id()),
        FIX_TARGET,
    );
    e.suggestion = NearIndex::new(ids)
        .near(addr.doc_id())
        .first()
        .map(|id| match addr.anchor() {
            Some(a)
                if g.node(&Address::parse(&format!("{id}#{a}")).expect("slug parts"))
                    .is_some() =>
            {
                format!("{id}#{a}")
            }
            _ => id.to_string(),
        });
    Err(e)
}

fn ambiguous(target: &str, addr: &Address) -> TargetError {
    let message = if addr.is_file() {
        format!("the ID `{addr}` is declared by more than one file")
    } else {
        format!("the anchor of `{addr}` is declared more than once in its file")
    };
    refuse(
        RuleCode::RefAmbiguousTarget,
        target,
        message,
        "make the ID or anchor unique (see `plumb validate`), then run impact again",
    )
}

/// The 0-1 BFS and the entry, soft and cycle lists (FR-015–FR-018). `filter` selects the
/// references the traversal follows besides containment (003 research R6; `class:hard` here).
fn compute(
    g: &Graph,
    all_cycles: &[CycleComponent],
    seeds: &[NodeIndex],
    soft: bool,
    filter: &RefFilter,
    out: &mut ImpactResult,
) {
    // dist: shortest number of hard references from the seeds; containment costs 0.
    let mut dist: BTreeMap<NodeIndex, u32> = BTreeMap::new();
    let mut queue: VecDeque<(NodeIndex, u32)> = VecDeque::new();
    for &s in seeds {
        crate::work::lookup(dist.len());
        if dist.insert(s, 0).is_none() {
            queue.push_back((s, 0));
        }
    }
    while let Some((n, d)) = queue.pop_front() {
        crate::work::lookup(dist.len());
        if dist.get(&n) != Some(&d) {
            continue; // settled earlier with a smaller distance
        }
        for (source, kind) in g.incoming(n) {
            crate::work::step(1);
            if !filter.follows(kind) {
                continue;
            }
            let (nd, front) = match kind {
                EdgeKind::Contains => (d, true),
                _ => (d + 1, false),
            };
            crate::work::lookup(dist.len());
            if dist.get(&source).is_none_or(|&old| nd < old) {
                dist.insert(source, nd);
                if front {
                    queue.push_front((source, nd));
                } else {
                    queue.push_back((source, nd));
                }
            }
        }
    }
    let changed: BTreeSet<NodeIndex> = dist
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(n, _)| *n)
        .collect();
    out.changed = changed.iter().map(|n| g.address(*n).clone()).collect();
    out.changed.sort();

    // Entries: affected, not changed, and the source of a hard reference to an affected node.
    // `via` is every reference on a shortest path to the entry (FR-017), including references
    // of its sections that reach it through containment.
    let mut vias: BTreeMap<NodeIndex, Vec<Location>> = BTreeMap::new();
    let mut hard: Vec<ImpactEntry> = Vec::new();
    for (&n, &d) in &dist {
        if changed.contains(&n) {
            continue;
        }
        let is_source = g.outgoing(n).into_iter().any(|(to, kind)| {
            crate::work::step(1);
            crate::work::lookup(dist.len());
            filter.selects(kind).is_some() && dist.contains_key(&to)
        });
        if is_source {
            hard.push(ImpactEntry {
                address: g.address(n).clone(),
                distance: d,
                class: "hard",
                via: shortest_via(g, filter, &dist, n, &mut vias).to_vec(),
                superseded_by: Vec::new(),
            });
        }
    }
    hard.sort_by(|a, b| (a.distance, &a.address).cmp(&(b.distance, &b.address)));
    let hard_set: BTreeSet<&Address> = hard.iter().map(|e| &e.address).collect();

    if soft {
        let mut referrers: BTreeMap<Address, Vec<Location>> = BTreeMap::new();
        for c in &changed {
            for (source, kind) in g.incoming(*c) {
                crate::work::step(1);
                let EdgeKind::Ref {
                    class: RefClass::Soft,
                    loc,
                    ..
                } = kind
                else {
                    continue;
                };
                let addr = g.address(source);
                if changed.contains(&source) || hard_set.contains(addr) {
                    continue;
                }
                referrers.entry(addr.clone()).or_default().push(loc.clone());
            }
        }
        out.soft = referrers
            .into_iter()
            .map(|(address, mut via)| {
                via.sort();
                via.dedup();
                ImpactEntry {
                    address,
                    distance: 1,
                    class: "soft",
                    via,
                    superseded_by: Vec::new(),
                }
            })
            .collect();
    }

    let (direct, transitive): (Vec<ImpactEntry>, Vec<ImpactEntry>) =
        hard.into_iter().partition(|e| e.distance == 1);
    out.direct = direct;
    out.transitive = transitive;

    let affected: BTreeSet<&Address> = dist.keys().map(|n| g.address(*n)).collect();
    out.cycles = all_cycles
        .iter()
        .filter(|c| {
            c.members.iter().any(|m| {
                crate::work::lookup(affected.len());
                affected.contains(m)
            })
        })
        .cloned()
        .collect();
}

/// The references on the shortest paths to the affected node `n` (distance ≥ 1): its own hard
/// references to a node one closer, plus those of its sections at the same distance (a change to
/// a section is a change to its containers, at cost 0). Memoized in `vias`; the recursion follows
/// containment only, so its depth is the heading depth. Sorted by (path, line), no duplicates.
fn shortest_via<'v>(
    g: &Graph,
    filter: &RefFilter,
    dist: &BTreeMap<NodeIndex, u32>,
    n: NodeIndex,
    vias: &'v mut BTreeMap<NodeIndex, Vec<Location>>,
) -> &'v [Location] {
    crate::work::lookup(vias.len());
    if !vias.contains_key(&n) {
        let d = dist[&n];
        let mut via: Vec<Location> = Vec::new();
        for (to, kind) in g.outgoing(n) {
            crate::work::step(1);
            crate::work::lookup(dist.len());
            let Some(&td) = dist.get(&to) else { continue };
            match kind {
                EdgeKind::Ref { .. } if td + 1 == d => {
                    if let Some((_, loc)) = filter.selects(kind) {
                        via.push(loc.clone());
                    }
                }
                EdgeKind::Contains if td == d => {
                    let child = shortest_via(g, filter, dist, to, vias);
                    crate::work::step(child.len());
                    via.extend_from_slice(child);
                }
                _ => {}
            }
        }
        via.sort();
        via.dedup();
        vias.insert(n, via);
    }
    &vias[&n]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RelPath;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");

    /// `n` rules in a chain: rule i requires rule i-1 (file level); rule 0 has a section.
    fn chain(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for i in 0..n {
            let refs = if i == 0 {
                String::new()
            } else {
                format!("refs:\n  requires:\n    - rule-c{:06}\n", i - 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n{refs}---\n# C\n\n## S\n<!-- plumb:anchor s -->\n\nText.\n"
                ),
            );
        }
        c
    }

    /// FR-038: counting dropped declarations is linear: the edges, documents, sections and
    /// references it scans (plus ordered lookups). Every file of the chain also declares one
    /// reference to an unknown target, so exactly `n` declarations are dropped. 4× the input
    /// costs at most 6× the counted work (quadratic would be 16×).
    #[test]
    fn dropped_declarations_work_is_linear() {
        let measure = |n: usize| {
            let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
            for i in 0..n {
                let refs = if i == 0 {
                    String::new()
                } else {
                    format!("refs:\n  requires:\n    - rule-c{:06}\n", i - 1)
                };
                c.insert_file(
                    RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                    &format!(
                        "---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n{refs}---\n# C\n\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires rule-nope -->\n\nText.\n"
                    ),
                );
            }
            let parsed = c.parse();
            crate::work::take();
            let dropped = dropped_declarations(&c, &parsed);
            let w = crate::work::take();
            assert_eq!(dropped, n);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        eprintln!(
            "dropped declarations: work {small} → {large} ({:.2}×)",
            large as f64 / small as f64
        );
        assert!(small > 0);
        assert!(
            large <= small * 6,
            "dropped-declarations work {small} → {large} for 4× the input"
        );
    }

    /// Impact work (items touched by the BFS, the entry pass and the soft pass) is linear in
    /// the graph: 4× the input costs at most 6× the counted work (quadratic would be 16×).
    #[test]
    fn impact_work_is_linear() {
        let measure = |n: usize| {
            let c = chain(n);
            let parsed = c.parse();
            let seeds = vec![
                parsed
                    .graph
                    .node(&Address::parse("rule-c000000#s").unwrap())
                    .unwrap(),
            ];
            let mut out = ImpactResult {
                changed: vec![],
                direct: vec![],
                transitive: vec![],
                soft: vec![],
                cycles: vec![],
                target: String::new(),
                soft_requested: true,
                validation_findings: 0,
                graph_findings: 0,
                refused: None,
                changed_against: None,
                queried: true,
                mentions: vec![],
                covers: "declared",
                notlinks_problems: vec![],
                superseded_by: vec![],
            };
            crate::work::take();
            let filter = RefFilter::hard(&c.schema);
            compute(&parsed.graph, &[], &seeds, true, &filter, &mut out);
            let w = crate::work::take();
            assert_eq!(out.direct.len() + out.transitive.len(), n - 1);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        eprintln!(
            "impact: work {small} → {large} ({:.2}×)",
            large as f64 / small as f64
        );
        assert!(small > 0);
        assert!(
            large <= small * 6,
            "impact work {small} → {large} for 4× the input"
        );
    }
}
