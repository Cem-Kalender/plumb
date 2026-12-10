//! 012 FR-052 (research R9; data-model.md "Finding `ref.superseded`"): a hard reference to a
//! superseded node.

use std::collections::BTreeMap;

use super::finding::{Issue, RuleCode};
use super::suggest::Slot;
use super::{Hint, Pending};
use crate::Parsed;
use crate::graph::EdgeKind;
use crate::schema::Schema;

/// FR-052: every hard reference (a graph edge) from A to a superseded node T is `ref.superseded`
/// at the reference's declaration, value T's address, the message naming T's replacements and
/// the suggestion the first replacement outside A's document that a reference from A may name:
/// the slot check
/// (`suggest::Checker::finalize`) rejects a replacement that is itself superseded, so applying
/// the suggestion never causes another `ref.superseded` there (R14's local rule). Exempt: a
/// reference whose own type has `replaces = true`, a superseded A, and an A that is, or lies
/// inside, one of T's replacements ([`crate::superseded::Superseded::violation`]). Soft
/// references are never findings.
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
        .filter_map(|(from, to, kind)| match kind {
            EdgeKind::Ref { ref_type, loc, .. } => {
                let by = sup.violation(g, schema, ref_type, Some(from), to);
                (!by.is_empty()).then_some((from, to, ref_type, loc, by))
            }
            EdgeKind::Contains => None,
        })
        .collect();
    edges.sort_by(|a, b| {
        (a.3, a.2, g.address(a.1), g.address(a.0)).cmp(&(b.3, b.2, g.address(b.1), g.address(b.0)))
    });
    for (from, to, ref_type, loc, by) in edges {
        crate::work::step(1);
        let source = g.address(from);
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
                // A replacement inside the source's own document adds nothing a reader of the
                // source lacks: removing the reference is the fix (review 012-us6-2 N1).
                Hint::FirstOf(
                    by.iter()
                        .filter(|a| a.doc_id() != source.doc_id())
                        .map(|a| a.as_str().to_string())
                        .collect(),
                ),
            )
            .in_slot(Slot::Target {
                doc: doc_of.get(source.doc_id()).copied(),
                source: Some(source.clone()),
                ref_type: ref_type.clone(),
            }),
        );
    }
}
