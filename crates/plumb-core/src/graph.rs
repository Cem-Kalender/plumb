//! Graph construction (data-model.md "Graph", research R7).
//!
//! Nodes are every document's file address and every anchored section address, inserted in
//! `Address` byte order so node indices — and everything derived from them — are
//! deterministic. Edges point in dependency direction:
//! - `Ref`: source → target ("source depends on target"), resolved references only;
//! - `Contains`: parent (enclosing section or file) → section ("the parent's content includes
//!   the section").
//!
//! The propagation graph is hard `Ref` edges plus `Contains` edges: a change to node *n*
//! affects every node that can reach *n*.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use petgraph::Direction;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;

use serde::Serialize;

use crate::model::{Address, Location, RelPath};
use crate::parse::{Document, Reference};
use crate::schema::{RefClass, Schema};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    Ref {
        ref_type: String,
        class: RefClass,
        loc: Location,
    },
    Contains,
}

impl EdgeKind {
    /// Part of the propagation graph (hard reference or containment).
    pub fn propagates(&self) -> bool {
        matches!(
            self,
            EdgeKind::Contains
                | EdgeKind::Ref {
                    class: RefClass::Hard,
                    ..
                }
        )
    }
}

#[derive(Debug)]
pub struct Graph {
    pub graph: DiGraph<Address, EdgeKind>,
    pub index: BTreeMap<Address, NodeIndex>,
}

/// True if `target` is the source itself or one of its containers (its file or an enclosing
/// section): such a reference is `ref.self` and never becomes an edge.
pub fn is_self_reference(doc: &Document, source: &Address, target: &Address) -> bool {
    if source == target {
        return true;
    }
    let Some(anchor) = source.anchor() else {
        return false;
    };
    if target.doc_id() != source.doc_id() {
        return false;
    }
    if target.is_file() {
        return true;
    }
    // Walk the parent chain of the source section.
    let mut current = doc
        .sections
        .iter()
        .find(|s| s.anchor.as_str() == anchor)
        .and_then(|s| s.parent.clone());
    while let Some(parent) = current {
        if target.anchor() == Some(parent.as_str()) {
            return true;
        }
        current = doc
            .sections
            .iter()
            .find(|s| s.anchor == parent)
            .and_then(|s| s.parent.clone());
    }
    false
}

impl Graph {
    /// Build the graph from parsed documents (in any order; nodes are sorted here).
    pub fn build(docs: &[Document], schema: &Schema) -> Graph {
        let mut addresses = BTreeSet::new();
        for doc in docs {
            let Some(id) = &doc.id else {
                continue;
            };
            addresses.insert(Address::file(id));
            for s in &doc.sections {
                addresses.insert(Address::section(id, &s.anchor));
            }
        }
        let mut graph = DiGraph::new();
        let mut index = BTreeMap::new();
        for addr in addresses {
            let n = graph.add_node(addr.clone());
            index.insert(addr, n);
        }
        // Edges in a deterministic order: documents by (id, path), then declaration order.
        let mut ordered: Vec<&Document> = docs.iter().filter(|d| d.id.is_some()).collect();
        ordered.sort_by(|a, b| (a.id.as_ref(), &a.path).cmp(&(b.id.as_ref(), &b.path)));
        let mut contains = BTreeSet::new();
        for doc in &ordered {
            let Some(id) = &doc.id else { continue };
            for s in &doc.sections {
                let child = Address::section(id, &s.anchor);
                let parent = match &s.parent {
                    Some(p) => Address::section(id, p),
                    None => Address::file(id),
                };
                if contains.insert((parent.clone(), child.clone())) {
                    graph.add_edge(index[&parent], index[&child], EdgeKind::Contains);
                }
            }
        }
        for doc in &ordered {
            for r in doc.references() {
                if let Some((from, to, kind)) = resolve(doc, r, schema, &index) {
                    graph.add_edge(from, to, kind);
                }
            }
        }
        Graph { graph, index }
    }

    pub fn node(&self, addr: &Address) -> Option<NodeIndex> {
        self.index.get(addr).copied()
    }

    /// Incoming edges of `n` (nodes that depend on `n`), sorted by source address and then by
    /// edge kind. petgraph returns edges in reverse insertion order; never rely on that (R7).
    pub fn incoming(&self, n: NodeIndex) -> Vec<(NodeIndex, &EdgeKind)> {
        let mut v: Vec<(NodeIndex, &EdgeKind)> = self
            .graph
            .edges_directed(n, Direction::Incoming)
            .map(|e| (e.source(), e.weight()))
            .collect();
        v.sort_by(|a, b| {
            self.graph[a.0]
                .cmp(&self.graph[b.0])
                .then_with(|| edge_key(a.1).cmp(&edge_key(b.1)))
        });
        v
    }

    /// Outgoing edges of `n` (nodes `n` depends on), sorted like [`Graph::incoming`].
    pub fn outgoing(&self, n: NodeIndex) -> Vec<(NodeIndex, &EdgeKind)> {
        let mut v: Vec<(NodeIndex, &EdgeKind)> = self
            .graph
            .edges_directed(n, Direction::Outgoing)
            .map(|e| (e.target(), e.weight()))
            .collect();
        v.sort_by(|a, b| {
            self.graph[a.0]
                .cmp(&self.graph[b.0])
                .then_with(|| edge_key(a.1).cmp(&edge_key(b.1)))
        });
        v
    }

    /// Every node that depends on `start` through the propagation graph (hard references and
    /// containment), excluding `start`, in address order. Used by impact.
    pub fn propagation_dependents(&self, start: &Address) -> Vec<Address> {
        let Some(s) = self.node(start) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::from([s]);
        let mut queue = VecDeque::from([s]);
        while let Some(n) = queue.pop_front() {
            // Incoming propagating edges: hard references to `n`, and `Contains` edges from
            // `n`'s containers, so a change to a section reaches its file (FR-015).
            for (source, kind) in self.incoming(n) {
                if kind.propagates() && seen.insert(source) {
                    queue.push_back(source);
                }
            }
        }
        let mut out: Vec<Address> = seen
            .into_iter()
            .filter(|n| *n != s)
            .map(|n| self.graph[n].clone())
            .collect();
        out.sort();
        out
    }
}

/// Total order on edge kinds for tie-breaking: containment first, then by type, then location.
/// One step of an example cycle (data-model.md `CycleComponent`): a reference with its source
/// location, or a containment step (a file or section containing a section).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CycleStep {
    pub from: Address,
    pub to: Address,
    /// `ref` or `contains`.
    pub kind: &'static str,
    #[serde(rename = "type")]
    pub ref_type: Option<String>,
    pub path: Option<RelPath>,
    pub line: Option<u32>,
}

/// A strongly connected component of the propagation graph with more than one member
/// (FR-018a/b). `allowed` is true when every hard reference inside it has a reference type with
/// `allow_cycles = true`; such components are reported in results but are not findings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct CycleComponent {
    /// Member addresses in byte order.
    pub members: Vec<Address>,
    /// The shortest cycle through `members[0]`, starting there; ties broken by the byte order
    /// of the address sequence.
    pub example: Vec<CycleStep>,
    pub allowed: bool,
    /// The hard references inside the component whose type does not allow cycles (empty when
    /// `allowed`), sorted by (from, to, type, location). These are what make it an error.
    pub disallowed: Vec<CycleStep>,
}

impl Graph {
    fn step(&self, from: NodeIndex, to: NodeIndex, kind: &EdgeKind) -> CycleStep {
        let (k, ref_type, path, line) = match kind {
            EdgeKind::Ref { ref_type, loc, .. } => (
                "ref",
                Some(ref_type.clone()),
                Some(loc.path.clone()),
                Some(loc.line),
            ),
            EdgeKind::Contains => ("contains", None, None, None),
        };
        CycleStep {
            from: self.graph[from].clone(),
            to: self.graph[to].clone(),
            kind: k,
            ref_type,
            path,
            line,
        }
    }

    /// Every cyclic component of the propagation graph (hard references + containment), sorted
    /// by smallest member. Linear in the size of the graph: one Tarjan pass plus one BFS per
    /// component; individual cycles are never enumerated (FR-018b).
    pub fn cycle_components(&self, schema: &Schema) -> Vec<CycleComponent> {
        // The propagation subgraph with identical node indices.
        let mut prop: DiGraph<(), ()> = DiGraph::with_capacity(self.graph.node_count(), 0);
        for _ in self.graph.node_indices() {
            prop.add_node(());
        }
        for e in self.graph.edge_references() {
            if e.weight().propagates() {
                prop.add_edge(e.source(), e.target(), ());
            }
        }
        let mut out = Vec::new();
        for scc in petgraph::algo::tarjan_scc(&prop) {
            if scc.len() < 2 {
                continue;
            }
            let within: BTreeSet<NodeIndex> = scc.iter().copied().collect();
            let mut members: Vec<Address> = scc.iter().map(|n| self.graph[*n].clone()).collect();
            members.sort();
            let mut disallowed: Vec<CycleStep> = Vec::new();
            for n in &within {
                for (t, k) in self.outgoing(*n) {
                    if !within.contains(&t) {
                        continue;
                    }
                    if let EdgeKind::Ref {
                        class: RefClass::Hard,
                        ref_type,
                        ..
                    } = k
                        && !schema
                            .ref_types
                            .get(ref_type)
                            .is_some_and(|rt| rt.allow_cycles)
                    {
                        disallowed.push(self.step(*n, t, k));
                    }
                }
            }
            disallowed.sort_by(|a, b| {
                (&a.from, &a.to, &a.ref_type, &a.path, a.line).cmp(&(
                    &b.from,
                    &b.to,
                    &b.ref_type,
                    &b.path,
                    b.line,
                ))
            });
            let allowed = disallowed.is_empty();
            let start = self.index[&members[0]];
            let example = self.shortest_cycle(start, &within);
            out.push(CycleComponent {
                members,
                example,
                allowed,
                disallowed,
            });
        }
        out.sort_by(|a, b| a.members[0].cmp(&b.members[0]));
        out
    }

    /// BFS from `start` inside `within` over propagating edges in [`Graph::outgoing`] order
    /// (sorted by address, then edge kind); the first node found with an edge back to `start`
    /// closes the shortest, lexicographically smallest cycle.
    fn shortest_cycle(&self, start: NodeIndex, within: &BTreeSet<NodeIndex>) -> Vec<CycleStep> {
        let mut parent: BTreeMap<NodeIndex, (NodeIndex, &EdgeKind)> = BTreeMap::new();
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(u) = queue.pop_front() {
            for (v, kind) in self.outgoing(u) {
                if !kind.propagates() || !within.contains(&v) {
                    continue;
                }
                if v == start {
                    let mut steps = vec![self.step(u, v, kind)];
                    let mut cur = u;
                    while cur != start {
                        let (p, pk) = parent[&cur];
                        steps.push(self.step(p, cur, pk));
                        cur = p;
                    }
                    steps.reverse();
                    return steps;
                }
                if seen.insert(v) {
                    parent.insert(v, (u, kind));
                    queue.push_back(v);
                }
            }
        }
        Vec::new()
    }
}

fn edge_key(k: &EdgeKind) -> (u8, &str, Option<&Location>) {
    match k {
        EdgeKind::Contains => (0, "", None),
        EdgeKind::Ref { ref_type, loc, .. } => (1, ref_type, Some(loc)),
    }
}

/// Resolve a reference to an edge, or `None` if it is unresolvable, of unknown type or a self
/// reference (those are reported by validation and never become edges, FR-012).
fn resolve(
    doc: &Document,
    r: &Reference,
    schema: &Schema,
    index: &BTreeMap<Address, NodeIndex>,
) -> Option<(NodeIndex, NodeIndex, EdgeKind)> {
    let class = r.class(schema)?;
    let target = r.target_address()?;
    if is_self_reference(doc, &r.source, &target) {
        return None;
    }
    let from = *index.get(&r.source)?;
    let to = *index.get(&target)?;
    Some((
        from,
        to,
        EdgeKind::Ref {
            ref_type: r.ref_type.clone(),
            class,
            loc: r.loc.clone(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Corpus;
    use crate::model::{AnchorId, DocId};
    use crate::schema::parse_schema;

    fn file(id: &str) -> Address {
        Address::file(&DocId::new(id).unwrap())
    }

    fn sec(id: &str, a: &str) -> Address {
        Address::section(&DocId::new(id).unwrap(), &AnchorId::new(a).unwrap())
    }

    fn corpus(files: &[(&str, &str)]) -> Corpus {
        let schema = parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap();
        let mut c = Corpus::new(schema);
        for (p, content) in files {
            c.insert_file(crate::model::RelPath::new(p).unwrap(), content);
        }
        c
    }

    const REG: &str = "---\nid: reg-x\ntype: regulation\ntitle: X\n---\n# X\n## Art 1\n<!-- plumb:anchor art-1 -->\n";
    const RULE: &str = "---\nid: rule-a\ntype: rule\ntitle: A\nrefs:\n  uses-term:\n    - def-t\n---\n# A\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires reg-x#art-1 -->\n<!-- plumb:requires rule-a -->\n<!-- plumb:requires reg-x#nope -->\n### Sub\n<!-- plumb:anchor sub -->\n";
    const PROC: &str = "---\nid: proc-p\ntype: procedure\ntitle: P\n---\n# P\n## Step\n<!-- plumb:anchor step -->\n<!-- plumb:requires rule-a#sub -->\n";
    const DEF: &str = "---\nid: def-t\ntype: definition\ntitle: T\n---\n# T\n";

    #[test]
    fn nodes_sorted_edges_resolved_only() {
        let c = corpus(&[
            ("r/a.md", RULE),
            ("p/p.md", PROC),
            ("g/x.md", REG),
            ("d/t.md", DEF),
        ]);
        let parsed = c.parse();
        let g = &parsed.graph;
        let nodes: Vec<&str> = g
            .graph
            .node_indices()
            .map(|n| g.graph[n].as_str())
            .collect();
        assert_eq!(
            nodes,
            [
                "def-t",
                "proc-p",
                "proc-p#step",
                "reg-x",
                "reg-x#art-1",
                "rule-a",
                "rule-a#s",
                "rule-a#sub"
            ]
        );
        let mut edges: Vec<String> = g
            .graph
            .edge_indices()
            .map(|e| {
                let (a, b) = g.graph.edge_endpoints(e).unwrap();
                let kind = match &g.graph[e] {
                    EdgeKind::Contains => "contains".to_string(),
                    EdgeKind::Ref { ref_type, .. } => ref_type.clone(),
                };
                format!("{} -{kind}-> {}", g.graph[a], g.graph[b])
            })
            .collect();
        edges.sort();
        // rule-a#s -> rule-a is a self reference and reg-x#nope is unresolved: no edges.
        assert_eq!(
            edges,
            [
                "proc-p -contains-> proc-p#step",
                "proc-p#step -requires-> rule-a#sub",
                "reg-x -contains-> reg-x#art-1",
                "rule-a -contains-> rule-a#s",
                "rule-a -uses-term-> def-t",
                "rule-a#s -contains-> rule-a#sub",
                "rule-a#s -requires-> reg-x#art-1",
            ]
        );
    }

    #[test]
    fn propagation_follows_hard_refs_and_containment_not_soft() {
        let c = corpus(&[
            ("r/a.md", RULE),
            ("p/p.md", PROC),
            ("g/x.md", REG),
            ("d/t.md", DEF),
        ]);
        let parsed = c.parse();
        let deps = parsed.graph.propagation_dependents(&sec("reg-x", "art-1"));
        let got: Vec<&str> = deps.iter().map(Address::as_str).collect();
        // reg-x (contains), rule-a#s (requires), rule-a (contains rule-a#s). proc-p depends on
        // rule-a#sub, which does not contain rule-a#s, so it is not affected.
        assert_eq!(got, ["reg-x", "rule-a", "rule-a#s"]);
        assert!(
            parsed
                .graph
                .propagation_dependents(&file("def-t"))
                .is_empty()
        );
        let via_sub = parsed.graph.propagation_dependents(&sec("rule-a", "sub"));
        let got: Vec<&str> = via_sub.iter().map(Address::as_str).collect();
        assert_eq!(got, ["proc-p", "proc-p#step", "rule-a", "rule-a#s"]);
    }

    #[test]
    fn self_reference_detection() {
        let c = corpus(&[("r/a.md", RULE)]);
        let parsed = c.parse();
        let doc = &parsed.documents[0];
        let sub = sec("rule-a", "sub");
        assert!(is_self_reference(doc, &sub, &sub));
        assert!(is_self_reference(doc, &sub, &file("rule-a")));
        assert!(is_self_reference(doc, &sub, &sec("rule-a", "s")));
        assert!(!is_self_reference(doc, &sec("rule-a", "s"), &sub));
        assert!(!is_self_reference(doc, &file("rule-a"), &sub));
    }

    #[test]
    fn incoming_is_sorted_by_address_not_insertion_order() {
        // Sources declared in the reverse of address order; petgraph yields incoming edges in
        // reverse insertion order, which here would coincide with address order for only one
        // of the two layouts. Both layouts must give the same, sorted result.
        let target =
            "---\nid: reg-t\ntype: regulation\ntitle: T\n---\n## A\n<!-- plumb:anchor a -->\n";
        let mk = |id: &str| {
            format!(
                "---\nid: {id}\ntype: rule\ntitle: R\n---\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires reg-t#a -->\n"
            )
        };
        for ids in [
            ["rule-a", "rule-b", "rule-c"],
            ["rule-c", "rule-b", "rule-a"],
        ] {
            let files: Vec<(String, String)> = ids
                .iter()
                .enumerate()
                .map(|(i, id)| (format!("r/{i}.md"), mk(id)))
                .collect();
            let mut all: Vec<(&str, &str)> = files
                .iter()
                .map(|(p, c)| (p.as_str(), c.as_str()))
                .collect();
            all.push(("t.md", target));
            let parsed = corpus(&all).parse();
            let g = &parsed.graph;
            let n = g.node(&sec("reg-t", "a")).unwrap();
            let got: Vec<&str> = g
                .incoming(n)
                .iter()
                .map(|(s, _)| g.graph[*s].as_str())
                .collect();
            assert_eq!(got, ["reg-t", "rule-a#s", "rule-b#s", "rule-c#s"]);
        }
    }

    #[test]
    fn rejected_anchor_never_becomes_a_node() {
        let src = "---\nid: rule-a\ntype: rule\ntitle: A\n---\n## X\n<!-- plumb:anchor a#b -->\n## Y\n<!-- plumb:anchor y -->\n";
        let parsed = corpus(&[("a.md", src)]).parse();
        let nodes: Vec<&str> = parsed.graph.index.keys().map(Address::as_str).collect();
        assert_eq!(nodes, ["rule-a", "rule-a#y"]);
        for a in parsed.graph.index.keys() {
            assert_eq!(Address::parse(a.as_str()).as_ref(), Some(a));
        }
        assert_eq!(parsed.documents[0].rejected_anchors[0].value, "a#b");
    }
}
