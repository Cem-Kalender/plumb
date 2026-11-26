//! Disallowed cycles as findings (FR-018a/b): one `cycle` finding per disallowed component, at
//! its smallest member (a file at line 1, a section at its heading line), with the example
//! cycle as value. The message and fix name the reference types that make the component an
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
        let line = first
            .anchor()
            .and_then(|a| anchors.get(a).copied())
            .unwrap_or(1);
        let mut chain: Vec<String> = c.example.iter().map(|s| s.from.to_string()).collect();
        if let Some(last) = c.example.last() {
            chain.push(last.to.to_string());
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
            chain.join(" -> "),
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
        let mut related: Vec<Location> = c.example.iter().filter_map(loc).collect();
        for l in c.disallowed.iter().filter_map(loc) {
            if !related.contains(&l) {
                related.push(l);
            }
        }
        f.related = related;
        out.push(Pending::plain(f));
    }
}
