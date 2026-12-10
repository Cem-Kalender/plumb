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

use crate::model::{Address, AnchorId, DocId, Location, RelPath};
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

/// 003 research R6: the reference types a propagation traversal follows, besides containment
/// (which it always follows). `class:hard` / `class:soft` expand to the type names of that class.
/// The default of impact and requirements is [`RefFilter::hard`], which follows exactly the
/// edges for which [`EdgeKind::propagates`] holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefFilter {
    types: BTreeSet<String>,
}

impl RefFilter {
    /// Every reference type of `class` in the schema.
    pub fn class(schema: &Schema, class: RefClass) -> RefFilter {
        RefFilter {
            types: schema
                .ref_types
                .values()
                .filter(|t| t.class == class)
                .map(|t| t.name.clone())
                .collect(),
        }
    }

    /// `class:hard`: the propagation graph of 001 (hard references and containment).
    pub fn hard(schema: &Schema) -> RefFilter {
        RefFilter::class(schema, RefClass::Hard)
    }

    /// Exactly these reference type names.
    pub fn types<I: IntoIterator<Item = S>, S: Into<String>>(types: I) -> RefFilter {
        RefFilter {
            types: types.into_iter().map(Into::into).collect(),
        }
    }

    /// The selected type names, sorted.
    pub fn names(&self) -> &BTreeSet<String> {
        &self.types
    }

    /// The type and location of a reference edge whose type is selected; `None` for
    /// containment and for other references.
    pub fn selects<'k>(&self, kind: &'k EdgeKind) -> Option<(&'k str, &'k Location)> {
        match kind {
            EdgeKind::Ref { ref_type, loc, .. } => {
                crate::work::lookup(self.types.len());
                self.types
                    .contains(ref_type)
                    .then_some((ref_type.as_str(), loc))
            }
            EdgeKind::Contains => None,
        }
    }

    /// True if the traversal follows this edge: containment, or a selected reference.
    pub fn follows(&self, kind: &EdgeKind) -> bool {
        matches!(kind, EdgeKind::Contains) || self.selects(kind).is_some()
    }
}

/// The dependency graph. Internals are private: callers use the sorted helpers, so petgraph's
/// iteration orders never reach output (R7).
#[derive(Debug)]
pub struct Graph {
    graph: DiGraph<Address, EdgeKind>,
    index: BTreeMap<Address, NodeIndex>,
    /// IDs declared by more than one document.
    ambiguous_ids: BTreeSet<DocId>,
    /// Section addresses whose anchor is declared more than once in its (unambiguous) file.
    ambiguous_sections: BTreeSet<Address>,
}

/// True if `target` is the source itself or one of its containers (its file or an enclosing
/// section): such a reference is `ref.self` and never becomes an edge.
pub fn is_self_reference(doc: &Document, source: &Address, target: &Address) -> bool {
    if source == target {
        return true;
    }
    // 006 US6: an entry's containers are its owner section, that section's ancestors and the
    // file.
    if let Some(key) = source.entry_key() {
        if target.doc_id() != source.doc_id() || target.is_entry() {
            return false;
        }
        let Some(target_anchor) = target.anchor() else {
            return true; // an entry referencing its own file
        };
        let Some(owner) = doc.entry(key).and_then(|e| e.owner) else {
            return false;
        };
        let owner = &doc.sections[owner].anchor;
        return owner.as_str() == target_anchor
            || doc
                .ancestors
                .get(owner.as_str())
                .is_some_and(|set| set.contains(target_anchor));
    }
    let Some(anchor) = source.anchor() else {
        return false;
    };
    if target.doc_id() != source.doc_id() {
        return false;
    }
    let Some(target_anchor) = target.anchor() else {
        return true; // a section referencing its own file
    };
    // A lookup in the per-file ancestor index (O(log n)), not a scan of the sections.
    crate::work::lookup(doc.ancestors.len());
    doc.ancestors.get(anchor).is_some_and(|set| {
        crate::work::lookup(set.len());
        set.contains(target_anchor)
    })
}

impl Graph {
    /// Build the graph from parsed documents (in any order; nodes are sorted here).
    ///
    /// Ambiguous identities never become nodes or edges: an ID declared by more than one
    /// document (all of those documents are left out, with their sections and references), and
    /// an anchor declared more than once in its file (those sections and their references are
    /// left out; their subsections are contained by the nearest unambiguous ancestor).
    /// References to ambiguous addresses are not edges either; validation reports them as
    /// `ref.ambiguous-target` using [`Graph::is_ambiguous`].
    pub fn build(docs: &[Document], schema: &Schema) -> Graph {
        let mut id_count: BTreeMap<&DocId, usize> = BTreeMap::new();
        for doc in docs {
            if let Some(id) = &doc.id {
                *id_count.entry(id).or_default() += 1;
            }
        }
        let ambiguous_ids: BTreeSet<DocId> = id_count
            .iter()
            .filter(|(_, n)| **n > 1)
            .map(|(id, _)| (*id).clone())
            .collect();
        let mut ambiguous_sections = BTreeSet::new();
        // Unambiguous documents, in a deterministic order: by (id, path).
        let mut ordered: Vec<(&DocId, &Document)> = docs
            .iter()
            .filter_map(|d| d.id.as_ref().map(|id| (id, d)))
            .filter(|(id, _)| !ambiguous_ids.contains(*id))
            .collect();
        ordered.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
        let mut addresses = BTreeSet::new();
        for (id, doc) in &ordered {
            addresses.insert(Address::file(id));
            let mut anchor_count: BTreeMap<&AnchorId, usize> = BTreeMap::new();
            for s in &doc.sections {
                *anchor_count.entry(&s.anchor).or_default() += 1;
            }
            for (anchor, n) in anchor_count {
                let addr = Address::section(id, anchor);
                if n > 1 {
                    ambiguous_sections.insert(addr);
                } else {
                    addresses.insert(addr);
                }
            }
            // 006 US6: entry nodes; a key defined twice in the register is ambiguous (as a
            // duplicate anchor, `numbering.duplicate` reports it).
            let mut key_count: BTreeMap<&str, usize> = BTreeMap::new();
            for e in &doc.entries {
                *key_count.entry(&e.key).or_default() += 1;
            }
            for (key, n) in key_count {
                let addr = Address::entry(id, key);
                if n > 1 {
                    ambiguous_sections.insert(addr);
                } else {
                    addresses.insert(addr);
                }
            }
        }
        let mut graph = DiGraph::new();
        let mut index = BTreeMap::new();
        for addr in addresses {
            let n = graph.add_node(addr.clone());
            index.insert(addr, n);
        }
        let mut g = Graph {
            graph,
            index,
            ambiguous_ids,
            ambiguous_sections,
        };
        for (id, doc) in &ordered {
            for s in &doc.sections {
                let child = Address::section(id, &s.anchor);
                let Some(c) = g.node(&child) else { continue };
                let parent = s
                    .ancestors
                    .iter()
                    .map(|a| Address::section(id, a))
                    .find(|a| g.index.contains_key(a))
                    .unwrap_or_else(|| Address::file(id));
                let p = g.index[&parent];
                g.graph.add_edge(p, c, EdgeKind::Contains);
            }
            for e in &doc.entries {
                let Some(c) = g.node(&Address::entry(id, &e.key)) else {
                    continue;
                };
                // The owner, or (when it is ambiguous) its nearest unambiguous ancestor.
                let parent = e
                    .owner
                    .map(|i| &doc.sections[i])
                    .into_iter()
                    .flat_map(|s| std::iter::once(&s.anchor).chain(s.ancestors.iter()))
                    .map(|a| Address::section(id, a))
                    .find(|a| g.index.contains_key(a))
                    .unwrap_or_else(|| Address::file(id));
                let p = g.index[&parent];
                g.graph.add_edge(p, c, EdgeKind::Contains);
            }
        }
        for (_, doc) in &ordered {
            for r in doc.references() {
                if let Some((from, to, kind)) = g.resolve(doc, r, schema) {
                    g.graph.add_edge(from, to, kind);
                }
            }
        }
        g
    }

    /// True if `addr` is ambiguous: its document ID is declared by more than one document, or
    /// it is a section whose anchor is declared more than once in its file.
    pub fn is_ambiguous(&self, addr: &Address) -> bool {
        DocId::new(addr.doc_id()).is_some_and(|id| self.ambiguous_ids.contains(&id))
            || self.ambiguous_sections.contains(addr)
    }

    /// IDs declared by more than one document, sorted.
    pub fn ambiguous_ids(&self) -> &BTreeSet<DocId> {
        &self.ambiguous_ids
    }

    /// Section addresses whose anchor is declared more than once in its file, sorted.
    pub fn ambiguous_sections(&self) -> &BTreeSet<Address> {
        &self.ambiguous_sections
    }

    /// All node addresses, in byte order.
    pub fn addresses(&self) -> impl Iterator<Item = &Address> {
        self.index.keys()
    }

    /// The node addresses of the document whose file address is `file` (the file, its sections
    /// and its entries), in byte order: those addresses start with the ID, so they are read
    /// from `file` on until the first address that does not.
    pub fn doc_addresses<'s>(&'s self, file: &'s Address) -> impl Iterator<Item = &'s Address> {
        let id = file.doc_id();
        self.index
            .range(file..)
            .map(|(a, _)| a)
            .take_while(move |a| a.as_str().starts_with(id))
            .filter(move |a| a.doc_id() == id)
    }

    /// The address of a node.
    pub fn address(&self, n: NodeIndex) -> &Address {
        &self.graph[n]
    }

    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Every edge as (from, to, kind), sorted by from, to and kind.
    pub fn edges(&self) -> Vec<(&Address, &Address, &EdgeKind)> {
        let mut v: Vec<(&Address, &Address, &EdgeKind)> = self
            .graph
            .edge_indices()
            .filter_map(|e| {
                let (a, b) = self.graph.edge_endpoints(e)?;
                Some((&self.graph[a], &self.graph[b], &self.graph[e]))
            })
            .collect();
        v.sort_by(|a, b| {
            (a.0, a.1)
                .cmp(&(b.0, b.1))
                .then_with(|| edge_key(a.2).cmp(&edge_key(b.2)))
        });
        v
    }

    /// 012 US6: every reference edge as (from, to, kind), in no particular order: callers
    /// that let the order reach output sort themselves (R7). Containment is left out.
    pub fn ref_edges(&self) -> impl Iterator<Item = (NodeIndex, NodeIndex, &EdgeKind)> {
        self.graph
            .edge_references()
            .filter(|e| matches!(e.weight(), EdgeKind::Ref { .. }))
            .map(|e| (e.source(), e.target(), e.weight()))
    }

    /// 012 US6: the node containing `n` (its enclosing section or file; for an entry its owner
    /// section, or the nearest unambiguous ancestor, as the graph's containment edges); `None`
    /// for a file.
    pub fn container(&self, n: NodeIndex) -> Option<NodeIndex> {
        self.graph
            .edges_directed(n, Direction::Incoming)
            .find(|e| matches!(e.weight(), EdgeKind::Contains))
            .map(|e| e.source())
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
    /// by smallest member. Linear in the size of the graph: one Kosaraju pass plus one BFS per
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
        // Kosaraju, not Tarjan: petgraph's Tarjan recurses once per node on a path and overflows
        // the stack on a long cyclic chain; Kosaraju's DFS is iterative. Both are linear, and
        // component order does not matter (sorted below).
        for scc in petgraph::algo::kosaraju_scc(&prop) {
            if scc.len() < 2 {
                continue;
            }
            let within: BTreeSet<NodeIndex> = scc.iter().copied().collect();
            let mut members: Vec<Address> = scc.iter().map(|n| self.graph[*n].clone()).collect();
            members.sort();
            let mut disallowed: Vec<CycleStep> = Vec::new();
            for n in &within {
                for (t, k) in self.outgoing(*n) {
                    crate::work::step(1);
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
                crate::work::step(1);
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

/// Total order on edge kinds for tie-breaking: containment first, then by type, then location.
fn edge_key(k: &EdgeKind) -> (u8, &str, Option<&Location>) {
    match k {
        EdgeKind::Contains => (0, "", None),
        EdgeKind::Ref { ref_type, loc, .. } => (1, ref_type, Some(loc)),
    }
}

impl Graph {
    /// Resolve a reference to an edge, or `None` if it is unresolvable, of unknown type, a self
    /// reference, or touches an ambiguous address (reported by validation; never an edge,
    /// FR-012).
    fn resolve(
        &self,
        doc: &Document,
        r: &Reference,
        schema: &Schema,
    ) -> Option<(NodeIndex, NodeIndex, EdgeKind)> {
        let class = r.class(schema)?;
        let target = r.target_address()?;
        if is_self_reference(doc, &r.source, &target)
            || self.is_ambiguous(&r.source)
            || self.is_ambiguous(&target)
        {
            return None;
        }
        let from = self.node(&r.source)?;
        let to = self.node(&target)?;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Corpus;
    use crate::model::{AnchorId, DocId};
    use crate::schema::parse_schema;

    /// SC-015: cycle detection on the cycle-heavy generated corpus (many overlapping cycles) does
    /// work linear in the graph: 2× the files costs at most 2.5× the counted items (SCC search,
    /// example cycle and disallowed references), whatever the cycle structure.
    #[test]
    fn cycle_detection_work_is_linear_on_overlapping_cycles() {
        let measure = |files: usize| {
            let g = plumb_fixtures::cycle_heavy(1, files);
            let schema = parse_schema(&g.schema).unwrap();
            let mut c = Corpus::new(schema.clone());
            for (p, t) in &g.files {
                c.insert_file(crate::model::RelPath::new(p).unwrap(), t);
            }
            let parsed = c.parse();
            crate::work::take();
            let components = parsed.graph.cycle_components(&schema);
            let w = crate::work::take();
            let rules = files * 3 / 10;
            assert_eq!(
                components.len(),
                plumb_fixtures::cycle_heavy_components(rules)
            );
            w
        };
        let (small, large) = (measure(1000), measure(2000));
        eprintln!(
            "cycle detection: work {small} → {large} ({:.2}×)",
            large as f64 / small as f64
        );
        assert!(small > 0, "nothing counted");
        assert!(
            large * 2 <= small * 5,
            "work {small} → {large} for 2× the files"
        );
    }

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

    #[test]
    fn duplicate_anchor_is_ambiguous_no_self_loop() {
        let src = "---\nid: rule-dup\ntype: rule\ntitle: D\n---\n## A\n<!-- plumb:anchor x -->\n<!-- plumb:requires reg-x#art-1 -->\n### B\n<!-- plumb:anchor x -->\n#### C\n<!-- plumb:anchor c -->\n## E\n<!-- plumb:anchor e -->\n<!-- plumb:requires rule-dup#x -->\n";
        let parsed = corpus(&[("d.md", src), ("g/x.md", REG)]).parse();
        let g = &parsed.graph;
        let x = sec("rule-dup", "x");
        assert!(g.is_ambiguous(&x));
        assert!(g.node(&x).is_none());
        let edges: Vec<String> = g
            .edges()
            .iter()
            .map(|(a, b, _)| format!("{a} -> {b}"))
            .collect();
        for (a, b, _) in g.edges() {
            assert_ne!(a, b, "self-loop");
            assert!(
                !g.is_ambiguous(a) && !g.is_ambiguous(b),
                "edge touches ambiguous address"
            );
        }
        // C's ancestors are x (ambiguous) and x (ambiguous): it is contained by the file.
        assert!(
            edges.contains(&"rule-dup -> rule-dup#c".to_string()),
            "{edges:?}"
        );
        assert!(
            !edges
                .iter()
                .any(|e| e.contains("reg-x#art-1") && e.starts_with("rule-dup")),
            "{edges:?}"
        );
    }

    #[test]
    fn duplicate_document_id_is_ambiguous_everywhere() {
        let dup = "---\nid: rule-a\ntype: rule\ntitle: A2\n---\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires reg-x#art-1 -->\n";
        let parsed = corpus(&[
            ("r/a.md", RULE),
            ("r/a2.md", dup),
            ("p/p.md", PROC),
            ("g/x.md", REG),
            ("d/t.md", DEF),
        ])
        .parse();
        let g = &parsed.graph;
        assert_eq!(
            g.ambiguous_ids()
                .iter()
                .map(DocId::as_str)
                .collect::<Vec<_>>(),
            ["rule-a"]
        );
        for a in [
            file("rule-a"),
            sec("rule-a", "s"),
            sec("rule-a", "sub"),
            sec("rule-a", "nope"),
        ] {
            assert!(g.is_ambiguous(&a), "{a}");
            assert!(g.node(&a).is_none(), "{a}");
        }
        for (a, b, _) in g.edges() {
            assert!(!g.is_ambiguous(a) && !g.is_ambiguous(b), "{a} -> {b}");
        }
        // proc-p#step requires rule-a#sub: no edge, and reg-x gets no dependents from rule-a.
        assert!(
            g.propagation_dependents(&sec("reg-x", "art-1"))
                .iter()
                .all(|a| a.doc_id() != "rule-a")
        );
    }
}
