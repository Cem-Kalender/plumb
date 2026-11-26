//! One check for every suggestion (research R14; review round 3, item A): a candidate is kept
//! only if writing it in place of the finding's value would not itself be a finding. Each hint
//! names its [`Slot`] — what the suggested text stands for — and [`Checker::accepts`] applies the
//! rules that text would face there. Hint resolution (`validate::validate`) filters every
//! candidate through it before choosing the closest one, so no rule can suggest an error.

use std::collections::{BTreeMap, BTreeSet};

use super::fields::id_problem;
use crate::graph::{Graph, is_self_reference};
use crate::model::{Address, AnchorId};
use crate::parse::Document;
use crate::parse::frontmatter::YamlNode;
use crate::schema::Schema;

/// What a suggestion would be written as.
#[derive(Clone, Debug, Default)]
pub enum Slot {
    /// A name from a closed vocabulary in plumb.toml (reference types, enum values): valid by
    /// construction.
    #[default]
    Vocabulary,
    /// A reference target, declared in `docs[doc]` from `source` (both `None` for a reference
    /// without a source). It must parse, resolve, be unambiguous and not be the source or one of
    /// its containers.
    Target {
        doc: Option<usize>,
        source: Option<Address>,
    },
    /// `plumb rename-id <old> <new>`: `<new>` is checked as a [`Slot::Target`] of this reference.
    Rename {
        doc: Option<usize>,
        source: Option<Address>,
    },
    /// A new anchor in `docs[doc]`: valid, short enough, not declared in that file yet.
    Anchor { doc: usize },
    /// A new ID for `docs[doc]`: valid for its type and declared by no file.
    Id { doc: usize },
    /// A new frontmatter key in `docs[doc]`: not present in its frontmatter yet.
    Field { doc: usize },
    /// The type of `docs[doc]`: declared, and its ID prefix matches the document's ID (otherwise
    /// the fix would trade `type.unknown` for `id.format`).
    DocType { doc: usize },
}

pub struct Checker<'a> {
    docs: &'a [Document],
    schema: &'a Schema,
    graph: &'a Graph,
    /// Every valid ID and the anchors declared under it.
    anchors: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

impl<'a> Checker<'a> {
    pub fn new(docs: &'a [Document], schema: &'a Schema, graph: &'a Graph) -> Checker<'a> {
        let mut anchors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for d in docs {
            if let Some(id) = &d.id {
                let set = anchors.entry(id.as_str()).or_default();
                set.extend(d.sections.iter().map(|s| s.anchor.as_str()));
            }
        }
        Checker {
            docs,
            schema,
            graph,
            anchors,
        }
    }

    /// True if `text`, written in `slot`, would not itself be a finding.
    pub fn accepts(&self, slot: &Slot, text: &str) -> bool {
        match slot {
            Slot::Vocabulary => true,
            Slot::Target { doc, source } => self.target_ok(*doc, source.as_ref(), text),
            Slot::Rename { doc, source } => text
                .strip_prefix("plumb rename-id ")
                .and_then(|args| args.split(' ').nth(1))
                .is_some_and(|new| self.target_ok(*doc, source.as_ref(), new)),
            Slot::Anchor { doc } => {
                AnchorId::new(text).is_some()
                    && text.len() <= self.schema.anchor.max_len
                    && !self.docs[*doc].ancestors.contains_key(text)
            }
            Slot::Id { doc } => {
                let d = &self.docs[*doc];
                let dt = d
                    .doc_type
                    .as_deref()
                    .and_then(|t| self.schema.doc_types.get(t));
                dt.is_some_and(|dt| id_problem(text, dt, self.schema).is_none())
                    && !self.anchors.contains_key(text)
            }
            Slot::Field { doc } => match &self.docs[*doc].frontmatter {
                Some(YamlNode::Map { entries, .. }) => !entries.iter().any(|e| e.key == text),
                _ => true,
            },
            Slot::DocType { doc } => self.schema.doc_types.get(text).is_some_and(|dt| {
                self.docs[*doc]
                    .raw_id
                    .as_str()
                    .is_none_or(|id| id.starts_with(&format!("{}-", dt.id_prefix)))
            }),
        }
    }

    fn target_ok(&self, doc: Option<usize>, source: Option<&Address>, text: &str) -> bool {
        let Some(target) = Address::parse(text) else {
            return false;
        };
        let resolves = self
            .anchors
            .get(target.doc_id())
            .is_some_and(|set| target.anchor().is_none_or(|a| set.contains(a)));
        let is_self = match (doc, source) {
            (Some(d), Some(src)) => is_self_reference(&self.docs[d], src, &target),
            _ => false,
        };
        resolves && !is_self && !self.graph.is_ambiguous(&target)
    }
}
