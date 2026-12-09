//! 012 US6 (spec FR-050, FR-051; research R9; data-model.md `Superseded`): superseded nodes
//! and their replacements, read from declared references only (FR-054: no status from words or
//! table columns).
//!
//! A resolved reference (a graph edge) of a type with `replaces = true` from S to T states that
//! S replaces T. A node is superseded when it or a node containing it is the target of such an
//! edge; its replacements are the sources of those edges, sorted, each once. A reference that is
//! no edge (`ref.unknown-target`, `ref.self`, an ambiguous target) states nothing.

use std::collections::{BTreeMap, BTreeSet};

use petgraph::graph::NodeIndex;

use crate::graph::{EdgeKind, Graph};
use crate::model::Address;
use crate::schema::{RefClass, Schema};

/// Target → the sorted, distinct sources of the `replaces` edges into it (direct targets only;
/// [`Superseded::of`] adds the containers).
#[derive(Clone, Debug, Default)]
pub struct Superseded {
    by: BTreeMap<Address, Vec<Address>>,
}

impl Superseded {
    /// Walk the reference edges of `graph` whose type has `replaces = true`. Nothing is walked
    /// when no reference type of `schema` has the role.
    pub fn build(graph: &Graph, schema: &Schema) -> Superseded {
        let types: BTreeSet<&str> = schema
            .ref_types
            .values()
            .filter(|t| t.replaces)
            .map(|t| t.name.as_str())
            .collect();
        let mut by: BTreeMap<Address, Vec<Address>> = BTreeMap::new();
        if types.is_empty() {
            return Superseded { by };
        }
        for (from, to, kind) in graph.ref_edges() {
            crate::work::step(1);
            if let EdgeKind::Ref { ref_type, .. } = kind
                && types.contains(ref_type.as_str())
            {
                by.entry(graph.address(to).clone())
                    .or_default()
                    .push(graph.address(from).clone());
            }
        }
        for sources in by.values_mut() {
            sources.sort();
            sources.dedup();
        }
        Superseded { by }
    }

    /// Whether no node is superseded.
    pub fn is_empty(&self) -> bool {
        self.by.is_empty()
    }

    /// FR-051: the replacements of `addr` (a graph address): the union over `addr` and the nodes
    /// containing it, sorted, each once; empty when it is not superseded or not in the graph.
    pub fn of(&self, graph: &Graph, addr: &Address) -> Vec<Address> {
        if self.by.is_empty() {
            return Vec::new();
        }
        graph
            .node(addr)
            .map_or_else(Vec::new, |n| self.of_node(graph, n))
    }

    /// FR-052: the replacements of `target` when a `ref_type` reference from `source` to it is
    /// `ref.superseded`; empty when it is not: the type is soft or has `replaces = true`, the
    /// target is not superseded, the source is superseded, or the source is, or lies inside, one
    /// of the target's replacements. `source` is `None` for a reference without a source (no
    /// exemption applies). Used by validation and by the suggestion check (a suggestion never
    /// names a target that would itself be `ref.superseded`).
    pub fn violation(
        &self,
        graph: &Graph,
        schema: &Schema,
        ref_type: &str,
        source: Option<NodeIndex>,
        target: NodeIndex,
    ) -> Vec<Address> {
        if self.by.is_empty() {
            return Vec::new();
        }
        let hard_plain = schema
            .ref_types
            .get(ref_type)
            .is_some_and(|t| t.class == RefClass::Hard && !t.replaces);
        if !hard_plain {
            return Vec::new();
        }
        let by = self.of_node(graph, target);
        if by.is_empty() {
            return by;
        }
        if let Some(a) = source {
            if !self.of_node(graph, a).is_empty() {
                return Vec::new();
            }
            // The source or a node containing it is a replacement.
            let mut at = Some(a);
            while let Some(c) = at {
                if by.binary_search(graph.address(c)).is_ok() {
                    return Vec::new();
                }
                at = graph.container(c);
            }
        }
        by
    }

    /// [`Superseded::of`] for a node.
    pub fn of_node(&self, graph: &Graph, n: NodeIndex) -> Vec<Address> {
        if self.by.is_empty() {
            return Vec::new();
        }
        let mut out: BTreeSet<&Address> = BTreeSet::new();
        let mut at = Some(n);
        while let Some(c) = at {
            crate::work::lookup(self.by.len());
            if let Some(sources) = self.by.get(graph.address(c)) {
                out.extend(sources);
            }
            at = graph.container(c);
        }
        out.into_iter().cloned().collect()
    }
}
