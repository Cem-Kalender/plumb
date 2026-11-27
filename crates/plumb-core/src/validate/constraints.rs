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

/// The references of one document that constraints count (FR-013a; research R8): every
/// reference of the document, from frontmatter and every section marker, that is a graph edge
/// (self-references excluded), with the declared type of the target document (`None` when the
/// target document is untyped or its type is not declared). Shared by validation and the
/// reference profile, so a suggested constraint is checked by exactly the counts it was
/// computed from.
pub struct CountedRefs<'d> {
    pub doc: &'d Document,
    /// The document's declared type; `None` when untyped or not declared in the schema.
    pub doc_type: Option<&'d str>,
    pub refs: Vec<(&'d Reference, Option<&'d str>)>,
}

/// [`CountedRefs`] for every document that constraints evaluate or that has a graph node: a
/// document with an ID that is not ambiguous, in `docs` order.
pub fn counted_references<'d>(
    docs: &'d [Document],
    schema: &Schema,
    graph: &Graph,
) -> Vec<CountedRefs<'d>> {
    // Document type per ID (first document with that ID in sorted order; duplicates are
    // reported by id.duplicate).
    let mut types: BTreeMap<&str, &str> = BTreeMap::new();
    for d in docs {
        crate::work::step(1);
        if let (Some(id), Some(t)) = (d.id.as_ref().map(DocId::as_str), d.doc_type.as_deref())
            && schema.doc_types.contains_key(t)
        {
            crate::work::lookup(types.len());
            types.entry(id).or_insert(t);
        }
    }
    let mut out = Vec::new();
    for d in docs {
        crate::work::step(1);
        let Some(id) = d.id.as_ref() else {
            continue;
        };
        // A document whose ID is declared by several files is not in the graph; it is reported
        // by id.duplicate and not evaluated here (no cascade).
        if graph.ambiguous_ids().contains(id) {
            continue;
        }
        let doc_type = d
            .doc_type
            .as_deref()
            .filter(|t| schema.doc_types.contains_key(*t));
        let refs: Vec<(&Reference, Option<&str>)> = d
            .references()
            .filter_map(|r| {
                crate::work::step(1);
                schema.ref_types.get(&r.ref_type)?;
                let target = r.target_address()?;
                if is_self_reference(d, &r.source, &target) {
                    return None;
                }
                graph.node(&r.source)?;
                graph.node(&target)?;
                crate::work::lookup(types.len());
                Some((r, types.get(target.doc_id()).copied()))
            })
            .collect();
        out.push(CountedRefs {
            doc: d,
            doc_type,
            refs,
        });
    }
    out
}

pub fn check(docs: &[Document], schema: &Schema, graph: &Graph, out: &mut Vec<Pending>) {
    for counted in counted_references(docs, schema, graph) {
        let (d, Some(t)) = (counted.doc, counted.doc_type) else {
            continue;
        };
        // (reference, target type) for every counted reference to a typed document.
        let edges: Vec<(&Reference, &str)> = counted
            .refs
            .iter()
            .filter_map(|(r, tt)| Some((*r, (*tt)?)))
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
