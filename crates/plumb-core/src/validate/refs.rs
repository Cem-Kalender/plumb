//! Reference rules (FR-009, FR-009a, FR-012): unknown type, malformed target, self reference,
//! ambiguous, unknown or deleted target, unknown anchor.
//!
//! Every declared reference is checked — also references without a source address (documents
//! without a valid ID, headings without a valid anchor): their type, target syntax and
//! resolution are source-independent. Only references with a source can be self references,
//! and only those become graph edges (graph construction applies the same criteria).

use std::collections::{BTreeMap, BTreeSet};

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::graph::{Graph, is_self_reference};
use crate::lockfile::Lock;
use crate::model::{Address, DocId, Location};
use crate::parse::Document;
use crate::schema::Schema;

struct Index<'a> {
    /// Every valid ID and the anchors declared under it (across files sharing an ID).
    anchors: BTreeMap<&'a str, BTreeSet<&'a str>>,
    ids: Vec<String>,
    lock: Option<&'a Lock>,
    schema: &'a Schema,
    graph: &'a Graph,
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
    let ids = anchors.keys().map(|s| s.to_string()).collect();
    let ix = Index {
        anchors,
        ids,
        lock,
        schema,
        graph,
    };
    for d in docs {
        for r in d.references() {
            check_one(
                &ix,
                &r.ref_type,
                &r.target,
                &r.loc,
                Some((d, &r.source)),
                out,
            );
        }
        for r in &d.unsourced_refs {
            check_one(&ix, &r.ref_type, &r.target, &r.loc, None, out);
        }
    }
}

fn check_one(
    ix: &Index<'_>,
    ref_type: &str,
    raw_target: &str,
    loc: &Location,
    source: Option<(&Document, &Address)>,
    out: &mut Vec<Pending>,
) {
    let at = |rule, value: &str, message: String, fix: &str| {
        Issue::new(rule, loc.line, value, message, fix).at(&loc.path)
    };
    if !ix.schema.ref_types.contains_key(ref_type) {
        out.push(Pending::new(
            at(
                RuleCode::RefUnknownType,
                ref_type,
                format!("unknown reference type `{ref_type}`"),
                "use a reference type declared in plumb.toml",
            ),
            Pending::closest(ref_type, ix.schema.ref_types.keys().cloned()),
        ));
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
    if let Some((doc, src)) = source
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
            "make the target unique (see the id.duplicate or anchor.duplicate finding), then keep this reference",
        )));
        return;
    }
    let doc_id = target.doc_id();
    let doc_known = ix.anchors.contains_key(doc_id);
    let anchor_known = match target.anchor() {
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
        ));
    } else if !doc_known {
        let anchor = target.anchor().map(str::to_string);
        let with_anchor = match &anchor {
            Some(a) => ix
                .anchors
                .iter()
                .filter(|(_, set)| set.contains(a.as_str()))
                .map(|(id, _)| id.to_string())
                .collect(),
            None => BTreeSet::new(),
        };
        out.push(Pending::new(
            at(
                RuleCode::RefUnknownTarget,
                raw_target,
                format!("no document has the ID `{doc_id}`"),
                "fix the ID, or create the target document (plumb new)",
            ),
            Hint::ClosestTarget {
                doc_id: doc_id.to_string(),
                // Never suggest a target that is itself an error: the source's own document
                // (a self reference) or an ID declared by several files (ambiguous).
                candidates: ix
                    .ids
                    .iter()
                    .filter(|c| Some(c.as_str()) != source.map(|(_, a)| a.doc_id()))
                    .filter(|c| {
                        DocId::new(c).is_none_or(|id| !ix.graph.ambiguous_ids().contains(&id))
                    })
                    .cloned()
                    .collect(),
                anchor,
                with_anchor,
            },
        ));
    } else {
        let anchor = target.anchor().unwrap_or_default();
        // Not the source's own section (self reference) nor an anchor declared twice (ambiguous).
        let candidates = ix.anchors[doc_id]
            .iter()
            .filter_map(|a| Address::parse(&format!("{doc_id}#{a}")))
            .filter(|addr| {
                source.is_none_or(|(_, src)| src != addr) && !ix.graph.is_ambiguous(addr)
            })
            .filter_map(|addr| addr.anchor().map(str::to_string))
            .collect::<Vec<_>>();
        let mut hint = Pending::closest(anchor, candidates);
        if let Hint::Closest { prefix, .. } = &mut hint {
            *prefix = format!("{doc_id}#");
        }
        out.push(Pending::new(
            at(
                RuleCode::RefUnknownAnchor,
                raw_target,
                format!("`{doc_id}` has no section with the anchor `{anchor}`"),
                "fix the anchor, or add `<!-- plumb:anchor <anchor> -->` under the target heading",
            ),
            hint,
        ));
    }
}
