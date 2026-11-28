//! `plumb view`: the data of the knowledge-graph view (004 research R1, R7; data-model.md).
//!
//! The view is computed from the graph export ([`crate::export::export`]): documents are its
//! file nodes, links its edges mapped to the documents that hold their ends. This module is
//! IO-free; the CLI assembles the page around the data.

pub mod layout;

use std::collections::{BTreeMap, BTreeSet};

use serde::ser::SerializeSeq;
use serde::{Serialize, Serializer};

use crate::InputError;
use crate::coverage::Op;
use crate::export::{Export, FieldValue};
use crate::output::ViewReport;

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
/// `["h", level, inlines]`, `["p", inlines]`, `["ul" | "ol", [blocks, …]]`, `["pre", text]`.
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
            Block::List { ordered, items } => {
                (if *ordered { "ol" } else { "ul" }, items).serialize(s)
            }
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

/// The group name of documents at the corpus root under folder grouping (FR-010).
pub const TOP_LEVEL: &str = "(top level)";

/// The folder of a corpus-relative path: everything before the last `/`, or
/// [`TOP_LEVEL`] for a file at the root (research R7).
pub fn dir_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => TOP_LEVEL,
    }
}

/// The weights of the links between different groups (data-model.md `ViewData.group_links`):
/// `[a, b, weight]` with `a < b`, sorted, one entry per unordered pair of groups that has at
/// least one link between them.
pub fn group_links(docs: &[LayoutDoc], links: &[LayoutLink]) -> Vec<[u32; 3]> {
    let mut weights: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for l in links {
        let (a, b) = (docs[l.s as usize].group, docs[l.t as usize].group);
        if a == b {
            continue;
        }
        *weights.entry((a.min(b), a.max(b))).or_default() += 1;
    }
    weights.into_iter().map(|((a, b), w)| [a, b, w]).collect()
}

/// The layout input of the default grouping (one group per folder), taken from the export: the
/// file nodes sorted by path, grouped by [`dir_of`] with groups sorted by name in byte order;
/// one link per (source document, target document, reference type), section ends mapped to
/// their document, references inside one document dropped; incoming count = distinct other
/// documents linking to a document (FR-008). The full view build (`view::build`, task T025)
/// produces the same input for folder grouping.
pub fn folder_layout_input(export: &Export) -> LayoutInput {
    // Documents: file nodes in path order.
    let mut files: Vec<(&str, &str)> = export
        .result
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| (n.path.as_str(), n.address.as_str()))
        .collect();
    files.sort();
    let index: BTreeMap<&str, u32> = files
        .iter()
        .enumerate()
        .map(|(i, (_, id))| (*id, i as u32))
        .collect();
    let names: BTreeSet<&str> = files.iter().map(|(p, _)| dir_of(p)).collect();
    let group_of: BTreeMap<&str, u32> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, i as u32))
        .collect();

    let mut hard: BTreeMap<(u32, u32, &str), bool> = BTreeMap::new();
    for e in &export.result.edges {
        let (Some(&s), Some(&t)) = (index.get(e.from.doc_id()), index.get(e.to.doc_id())) else {
            continue;
        };
        if s == t {
            continue;
        }
        hard.entry((s, t, e.ref_type.as_str()))
            .or_insert(e.class == "hard");
    }
    let links: Vec<LayoutLink> = hard
        .into_iter()
        .map(|((s, t, _), hard)| LayoutLink { s, t, hard })
        .collect();
    let mut sources: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); files.len()];
    for l in &links {
        sources[l.t as usize].insert(l.s);
    }
    let docs: Vec<LayoutDoc> = files
        .iter()
        .zip(&sources)
        .map(|((p, _), s)| LayoutDoc {
            group: group_of[dir_of(p)],
            incoming: s.len() as u32,
        })
        .collect();
    let group_links = group_links(&docs, &links);
    LayoutInput {
        groups: names.len(),
        docs,
        links,
        group_links,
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
                items: vec![vec![Block::Pre { text: "a\n".into() }]],
            },
        ];
        assert_eq!(
            serde_json::to_string(&b).unwrap(),
            r#"[["h",2,[["t","Terms"]]],["p",[["t","Pay within "],["strong",[["t","30 days"]]],["br"],["em",[["code","x"]]]]],["ol",[[["pre","a\n"]]]]]"#
        );
    }

    #[test]
    fn dir_of_root_and_nested() {
        assert_eq!(dir_of("a.md"), TOP_LEVEL);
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
