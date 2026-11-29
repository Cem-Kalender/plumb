//! Disallowed cycles as findings (FR-018a/b): one `cycle` finding per disallowed component, at
//! its smallest member (a file at line 1, a section at its heading line), with the example
//! cycle as value (`->` for a reference, `=contains=>` for containment). The message and fix name the reference types that make the component an
//! error (taken from all its internal hard references, not only the example), and `related`
//! lists the example's references followed by the other disallowed references.

use std::collections::{BTreeMap, BTreeSet};

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::graph::{CycleComponent, CycleStep};
use crate::model::Location;
use crate::parse::Document;

fn loc(s: &CycleStep) -> Option<Location> {
    Some(Location {
        path: s.path.clone()?,
        line: s.line?,
    })
}

pub fn check(docs: &[Document], cycles: &[CycleComponent], out: &mut Vec<Pending>) {
    // Index once: ID → first document (in sorted order) → anchor → heading line. Linear overall.
    let mut by_id: BTreeMap<&str, (&Document, BTreeMap<&str, u32>)> = BTreeMap::new();
    for d in docs {
        if let Some(id) = &d.id {
            by_id.entry(id.as_str()).or_insert_with(|| {
                let mut lines = BTreeMap::new();
                for s in &d.sections {
                    lines.entry(s.anchor.as_str()).or_insert(s.heading_line);
                }
                (d, lines)
            });
        }
    }
    for c in cycles.iter().filter(|c| !c.allowed) {
        let first = &c.members[0];
        let Some((doc, anchors)) = by_id.get(first.doc_id()) else {
            continue;
        };
        let line = match first.entry_key() {
            // 006 US6: an entry's line is its key's line.
            Some(k) => doc.entry(k).map_or(1, |e| e.line),
            None => first
                .anchor()
                .and_then(|a| anchors.get(a).copied())
                .unwrap_or(1),
        };
        // `a -> b` is a reference, `a =contains=> a#x` a containment step (FR-018b).
        let mut chain = c
            .example
            .first()
            .map(|s| s.from.to_string())
            .unwrap_or_default();
        for s in &c.example {
            chain.push_str(if s.kind == "contains" {
                " =contains=> "
            } else {
                " -> "
            });
            chain.push_str(s.to.as_str());
        }
        let types: BTreeSet<&str> = c
            .disallowed
            .iter()
            .filter_map(|s| s.ref_type.as_deref())
            .collect();
        let types = types
            .iter()
            .map(|t| format!("`{t}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut f = Issue::new(
            RuleCode::Cycle,
            line,
            chain,
            format!(
                "cycle of hard dependencies through {} addresses ({}); reference types that do not allow cycles: {types}",
                c.members.len(),
                c.members
                    .iter()
                    .map(|m| m.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            format!(
                "remove one of the {types} references in the cycle, or set allow_cycles = true for {types} in plumb.toml if the mutual dependency is intended"
            ),
        )
        .at(&doc.path);
        // Example references first, then the other disallowed ones, each once. Membership via a
        // set keeps this O(m log m) on large components (FR-018b).
        let mut seen: BTreeSet<Location> = BTreeSet::new();
        let mut related: Vec<Location> = Vec::new();
        for l in c.example.iter().chain(&c.disallowed).filter_map(loc) {
            crate::work::lookup(seen.len());
            if seen.insert(l.clone()) {
                related.push(l);
            }
        }
        let in_example = c
            .example
            .iter()
            .filter_map(loc)
            .collect::<BTreeSet<_>>()
            .len();
        let others = related.len() - in_example;
        f.message.push_str(&format!(
            "; related: the {in_example} reference(s) of this example cycle first, then {others} other reference(s) of these types inside the component"
        ));
        f.related = related;
        out.push(Pending::plain(f));
    }
}
