//! 012 FR-052 (research R9; data-model.md "Finding `ref.superseded`"): a hard reference to a
//! superseded node.

use std::collections::BTreeMap;

use super::finding::{Issue, RuleCode};
use super::suggest::Slot;
use super::{Hint, Pending};
use crate::Parsed;
use crate::graph::EdgeKind;
use crate::schema::{RefClass, Schema};

/// FR-052: every hard reference (a graph edge) from A to a superseded node T is `ref.superseded`
/// at the reference's declaration, value T's address, the message naming T's replacements and
/// the suggestion the first replacement a reference from A may name (a suggestion is never
/// itself a finding: R14's local rule). Exempt: a reference whose own type has
/// `replaces = true`, a superseded A, and an A that is one of T's replacements. Soft references
/// are never findings.
pub fn check(parsed: &Parsed, schema: &Schema, out: &mut Vec<Pending>) {
    let sup = &parsed.superseded;
    if sup.is_empty() {
        return;
    }
    let g = &parsed.graph;
    // The document of each graph ID (graph IDs are unambiguous), as an index into `documents`.
    let doc_of: BTreeMap<&str, usize> = parsed
        .documents
        .iter()
        .enumerate()
        .filter_map(|(i, d)| d.id.as_ref().map(|id| (id.as_str(), i)))
        .collect();
    // In (location, type, target) order, so equal-looking findings keep one order (R7).
    let mut edges: Vec<_> = g
        .ref_edges()
        .filter(|(_, to, kind)| kind.propagates() && !sup.of_node(g, *to).is_empty())
        .collect();
    edges.sort_by_key(|(from, to, kind)| match kind {
        EdgeKind::Ref { ref_type, loc, .. } => (loc, ref_type, g.address(*to), g.address(*from)),
        EdgeKind::Contains => unreachable!("ref_edges yields references only"),
    });
    for (from, to, kind) in edges {
        crate::work::step(1);
        let EdgeKind::Ref {
            ref_type,
            class: RefClass::Hard,
            loc,
        } = kind
        else {
            continue;
        };
        if schema.ref_types.get(ref_type).is_some_and(|t| t.replaces) {
            continue;
        }
        let by = sup.of_node(g, to);
        let source = g.address(from);
        if by.is_empty() || by.contains(source) || !sup.of_node(g, from).is_empty() {
            continue;
        }
        let target = g.address(to);
        let named: Vec<String> = by.iter().map(|a| format!("`{a}`")).collect();
        let issue = Issue::new(
            RuleCode::RefSuperseded,
            loc.line,
            target.as_str(),
            format!(
                "`{target}` is superseded by {}; a hard reference to it depends on what is no longer in force",
                named.join(", ")
            ),
            "point the reference to a replacement and remove this one, or remove it",
        );
        out.push(
            Pending::new(
                issue.at(&loc.path),
                Hint::FirstOf(by.iter().map(|a| a.as_str().to_string()).collect()),
            )
            .in_slot(Slot::Target {
                doc: doc_of.get(source.doc_id()).copied(),
                source: Some(source.clone()),
                ref_type: ref_type.clone(),
            }),
        );
    }
}
