//! 012 US1 `plumb anchor`'s mention report (spec FR-004, FR-009; research R2; data-model.md
//! `MentionChanges`).
//!
//! The rule: the report is the difference between the mention state before and after the write,
//! over every list of `plumb mentions --all` except the corpus-wide aggregates `common_terms` and
//! `common_names`, computed exactly over the affected documents A (research R2 step 1):
//!
//! - the anchored file;
//! - every document holding an occurrence whose target, or an ambiguous path whose candidate, or
//!   an ambiguous key whose definition, is a node of the anchored document, before (the nodes
//!   before the write) or after (the new section included): `MentionIndex::inbound_documents`;
//! - with heading titles as names, every document whose text may contain the anchored heading's
//!   title (an occurrence of an item carrying that name may become ambiguous, or the title's);
//! - every document declaring a reference or a mention marker whose target is the new address;
//! - every document when a numbering's `sections` or `binds` names the new address (its
//!   definitions, bound regions and every undefined citation's `hint` can change).
//!
//! A document outside A has the same text, resolves against nothing the write changed, and the
//! records applying to its occurrences are the same, so its part of the state is unchanged. The
//! per-document lists are unions of per-document parts; `ambiguous_keys` (one element per key and
//! definitions, whatever the citing documents) is checked outside A when an element appears in
//! A on one side only; `ambiguous_names` comes from the indexes whole; `unused_notlinks` from the
//! records whose `from` names a document of A (a record applies only in that document).
//!
//! Elements are matched by list and place, in after-write coordinates (a line of the anchored
//! file at or below the marker line is one more before the write): (path, line, column) for
//! occurrences, (path, line, target) and the order on the line for unused markers, (path, key)
//! for local keys (US3), the whole element for ambiguous keys and names and records. A pair at one place that differs in any
//! member is `changed`, a move when its only differing members are `source` and the commands
//! built from it.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::mentions::{
    AmbiguousKey, AmbiguousName, AmbiguousPath, DocPart, LocalKey, Mention, MentionIndex,
    MentionStatus, Scan, UndefinedCitation, UnresolvedPath, UnusedMarker,
};
use crate::model::{Address, RelPath};
use crate::notlinks::UnusedNotlink;
use crate::schema::BindEntry;
use crate::{Corpus, Parsed};

/// The list of `plumb mentions --all` an element belongs to (spec FR-004), in name order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum MentionList {
    AmbiguousKeys,
    AmbiguousNames,
    AmbiguousPaths,
    Entries,
    LocalKeys,
    Undefined,
    UnresolvedPaths,
    UnusedMarkers,
    UnusedNotlinks,
}

impl MentionList {
    pub fn as_str(self) -> &'static str {
        match self {
            MentionList::AmbiguousKeys => "ambiguous_keys",
            MentionList::AmbiguousNames => "ambiguous_names",
            MentionList::AmbiguousPaths => "ambiguous_paths",
            MentionList::Entries => "entries",
            MentionList::LocalKeys => "local_keys",
            MentionList::Undefined => "undefined",
            MentionList::UnresolvedPaths => "unresolved_paths",
            MentionList::UnusedMarkers => "unused_markers",
            MentionList::UnusedNotlinks => "unused_notlinks",
        }
    }
}

/// An element of a list, exactly as `plumb mentions --all --format json` prints it there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum MentionElement {
    Mention(Mention),
    Undefined(UndefinedCitation),
    UnresolvedPath(UnresolvedPath),
    AmbiguousPath(AmbiguousPath),
    AmbiguousKey(AmbiguousKey),
    AmbiguousName(AmbiguousName),
    UnusedMarker(UnusedMarker),
    UnusedNotlink(UnusedNotlink),
    LocalKey(LocalKey),
}

/// data-model.md `ChangedElement`: an element added or removed, tagged with its list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ChangedElement {
    pub list: MentionList,
    pub element: MentionElement,
}

/// data-model.md `ChangedPair`: the element of one list at one place before (in after-write
/// coordinates) and after the write.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ChangedPair {
    pub list: MentionList,
    pub before: MentionElement,
    pub after: MentionElement,
}

/// data-model.md `MentionChangeCounts.added`: added `entries` by status, and the added elements
/// of the other lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AddedCounts {
    pub unlinked: usize,
    pub linked: usize,
    pub marked: usize,
    pub dismissed: usize,
    pub other: usize,
}

/// data-model.md `MentionChangeCounts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionChangeCounts {
    pub added: AddedCounts,
    pub removed: usize,
    pub changed: usize,
    /// The changed pairs whose only differing members are `source` (the mentioning item) and
    /// the commands built from it (`link_command`, `notlink_command`).
    pub moved: usize,
}

/// data-model.md `MentionChanges` (spec FR-004): `added` and `removed` sorted by (list, the
/// list's own order), `changed` by (list, `after`'s order).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionChanges {
    pub added: Vec<ChangedElement>,
    pub removed: Vec<ChangedElement>,
    pub changed: Vec<ChangedPair>,
    pub counts: MentionChangeCounts,
}

/// The members a move may differ in (spec FR-004).
const MOVE_MEMBERS: [&str; 3] = ["source", "link_command", "notlink_command"];

impl MentionElement {
    /// The element's file and line, for the elements that have them.
    fn line_mut(&mut self) -> Option<(&RelPath, &mut u32)> {
        match self {
            MentionElement::Mention(m) => Some((&m.path, &mut m.line)),
            MentionElement::Undefined(u) => Some((&u.path, &mut u.line)),
            MentionElement::UnresolvedPath(u) => Some((&u.path, &mut u.line)),
            MentionElement::AmbiguousPath(a) => Some((&a.path, &mut a.line)),
            MentionElement::UnusedMarker(u) => Some((&u.path, &mut u.line)),
            MentionElement::LocalKey(k) => Some((&k.path, &mut k.line)),
            _ => None,
        }
    }

    /// The order of two elements of one list, as `plumb mentions` sorts that list.
    fn list_order(&self, other: &MentionElement) -> Ordering {
        use MentionElement as E;
        match (self, other) {
            (E::Mention(a), E::Mention(b)) => {
                (&a.path, a.line, a.column, &a.target).cmp(&(&b.path, b.line, b.column, &b.target))
            }
            (E::Undefined(a), E::Undefined(b)) => (&a.path, a.line, a.column, &a.numbering).cmp(&(
                &b.path,
                b.line,
                b.column,
                &b.numbering,
            )),
            (E::UnresolvedPath(a), E::UnresolvedPath(b)) => a.cmp(b),
            (E::AmbiguousPath(a), E::AmbiguousPath(b)) => a.cmp(b),
            (E::AmbiguousKey(a), E::AmbiguousKey(b)) => a.cmp(b),
            (E::AmbiguousName(a), E::AmbiguousName(b)) => a.cmp(b),
            (E::UnusedMarker(a), E::UnusedMarker(b)) => a.cmp(b),
            (E::UnusedNotlink(a), E::UnusedNotlink(b)) => a.cmp(b),
            (E::LocalKey(a), E::LocalKey(b)) => {
                (&a.path, a.line, &a.key).cmp(&(&b.path, b.line, &b.key))
            }
            _ => Ordering::Equal,
        }
    }

    /// The JSON form (what `plumb mentions --all` prints).
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("elements serialize")
    }
}

/// The members in which two elements differ (a member absent from both counts as equal).
pub fn differing_members(before: &MentionElement, after: &MentionElement) -> Vec<String> {
    let (b, a) = (before.to_value(), after.to_value());
    let (Some(b), Some(a)) = (b.as_object(), a.as_object()) else {
        return Vec::new();
    };
    let keys: BTreeSet<&String> = b.keys().chain(a.keys()).collect();
    keys.into_iter()
        .filter(|k| b.get(*k) != a.get(*k))
        .cloned()
        .collect()
}

/// A move (spec FR-004): `source` differs and every other differing member is a command built
/// from it.
pub fn is_move(before: &MentionElement, after: &MentionElement) -> bool {
    let d = differing_members(before, after);
    d.iter().any(|k| k == "source") && d.iter().all(|k| MOVE_MEMBERS.contains(&k.as_str()))
}

/// The place of an element in its list (spec FR-004).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// An occurrence: (path, line, column), and its order among the elements of the list at
    /// that position.
    At(RelPath, u32, u32, usize),
    /// An unused marker: (path, line, target), and its order among those markers on the line
    /// (source order).
    Marker(RelPath, u32, String, usize),
    /// 012 US3: a local key: (path, key under its numberings' case rule, so a recased first
    /// defining block is a change, not a removal and an addition).
    Key(RelPath, String),
    /// The whole element (ambiguous keys and names, unused records).
    Whole(String),
}

/// One side of the report: every element of the affected part of the state, by list and place.
type Side = BTreeMap<(MentionList, Place), MentionElement>;

/// The elements of the affected documents `docs` on one side (positions as found).
struct Parts {
    /// (list, element, source offset for unused markers).
    elements: Vec<(MentionList, MentionElement, usize)>,
    ambiguous_keys: BTreeSet<AmbiguousKey>,
    used_records: BTreeSet<crate::notlinks::OwnedKey>,
}

/// `scans`: the documents' scans by `index` already made (they are not scanned again).
fn parts(
    index: &MentionIndex<'_>,
    docs: &BTreeSet<usize>,
    mut scans: BTreeMap<usize, Scan>,
) -> Parts {
    let mut out = Parts {
        elements: Vec::new(),
        ambiguous_keys: BTreeSet::new(),
        used_records: BTreeSet::new(),
    };
    for &di in docs {
        let DocPart {
            entries,
            undefined,
            unresolved_paths,
            ambiguous_paths,
            ambiguous_keys,
            unused_markers,
            used_records,
            local_keys,
        } = index.doc_part(di, scans.remove(&di));
        let el = &mut out.elements;
        el.extend(
            entries
                .into_iter()
                .map(|m| (MentionList::Entries, MentionElement::Mention(m), 0)),
        );
        el.extend(
            undefined
                .into_iter()
                .map(|u| (MentionList::Undefined, MentionElement::Undefined(u), 0)),
        );
        el.extend(unresolved_paths.into_iter().map(|u| {
            (
                MentionList::UnresolvedPaths,
                MentionElement::UnresolvedPath(u),
                0,
            )
        }));
        el.extend(ambiguous_paths.into_iter().map(|a| {
            (
                MentionList::AmbiguousPaths,
                MentionElement::AmbiguousPath(a),
                0,
            )
        }));
        el.extend(unused_markers.into_iter().map(|(u, at)| {
            (
                MentionList::UnusedMarkers,
                MentionElement::UnusedMarker(u),
                at,
            )
        }));
        el.extend(
            local_keys
                .into_iter()
                .map(|k| (MentionList::LocalKeys, MentionElement::LocalKey(k), 0)),
        );
        out.ambiguous_keys.extend(ambiguous_keys);
        out.used_records.extend(used_records);
    }
    out
}

/// The side's elements keyed by list and place, positions in after-write coordinates (`shift`:
/// the anchored file and its marker line, for the side before the write).
fn keyed(
    elements: Vec<(MentionList, MentionElement, usize)>,
    shift: Option<(&RelPath, u32)>,
    index: &MentionIndex<'_>,
) -> Side {
    let mut placed: Vec<(MentionList, Place, MentionElement, usize)> = Vec::new();
    for (list, mut e, at) in elements {
        if let Some((file, marker)) = shift
            && let Some((path, line)) = e.line_mut()
            && path == file
            && *line >= marker
        {
            *line += 1;
        }
        let place = match &e {
            MentionElement::Mention(m) => Place::At(m.path.clone(), m.line, m.column, 0),
            MentionElement::Undefined(u) => Place::At(u.path.clone(), u.line, u.column, 0),
            MentionElement::UnresolvedPath(u) => Place::At(u.path.clone(), u.line, u.column, 0),
            MentionElement::AmbiguousPath(a) => Place::At(a.path.clone(), a.line, a.column, 0),
            MentionElement::UnusedMarker(u) => {
                Place::Marker(u.path.clone(), u.line, u.target.clone(), 0)
            }
            MentionElement::LocalKey(k) => Place::Key(k.path.clone(), index.folded_local_key(k)),
            other => Place::Whole(other.to_value().to_string()),
        };
        placed.push((list, place, e, at));
    }
    // The order among the elements of one list at one place: the list's own order, and source
    // order for unused markers.
    placed.sort_by(|a, b| {
        (a.0, &a.1)
            .cmp(&(b.0, &b.1))
            .then(a.3.cmp(&b.3))
            .then_with(|| a.2.list_order(&b.2))
    });
    let mut out = Side::new();
    let mut last: Option<(MentionList, Place)> = None;
    let mut n = 0;
    for (list, place, e, _) in placed {
        if last.as_ref() == Some(&(list, place.clone())) {
            n += 1;
        } else {
            n = 0;
            last = Some((list, place.clone()));
        }
        let place = match place {
            Place::At(p, l, c, _) => Place::At(p, l, c, n),
            Place::Marker(p, l, t, _) => Place::Marker(p, l, t, n),
            w => w,
        };
        out.insert((list, place), e);
    }
    out
}

/// The affected documents (research R2 step 1) and the scans made to find them, before and
/// after the write.
type Affected = (
    BTreeSet<usize>,
    BTreeMap<usize, Scan>,
    BTreeMap<usize, Scan>,
);

/// Research R2 step 1: the affected documents of anchoring `address` in `file` (indices of
/// `before`'s documents, which are `after`'s: the write changes no file list), with the
/// documents' scans made on the way by each side's index.
fn affected(
    (before, after): (&MentionIndex<'_>, &MentionIndex<'_>),
    (bp, ap): (&Parsed, &Parsed),
    corpus: &Corpus,
    file: &RelPath,
    address: &Address,
    title: Option<&str>,
) -> Affected {
    let all: BTreeSet<usize> = (0..bp.documents.len()).collect();
    let whole = corpus.schema.numberings.values().any(|n| {
        n.sections.contains(address)
            || n.binds
                .iter()
                .any(|b| matches!(b, BindEntry::Section(a) if a == address))
    });
    if whole {
        return (all, BTreeMap::new(), BTreeMap::new());
    }
    let mut out = BTreeSet::new();
    out.extend(bp.documents.iter().position(|d| d.path == *file));
    let doc_file = Address::parse(address.doc_id()).expect("an address's ID is an address");
    let nodes =
        |p: &Parsed| -> BTreeSet<Address> { p.graph.doc_addresses(&doc_file).cloned().collect() };
    let (inbound, before_scans) = before.inbound_documents(&nodes(bp));
    out.extend(inbound);
    let (inbound, after_scans) = after.inbound_documents(&nodes(ap));
    out.extend(inbound);
    if corpus.schema.mentions.headings.is_some()
        && let Some(title) = title
    {
        out.extend(
            all.iter()
                .copied()
                .filter(|&di| before.may_contain(di, title)),
        );
    }
    let named = address.as_str();
    for (di, d) in ap.documents.iter().enumerate() {
        let refs = d
            .file_refs
            .iter()
            .chain(&d.section_refs)
            .any(|r| r.target == named)
            || d.unsourced_refs.iter().any(|r| r.target == named);
        let markers = d.mention_markers.iter().any(|m| m.target == named)
            || d.text_blocks
                .iter()
                .any(|b| b.inline_markers.iter().any(|m| m.target == named));
        if refs || markers {
            out.insert(di);
        }
    }
    (out, before_scans, after_scans)
}

/// What the report measured besides the changes: the affected documents (research R12).
#[derive(Clone, Debug, Default)]
pub struct AnchorReport {
    pub changes: MentionChanges,
    /// |A|: the number of affected documents.
    pub affected: usize,
    /// 012 FR-013: the anchored title's name status, with `{ headings = true }`.
    pub title_name: Option<crate::edit::anchor::TitleName>,
}

/// Spec FR-004 (research R2): the mention changes of anchoring `address` (marker on
/// `marker_line` of `file`) between `before` and `after`; `title` is the anchored heading's
/// title.
pub(crate) fn anchor_changes(
    before: (&Corpus, &Parsed),
    after: (&Corpus, &Parsed),
    file: &RelPath,
    marker_line: u32,
    address: &Address,
    title: Option<&str>,
) -> AnchorReport {
    let (bc, bp) = before;
    let (ac, ap) = after;
    let bi = MentionIndex::new(bc, bp);
    let ai = MentionIndex::new(ac, ap);
    let (docs, before_scans, after_scans) =
        affected((&bi, &ai), (bp, ap), bc, file, address, title);
    let mut b = parts(&bi, &docs, before_scans);
    let mut a = parts(&ai, &docs, after_scans);
    let title_name = title_name(&ai, &a, ac, address);
    // Step 2: an ambiguous key found in A on one side only may be cited outside A too.
    let outside: Vec<usize> = (0..bp.documents.len())
        .filter(|d| !docs.contains(d))
        .collect();
    let one_side: Vec<AmbiguousKey> = b
        .ambiguous_keys
        .symmetric_difference(&a.ambiguous_keys)
        .cloned()
        .collect();
    for k in one_side {
        let elsewhere = outside
            .iter()
            .any(|&di| bi.may_cite(di, &k.key) && bi.ambiguous_keys_in(di).contains(&k));
        if elsewhere {
            b.ambiguous_keys.insert(k.clone());
            a.ambiguous_keys.insert(k);
        }
    }
    let side = |p: Parts, index: &MentionIndex<'_>, shift| {
        let mut el = p.elements;
        el.extend(p.ambiguous_keys.into_iter().map(|k| {
            (
                MentionList::AmbiguousKeys,
                MentionElement::AmbiguousKey(k),
                0,
            )
        }));
        el.extend(index.ambiguous_names.iter().cloned().map(|n| {
            (
                MentionList::AmbiguousNames,
                MentionElement::AmbiguousName(n),
                0,
            )
        }));
        el.extend(
            index
                .unused_records_in(&p.used_records, &docs)
                .into_iter()
                .map(|u| {
                    (
                        MentionList::UnusedNotlinks,
                        MentionElement::UnusedNotlink(u),
                        0,
                    )
                }),
        );
        keyed(el, shift, index)
    };
    let before = side(b, &bi, Some((file, marker_line)));
    let after = side(a, &ai, None);
    AnchorReport {
        changes: diff(before, after),
        affected: docs.len(),
        title_name,
    }
}

/// 012 FR-013 (research R4): the new section's title, whether it carries a name (no other
/// heading has it, FR-010), the number of headings with it, and when it carries one, D (the
/// documents holding an open name mention of the new section after the write), N and whether
/// it is common (D² > N, FR-011). D is read from the after state of A, never from the added
/// list: every open name mention of the title names the new section, a node of the anchored
/// file, so its document is in A (the after inbound scan).
fn title_name(
    after: &MentionIndex<'_>,
    parts: &Parts,
    corpus: &Corpus,
    address: &Address,
) -> Option<crate::edit::anchor::TitleName> {
    corpus.schema.mentions.headings.as_ref()?;
    let t = after.section_title(address)?;
    let carries_name = t.headings == 1;
    let mut out = crate::edit::anchor::TitleName {
        title: t.title.clone(),
        carries_name,
        headings: t.headings,
        documents: None,
        scanned: None,
        common: None,
        quiet_names: Vec::new(),
    };
    if carries_name {
        let docs: BTreeSet<&RelPath> = parts
            .elements
            .iter()
            .filter_map(|(list, e, _)| match (list, e) {
                (MentionList::Entries, MentionElement::Mention(m))
                    if m.kind == crate::mentions::MentionKind::Name
                        && m.status == MentionStatus::Unlinked
                        && m.target == *address =>
                {
                    Some(&m.path)
                }
                _ => None,
            })
            .collect();
        let (d, n) = (docs.len(), after.scanned());
        out.documents = Some(d);
        out.scanned = Some(n);
        out.common = Some(d * d > n);
        if d * d > n {
            let mut q = corpus.schema.mentions.quiet_names.clone();
            if !q.contains(&t.title) {
                q.push(t.title.clone());
            }
            out.quiet_names = q;
        }
    }
    Some(out)
}

/// The report of two sides (research R2 step 3).
fn diff(before: Side, after: Side) -> MentionChanges {
    let mut out = MentionChanges::default();
    for (k, e) in &after {
        match before.get(k) {
            Some(x) if x == e => {}
            Some(x) => {
                if is_move(x, e) {
                    out.counts.moved += 1;
                }
                out.changed.push(ChangedPair {
                    list: k.0,
                    before: x.clone(),
                    after: e.clone(),
                });
            }
            None => {
                let c = &mut out.counts.added;
                match e {
                    MentionElement::Mention(m) => match m.status {
                        MentionStatus::Unlinked => c.unlinked += 1,
                        MentionStatus::Linked => c.linked += 1,
                        MentionStatus::Marked => c.marked += 1,
                        MentionStatus::Dismissed => c.dismissed += 1,
                    },
                    _ => c.other += 1,
                }
                out.added.push(ChangedElement {
                    list: k.0,
                    element: e.clone(),
                });
            }
        }
    }
    for (k, e) in &before {
        if !after.contains_key(k) {
            out.removed.push(ChangedElement {
                list: k.0,
                element: e.clone(),
            });
        }
    }
    let by_list = |a: &ChangedElement, b: &ChangedElement| {
        a.list
            .cmp(&b.list)
            .then_with(|| a.element.list_order(&b.element))
    };
    out.added.sort_by(by_list);
    out.removed.sort_by(by_list);
    out.changed.sort_by(|a, b| {
        a.list
            .cmp(&b.list)
            .then_with(|| a.after.list_order(&b.after))
    });
    out.counts.removed = out.removed.len();
    out.counts.changed = out.changed.len();
    out
}
