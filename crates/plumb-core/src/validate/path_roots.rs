//! 007 FR-022 (research R7; contracts/schema-toml.md "Validation finding `path-root.unknown`"):
//! a `[mentions] path_roots` directory that contains no corpus file. The schema stays valid
//! without a corpus, so this is a finding, not a schema error.

use std::collections::BTreeSet;

use super::Pending;
use super::finding::{Issue, RuleCode};
use crate::Corpus;
use crate::model::RelPath;

pub fn check(corpus: &Corpus, out: &mut Vec<Pending>) {
    let roots = &corpus.schema.mentions.path_roots;
    if roots.is_empty() {
        return;
    }
    // Every directory that contains a corpus file (at any depth).
    let mut dirs: BTreeSet<&str> = BTreeSet::new();
    for path in corpus.files().keys() {
        let p = path.as_str();
        for (i, b) in p.bytes().enumerate() {
            if b == b'/' {
                dirs.insert(&p[..i]);
            }
        }
    }
    let toml = RelPath::new("plumb.toml").expect("valid path");
    // `path_roots` is sorted by `dir` (schema), so findings come in `dir` order.
    for root in roots {
        if dirs.contains(root.dir.as_str()) {
            continue;
        }
        let f = Issue::new(
            RuleCode::PathRootUnknown,
            1,
            root.dir.as_str(),
            format!("path root `{}` contains no corpus file", root.dir),
            "set `dir` to a directory of the corpus that holds the sub-project's files, or remove the path root",
        )
        .at(&toml);
        out.push(Pending::new(
            f,
            Pending::closest(&root.dir, dirs.iter().map(|d| d.to_string())),
        ));
    }
}
