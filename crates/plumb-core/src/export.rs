//! `graph` export (US9, FR-039; contracts/output-json.md).
//!
//! Nodes are the graph's nodes: every file with a usable, unambiguous ID and every anchored
//! section with an unambiguous anchor, sorted by address. A file node's `line` is 1, a
//! section's is its heading line; `parent` is the node that contains it (a section's enclosing
//! file or section, `null` for a file) — containment is not a declared reference, so it is not
//! an edge. Edges are the declared references that are in the graph: known reference type,
//! resolvable and unambiguous target, not a self reference; sorted by (`from`, `type`, `to`),
//! then source location. References and documents with findings (unknown, ambiguous, deleted or
//! malformed targets; missing or invalid IDs) are not in the graph, so whenever validation
//! reports findings the export is marked `complete: false` and the findings are reported with
//! it. `cycles` is the same list `validate` reports.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::graph::{CycleComponent, EdgeKind};
use crate::model::{Address, RelPath};
use crate::validate::finding::Finding;
use crate::validate::validate_parsed;
use crate::{Corpus, InputError};

/// One node of the export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ExportNode {
    pub address: Address,
    /// `file` or `section`.
    pub kind: &'static str,
    /// The document's type, or `null` when it is missing or not declared in plumb.toml.
    pub doc_type: Option<String>,
    pub path: RelPath,
    /// 1 for a file, the heading line for a section.
    pub line: u32,
    /// The containing node (enclosing section or file); `null` for a file.
    pub parent: Option<Address>,
}

/// One declared reference of the export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ExportEdge {
    pub from: Address,
    pub to: Address,
    #[serde(rename = "type")]
    pub ref_type: String,
    /// `hard` or `soft`.
    pub class: &'static str,
    pub path: RelPath,
    pub line: u32,
}

/// The `result` object of `graph` (contracts/output-json.md). `findings` is additive: the
/// validation findings that make the export incomplete (empty when it is complete).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct GraphExport {
    pub nodes: Vec<ExportNode>,
    pub edges: Vec<ExportEdge>,
    pub cycles: Vec<CycleComponent>,
    pub findings: Vec<Finding>,
}

/// The export, whether it is complete (no input errors and no findings, FR-039), and the input
/// errors that are not findings.
#[derive(Clone, Debug)]
pub struct Export {
    pub result: GraphExport,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Export the graph of `corpus`. One parse; O(n log n) in nodes and edges.
pub fn export(corpus: &Corpus) -> Export {
    let parsed = corpus.parse();
    let validation = validate_parsed(corpus, &parsed);
    let graph = &parsed.graph;

    // Address → (path, line, type) of every file and section, from the documents.
    let mut info: BTreeMap<Address, (&RelPath, u32, Option<String>)> = BTreeMap::new();
    for d in &parsed.documents {
        let Some(id) = &d.id else { continue };
        let doc_type = d
            .doc_type
            .as_ref()
            .filter(|t| corpus.schema.doc_types.contains_key(*t))
            .cloned();
        info.entry(Address::file(id))
            .or_insert((&d.path, 1, doc_type.clone()));
        for s in &d.sections {
            info.entry(Address::section(id, &s.anchor)).or_insert((
                &d.path,
                s.heading_line,
                doc_type.clone(),
            ));
        }
    }

    let mut parent: BTreeMap<&Address, &Address> = BTreeMap::new();
    let mut edges = Vec::new();
    for (from, to, kind) in graph.edges() {
        crate::work::step(1);
        match kind {
            EdgeKind::Contains => {
                parent.insert(to, from);
            }
            EdgeKind::Ref {
                ref_type,
                class,
                loc,
            } => edges.push(ExportEdge {
                from: from.clone(),
                to: to.clone(),
                ref_type: ref_type.clone(),
                class: class.as_str(),
                path: loc.path.clone(),
                line: loc.line,
            }),
        }
    }
    edges.sort_by(|a, b| {
        (&a.from, &a.ref_type, &a.to, &a.path, a.line).cmp(&(
            &b.from,
            &b.ref_type,
            &b.to,
            &b.path,
            b.line,
        ))
    });

    let nodes = graph
        .addresses()
        .filter_map(|a| {
            crate::work::lookup(info.len());
            let (path, line, doc_type) = info.get(a)?;
            Some(ExportNode {
                address: a.clone(),
                kind: if a.is_file() { "file" } else { "section" },
                doc_type: doc_type.clone(),
                path: (*path).clone(),
                line: *line,
                parent: parent.get(a).map(|p| (*p).clone()),
            })
        })
        .collect();

    let complete = validation.complete && validation.result.findings.is_empty();
    Export {
        result: GraphExport {
            nodes,
            edges,
            cycles: validation.result.cycles,
            findings: validation.result.findings,
        },
        complete,
        errors: validation.errors,
    }
}

#[cfg(test)]
mod tests {
    /// The graph result has a JSON Schema; run with `--features json-schema`.
    #[cfg(feature = "json-schema")]
    #[test]
    fn graph_export_has_a_json_schema() {
        let schema = schemars::schema_for!(crate::output::Envelope<super::GraphExport>);
        let json = serde_json::to_string(&schema).unwrap();
        for needle in [
            "\"nodes\"",
            "\"edges\"",
            "\"cycles\"",
            "\"findings\"",
            "\"parent\"",
            "ExportNode",
            "ExportEdge",
        ] {
            assert!(json.contains(needle), "{needle}");
        }
    }

    use crate::Corpus;
    use crate::model::RelPath;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");

    /// `n` rules, each with two sections; every section requires the next rule's first section.
    fn chain(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for i in 0..n {
            let next = (i + 1) % n;
            c.insert_file(
                RelPath::new(&format!("rules/r{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-r{i:06}\ntype: rule\ntitle: R\n---\n# R\n\n## A\n<!-- plumb:anchor a -->\n<!-- plumb:see-also rule-r{next:06}#a -->\n\n## B\n<!-- plumb:anchor b -->\n<!-- plumb:see-also rule-r{next:06}#b -->\n"
                ),
            );
        }
        c
    }

    /// The export does near-linear work: 4× the corpus costs at most 6× the counted steps (its
    /// own edge and node passes plus the validation it runs).
    #[test]
    fn export_work_is_linear() {
        let work = |n| {
            let c = chain(n);
            crate::work::take();
            let e = super::export(&c);
            assert_eq!(e.result.nodes.len(), 3 * n);
            assert_eq!(e.result.edges.len(), 2 * n);
            crate::work::take()
        };
        let (small, large) = (work(500), work(2000));
        assert!(large <= small * 6, "{small} → {large}");
    }
}
