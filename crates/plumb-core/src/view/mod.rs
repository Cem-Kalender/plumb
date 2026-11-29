//! `plumb view`: the data of the knowledge-graph view (004 research R1, R7; data-model.md).
//!
//! The view is computed from the graph export ([`crate::export::export`]): documents are its
//! file nodes, links its edges mapped to the documents that hold their ends. This module is
//! IO-free; the CLI assembles the page around the data.

pub mod body;
pub mod data;
pub mod layout;

use std::collections::{BTreeMap, BTreeSet};

use serde::ser::SerializeSeq;
use serde::{Serialize, Serializer};

use crate::InputError;
use crate::coverage::Op;
use crate::export::FieldValue;
use crate::output::ViewReport;
use crate::schema::GroupKey;

pub use layout::{Circle, Layout, LayoutDoc, LayoutInput, LayoutLink, layout};

/// data-model.md `ViewInput`: the options of one view build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewInput {
    /// `ViewInput.text`: `false` with `--no-text` (every `ViewDoc.body` is `None`).
    pub text: bool,
}

/// data-model.md `View`: the result of the view build.
#[derive(Clone, Debug)]
pub struct View {
    /// `View.data`: embedded in the page (internal, not a contract; FR-037).
    pub data: ViewData,
    /// `View.report`: without `path`/`bytes`, which the CLI fills in.
    pub report: ViewReport,
    /// `View.errors`: input errors carried from loading (exit 5).
    pub errors: Vec<InputError>,
    /// `View.complete`: `false` when findings or input errors kept items out.
    pub complete: bool,
}

/// data-model.md `ViewData`: the data block of the page; fields in serialized order.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewData {
    /// `ViewData.v`: internal layout version of the block (1).
    pub v: u32,
    /// `ViewData.title`: `ViewConfig.title`.
    pub title: String,
    /// `ViewData.grouping`: the grouping keys as configured (`dir`, `type`, field names).
    pub grouping: Vec<String>,
    /// `ViewData.text`: whether bodies are included.
    pub text: bool,
    /// `ViewData.hidden`: excluded documents and hidden reference types.
    pub hidden: Hidden,
    /// `ViewData.not_shown`: items kept out by findings or input errors (FR-031).
    pub not_shown: NotShown,
    /// `ViewData.unread`: corpus inputs that could not be read (the page says "some files
    /// could not be read", contracts/html.md "Header"); 0 when every file was read.
    pub unread: u32,
    /// `ViewData.groups`: sorted by (name, key) in byte order (research R7).
    pub groups: Vec<ViewGroup>,
    /// `ViewData.docs`: sorted by path.
    pub docs: Vec<ViewDoc>,
    /// `ViewData.links`: sorted by (source index, target index, type).
    pub links: Vec<ViewLink>,
    /// `ViewData.group_links`: `[group a, group b, weight]`, `a < b`, sorted.
    pub group_links: Vec<[u32; 3]>,
}

/// data-model.md `ViewData.hidden`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Hidden {
    pub documents: u32,
    pub by: Vec<ExcludedBy>,
    pub ref_types: Vec<String>,
}

/// One `[view] exclude` selector and the number of documents it matches (data-model.md
/// `ViewData.hidden`, `ViewReport.excluded`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ExcludedBy {
    pub field: String,
    /// `=` or `!=`.
    pub op: Op,
    pub value: String,
    pub documents: u32,
}

/// data-model.md `NotShown`: documents and references kept out of the view by findings or
/// input errors (FR-031); zeros when the view is complete.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NotShown {
    pub documents: u32,
    pub references: u32,
}

/// data-model.md `ViewGroup`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewGroup {
    /// `ViewGroup.key`: the grouping key that formed it (`dir`, `type` or the field).
    pub key: String,
    /// `ViewGroup.name`: folder path, type, field value, `(top level)` or `(no <key>)`.
    pub name: String,
    /// `ViewGroup.explicit`: `true` for a `(no <key>)` group.
    pub explicit: bool,
    /// `ViewGroup.x`, `ViewGroup.y`: rounded to 0.1.
    pub x: f64,
    pub y: f64,
    /// `ViewGroup.r`: rounded up to 0.1 after 0.5 of slack (research R4).
    pub r: f64,
    /// `ViewGroup.members`: document indices, sorted by path.
    pub members: Vec<u32>,
    /// `ViewGroup.top`: the member with the highest incoming count, ties by ID; `None` when
    /// all are 0.
    pub top: Option<u32>,
}

/// data-model.md `ViewDoc`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewDoc {
    pub id: String,
    /// `ViewDoc.label` (FR-009).
    pub label: String,
    /// `ViewDoc.type`: the declared type or `null`.
    #[serde(rename = "type")]
    pub doc_type: Option<String>,
    pub path: String,
    /// `ViewDoc.group`: group index.
    pub group: u32,
    /// `ViewDoc.incoming`: distinct other documents linking to it (FR-008).
    pub incoming: u32,
    /// `ViewDoc.x`, `ViewDoc.y`, `ViewDoc.r`: rounded to 0.1; `r = 2 + 1.4 · sqrt(incoming)`.
    pub x: f64,
    pub y: f64,
    pub r: f64,
    /// `ViewDoc.fields`: declared fields in field-name order (the export's `fields`).
    pub fields: Vec<(String, FieldValue)>,
    /// `ViewDoc.body`: `None` with `--no-text`.
    pub body: Option<Vec<Block>>,
}

/// data-model.md `ViewLink`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ViewLink {
    pub s: u32,
    pub t: u32,
    #[serde(rename = "type")]
    pub ref_type: String,
    pub hard: bool,
}

/// data-model.md `Block` (research R6), serialized compactly as an array:
/// `["h", level, inlines]`, `["p", inlines]`, `["ul" | "ol", [blocks, …]]` (an ordered list
/// that does not start at 1: `["ol", [blocks, …], start]`), `["pre", text]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// Level 2..=4.
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Para {
        inlines: Vec<Inline>,
    },
    List {
        ordered: bool,
        /// The number of the first item of an ordered list as written (`None` for an
        /// unordered list); serialized only when it is not 1.
        start: Option<u64>,
        items: Vec<Vec<Block>>,
    },
    Pre {
        text: String,
    },
}

/// data-model.md `Inline`, serialized as `["t", text]`, `["em", inlines]`,
/// `["strong", inlines]`, `["code", text]`, `["br"]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    Text(String),
    Em(Vec<Inline>),
    Strong(Vec<Inline>),
    Code(String),
    Break,
}

impl Serialize for Block {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Block::Heading { level, inlines } => ("h", level, inlines).serialize(s),
            Block::Para { inlines } => ("p", inlines).serialize(s),
            Block::List {
                ordered,
                start,
                items,
            } => match start {
                Some(n) if *ordered && *n != 1 => ("ol", items, n).serialize(s),
                _ => (if *ordered { "ol" } else { "ul" }, items).serialize(s),
            },
            Block::Pre { text } => ("pre", text).serialize(s),
        }
    }
}

impl Serialize for Inline {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Inline::Text(t) => ("t", t).serialize(s),
            Inline::Em(i) => ("em", i).serialize(s),
            Inline::Strong(i) => ("strong", i).serialize(s),
            Inline::Code(t) => ("code", t).serialize(s),
            Inline::Break => {
                let mut seq = s.serialize_seq(Some(1))?;
                seq.serialize_element("br")?;
                seq.end()
            }
        }
    }
}

/// The display name of the folder group of files at the corpus root (FR-010). Only the name:
/// the group's identity is (`dir`, the empty folder), so a real folder literally named
/// `(top level)` is a different group with the same name (spec edge cases, research R7).
pub const TOP_LEVEL: &str = "(top level)";

/// The folder of a corpus-relative path: everything before the last `/`, or the empty string
/// for a file at the corpus root (research R7).
pub fn dir_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => "",
    }
}

/// The identity of a group (research R7): the grouping key and the value; `None` is the
/// explicit `(no <key>)` group. Ordered by (display name, key, value) in byte order, which
/// fixes the group order and so the colour index; the value only separates groups whose name
/// and key are equal (the root folder and a folder named `(top level)`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct GroupId {
    name: String,
    key: String,
    value: Option<String>,
}

impl GroupId {
    fn new(key: &str, value: Option<&str>) -> GroupId {
        let name = match value {
            None => format!("(no {key})"),
            Some("") if key == "dir" => TOP_LEVEL.to_string(),
            Some(v) => v.to_string(),
        };
        GroupId {
            name,
            key: key.to_string(),
            value: value.map(str::to_string),
        }
    }
}

/// The group of a document (FR-010, FR-011; contracts/config.md "Applying a key"): the first
/// key that applies — `dir` always, `type` when the document has a declared type, a field when
/// its value is a string that is not empty or whitespace-only after trimming (the group is named
/// by the value as written) — else the explicit `(no <last key>)` group.
fn group_of(n: &crate::export::ExportNode, keys: &[GroupKey]) -> GroupId {
    for key in keys {
        let value = match key {
            GroupKey::Dir => Some(dir_of(n.path.as_str())),
            GroupKey::Type => n.doc_type.as_deref().filter(|t| !t.is_empty()),
            GroupKey::Field(f) => match n.fields.as_ref().and_then(|fs| fs.get(f)) {
                Some(FieldValue::One(v)) if !v.trim().is_empty() => Some(v.as_str()),
                _ => None,
            },
        };
        if let Some(v) = value {
            return GroupId::new(key.as_str(), Some(v));
        }
    }
    let last = keys.last().map_or("dir", GroupKey::as_str);
    GroupId::new(last, None)
}

/// The weights of the links between different groups (data-model.md `ViewData.group_links`):
/// `[a, b, weight]` with `a < b`, sorted, one entry per unordered pair of groups that has at
/// least one link between them.
pub fn group_links(docs: &[LayoutDoc], links: &[LayoutLink]) -> Vec<[u32; 3]> {
    let mut weights: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for l in links {
        crate::work::step(1);
        let (a, b) = (docs[l.s as usize].group, docs[l.t as usize].group);
        if a == b {
            continue;
        }
        *weights.entry((a.min(b), a.max(b))).or_default() += 1;
    }
    weights.into_iter().map(|((a, b), w)| [a, b, w]).collect()
}

/// The layout input of a view's data: groups, each document's group and incoming count, the
/// links and the group link weights (research R2). [`build`] lays out exactly this input.
pub fn layout_input(data: &ViewData) -> LayoutInput {
    let docs: Vec<LayoutDoc> = data
        .docs
        .iter()
        .map(|d| LayoutDoc {
            group: d.group,
            incoming: d.incoming,
        })
        .collect();
    LayoutInput {
        groups: data.groups.len(),
        docs,
        links: data
            .links
            .iter()
            .map(|l| LayoutLink {
                s: l.s,
                t: l.t,
                hard: l.hard,
            })
            .collect(),
        group_links: data.group_links.clone(),
    }
}

/// The plain text of a document's first heading with text (FR-009): its text and code spans,
/// line breaks as spaces, trimmed. The scan stops at that heading.
fn first_heading(content: &str) -> Option<String> {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut inside = false;
    let mut text = String::new();
    for event in Parser::new_ext(content, crate::parse::markdown::options()) {
        crate::work::step(1);
        match event {
            Event::Start(Tag::Heading { .. }) => {
                inside = true;
                text.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                let t = text.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
                inside = false;
            }
            Event::Text(t) | Event::Code(t) if inside => text.push_str(&t),
            Event::SoftBreak | Event::HardBreak if inside => text.push(' '),
            _ => {}
        }
    }
    None
}

/// The declared references of the shown documents that are not edges of the graph
/// (`ViewData.not_shown.references`, FR-031): every reference of a document with a file node
/// that a finding keeps out — matched one by one against the edges on (location, type, target),
/// so the `ref.*` findings (unknown, ambiguous, deleted or malformed target, unknown anchor or
/// type, self reference) count; plus the references under a heading that did not become a
/// section (`anchor.required`, `anchor.format`) and the reference declarations the parser
/// ignored (`marker.misplaced`, `marker.level1`, a reference made malformed by its layout,
/// frontmatter `refs` entries of the wrong shape or under a duplicate key). References of
/// documents that are not shown are not counted (the document is), nor references of a
/// `[view] hide_ref_types` type (`hidden`): a hidden type is removed entirely (FR-014).
fn references_not_shown(
    parsed: &crate::Parsed,
    shown: &BTreeSet<&str>,
    hidden: &BTreeSet<&str>,
) -> usize {
    use crate::graph::EdgeKind;
    use crate::model::Location;
    let mut edges: BTreeMap<(&Location, &str, &str), usize> = BTreeMap::new();
    for (_, to, kind) in parsed.graph.edges() {
        crate::work::step(1);
        if let EdgeKind::Ref { loc, ref_type, .. } = kind {
            crate::work::lookup(edges.len());
            *edges
                .entry((loc, ref_type.as_str(), to.as_str()))
                .or_default() += 1;
        }
    }
    let mut count = 0;
    for d in &parsed.documents {
        crate::work::lookup(shown.len());
        if !shown.contains(d.path.as_str()) {
            continue;
        }
        for r in d.references() {
            crate::work::lookup(hidden.len());
            if hidden.contains(r.ref_type.as_str()) {
                continue;
            }
            crate::work::lookup(edges.len());
            match edges
                .get_mut(&(&r.loc, r.ref_type.as_str(), r.target.as_str()))
                .filter(|n| **n > 0)
            {
                Some(n) => *n -= 1,
                None => count += 1,
            }
        }
        count += d
            .unsourced_refs
            .iter()
            .filter(|r| {
                crate::work::lookup(hidden.len());
                !hidden.contains(r.ref_type.as_str())
            })
            .count()
            + d.ignored_references;
    }
    count
}

/// Build the view of `corpus` (research R1, R7; data-model.md `View`). One export (one parse),
/// then O(n log n) in documents and links, plus the layout.
///
/// Documents are the export's file nodes in path order without the ones an `[view] exclude`
/// selector matches (FR-013), labelled by FR-009 and grouped by the first `[view] group_by` key
/// that applies ([`group_of`], FR-010, FR-011). Links: one per (source document, target
/// document, reference type) between shown documents, section ends mapped to their document,
/// references inside one document dropped. Incoming count: distinct other shown documents
/// linking to a document (FR-008). `not_shown`: corpus files that are not file nodes (no
/// usable, unambiguous ID) and the shown documents' references that findings keep out
/// ([`references_not_shown`], FR-031); excluded documents are not counted there. `unread`: corpus inputs that could not be read (`corpus.input_errors`). `complete` is false
/// exactly when something is not shown or an input could not be read.
///
/// References of a `[view] hide_ref_types` type are dropped before anything is counted
/// (FR-014): they are not links, not incoming, not group link weight, not layout input, and
/// not counted as not shown.
pub fn build(corpus: &crate::Corpus, input: &ViewInput) -> View {
    let parsed = corpus.parse();
    let export = crate::export::export_parsed(corpus, &parsed);
    let config = &corpus.schema.view;

    // Documents: the file nodes in path order, without the ones an `exclude` selector
    // matches (FR-013: any selector; each counts every document it matches).
    let mut nodes: Vec<&crate::export::ExportNode> = export
        .result
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .collect();
    nodes.sort_by(|a, b| a.path.cmp(&b.path));
    let files_of_graph: BTreeSet<&str> = nodes.iter().map(|n| n.path.as_str()).collect();
    let no_fields = BTreeMap::new();
    let mut by: Vec<ExcludedBy> = config
        .exclude
        .iter()
        .map(|c| ExcludedBy {
            field: c.field.clone(),
            op: c.op,
            value: c.value.clone(),
            documents: 0,
        })
        .collect();
    let mut excluded = 0u32;
    nodes.retain(|n| {
        crate::work::step(1);
        let fields = n.fields.as_ref().unwrap_or(&no_fields);
        let mut hit = false;
        for (c, b) in config.exclude.iter().zip(by.iter_mut()) {
            if c.matches_fields(fields) {
                b.documents += 1;
                hit = true;
            }
        }
        excluded += u32::from(hit);
        !hit
    });
    let index: BTreeMap<&str, u32> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.address.as_str(), i as u32))
        .collect();

    // Groups (FR-010, FR-011): the first `group_by` key that applies, else `(no <last key>)`.
    let ids: Vec<GroupId> = nodes
        .iter()
        .map(|n| {
            crate::work::step(config.group_by.len());
            group_of(n, &config.group_by)
        })
        .collect();
    let order: BTreeSet<&GroupId> = ids.iter().collect();
    let group_index: BTreeMap<&GroupId, u32> = order
        .iter()
        .enumerate()
        .map(|(i, g)| (*g, i as u32))
        .collect();

    // Links: one per (source, target, type); the class of the first edge (a type has one).
    // Hidden reference types (FR-014, clarification Q3) are removed entirely: not drawn, not
    // counted, not in the layout.
    let hidden_types: BTreeSet<&str> = config.hide_ref_types.iter().map(String::as_str).collect();
    let mut hard: BTreeMap<(u32, u32, &str), bool> = BTreeMap::new();
    for e in &export.result.edges {
        crate::work::lookup(index.len());
        if hidden_types.contains(e.ref_type.as_str()) {
            continue;
        }
        let (Some(&s), Some(&t)) = (index.get(e.from.doc_id()), index.get(e.to.doc_id())) else {
            continue;
        };
        if s == t {
            continue;
        }
        hard.entry((s, t, e.ref_type.as_str()))
            .or_insert(e.class == "hard");
    }
    let links: Vec<ViewLink> = hard
        .into_iter()
        .map(|((s, t, ref_type), hard)| ViewLink {
            s,
            t,
            ref_type: ref_type.to_string(),
            hard,
        })
        .collect();
    let mut sources: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); nodes.len()];
    for l in &links {
        crate::work::step(1);
        sources[l.t as usize].insert(l.s);
    }

    let files = corpus.files();
    let docs: Vec<ViewDoc> = nodes
        .iter()
        .zip(&ids)
        .zip(&sources)
        .map(|((n, g), s)| {
            crate::work::step(1);
            let fields = n.fields.clone().unwrap_or_default();
            let label = match fields.get("title") {
                Some(FieldValue::One(t)) if !t.trim().is_empty() => t.clone(),
                _ => files
                    .get(&n.path)
                    .and_then(|c| first_heading(c))
                    .unwrap_or_else(|| n.address.to_string()),
            };
            ViewDoc {
                id: n.address.to_string(),
                label,
                doc_type: n.doc_type.clone(),
                path: n.path.to_string(),
                group: group_index[g],
                incoming: s.len() as u32,
                x: 0.0,
                y: 0.0,
                r: 0.0,
                fields: fields.into_iter().collect(),
                body: input.text.then(|| {
                    files
                        .get(&n.path)
                        .map(|c| body::blocks(&crate::parse::text_outside_block(c, 0..c.len())))
                        .unwrap_or_default()
                }),
            }
        })
        .collect();

    let mut groups: Vec<ViewGroup> = order
        .iter()
        .map(|g| ViewGroup {
            key: g.key.clone(),
            name: g.name.clone(),
            explicit: g.value.is_none(),
            x: 0.0,
            y: 0.0,
            r: 0.0,
            members: Vec::new(),
            top: None,
        })
        .collect();
    for (i, d) in docs.iter().enumerate() {
        crate::work::step(1);
        let g = &mut groups[d.group as usize];
        g.members.push(i as u32);
        // Highest incoming count, ties by ID; none when every member has 0.
        let better = match g.top {
            None => d.incoming > 0,
            Some(t) => {
                let top = &docs[t as usize];
                (d.incoming, std::cmp::Reverse(&d.id)) > (top.incoming, std::cmp::Reverse(&top.id))
            }
        };
        if better {
            g.top = Some(i as u32);
        }
    }

    // Not shown (FR-031): corpus files without a file node, and the shown documents'
    // references with a finding. Excluded documents are hidden by configuration, not by a
    // finding: neither they nor their references count here.
    let shown: BTreeSet<&str> = nodes.iter().map(|n| n.path.as_str()).collect();
    let missing = files
        .keys()
        .filter(|p| {
            crate::work::lookup(files_of_graph.len());
            !files_of_graph.contains(p.as_str())
        })
        .count();
    let references = references_not_shown(&parsed, &shown, &hidden_types);
    let not_shown = NotShown {
        documents: missing as u32,
        references: references as u32,
    };

    let mut data = ViewData {
        v: 1,
        title: config.title.clone(),
        grouping: config
            .group_by
            .iter()
            .map(|k| k.as_str().to_string())
            .collect(),
        text: input.text,
        hidden: Hidden {
            documents: excluded,
            by,
            ref_types: config.hide_ref_types.clone(),
        },
        not_shown,
        unread: corpus.input_errors.len() as u32,
        groups,
        docs,
        links,
        group_links: Vec::new(),
    };
    // Group links, then positions and radii (FR-015–FR-017), from one layout input.
    let mut input = layout_input(&data);
    input.group_links = group_links(&input.docs, &input.links);
    data.group_links = input.group_links.clone();
    let placed = layout(&input);
    for (g, c) in data.groups.iter_mut().zip(&placed.groups) {
        (g.x, g.y, g.r) = (c.x, c.y, c.r);
    }
    for (d, c) in data.docs.iter_mut().zip(&placed.docs) {
        (d.x, d.y, d.r) = (c.x, c.y, c.r);
    }

    // `ViewReport.ungrouped`: every `(no <key>)` group, sorted by key.
    let mut ungrouped: Vec<crate::output::UngroupedEntry> = data
        .groups
        .iter()
        .filter(|g| g.explicit)
        .map(|g| crate::output::UngroupedEntry {
            key: g.key.clone(),
            group: g.name.clone(),
            documents: g.members.len() as u32,
        })
        .collect();
    ungrouped.sort_by(|a, b| a.key.cmp(&b.key));
    let complete =
        not_shown.documents + not_shown.references == 0 && corpus.input_errors.is_empty();
    let report = ViewReport {
        written: false,
        path: String::new(),
        bytes: 0,
        title: data.title.clone(),
        documents: data.docs.len() as u32,
        links: data.links.len() as u32,
        groups: data.groups.len() as u32,
        grouping: data.grouping.clone(),
        text: data.text,
        excluded: crate::output::Excluded {
            documents: data.hidden.documents,
            by: data.hidden.by.clone(),
        },
        hidden_ref_types: data.hidden.ref_types.clone(),
        ungrouped,
        not_shown,
        findings: export.result.findings,
    };
    View {
        data,
        report,
        errors: export.errors,
        complete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_serialize_as_compact_arrays() {
        let b = vec![
            Block::Heading {
                level: 2,
                inlines: vec![Inline::Text("Terms".into())],
            },
            Block::Para {
                inlines: vec![
                    Inline::Text("Pay within ".into()),
                    Inline::Strong(vec![Inline::Text("30 days".into())]),
                    Inline::Break,
                    Inline::Em(vec![Inline::Code("x".into())]),
                ],
            },
            Block::List {
                ordered: true,
                start: Some(1),
                items: vec![vec![Block::Pre { text: "a\n".into() }]],
            },
            Block::List {
                ordered: true,
                start: Some(3),
                items: vec![vec![]],
            },
        ];
        assert_eq!(
            serde_json::to_string(&b).unwrap(),
            r#"[["h",2,[["t","Terms"]]],["p",[["t","Pay within "],["strong",[["t","30 days"]]],["br"],["em",[["code","x"]]]]],["ol",[[["pre","a\n"]]]],["ol",[[]],3]]"#
        );
    }

    /// Work (Principle VI): the counted work of `build` outside the layout (export,
    /// documents, links, groups, labels, not-shown counts) grows linearly with the corpus, and
    /// the layout's (a fixed number of ticks of Barnes–Hut many-body, grid collision and links)
    /// as n log n. Doubling the generated corpus at most doubles the first (with a margin for
    /// the logarithmic lookups) and at most multiplies the second by 2.6 (2 log 800 / log 400 is
    /// 2.23).
    #[test]
    fn build_work_scales() {
        fn work(files: usize) -> (u64, u64) {
            let g = plumb_fixtures::generate(3, files);
            let mut corpus = crate::Corpus::new(crate::schema::parse_schema(&g.schema).unwrap());
            for (p, content) in &g.files {
                corpus.insert_file(crate::model::RelPath::new(p).unwrap(), content);
            }
            crate::work::take();
            let v = build(&corpus, &ViewInput { text: true });
            let all = crate::work::take();
            assert!(v.data.docs.len() + 10 >= files);
            let _ = layout(&layout_input(&v.data));
            let placing = crate::work::take();
            (all - placing, placing)
        }
        let ((small, small_l), (large, large_l)) = (work(400), work(800));
        assert!(small > 0 && small_l > 0);
        assert!(
            large * 10 <= small * 23,
            "work {small} for 400 files, {large} for 800: not linear"
        );
        assert!(
            large_l * 10 <= small_l * 26,
            "layout work {small_l} for 400 files, {large_l} for 800: not n log n"
        );
    }

    #[test]
    fn dir_of_root_and_nested() {
        assert_eq!(dir_of("a.md"), "");
        assert_eq!(dir_of("rules/a.md"), "rules");
        assert_eq!(dir_of("a/b/c.md"), "a/b");
    }

    #[test]
    fn group_links_count_unordered_pairs() {
        let docs = [
            LayoutDoc {
                group: 0,
                incoming: 0,
            },
            LayoutDoc {
                group: 1,
                incoming: 0,
            },
            LayoutDoc {
                group: 1,
                incoming: 0,
            },
        ];
        let l = |s, t| LayoutLink { s, t, hard: true };
        assert_eq!(
            group_links(&docs, &[l(0, 1), l(2, 0), l(1, 2)]),
            vec![[0, 1, 2]]
        );
    }
}
