//! Reference resolution rules (FR-009, FR-009a, FR-012): unknown type, malformed target, self
//! reference, unknown or deleted target, unknown anchor. Unresolved references never become
//! graph edges; that is enforced in graph construction with the same criteria.

use std::collections::{BTreeMap, BTreeSet};

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::graph::is_self_reference;
use crate::lockfile::Lock;
use crate::model::{Address, DocId};
use crate::parse::Document;
use crate::schema::Schema;

pub fn check(docs: &[Document], schema: &Schema, lock: Option<&Lock>, out: &mut Vec<Pending>) {
    // Every ID and the anchors declared under it (across files that share an ID).
    let mut anchors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in docs {
        if let Some(id) = &d.id {
            let set = anchors.entry(id.as_str()).or_default();
            for s in &d.sections {
                set.insert(s.anchor.as_str());
            }
        }
    }
    let ids: Vec<String> = anchors.keys().map(|s| s.to_string()).collect();
    let in_lock = |a: &Address| lock.and_then(|l| l.nodes.get(a));

    for d in docs {
        for r in d.references() {
            let at = |rule, value: &str, message: String, fix: &str| {
                Issue::new(rule, r.loc.line, value, message, fix).at(&r.loc.path)
            };
            if !schema.ref_types.contains_key(&r.ref_type) {
                out.push(Pending::new(
                    at(
                        RuleCode::RefUnknownType,
                        &r.ref_type,
                        format!("unknown reference type `{}`", r.ref_type),
                        "use a reference type declared in plumb.toml",
                    ),
                    Pending::closest(&r.ref_type, schema.ref_types.keys().cloned()),
                ));
                continue;
            }
            let Some(target) = r.target_address() else {
                out.push(Pending::plain(at(
                    RuleCode::RefMalformed,
                    &r.target,
                    format!("`{}` is not a valid target `<id>[#<anchor>]`", r.target),
                    "write the target as an ID, optionally followed by `#<anchor>`, in lowercase letters, digits and hyphens",
                )));
                continue;
            };
            if is_self_reference(d, &r.source, &target) {
                out.push(Pending::plain(at(
                    RuleCode::RefSelf,
                    &r.target,
                    format!(
                        "`{}` refers to itself or to a section or file that contains it",
                        r.source
                    ),
                    "remove the reference; a section already depends on its own content",
                )));
                continue;
            }
            let doc_id = target.doc_id();
            let doc_known = anchors.contains_key(doc_id);
            let anchor_known = match target.anchor() {
                None => true,
                Some(a) => anchors.get(doc_id).is_some_and(|s| s.contains(a)),
            };
            if doc_known && anchor_known {
                continue;
            }
            // Gone now; was it there at the last lock (FR-009a)?
            let lock_node = in_lock(&target).or_else(|| {
                (!doc_known)
                    .then(|| DocId::new(doc_id).and_then(|i| in_lock(&Address::file(&i))))
                    .flatten()
            });
            if let Some(node) = lock_node {
                let hint = match target.anchor() {
                    Some(a) => {
                        let holders: Vec<&str> = anchors
                            .iter()
                            .filter(|(id, set)| **id != doc_id && set.contains(a))
                            .map(|(id, _)| *id)
                            .collect();
                        match holders.as_slice() {
                            [one] => Hint::Exact(format!("plumb rename-id {target} {one}#{a}")),
                            _ => Hint::None,
                        }
                    }
                    None => Hint::None,
                };
                out.push(Pending::new(
                    at(
                        RuleCode::RefDeletedTarget,
                        &r.target,
                        format!(
                            "target `{target}` was deleted since the last lock (was at `{}`)",
                            node.path
                        ),
                        "point the reference at the target's new ID or anchor, or remove it; for a moved section use plumb rename-id",
                    ),
                    hint,
                ));
            } else if !doc_known {
                let mut hint = Pending::closest(doc_id, ids.iter().cloned());
                if let (Hint::Closest { suffix, .. }, Some(a)) = (&mut hint, target.anchor()) {
                    *suffix = format!("#{a}");
                }
                out.push(Pending::new(
                    at(
                        RuleCode::RefUnknownTarget,
                        &r.target,
                        format!("no document has the ID `{doc_id}`"),
                        "fix the ID, or create the target document (plumb new)",
                    ),
                    hint,
                ));
            } else {
                let anchor = target.anchor().unwrap_or_default();
                let mut hint =
                    Pending::closest(anchor, anchors[doc_id].iter().map(|s| s.to_string()));
                if let Hint::Closest { prefix, .. } = &mut hint {
                    *prefix = format!("{doc_id}#");
                }
                out.push(Pending::new(
                    at(
                        RuleCode::RefUnknownAnchor,
                        &r.target,
                        format!("`{doc_id}` has no section with the anchor `{anchor}`"),
                        "fix the anchor, or add `<!-- plumb:anchor <anchor> -->` under the target heading",
                    ),
                    hint,
                ));
            }
        }
    }
}
