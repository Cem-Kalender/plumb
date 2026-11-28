//! `plumb view`: the data of the knowledge-graph view (004 research R1, R7; data-model.md).
//!
//! The view is computed from the graph export ([`crate::export::export`]): documents are its
//! file nodes, links its edges mapped to the documents that hold their ends. This module is
//! IO-free; the CLI assembles the page around the data.

pub mod layout;

use std::collections::{BTreeMap, BTreeSet};

use crate::export::Export;

pub use layout::{Circle, Layout, LayoutDoc, LayoutInput, LayoutLink, layout};

/// The group name of documents at the corpus root under folder grouping (FR-010).
pub const TOP_LEVEL: &str = "(top level)";

/// The folder of a corpus-relative path: everything before the last `/`, or
/// [`TOP_LEVEL`] for a file at the root (research R7).
pub fn dir_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(i) => &path[..i],
        None => TOP_LEVEL,
    }
}

/// The weights of the links between different groups (data-model.md `ViewData.group_links`):
/// `[a, b, weight]` with `a < b`, sorted, one entry per unordered pair of groups that has at
/// least one link between them.
pub fn group_links(docs: &[LayoutDoc], links: &[LayoutLink]) -> Vec<[u32; 3]> {
    let mut weights: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for l in links {
        let (a, b) = (docs[l.s as usize].group, docs[l.t as usize].group);
        if a == b {
            continue;
        }
        *weights.entry((a.min(b), a.max(b))).or_default() += 1;
    }
    weights.into_iter().map(|((a, b), w)| [a, b, w]).collect()
}

/// The layout input of the default grouping (one group per folder), taken from the export: the
/// file nodes sorted by path, grouped by [`dir_of`] with groups sorted by name in byte order;
/// one link per (source document, target document, reference type), section ends mapped to
/// their document, references inside one document dropped; incoming count = distinct other
/// documents linking to a document (FR-008). The full view build (`view::build`, task T025)
/// produces the same input for folder grouping.
pub fn folder_layout_input(export: &Export) -> LayoutInput {
    // Documents: file nodes in path order.
    let mut files: Vec<(&str, &str)> = export
        .result
        .nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| (n.path.as_str(), n.address.as_str()))
        .collect();
    files.sort();
    let index: BTreeMap<&str, u32> = files
        .iter()
        .enumerate()
        .map(|(i, (_, id))| (*id, i as u32))
        .collect();
    let names: BTreeSet<&str> = files.iter().map(|(p, _)| dir_of(p)).collect();
    let group_of: BTreeMap<&str, u32> = names
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, i as u32))
        .collect();

    let mut hard: BTreeMap<(u32, u32, &str), bool> = BTreeMap::new();
    for e in &export.result.edges {
        let (Some(&s), Some(&t)) = (index.get(e.from.doc_id()), index.get(e.to.doc_id())) else {
            continue;
        };
        if s == t {
            continue;
        }
        hard.entry((s, t, e.ref_type.as_str()))
            .or_insert(e.class == "hard");
    }
    let links: Vec<LayoutLink> = hard
        .into_iter()
        .map(|((s, t, _), hard)| LayoutLink { s, t, hard })
        .collect();
    let mut sources: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); files.len()];
    for l in &links {
        sources[l.t as usize].insert(l.s);
    }
    let docs: Vec<LayoutDoc> = files
        .iter()
        .zip(&sources)
        .map(|((p, _), s)| LayoutDoc {
            group: group_of[dir_of(p)],
            incoming: s.len() as u32,
        })
        .collect();
    let group_links = group_links(&docs, &links);
    LayoutInput {
        groups: names.len(),
        docs,
        links,
        group_links,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_of_root_and_nested() {
        assert_eq!(dir_of("a.md"), TOP_LEVEL);
        assert_eq!(dir_of("rules/a.md"), "rules");
        assert_eq!(dir_of("a/b/c.md"), "a/b");
    }

    #[test]
    fn group_links_count_unordered_pairs() {
        let docs = [
            LayoutDoc {
                group: 0,
                incoming: 0,
            },
            LayoutDoc {
                group: 1,
                incoming: 0,
            },
            LayoutDoc {
                group: 1,
                incoming: 0,
            },
        ];
        let l = |s, t| LayoutLink { s, t, hard: true };
        assert_eq!(
            group_links(&docs, &[l(0, 1), l(2, 0), l(1, 2)]),
            vec![[0, 1, 2]]
        );
    }
}
