//! The local rule for suggestions (research R14; contracts/findings.md). A suggestion must
//! (a) make the reported finding go away when applied, and (b) not cause a new finding at the
//! same spot: the same reference (including its `constraint.forbid`, `ref.self`, ambiguity,
//! unknown target or anchor), the same frontmatter key or field (including a duplicate key and
//! the field's value kind, enum or date), the same anchor or ID (including duplicates); and
//! (c) an `id.format` or anchor change on an address that other documents reference is
//! suggested as `plumb rename-id <old> <new>` instead of a hand edit, or not at all if rename-id
//! cannot apply; (d) a rename-id command makes no reference it rewrites `ref.superseded`.
//!
//! Each hint names its [`Slot`] — what the suggested text would be written as — and
//! [`Checker::finalize`] applies the rules that text would face there, returning what to
//! suggest (the text itself, a rename-id command, or nothing). Hint resolution
//! (`validate::validate`) calls it only for candidates already within the hint distance, in
//! distance order, so no rule can suggest an error and the check stays cheap.

use std::collections::{BTreeMap, BTreeSet};

use super::fields::{id_problem, kind_problem};
use crate::graph::{Graph, is_self_reference};
use crate::model::{Address, AnchorId};
use crate::parse::Document;
use crate::parse::frontmatter::{YamlEntry, YamlNode};
use crate::schema::{ConstraintKind, Schema, Selector};

/// What a suggestion would be written as.
#[derive(Clone, Debug, Default)]
pub enum Slot {
    /// A value from a closed vocabulary in plumb.toml (enum values): valid by construction.
    #[default]
    Vocabulary,
    /// A reference type. In a frontmatter `refs` map of `docs[doc]` it must not already be a
    /// key there (`frontmatter.duplicate-key`); in a marker any declared type is fine.
    RefType { doc: usize, in_refs_map: bool },
    /// A reference target of type `ref_type`, declared in `docs[doc]` from `source` (both
    /// `None` for a reference without a source). It must parse, resolve, be unambiguous, not be
    /// the source or one of its containers, and not be forbidden by a `forbid` constraint.
    Target {
        doc: Option<usize>,
        source: Option<Address>,
        ref_type: String,
    },
    /// `plumb rename-id <old> <new>` for a deleted target: `<new>` is checked as a
    /// [`Slot::Target`] of this reference.
    Rename {
        doc: Option<usize>,
        source: Option<Address>,
        ref_type: String,
    },
    /// A new anchor in place of `old` in `docs[doc]`: valid, short enough, not declared in that
    /// file yet; renamed with rename-id if `<id>#<old>` is referenced.
    Anchor { doc: usize, old: String },
    /// A new ID for `docs[doc]`: valid for its type and declared by no file; renamed with
    /// rename-id if the current ID is referenced.
    Id { doc: usize },
    /// A frontmatter key in place of the key `old` of `docs[doc]`: not present yet, and the
    /// value already written must be valid for that field.
    Field { doc: usize, old: String },
    /// The type of `docs[doc]`: declared, and its ID prefix matches the document's ID (otherwise
    /// the fix would trade `type.unknown` for `id.format` at the same document).
    DocType { doc: usize },
}

pub struct Checker<'a> {
    docs: &'a [Document],
    schema: &'a Schema,
    graph: &'a Graph,
    /// Every valid ID, its anchors, and the type of its first document.
    anchors: BTreeMap<&'a str, BTreeSet<&'a str>>,
    types: BTreeMap<&'a str, &'a str>,
    /// Every target some reference names (when it parses), and their IDs.
    referenced: BTreeSet<Address>,
    referenced_ids: BTreeSet<String>,
    /// 012 FR-052: a target that would be `ref.superseded` is never suggested.
    superseded: &'a crate::superseded::Superseded,
}

impl<'a> Checker<'a> {
    pub fn new(
        docs: &'a [Document],
        schema: &'a Schema,
        graph: &'a Graph,
        superseded: &'a crate::superseded::Superseded,
    ) -> Checker<'a> {
        let mut anchors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut types: BTreeMap<&str, &str> = BTreeMap::new();
        let mut referenced = BTreeSet::new();
        for d in docs {
            if let Some(id) = &d.id {
                let set = anchors.entry(id.as_str()).or_default();
                set.extend(d.sections.iter().map(|s| s.anchor.as_str()));
                if let Some(t) = d.doc_type.as_deref() {
                    types.entry(id.as_str()).or_insert(t);
                }
            }
            let targets = d
                .references()
                .map(|r| r.target.as_str())
                .chain(d.unsourced_refs.iter().map(|r| r.target.as_str()));
            referenced.extend(targets.filter_map(Address::parse));
        }
        let referenced_ids = referenced.iter().map(|a| a.doc_id().to_string()).collect();
        Checker {
            docs,
            schema,
            graph,
            anchors,
            types,
            referenced,
            referenced_ids,
            superseded,
        }
    }

    /// The anchors declared under each valid ID (hint candidates for unknown anchors).
    pub fn anchors_of(&self, id: &str) -> impl Iterator<Item = &str> {
        self.anchors.get(id).into_iter().flatten().copied()
    }

    /// Every valid ID (hint candidates for unknown targets).
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.anchors.keys().copied()
    }

    /// What to suggest for `text` written in `slot`: `text` itself, a rename-id command, or
    /// `None` if it would itself be a finding at that spot.
    pub fn finalize(&self, slot: &Slot, text: &str) -> Option<String> {
        crate::work::step(1);
        let keep = |ok: bool| ok.then(|| text.to_string());
        match slot {
            Slot::Vocabulary => keep(true),
            Slot::RefType { doc, in_refs_map } => keep(
                self.schema.ref_types.contains_key(text)
                    && !(*in_refs_map && self.refs_map_has_key(*doc, text)),
            ),
            Slot::Target {
                doc,
                source,
                ref_type,
            } => keep(self.target_ok(*doc, source.as_ref(), ref_type, text)),
            Slot::Rename {
                doc,
                source,
                ref_type,
            } => keep(
                text.strip_prefix("plumb rename-id ")
                    .and_then(|args| args.split_once(' '))
                    .is_some_and(|(old, new)| {
                        self.target_ok(*doc, source.as_ref(), ref_type, new)
                            && self.rename_supersedes_nothing(old, new)
                    }),
            ),
            Slot::Anchor { doc, old } => {
                let d = &self.docs[*doc];
                let valid = AnchorId::new(text).is_some()
                    && text.len() <= self.schema.anchor.max_len
                    && !d.ancestors.contains_key(text);
                if !valid {
                    return None;
                }
                let old_addr =
                    d.id.as_ref()
                        .and_then(|id| Address::parse(&format!("{id}#{old}")));
                match old_addr {
                    Some(a) if self.referenced.contains(&a) => (!self.graph.is_ambiguous(&a))
                        .then(|| format!("plumb rename-id {a} {}#{text}", a.doc_id())),
                    _ => keep(true),
                }
            }
            Slot::Id { doc } => {
                let d = &self.docs[*doc];
                let dt = d
                    .doc_type
                    .as_deref()
                    .and_then(|t| self.schema.doc_types.get(t));
                let valid = dt.is_some_and(|dt| id_problem(text, dt, self.schema).is_none())
                    && !self.anchors.contains_key(text);
                if !valid {
                    return None;
                }
                match &d.id {
                    Some(old) if self.referenced_ids.contains(old.as_str()) => {
                        (!self.graph.ambiguous_ids().contains(old))
                            .then(|| format!("plumb rename-id {old} {text}"))
                    }
                    _ => keep(true),
                }
            }
            Slot::Field { doc, old } => {
                let d = &self.docs[*doc];
                let dt = d
                    .doc_type
                    .as_deref()
                    .and_then(|t| self.schema.doc_types.get(t));
                let (Some(fd), Some(entries)) = (
                    dt.and_then(|dt| dt.fields.get(text)),
                    frontmatter_entries(d),
                ) else {
                    return None;
                };
                if entries.iter().any(|e| e.key == text) {
                    return None; // frontmatter.duplicate-key
                }
                let value_ok =
                    entries
                        .iter()
                        .find(|e| e.key == *old)
                        .is_some_and(|e| match &e.value {
                            YamlNode::Null { .. } => !fd.required, // else field.missing
                            v => kind_problem(v, &fd.kind).is_none(),
                        });
                keep(value_ok)
            }
            Slot::DocType { doc } => keep(self.schema.doc_types.get(text).is_some_and(|dt| {
                self.docs[*doc]
                    .raw_id
                    .as_str()
                    .is_none_or(|id| id.starts_with(&format!("{}-", dt.id_prefix)))
            })),
        }
    }

    fn refs_map_has_key(&self, doc: usize, key: &str) -> bool {
        frontmatter_entries(&self.docs[doc])
            .and_then(|es| es.iter().find(|e| e.key == "refs"))
            .is_some_and(|refs| match &refs.value {
                YamlNode::Map { entries, .. } => entries.iter().any(|e| e.key == key),
                _ => false,
            })
    }

    fn target_ok(
        &self,
        doc: Option<usize>,
        source: Option<&Address>,
        ref_type: &str,
        text: &str,
    ) -> bool {
        let Some(target) = Address::parse(text) else {
            return false;
        };
        let resolves = if target.is_entry() {
            self.graph.node(&target).is_some()
        } else {
            self.anchors
                .get(target.doc_id())
                .is_some_and(|set| target.anchor().is_none_or(|a| set.contains(a)))
        };
        if !resolves || self.graph.is_ambiguous(&target) {
            return false;
        }
        // 012 FR-052: never a target the reference would be `ref.superseded` for.
        if !self.superseded.is_empty()
            && let Some(t) = self.graph.node(&target)
            && !self
                .superseded
                .violation(
                    self.graph,
                    self.schema,
                    ref_type,
                    source.and_then(|a| self.graph.node(a)),
                    t,
                )
                .is_empty()
        {
            return false;
        }
        let (Some(d), Some(src)) = (doc, source) else {
            return true; // no source: neither self references nor constraints apply
        };
        let d = &self.docs[d];
        !is_self_reference(d, src, &target) && !self.forbidden(d, ref_type, &target)
    }

    /// 012 FR-052 for `plumb rename-id <old> <new>`: the command rewrites every reference to
    /// `old` (for a document ID, also to its sections and entries), so none of them may become
    /// `ref.superseded` (review 012-us6-2 L1). Free when nothing is superseded.
    fn rename_supersedes_nothing(&self, old: &str, new: &str) -> bool {
        if self.superseded.is_empty() {
            return true;
        }
        let (Some(old), Some(new)) = (Address::parse(old), Address::parse(new)) else {
            return false;
        };
        let renamed = |a: &Address| -> Option<Address> {
            if !old.is_file() {
                return (*a == old).then(|| new.clone());
            }
            if a.doc_id() != old.doc_id() {
                return None;
            }
            match (a.anchor(), a.entry_key()) {
                (Some(x), _) => Address::parse(&format!("{new}#{x}")),
                (None, Some(k)) => Address::parse(&format!("{new}@{k}")),
                (None, None) => Some(new.clone()),
            }
        };
        let refs = self.docs.iter().flat_map(|d| {
            d.references()
                .map(|r| (Some(&r.source), &r.ref_type, &r.target))
                .chain(
                    d.unsourced_refs
                        .iter()
                        .map(|r| (None, &r.ref_type, &r.target)),
                )
        });
        for (source, ref_type, target) in refs {
            crate::work::step(1);
            let Some(to) = Address::parse(target)
                .and_then(|a| renamed(&a))
                .and_then(|a| self.graph.node(&a))
            else {
                continue;
            };
            let from = source.and_then(|a| self.graph.node(a));
            if !self
                .superseded
                .violation(self.graph, self.schema, ref_type, from, to)
                .is_empty()
            {
                return false;
            }
        }
        true
    }

    /// True if a `forbid` constraint matches a `ref_type` reference from `d` to `target`.
    fn forbidden(&self, d: &Document, ref_type: &str, target: &Address) -> bool {
        let (Some(from), Some(to)) = (d.doc_type.as_deref(), self.types.get(target.doc_id()))
        else {
            return false;
        };
        let class = self.schema.ref_types.get(ref_type).map(|rt| rt.class);
        self.schema.constraints.iter().any(|c| {
            matches!(c.kind, ConstraintKind::Forbid)
                && c.from == from
                && c.to == *to
                && match &c.selector {
                    Selector::RefType(name) => name == ref_type,
                    Selector::Class(k) => class == Some(*k),
                }
        })
    }
}

fn frontmatter_entries(d: &Document) -> Option<&[YamlEntry]> {
    match &d.frontmatter {
        Some(YamlNode::Map { entries, .. }) => Some(entries),
        _ => None,
    }
}
