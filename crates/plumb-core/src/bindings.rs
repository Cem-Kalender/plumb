//! 008 US3 key bindings (spec FR-020–FR-024; data-model.md "US3"; research R4): the region each
//! `binds` entry of a numbering names, and the numberings read at a key token.
//!
//! **Rule.** At a key token, if a numbering whose pattern matches it binds a region containing
//! the token, only the numberings with the innermost such regions are read there; otherwise
//! 0.1.4's resolution is unchanged. Regions compile once per index as a document set plus, for
//! a section, its source range; "inner" is a strict-subset test on the corpus.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::Parsed;
use crate::numbering::CompiledNumbering;
use crate::schema::BindEntry;

/// 008 data-model.md `Region`: the part of the corpus a `binds` entry names: documents (indices
/// into `Parsed.documents`) and, for a section, its source range in its one document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub docs: BTreeSet<usize>,
    pub range: Option<Range<usize>>,
}

impl Region {
    /// Whether the region contains source offset `at` of document `doc`.
    pub fn contains(&self, doc: usize, at: usize) -> bool {
        self.docs.contains(&doc) && self.range.as_ref().is_none_or(|r| r.contains(&at))
    }

    /// Whether every position of `self` is a position of `other`.
    fn subset_of(&self, other: &Region) -> bool {
        self.docs.iter().all(|d| other.docs.contains(d))
            && match (&self.range, &other.range) {
                (_, None) => true,
                (None, Some(_)) => false,
                (Some(a), Some(b)) => b.start <= a.start && a.end <= b.end,
            }
    }

    /// FR-021: `self` is inner to `other` (a strict subset on the corpus).
    pub fn strictly_inside(&self, other: &Region) -> bool {
        self.subset_of(other) && !other.subset_of(self)
    }
}

/// Why a `binds` entry names no part of the corpus (`numbering.unknown-bind`, FR-024).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unbound {
    /// `doc:<id>`: no document declares the ID.
    NoDocument { id: String },
    /// `doc:<id>`: more than one document declares the ID.
    NotUnique { id: String },
    /// `doc:<id>#<anchor>`: the document declares the anchor not exactly once.
    NoAnchor { id: String, anchor: String },
    /// A glob or type that matches no corpus file.
    NoFile,
}

/// FR-021: the region of `entry` in `parsed`, or why it is empty.
pub fn region(entry: &BindEntry, parsed: &Parsed) -> Result<Region, Unbound> {
    let docs = &parsed.documents;
    let whole = |set: BTreeSet<usize>| {
        if set.is_empty() {
            Err(Unbound::NoFile)
        } else {
            Ok(Region {
                docs: set,
                range: None,
            })
        }
    };
    let by_id = |id: &str| -> Result<usize, Unbound> {
        let mut found = docs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.id.as_ref().is_some_and(|i| i.as_str() == id))
            .map(|(i, _)| i);
        match (found.next(), found.next()) {
            (None, _) => Err(Unbound::NoDocument { id: id.to_string() }),
            (Some(i), None) => Ok(i),
            (Some(_), Some(_)) => Err(Unbound::NotUnique { id: id.to_string() }),
        }
    };
    match entry {
        BindEntry::Glob(g) => {
            let m = globset::GlobBuilder::new(g)
                .literal_separator(true)
                .build()
                .expect("validated glob")
                .compile_matcher();
            whole(
                docs.iter()
                    .enumerate()
                    .filter(|(_, d)| m.is_match(d.path.as_str()))
                    .map(|(i, _)| i)
                    .collect(),
            )
        }
        BindEntry::Type(t) => whole(
            docs.iter()
                .enumerate()
                .filter(|(_, d)| d.doc_type.as_deref() == Some(t.as_str()))
                .map(|(i, _)| i)
                .collect(),
        ),
        BindEntry::Doc(id) => Ok(Region {
            docs: BTreeSet::from([by_id(id)?]),
            range: None,
        }),
        BindEntry::Section(a) => {
            let id = a.doc_id();
            let anchor = a.anchor().unwrap_or_default();
            let di = by_id(id)?;
            let mut found = docs[di]
                .sections
                .iter()
                .filter(|s| s.anchor.as_str() == anchor);
            match (found.next(), found.next()) {
                (Some(s), None) => Ok(Region {
                    docs: BTreeSet::from([di]),
                    range: Some(s.range.clone()),
                }),
                _ => Err(Unbound::NoAnchor {
                    id: id.to_string(),
                    anchor: anchor.to_string(),
                }),
            }
        }
    }
}

/// 008 data-model.md `Bindings`: per numbering (in `numbering::compile` order) its non-empty
/// regions and the documents they touch.
#[derive(Clone, Debug, Default)]
pub struct Bindings {
    regions: Vec<Vec<Region>>,
    docs: Vec<BTreeSet<usize>>,
    any: bool,
}

impl Bindings {
    pub fn new(numberings: &[CompiledNumbering<'_>], parsed: &Parsed) -> Bindings {
        let mut out = Bindings::default();
        for n in numberings {
            let regions: Vec<Region> = n
                .numbering
                .binds
                .iter()
                .filter_map(|e| region(e, parsed).ok())
                .collect();
            let docs = regions
                .iter()
                .flat_map(|r| r.docs.iter().copied())
                .collect();
            out.any |= !regions.is_empty();
            out.regions.push(regions);
            out.docs.push(docs);
        }
        out
    }

    /// No numbering binds a non-empty region: 0.1.4's resolution everywhere.
    pub fn is_empty(&self) -> bool {
        !self.any
    }

    /// FR-022: whether numbering `k` binds a region touching document `doc` (it is then read
    /// there, also outside its `scope`).
    pub fn binds_doc(&self, k: usize, doc: usize) -> bool {
        self.any && self.docs.get(k).is_some_and(|d| d.contains(&doc))
    }

    /// FR-022: the numberings read at source offset `at` of document `doc` among `matching`
    /// (the numberings whose pattern matches there): `None` when none of them binds a region
    /// containing it (0.1.4's resolution); else, sorted, those owning a containing region with
    /// no inner containing region of another of them (ties keep all).
    pub fn read_at(&self, doc: usize, at: usize, matching: &[usize]) -> Option<Vec<usize>> {
        if !self.any {
            return None;
        }
        let containing: Vec<(usize, &Region)> = matching
            .iter()
            .flat_map(|&k| {
                self.regions[k]
                    .iter()
                    .filter(move |r| r.contains(doc, at))
                    .map(move |r| (k, r))
            })
            .collect();
        if containing.is_empty() {
            return None;
        }
        let mut read: Vec<usize> = containing
            .iter()
            .filter(|(k, r)| {
                !containing
                    .iter()
                    .any(|(k2, r2)| k2 != k && r2.strictly_inside(r))
            })
            .map(|(k, _)| *k)
            .collect();
        read.sort_unstable();
        read.dedup();
        Some(read)
    }
}
