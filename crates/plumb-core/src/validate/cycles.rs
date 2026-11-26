//! Disallowed cycles as findings (FR-018a/b): one `cycle` finding per disallowed component, at
//! its smallest member (a file at line 1, a section at its heading line), with the example
//! cycle as value and the references of the example as related locations.

use std::collections::BTreeSet;

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::graph::CycleComponent;
use crate::model::{DocId, Location};
use crate::parse::Document;
use crate::schema::Schema;

pub fn check(
    docs: &[Document],
    cycles: &[CycleComponent],
    schema: &Schema,
    out: &mut Vec<Pending>,
) {
    for c in cycles.iter().filter(|c| !c.allowed) {
        let first = &c.members[0];
        let Some(doc) = docs
            .iter()
            .find(|d| d.id.as_ref().map(DocId::as_str) == Some(first.doc_id()))
        else {
            continue;
        };
        let line = match first.anchor() {
            None => 1,
            Some(a) => doc
                .sections
                .iter()
                .find(|s| s.anchor.as_str() == a)
                .map_or(1, |s| s.heading_line),
        };
        let mut chain: Vec<String> = c.example.iter().map(|s| s.from.to_string()).collect();
        if let Some(last) = c.example.last() {
            chain.push(last.to.to_string());
        }
        let types: BTreeSet<&str> = c
            .example
            .iter()
            .filter_map(|s| s.ref_type.as_deref())
            .filter(|t| schema.ref_types.get(*t).is_some_and(|rt| !rt.allow_cycles))
            .collect();
        let mut f = Issue::new(
            RuleCode::Cycle,
            line,
            chain.join(" -> "),
            format!(
                "cycle of hard dependencies through {} addresses: {}",
                c.members.len(),
                c.members.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(", ")
            ),
            format!(
                "remove one of the references in the cycle, or set allow_cycles = true for {} in plumb.toml if the mutual dependency is intended",
                types.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ")
            ),
        )
        .at(&doc.path);
        f.related = c
            .example
            .iter()
            .filter_map(|s| {
                Some(Location {
                    path: s.path.clone()?,
                    line: s.line?,
                })
            })
            .collect();
        out.push(Pending::plain(f));
    }
}
