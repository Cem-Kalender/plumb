//! Reference rules (FR-009, FR-009a, FR-012): unknown type, malformed target, self reference,
//! ambiguous, unknown or deleted target, unknown anchor.
//!
//! Every declared reference is checked — also references without a source address (documents
//! without a valid ID, headings without a valid anchor): their type, target syntax and
//! resolution are source-independent. Only references with a source can be self references,
//! and only those become graph edges (graph construction applies the same criteria).

use std::collections::{BTreeMap, BTreeSet};

use super::finding::{Issue, RuleCode};
use super::suggest::Slot;
use super::{Hint, Pending};
use crate::graph::{Graph, is_self_reference};
use crate::lockfile::Lock;
use crate::model::{Address, DocId, Location};
use crate::parse::{Document, Origin};
use crate::schema::Schema;

struct Index<'a> {
    /// Every valid ID and the anchors declared under it (across files sharing an ID).
    anchors: BTreeMap<&'a str, BTreeSet<&'a str>>,
    lock: Option<&'a Lock>,
    schema: &'a Schema,
    graph: &'a Graph,
    docs: &'a [Document],
}

pub fn check(
    docs: &[Document],
    schema: &Schema,
    lock: Option<&Lock>,
    graph: &Graph,
    out: &mut Vec<Pending>,
) {
    let mut anchors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for d in docs {
        if let Some(id) = &d.id {
            let set = anchors.entry(id.as_str()).or_default();
            for s in &d.sections {
                set.insert(s.anchor.as_str());
            }
        }
    }
    let ix = Index {
        anchors,
        lock,
        schema,
        graph,
        docs,
    };
    for (i, d) in docs.iter().enumerate() {
        for r in d.references() {
            check_one(
                &ix,
                (i, r.origin),
                &r.ref_type,
                &r.target,
                &r.loc,
                Some((i, d, &r.source)),
                out,
            );
        }
        for r in &d.unsourced_refs {
            check_one(
                &ix,
                (i, r.origin),
                &r.ref_type,
                &r.target,
                &r.loc,
                None,
                out,
            );
        }
    }
}

/// `declared`: the document the reference is written in, and where (a frontmatter `refs`
/// map or a marker). `source`: its source address, if it has one.
fn check_one(
    ix: &Index<'_>,
    declared: (usize, Origin),
    ref_type: &str,
    raw_target: &str,
    loc: &Location,
    source: Option<(usize, &Document, &Address)>,
    out: &mut Vec<Pending>,
) {
    // Where a suggested target would be written: checked like any target of this reference.
    let target_slot = || Slot::Target {
        doc: source.map(|(i, _, _)| i),
        source: source.map(|(_, _, a)| a.clone()),
        ref_type: ref_type.to_string(),
    };
    let at = |rule, value: &str, message: String, fix: &str| {
        Issue::new(rule, loc.line, value, message, fix).at(&loc.path)
    };
    if !ix.schema.ref_types.contains_key(ref_type) {
        out.push(
            Pending::new(
                at(
                    RuleCode::RefUnknownType,
                    ref_type,
                    format!("unknown reference type `{ref_type}`"),
                    "use a reference type declared in plumb.toml",
                ),
                Pending::closest(ref_type, ix.schema.ref_types.keys().cloned()),
            )
            .in_slot(Slot::RefType {
                doc: declared.0,
                in_refs_map: declared.1 == Origin::Frontmatter,
            }),
        );
        // The target is still checked: type and target are independent problems.
    }
    let Some(target) = Address::parse(raw_target) else {
        out.push(Pending::plain(at(
            RuleCode::RefMalformed,
            raw_target,
            format!("`{raw_target}` is not a valid target `<id>[#<anchor>]`"),
            "write the target as an ID, optionally followed by `#<anchor>`, in lowercase letters, digits and hyphens",
        )));
        return;
    };
    if let Some((_, doc, src)) = source
        && is_self_reference(doc, src, &target)
    {
        out.push(Pending::plain(at(
            RuleCode::RefSelf,
            raw_target,
            format!("`{src}` refers to itself or to a section or file that contains it"),
            "remove the reference; a section already depends on its own content",
        )));
        return;
    }
    // A target declared more than once (an ID used by several files, or an anchor declared
    // twice in its file) is not used at all: no edge, no further checks.
    if ix.graph.is_ambiguous(&target) {
        out.push(Pending::plain(at(
            RuleCode::RefAmbiguousTarget,
            raw_target,
            format!("target `{target}` is declared more than once, so this reference is not used"),
            if target.is_entry() {
                // 006 US6: an entry key defined twice in its register.
                "make the key unique in its register (see the numbering.duplicate finding), then keep this reference"
            } else {
                "make the target unique (see the id.duplicate or anchor.duplicate finding), then keep this reference"
            },
        )));
        return;
    }
    let doc_id = target.doc_id();
    let doc_known = ix.anchors.contains_key(doc_id);
    let anchor_known = match target.anchor() {
        None if target.is_entry() => ix.graph.node(&target).is_some(),
        None => true,
        Some(a) => ix.anchors.get(doc_id).is_some_and(|s| s.contains(a)),
    };
    if doc_known && anchor_known {
        return;
    }
    let in_lock = |a: &Address| ix.lock.and_then(|l| l.nodes.get(a));
    // Gone now; was it there at the last lock (FR-009a)?
    let lock_node = in_lock(&target).or_else(|| {
        (!doc_known)
            .then(|| DocId::new(doc_id).and_then(|i| in_lock(&Address::file(&i))))
            .flatten()
    });
    if let Some(node) = lock_node {
        let hint = match target.anchor() {
            Some(a) => {
                let holders: Vec<&str> = ix
                    .anchors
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
                raw_target,
                format!(
                    "target `{target}` was deleted since the last lock (was at `{}`)",
                    node.path
                ),
                "point the reference at the target's new ID or anchor, or remove it; for a moved section use plumb rename-id",
            ),
            hint,
        )
        .in_slot(Slot::Rename {
            doc: source.map(|(i, _, _)| i),
            source: source.map(|(_, _, a)| a.clone()),
            ref_type: ref_type.to_string(),
        }));
    } else if !doc_known {
        out.push(
            Pending::new(
                at(
                    RuleCode::RefUnknownTarget,
                    raw_target,
                    format!("no document has the ID `{doc_id}`"),
                    "fix the ID, or create the target document (plumb new)",
                ),
                Hint::ClosestTarget {
                    doc_id: doc_id.to_string(),
                    anchor: target.anchor().map(str::to_string),
                },
            )
            .in_slot(target_slot()),
        );
    } else if let Some((message, fix, container)) =
        crate::numbering::unknown_entry(ix.schema, ix.docs, &target)
    {
        // 006 US6 (FR-054): no entry node of that key; a heading-defined key is never an
        // address, so the suggestion names the address that contains its definition.
        out.push(
            Pending::new(
                at(RuleCode::RefUnknownTarget, raw_target, message, &fix),
                container.map_or(Hint::None, |c| Hint::Exact(c.to_string())),
            )
            .in_slot(target_slot()),
        );
    } else {
        let anchor = target.anchor().unwrap_or_default();
        let hint = Hint::ClosestAnchor {
            doc_id: doc_id.to_string(),
            anchor: anchor.to_string(),
        };
        out.push(Pending::new(
            at(
                RuleCode::RefUnknownAnchor,
                raw_target,
                format!("`{doc_id}` has no section with the anchor `{anchor}`"),
                "fix the anchor, or add `<!-- plumb:anchor <anchor> -->` under the target heading",
            ),
            hint,
        )
        .in_slot(target_slot()));
    }
}
