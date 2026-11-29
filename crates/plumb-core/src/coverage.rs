//! Coverage (003 US2, FR-014–FR-019; research R6, R7; data-model.md "Coverage"): which nodes of a
//! set X have no path to (upstream) or from (downstream) any node of a set Y over chosen
//! reference types.
//!
//! **Per-item definition** (FR-016). X node `x` is covered when a Y node outside `x`'s own
//! document is reached by the traversal that `requirements` (upstream) or `impact` (downstream)
//! performs for `x`, following containment and the selected reference types (`RefFilter`), within
//! `max_depth` references when given:
//!
//! - upstream (as [`crate::requirements`]): `x` and its subsections are fully expanded (every
//!   reached node's subsections are reached at the same distance), a selected reference costs 1,
//!   and `x`'s enclosing sections and file contribute their own references only (they are not
//!   expanded downwards, so `x`'s siblings never count);
//! - downstream (as [`crate::impact`]): from `x` (a file: the file and all its sections) over
//!   incoming edges — containers at cost 0, referrers over a selected reference at cost 1.
//!
//! **Multi-source computation** (research R6). One search from the Y set in the reverse
//! direction of the per-item traversal. Every node keeps at most two labels `(distance,
//! witness)` whose witnesses lie in distinct documents: the best one, and the best one from
//! another document than the first. A Y node in `x`'s own document never covers `x`, so `x`
//! needs the best label from another document, which is always one of the two. Upstream, every
//! node also keeps up to two "references only" labels (reached through one of its own
//! references), which are what an enclosing section or the file of `x` contributes. Labels are
//! settled in `(distance, witness address)` order from a priority queue, so the first label a node
//! accepts per document is that document's best, and ties go to the smallest witness address.
//! Each node accepts at most four labels and each accepted label is pushed once along each
//! incident edge: O((nodes + edges) · log) whatever the size of X. The witness path is rebuilt
//! from the predecessor stored with each label.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{CycleStep, EdgeKind, Graph, RefFilter};
use crate::model::{Address, RelPath};
use crate::parse::Document;
use crate::schema::{RefClass, Schema};
use crate::{Corpus, InputError};

/// data-model.md `Selector.kind`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    File,
    Section,
    /// 006 US6: an entry (one table row or list item of a register).
    Entry,
    #[default]
    Any,
}

/// `=` or `!=` (data-model.md `Selector.where`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub enum Op {
    /// The field's value is the value; for a list field, the list contains it. A missing field
    /// never satisfies it.
    #[serde(rename = "=")]
    Eq,
    /// The negation of `=`: a missing field always satisfies it.
    #[serde(rename = "!=")]
    Ne,
}

/// One field condition of a selector.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Condition {
    pub field: String,
    pub op: Op,
    pub value: String,
}

impl Condition {
    /// The CLI form (contracts/cli.md): the first `!=` splits field and value, else the first
    /// `=`; a value may contain `=`. `None` when the text has no `=` at all.
    pub fn parse(text: &str) -> Option<Condition> {
        let (field, op, value) = match text.split_once("!=") {
            Some((f, v)) => (f, Op::Ne, v),
            None => {
                let (f, v) = text.split_once('=')?;
                (f, Op::Eq, v)
            }
        };
        Some(Condition {
            field: field.to_string(),
            op,
            value: value.to_string(),
        })
    }

    /// Whether a document with these field values (the export's `fields`) satisfies the
    /// condition (003/FR-015): `=` holds when the value equals it, or a list contains it; a
    /// missing field never satisfies `=`; `!=` is its negation. Shared by `coverage` and the
    /// `[view] exclude` selectors (004 research R7).
    pub fn matches_fields(&self, fields: &BTreeMap<String, crate::export::FieldValue>) -> bool {
        crate::work::lookup(fields.len());
        let has = match fields.get(&self.field) {
            None => false,
            Some(crate::export::FieldValue::One(v)) => *v == self.value,
            Some(crate::export::FieldValue::Many(vs)) => {
                crate::work::step(vs.len());
                vs.contains(&self.value)
            }
        };
        match self.op {
            Op::Eq => has,
            Op::Ne => !has,
        }
    }
}

/// data-model.md `Selector`: document types (none = all, untyped documents included), node
/// kind and field conditions (all must hold). A section has its file's type and fields.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Selector {
    /// Sorted, without duplicates, in the resolved request.
    pub doc_types: Vec<String>,
    pub kind: NodeKind,
    #[serde(rename = "where")]
    pub where_: Vec<Condition>,
}

/// `upstream` (X's references lead to Y, as `requirements`) or `downstream` (Y's references lead
/// to X, as `impact`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Upstream,
    Downstream,
}

/// data-model.md `CoverageRequest`; in the result, the request as resolved: document types and
/// `via` sorted without duplicates (`class:` selectors kept as given) and `via_types` the
/// expanded reference type names, sorted (filled in by the command; ignored on input).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CoverageRequest {
    pub from: Selector,
    pub to: Selector,
    /// Reference type names, `class:hard` or `class:soft` (union). Default `["class:hard"]`.
    pub via: Vec<String>,
    pub via_types: Vec<String>,
    pub direction: Direction,
    /// At most this many references on a path (≥ 1; 1 = direct references only); `null`: any
    /// length.
    pub max_depth: Option<u32>,
    /// Also list the covered X nodes with witness and path.
    pub covered: bool,
}

impl Default for CoverageRequest {
    fn default() -> Self {
        CoverageRequest {
            from: Selector::default(),
            to: Selector::default(),
            via: vec!["class:hard".into()],
            via_types: Vec::new(),
            direction: Direction::Upstream,
            max_depth: None,
            covered: false,
        }
    }
}

/// data-model.md `CoverageEntry`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CoverageEntry {
    pub address: Address,
    /// `file`, `section` or (006) `entry`.
    pub kind: &'static str,
    /// The document's type, or `null` when it is missing or not declared in plumb.toml.
    pub doc_type: Option<String>,
    pub path: RelPath,
    /// 1 for a file, the heading line for a section, the key's line for an entry.
    pub line: u32,
}

/// data-model.md `CoveredEntry`: a covered X node, its witness and the path to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CoveredEntry {
    pub address: Address,
    /// `file`, `section` or (006) `entry`.
    pub kind: &'static str,
    pub doc_type: Option<String>,
    pub path: RelPath,
    pub line: u32,
    /// The reached Y node at the smallest distance, ties broken by address.
    pub witness: Address,
    /// The number of references on the path (≥ 1).
    pub distance: u32,
    /// The edges from the X node to the witness, in traversal order; each step is the edge as
    /// declared (`from` is the referring or containing node), so a downstream path lists the
    /// references that lead to X.
    pub witness_path: Vec<CycleStep>,
}

/// Why a query was refused (exit 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RefusalRule {
    UnknownDocType,
    /// 001's rule for an unknown reference type (as every command that refuses one).
    #[serde(rename = "ref.unknown-type")]
    UnknownRefType,
    UnknownField,
    InvalidSelector,
}

/// data-model.md `CoverageResult.refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CoverageRefusal {
    pub rule: RefusalRule,
    /// The refused value as given.
    pub value: String,
    pub message: String,
    pub fix: String,
    /// The closest accepted name; omitted when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// The `result` object of `coverage` (data-model.md `CoverageResult`).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CoverageResult {
    pub request: CoverageRequest,
    /// The number of X nodes (matched by `from`).
    pub from_count: usize,
    /// The number of Y nodes (matched by `to`). 0: nothing can be covered.
    pub to_count: usize,
    pub covered_count: usize,
    pub uncovered_count: usize,
    /// The X nodes with no path, sorted by address.
    pub uncovered: Vec<CoverageEntry>,
    /// With `covered`: the covered X nodes, sorted by address; otherwise `null`.
    pub covered: Option<Vec<CoveredEntry>>,
    /// Declared documents, sections and references missing from the graph because of findings
    /// (002 FR-038): when non-zero, paths may be missing (run `plumb validate`).
    pub graph_findings: usize,
    /// Always `declared`: only declared references are followed.
    pub covers: &'static str,
    /// Set when a selector or type was refused; the counts are then 0 and the lists empty.
    pub refused: Option<CoverageRefusal>,
}

/// A coverage run: the result, whether all input was processed, and the input errors.
#[derive(Clone, Debug)]
pub struct Coverage {
    pub result: CoverageResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// The refusal of a `--from-where`/`--to-where` text that is not `<field>=<value>` or
/// `<field>!=<value>` (no `=`).
pub fn invalid_selector(text: &str) -> CoverageRefusal {
    CoverageRefusal {
        rule: RefusalRule::InvalidSelector,
        value: text.to_string(),
        message: format!("`{text}` is not a field condition"),
        fix: "write `<field>=<value>` or `<field>!=<value>`".into(),
        suggestion: None,
    }
}

/// Answer the coverage query `req` (FR-014–FR-019).
pub fn coverage(corpus: &Corpus, req: &CoverageRequest) -> Coverage {
    coverage_or_refused(corpus, req, None)
}

/// [`coverage`], or the result of a query refused before it reached the core (`refusal`, e.g.
/// [`invalid_selector`]): the request as resolved so far, no counts.
pub fn coverage_or_refused(
    corpus: &Corpus,
    req: &CoverageRequest,
    refusal: Option<CoverageRefusal>,
) -> Coverage {
    let parsed = corpus.parse();
    let mut request = req.clone();
    for s in [&mut request.from, &mut request.to] {
        s.doc_types.sort();
        s.doc_types.dedup();
    }
    request.via.sort();
    request.via.dedup();
    let refused = refusal.or_else(|| check(&corpus.schema, &request).err());
    let mut result = CoverageResult {
        from_count: 0,
        to_count: 0,
        covered_count: 0,
        uncovered_count: 0,
        uncovered: Vec::new(),
        covered: request.covered.then(Vec::new),
        graph_findings: crate::impact::dropped_declarations(corpus, &parsed),
        covers: "declared",
        refused: None,
        request,
    };
    match refused {
        Some(r) => result.refused = Some(r),
        None => {
            let filter = filter(&corpus.schema, &result.request.via);
            result.request.via_types = filter.names().iter().cloned().collect();
            compute(
                &parsed.graph,
                &parsed.documents,
                &corpus.schema,
                &filter,
                &mut result,
            );
        }
    }
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    Coverage {
        result,
        complete: corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors,
    }
}

/// The reference filter of a checked `via` list: the union of the named types and classes.
fn filter(schema: &Schema, via: &[String]) -> RefFilter {
    let mut names: BTreeSet<String> = BTreeSet::new();
    for v in via {
        match v.as_str() {
            "class:hard" => names.extend(RefFilter::class(schema, RefClass::Hard).names().clone()),
            "class:soft" => names.extend(RefFilter::class(schema, RefClass::Soft).names().clone()),
            name => {
                names.insert(name.to_string());
            }
        }
    }
    RefFilter::types(names)
}

fn list(names: impl Iterator<Item = String>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

/// Refuse unknown document types, field conditions that are malformed or name a field no
/// selected type declares, and unknown reference types (in that order: `from`, `to`, `via`).
fn check(schema: &Schema, req: &CoverageRequest) -> Result<(), CoverageRefusal> {
    for (option, s) in [("from", &req.from), ("to", &req.to)] {
        for t in &s.doc_types {
            if !schema.doc_types.contains_key(t) {
                return Err(CoverageRefusal {
                    rule: RefusalRule::UnknownDocType,
                    value: t.clone(),
                    message: format!("`{t}` (in `{option}`) is not a document type in plumb.toml"),
                    fix: format!(
                        "use document types from plumb.toml: {}",
                        list(schema.doc_types.keys().cloned())
                    ),
                    suggestion: crate::hints::closest(
                        t,
                        schema.doc_types.keys().map(String::as_str),
                    ),
                });
            }
        }
        // The fields declared by the selected types (all types when none is selected), and
        // the terms field.
        let mut declared: BTreeSet<&str> = schema
            .doc_types
            .values()
            .filter(|d| s.doc_types.is_empty() || s.doc_types.contains(&d.name))
            .flat_map(|d| d.fields.keys().map(String::as_str))
            .collect();
        if let Some(t) = &schema.terms {
            declared.insert(t.field.as_str());
        }
        for c in &s.where_ {
            if c.field.is_empty() {
                let op = match c.op {
                    Op::Eq => "=",
                    Op::Ne => "!=",
                };
                let mut r = invalid_selector(&format!("{}{op}{}", c.field, c.value));
                r.message = format!("{} (the field name is empty)", r.message);
                return Err(r);
            }
            if !declared.contains(c.field.as_str()) {
                let types = if s.doc_types.is_empty() {
                    "no document type".to_string()
                } else {
                    format!("none of {}", s.doc_types.join(", "))
                };
                return Err(CoverageRefusal {
                    rule: RefusalRule::UnknownField,
                    value: c.field.clone(),
                    message: format!("{types} declares the field `{}` (in `{option}`)", c.field),
                    fix: format!(
                        "use a field declared for the selected document types: {}",
                        list(declared.iter().map(|f| f.to_string()))
                    ),
                    suggestion: crate::hints::closest(&c.field, declared.iter().copied()),
                });
            }
        }
    }
    let mut known: Vec<&str> = schema.ref_types.keys().map(String::as_str).collect();
    known.extend(["class:hard", "class:soft"]);
    for v in &req.via {
        if !known.contains(&v.as_str()) {
            return Err(CoverageRefusal {
                rule: RefusalRule::UnknownRefType,
                value: v.clone(),
                message: format!("`{v}` is not a reference type in plumb.toml"),
                fix: format!(
                    "use reference types from plumb.toml, `class:hard` or `class:soft`: {}",
                    list(known.iter().map(|k| k.to_string()))
                ),
                suggestion: crate::hints::closest(v, known.iter().copied()),
            });
        }
    }
    Ok(())
}

/// What a node is: its document, kind, type, location and the document's field values.
struct Info<'a> {
    doc: usize,
    is_file: bool,
    /// 006 US6.
    is_entry: bool,
    doc_type: Option<&'a str>,
    path: &'a RelPath,
    line: u32,
    fields: &'a BTreeMap<String, crate::export::FieldValue>,
}

fn matches(s: &Selector, n: &Info<'_>) -> bool {
    let kind = match s.kind {
        NodeKind::Any => true,
        NodeKind::File => n.is_file,
        NodeKind::Section => !n.is_file && !n.is_entry,
        NodeKind::Entry => n.is_entry,
    };
    let typed = s.doc_types.is_empty()
        || n.doc_type
            .is_some_and(|t| s.doc_types.iter().any(|d| d == t));
    kind && typed && s.where_.iter().all(|c| c.matches_fields(n.fields))
}

/// A label: `witness` reaches (or is reached from) the node at `dist` references. `pred` is the
/// neighbour the label came from, with its label slot and the edge between them.
#[derive(Clone, Copy, Debug)]
struct Label {
    dist: u32,
    witness: usize,
    pred: Option<(usize, Set, u8, usize)>,
}

/// Which label set of a node: the full traversal (`F`) or, upstream, the node's own references
/// only (`R`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Set {
    F,
    R,
}

/// At most two labels from distinct witness documents.
#[derive(Clone, Copy, Debug, Default)]
struct Slots([Option<Label>; 2]);

impl Slots {
    /// Accept `l` when there is room and no label from its witness's document; the slot.
    fn accept(&mut self, l: Label, doc_of: &[usize]) -> Option<u8> {
        for (i, s) in self.0.iter_mut().enumerate() {
            match s {
                Some(have) if doc_of[have.witness] == doc_of[l.witness] => return None,
                Some(_) => {}
                None => {
                    *s = Some(l);
                    return Some(i as u8);
                }
            }
        }
        None
    }

    /// The best label whose witness is outside document `doc`.
    fn outside(&self, doc: usize, doc_of: &[usize]) -> Option<Label> {
        self.0
            .iter()
            .flatten()
            .find(|l| doc_of[l.witness] != doc)
            .copied()
    }
}

/// The multi-source search and the X lists (research R6).
fn compute(
    g: &Graph,
    docs: &[Document],
    schema: &Schema,
    filter: &RefFilter,
    out: &mut CoverageResult,
) {
    let n = g.node_count();
    // Documents by ID (unambiguous ones have nodes) and their field values.
    let mut by_id: BTreeMap<&str, &Document> = BTreeMap::new();
    for d in docs {
        if let Some(id) = &d.id {
            crate::work::lookup(by_id.len());
            by_id.entry(id.as_str()).or_insert(d);
        }
    }
    let mut fields: BTreeMap<&str, BTreeMap<String, crate::export::FieldValue>> = BTreeMap::new();
    for (id, d) in &by_id {
        crate::work::step(1);
        fields.insert(id, crate::export::doc_fields(d, schema));
    }
    // The heading line of every section node.
    let mut lines: BTreeMap<Address, u32> = BTreeMap::new();
    for d in by_id.values() {
        let Some(doc_id) = &d.id else { continue };
        for s in &d.sections {
            crate::work::lookup(lines.len());
            lines
                .entry(Address::section(doc_id, &s.anchor))
                .or_insert(s.heading_line);
        }
        for e in &d.entries {
            crate::work::lookup(lines.len());
            lines
                .entry(Address::entry(doc_id, &e.key))
                .or_insert(e.line);
        }
    }
    let empty = BTreeMap::new();
    // Node i is `NodeIndex::new(i)`; indices follow address order (graph.rs).
    let mut info: Vec<Info<'_>> = Vec::with_capacity(n);
    for i in 0..n {
        crate::work::step(1);
        let a = g.address(NodeIndex::new(i));
        let file = g
            .node(&Address::parse(a.doc_id()).expect("the ID part of an address is an address"))
            .expect("a section's file is a node")
            .index();
        crate::work::lookup(by_id.len());
        let d = by_id
            .get(a.doc_id())
            .copied()
            .expect("every node comes from a document");
        crate::work::lookup(lines.len());
        info.push(Info {
            doc: file,
            is_file: a.is_file(),
            is_entry: a.is_entry(),
            doc_type: d
                .doc_type
                .as_deref()
                .filter(|t| schema.doc_types.contains_key(*t)),
            path: &d.path,
            line: lines.get(a).copied().unwrap_or(1),
            fields: fields.get(a.doc_id()).unwrap_or(&empty),
        });
    }
    let doc_of: Vec<usize> = info.iter().map(|i| i.doc).collect();

    // Edges once, in the graph's sorted order; per node: its container (with the edge), its
    // children, and its selected references out and in.
    let edges: Vec<(usize, usize, &EdgeKind)> = g
        .edges()
        .into_iter()
        .map(|(a, b, k)| {
            crate::work::step(1);
            (
                g.node(a).expect("edge endpoints are nodes").index(),
                g.node(b).expect("edge endpoints are nodes").index(),
                k,
            )
        })
        .collect();
    let mut parent: Vec<Option<(usize, usize)>> = vec![None; n];
    let mut children: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    let mut refs_out: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    let mut refs_in: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (e, &(a, b, k)) in edges.iter().enumerate() {
        crate::work::step(1);
        match k {
            EdgeKind::Contains => {
                parent[b] = Some((a, e));
                children[a].push((b, e));
            }
            _ if filter.selects(k).is_some() => {
                refs_out[a].push((b, e));
                refs_in[b].push((a, e));
            }
            _ => {}
        }
    }

    let x: Vec<usize> = (0..n)
        .filter(|&i| matches(&out.request.from, &info[i]))
        .collect();
    let y: Vec<usize> = (0..n)
        .filter(|&i| matches(&out.request.to, &info[i]))
        .collect();
    out.from_count = x.len();
    out.to_count = y.len();

    let upstream = out.request.direction == Direction::Upstream;
    let cap = out.request.max_depth;
    let mut full: Vec<Slots> = vec![Slots::default(); n];
    let mut own: Vec<Slots> = vec![Slots::default(); n];
    // (dist, witness, node, set, pred node, pred set, pred slot, edge): settled in this order.
    type Key = (u32, usize, usize, Set, usize, Set, u8, usize);
    let mut heap: BinaryHeap<Reverse<Key>> = BinaryHeap::new();
    const NONE: usize = usize::MAX;
    for &w in &y {
        crate::work::step(1);
        heap.push(Reverse((0, w, w, Set::F, NONE, Set::F, 0, NONE)));
    }
    while let Some(Reverse((dist, w, v, set, pn, ps, pk, e))) = heap.pop() {
        crate::work::step(1);
        let label = Label {
            dist,
            witness: w,
            pred: (pn != NONE).then_some((pn, ps, pk, e)),
        };
        let slots = match set {
            Set::F => &mut full[v],
            Set::R => &mut own[v],
        };
        let Some(k) = slots.accept(label, &doc_of) else {
            continue;
        };
        if set == Set::R {
            continue; // references-only labels are read, never passed on
        }
        let mut push = |d: u32, to: usize, s: Set, e: usize| {
            crate::work::step(1);
            if cap.is_none_or(|c| d <= c) {
                heap.push(Reverse((d, w, to, s, v, Set::F, k, e)));
            }
        };
        if upstream {
            // Reverse of requirements: a container reaches what its subsections reach, and a
            // referrer reaches what its target reaches, one reference further.
            if let Some((p, e)) = parent[v] {
                push(dist, p, Set::F, e);
            }
            for &(s, e) in &refs_in[v] {
                push(dist + 1, s, Set::F, e);
                push(dist + 1, s, Set::R, e);
            }
        } else {
            // Reverse of impact: a subsection reaches what its container reaches, and a target
            // reaches what its referrers reach, one reference further.
            for &(c, e) in &children[v] {
                push(dist, c, Set::F, e);
            }
            for &(t, e) in &refs_out[v] {
                push(dist + 1, t, Set::F, e);
            }
        }
    }

    let step = |e: usize| {
        let (a, b, k) = edges[e];
        let (kind, ref_type, path, line) = match k {
            EdgeKind::Ref { ref_type, loc, .. } => (
                "ref",
                Some(ref_type.clone()),
                Some(loc.path.clone()),
                Some(loc.line),
            ),
            EdgeKind::Contains => ("contains", None, None, None),
        };
        CycleStep {
            from: g.address(NodeIndex::new(a)).clone(),
            to: g.address(NodeIndex::new(b)).clone(),
            kind,
            ref_type,
            path,
            line,
        }
    };
    // The steps of a label's chain, from its node to its witness.
    let chain = |mut l: Label, steps: &mut Vec<CycleStep>| {
        while let Some((u, s, k, e)) = l.pred {
            crate::work::step(1);
            steps.push(step(e));
            let slots = match s {
                Set::F => &full[u],
                Set::R => &own[u],
            };
            l = slots.0[k as usize].expect("a predecessor label is kept");
        }
    };
    // Every node of a document, for downstream file queries (impact seeds the whole file).
    let mut nodes_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    if !upstream {
        for (i, d) in doc_of.iter().enumerate() {
            crate::work::lookup(nodes_of.len());
            nodes_of.entry(*d).or_default().push(i);
        }
    }

    let mut uncovered = Vec::new();
    let mut covered = Vec::new();
    for &xi in &x {
        crate::work::step(1);
        let doc = doc_of[xi];
        // The best label outside x's document, and the containment steps that lead from x to
        // the node holding it.
        let mut best: Option<(Label, Vec<usize>)> = None;
        let mut consider = |l: Option<Label>, prefix: &dyn Fn() -> Vec<usize>| {
            if let Some(l) = l
                && best
                    .as_ref()
                    .is_none_or(|(b, _)| (l.dist, l.witness) < (b.dist, b.witness))
            {
                best = Some((l, prefix()));
            }
        };
        consider(full[xi].outside(doc, &doc_of), &Vec::<usize>::new);
        if upstream {
            // The enclosing sections and the file contribute their own references.
            let mut up = Vec::new();
            let mut cur = xi;
            while let Some((p, e)) = parent[cur] {
                crate::work::step(1);
                up.push(e);
                consider(own[p].outside(doc, &doc_of), &|| up.clone());
                cur = p;
            }
        } else if info[xi].is_file {
            // A file query starts from the file and all its sections.
            for &s in nodes_of.get(&doc).into_iter().flatten() {
                crate::work::step(1);
                if s == xi {
                    continue;
                }
                consider(full[s].outside(doc, &doc_of), &|| {
                    let mut down = Vec::new();
                    let mut cur = s;
                    while let Some((p, e)) = parent[cur] {
                        down.push(e);
                        if p == xi {
                            break;
                        }
                        cur = p;
                    }
                    down.reverse();
                    down
                });
            }
        }
        let i = &info[xi];
        let address = g.address(NodeIndex::new(xi)).clone();
        let kind = if i.is_file {
            "file"
        } else if i.is_entry {
            "entry"
        } else {
            "section"
        };
        let doc_type = i.doc_type.map(str::to_string);
        match best {
            None => uncovered.push(CoverageEntry {
                address,
                kind,
                doc_type,
                path: i.path.clone(),
                line: i.line,
            }),
            Some((l, prefix)) => {
                if out.request.covered {
                    let mut steps: Vec<CycleStep> = prefix
                        .into_iter()
                        .map(|e| {
                            crate::work::step(1);
                            step(e)
                        })
                        .collect();
                    chain(l, &mut steps);
                    covered.push(CoveredEntry {
                        address,
                        kind,
                        doc_type,
                        path: i.path.clone(),
                        line: i.line,
                        witness: g.address(NodeIndex::new(l.witness)).clone(),
                        distance: l.dist,
                        witness_path: steps,
                    });
                }
                out.covered_count += 1;
            }
        }
    }
    out.uncovered_count = uncovered.len();
    out.uncovered = uncovered;
    if out.request.covered {
        out.covered = Some(covered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");

    /// `n` rules in a chain: rule i's section requires rule i+1's section; the last requires a
    /// regulation article. Every rule section reaches the regulation, at distances n..1.
    fn chain(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for i in 0..n {
            let target = if i + 1 == n {
                "reg-r#a".to_string()
            } else {
                format!("rule-c{:06}#s", i + 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n---\n# C\n\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires {target} -->\n\nText.\n"
                ),
            );
        }
        c.insert_file(
            RelPath::new("regulations/r.md").unwrap(),
            "---\nid: reg-r\ntype: regulation\ntitle: R\n---\n# R\n\n## A\n<!-- plumb:anchor a -->\n\nText.\n",
        );
        c
    }

    fn req(from: &str, to: &str, direction: Direction) -> CoverageRequest {
        CoverageRequest {
            from: Selector {
                doc_types: vec![from.into()],
                kind: NodeKind::Section,
                where_: vec![],
            },
            to: Selector {
                doc_types: vec![to.into()],
                ..Selector::default()
            },
            direction,
            covered: false,
            ..CoverageRequest::default()
        }
    }

    /// The counted work of `compute` on a parsed corpus.
    fn work(c: &Corpus, r: &CoverageRequest, expect_covered: usize) -> u64 {
        let parsed = c.parse();
        let mut out = CoverageResult {
            request: r.clone(),
            from_count: 0,
            to_count: 0,
            covered_count: 0,
            uncovered_count: 0,
            uncovered: vec![],
            covered: None,
            graph_findings: 0,
            covers: "declared",
            refused: None,
        };
        let f = filter(&c.schema, &r.via);
        crate::work::take();
        compute(&parsed.graph, &parsed.documents, &c.schema, &f, &mut out);
        let w = crate::work::take();
        assert_eq!(out.covered_count, expect_covered);
        // With `covered`, rebuilding the paths adds one step per listed path step (the output).
        let steps: usize = out
            .covered
            .iter()
            .flatten()
            .map(|e| e.witness_path.len())
            .sum();
        w - steps as u64
    }

    /// A per-item traversal for every X node (the quadratic alternative R6 rejects), counted
    /// the same way: one step per edge looked at. Used only to show that the bound below
    /// tells linear from quadratic work.
    fn per_item_work(c: &Corpus) -> u64 {
        let parsed = c.parse();
        let g = &parsed.graph;
        let xs: Vec<NodeIndex> = g
            .addresses()
            .filter(|a| a.doc_id().starts_with("rule-") && !a.is_file())
            .map(|a| g.node(a).unwrap())
            .collect();
        crate::work::take();
        for x in xs {
            let mut seen = BTreeSet::from([x]);
            let mut stack = vec![x];
            while let Some(n) = stack.pop() {
                for (t, _) in g.outgoing(n) {
                    crate::work::step(1);
                    if seen.insert(t) {
                        stack.push(t);
                    }
                }
            }
        }
        crate::work::take()
    }

    /// FR-018: the work is linear in the graph whatever the size of X — here every rule section
    /// is an X node and each one's traversal spans the rest of the chain. With `--covered` the
    /// listed paths are output (their total length is quadratic on a chain); the work besides
    /// one step per listed path step is still linear. 4× the input costs at
    /// most 6× the counted work (quadratic is 16×). The per-item alternative fails the same
    /// bound on the same corpora, so the bound can fail.
    #[test]
    fn coverage_work_is_linear_in_the_graph() {
        let (s, l) = (chain(500), chain(2000));
        let up = (
            work(&s, &req("rule", "regulation", Direction::Upstream), 500),
            work(&l, &req("rule", "regulation", Direction::Upstream), 2000),
        );
        // Downstream: rule i's section is reached from every earlier rule; the first rule's
        // file covers all the others.
        let mut first = req("rule", "rule", Direction::Downstream);
        first.to.where_ = vec![];
        let down = (work(&s, &first, 499), work(&l, &first, 1999));
        // With the covered list, the work beyond the listed path steps stays linear too.
        let mut listed = req("rule", "regulation", Direction::Upstream);
        listed.covered = true;
        let paths = (work(&s, &listed, 500), work(&l, &listed, 2000));
        for (what, (small, large)) in [("upstream", up), ("downstream", down), ("paths", paths)] {
            eprintln!(
                "coverage {what}: work {small} → {large} ({:.2}×)",
                large as f64 / small as f64
            );
            assert!(small > 0);
            assert!(
                large <= small * 6,
                "{what}: work {small} → {large} for 4× the input"
            );
        }
        let (ps, pl) = (per_item_work(&s), per_item_work(&l));
        eprintln!("per-item: work {ps} → {pl} ({:.2}×)", pl as f64 / ps as f64);
        assert!(
            pl > ps * 6,
            "the bound does not tell per-item work apart: {ps} → {pl}"
        );
    }
}
