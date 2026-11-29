//! 006 research R9: compiled scopes of name sources and numberings, and per-document
//! membership. A scope list is compiled once into a `GlobSet` (001's `[corpus]` glob syntax:
//! `*` does not cross `/`) plus a set of document types; the membership of every document in
//! every scope is computed once as a bitset, so a scope test per occurrence is a bit test.

use std::collections::BTreeSet;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::schema::Scope;

/// A compiled [`Scope`].
#[derive(Clone, Debug)]
pub struct CompiledScope {
    /// `None`: the whole corpus.
    globs: Option<GlobSet>,
    doc_types: BTreeSet<String>,
}

impl CompiledScope {
    /// Compile `scope`; an invalid glob is reported with its pattern.
    pub fn compile(scope: &Scope) -> Result<CompiledScope, String> {
        match scope {
            Scope::All => Ok(CompiledScope {
                globs: None,
                doc_types: BTreeSet::new(),
            }),
            Scope::Listed { globs, doc_types } => {
                let mut b = GlobSetBuilder::new();
                for g in globs {
                    let glob = GlobBuilder::new(g)
                        .literal_separator(true)
                        .build()
                        .map_err(|e| format!("invalid glob `{g}`: {e}"))?;
                    b.add(glob);
                }
                Ok(CompiledScope {
                    globs: Some(b.build().map_err(|e| e.to_string())?),
                    doc_types: doc_types.clone(),
                })
            }
        }
    }

    /// Whether the file at corpus path `path` with document type `doc_type` is in scope.
    pub fn contains(&self, path: &str, doc_type: Option<&str>) -> bool {
        match &self.globs {
            None => true,
            Some(g) => doc_type.is_some_and(|t| self.doc_types.contains(t)) || g.is_match(path),
        }
    }
}

/// research R9: for each document, a bitset over a list of scopes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeMembership {
    words: usize,
    bits: Vec<u64>,
}

impl ScopeMembership {
    /// The membership of `docs` (corpus path, document type) in each of `scopes`, in order.
    pub fn new<'a>(
        scopes: &[CompiledScope],
        docs: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    ) -> ScopeMembership {
        let words = scopes.len().div_ceil(64);
        let mut bits = Vec::new();
        for (path, doc_type) in docs {
            let start = bits.len();
            bits.resize(start + words, 0);
            for (k, s) in scopes.iter().enumerate() {
                if s.contains(path, doc_type) {
                    bits[start + k / 64] |= 1 << (k % 64);
                }
            }
        }
        ScopeMembership { words, bits }
    }

    /// Whether document `doc` (its position in the input) is in scope `scope`.
    pub fn contains(&self, doc: usize, scope: usize) -> bool {
        self.bits
            .get(doc * self.words + scope / 64)
            .is_some_and(|w| w & (1 << (scope % 64)) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(globs: &[&str], types: &[&str]) -> Scope {
        Scope::Listed {
            globs: globs.iter().map(|s| s.to_string()).collect(),
            doc_types: types.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn globs_and_types() {
        let s =
            CompiledScope::compile(&listed(&["policies/**", "CLAUDE.md"], &["procedure"])).unwrap();
        assert!(s.contains("policies/a.md", Some("policy")));
        assert!(s.contains("policies/x/b.md", None));
        assert!(s.contains("CLAUDE.md", Some("instructions")));
        assert!(!s.contains("rules/CLAUDE.md", Some("instructions")));
        assert!(s.contains("procedures/p.md", Some("procedure")));
        assert!(!s.contains("procedures/p.md", Some("rule")));
        // `*` does not cross `/`, as in `[corpus]`.
        let s = CompiledScope::compile(&listed(&["docs/*.md"], &[])).unwrap();
        assert!(s.contains("docs/a.md", None));
        assert!(!s.contains("docs/x/a.md", None));
        let all = CompiledScope::compile(&Scope::All).unwrap();
        assert!(all.contains("anything.md", None));
        assert!(CompiledScope::compile(&listed(&["a/[.md"], &[])).is_err());
    }

    #[test]
    fn membership_bitset() {
        // More than 64 scopes: scope k contains the document with index k % 3.
        let docs = ["d0.md", "d1.md", "d2.md"];
        let scopes: Vec<CompiledScope> = (0..70)
            .map(|k| CompiledScope::compile(&listed(&[docs[k % 3]], &[])).unwrap())
            .collect();
        let m = ScopeMembership::new(&scopes, docs.iter().map(|d| (*d, None)));
        for (d, _) in docs.iter().enumerate() {
            for k in 0..70 {
                assert_eq!(m.contains(d, k), k % 3 == d, "{d} {k}");
            }
        }
        assert!(!m.contains(3, 0));
    }
}
