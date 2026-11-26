//! Reference constraints between document types (FR-013a/b; data-model.md `Constraint.kind`,
//! `Constraint.selector`). Evaluated on the finished graph: only references that became graph
//! edges count, from frontmatter and every section marker of the document.

use std::collections::BTreeMap;

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::graph::{Graph, is_self_reference};
use crate::model::DocId;
use crate::parse::{Document, Reference};
use crate::schema::{ConstraintKind, Schema, Selector};

pub fn check(docs: &[Document], schema: &Schema, graph: &Graph, out: &mut Vec<Pending>) {
    // Document type per ID (first document with that ID in sorted order; duplicates are
    // reported by id.duplicate).
    let mut types: BTreeMap<&str, &str> = BTreeMap::new();
    for d in docs {
        if let (Some(id), Some(t)) = (d.id.as_ref().map(DocId::as_str), d.doc_type.as_deref())
            && schema.doc_types.contains_key(t)
        {
            types.entry(id).or_insert(t);
        }
    }
    for d in docs {
        let (Some(id), Some(t)) = (d.id.as_ref(), d.doc_type.as_deref()) else {
            continue;
        };
        // A document whose ID is declared by several files is not in the graph; it is reported
        // by id.duplicate and not evaluated here (no cascade).
        if graph.ambiguous_ids().contains(id) {
            continue;
        }
        if !schema.doc_types.contains_key(t) {
            continue;
        }
        // (reference, target type) for every reference that is a graph edge.
        let edges: Vec<(&Reference, &str)> = d
            .references()
            .filter_map(|r| {
                schema.ref_types.get(&r.ref_type)?;
                let target = r.target_address()?;
                if is_self_reference(d, &r.source, &target) {
                    return None;
                }
                graph.node(&r.source)?;
                graph.node(&target)?;
                Some((r, *types.get(target.doc_id())?))
            })
            .collect();
        for c in schema.constraints.iter().filter(|c| c.from == t) {
            let matching: Vec<&Reference> = edges
                .iter()
                .filter(|(r, tt)| {
                    *tt == c.to
                        && match &c.selector {
                            Selector::RefType(name) => &r.ref_type == name,
                            Selector::Class(class) => r.class(schema) == Some(*class),
                        }
                })
                .map(|(r, _)| *r)
                .collect();
            let kind = match &c.selector {
                Selector::RefType(name) => format!("`{name}`"),
                Selector::Class(class) => class.as_str().to_string(),
            };
            let what = format!("{kind} references");
            let counted = |k: u32| format!("{k} {kind} reference{}", if k == 1 { "" } else { "s" });
            let n = matching.len();
            match c.kind {
                ConstraintKind::Min(min) if (n as u32) < min => out.push(Pending::plain(
                    Issue::new(
                        RuleCode::ConstraintMin,
                        1,
                        n.to_string(),
                        format!(
                            "constraint \"{}\": a {} needs at least {} to a {}, found {n}",
                            c.description,
                            c.from,
                            counted(min),
                            c.to
                        ),
                        format!("add {what} to a {} (plumb link)", c.to),
                    )
                    .at(&d.path),
                )),
                ConstraintKind::Max(max) if (n as u32) > max => out.push(Pending::plain(
                    Issue::new(
                        RuleCode::ConstraintMax,
                        1,
                        n.to_string(),
                        format!(
                            "constraint \"{}\": a {} may have at most {} to a {}, found {n}",
                            c.description,
                            c.from,
                            counted(max),
                            c.to
                        ),
                        format!("remove {what} to a {} until at most {max} remain", c.to),
                    )
                    .at(&d.path),
                )),
                ConstraintKind::Forbid => {
                    for r in matching {
                        out.push(Pending::plain(
                            Issue::new(
                                RuleCode::ConstraintForbid,
                                r.loc.line,
                                r.target.as_str(),
                                format!(
                                    "constraint \"{}\": a {} must not have {what} to a {}",
                                    c.description, c.from, c.to
                                ),
                                "remove this reference, or change its type to one the constraint allows",
                            )
                            .at(&r.loc.path),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
}
