//! 010 US4 (spec FR-040, FR-041): the section export (`plumb sections`).
//!
//! Every segment of the selected documents with a usable ID, with US3's definitions and no
//! second reading of the text: the segments, their prose and their words are
//! [`crate::segments::segments`]'s (so `prose` is exactly what `plumb related` indexes), the
//! mentions and keys and terms are [`Signals`]'s, and reference ends follow FR-033's rule as
//! US3's evidence does ([`SegmentNodes`]): the source end on the smallest segment holding the
//! declaration line (a marker's line; frontmatter: the head segment), the target end on the
//! smallest segment holding the target node.
//!
//! - **Selection**: no argument selects every document; an argument is a corpus file path (the
//!   file) or a document ID (every document declaring it). An argument naming neither is
//!   refused (`sections.unknown`, the first such argument). A selected file without a usable ID
//!   (no frontmatter, no or a malformed ID, an ID declared twice) has no segments and is listed
//!   in `skipped`.
//! - **Signals** of a segment: `refs_out` (the target and type of each declared reference
//!   declared in it, an inline entry reference under an unanchored heading included),
//!   `refs_in` (the source and type of each whose target it holds), each sorted and once;
//!   `mentions` (any status) located in it, each distinct (kind, target, text) once in source
//!   order; `keys` and `terms` it cites or defines (a key's defining block, a document's
//!   declared terms on its head segment), each named as defined or declared, in item order.

use std::collections::BTreeSet;

use plumb_core::Corpus;
use plumb_core::graph::EdgeKind;
use plumb_core::model::RelPath;
use rayon::prelude::*;
use serde::Serialize;

use crate::rank::{Candidate, RelatedRefusal, Run, early};
use crate::segments::{segments, usable};
use crate::signals::{SegmentNodes, Signals};

/// The refusal of an argument that names no document or corpus file (FR-041, FR-061).
pub const UNKNOWN: &str = "sections.unknown";

/// data-model.md `SectionsResult` (contracts/json.md `sections`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SectionsResult {
    /// Every segment of the selected documents with a usable ID, by (path, line).
    pub segments: Vec<SectionSegment>,
    /// The selected files without a usable ID (no segments), sorted.
    pub skipped: Vec<RelPath>,
    /// Why there is no list (`sections.unknown`); absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<RelatedRefusal>,
}

/// data-model.md `Segment` as `plumb sections` exports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SectionSegment {
    #[serde(flatten)]
    pub segment: Candidate,
    /// The text `plumb related` indexes (spec Terms "Prose"), its text blocks joined by `\n`.
    pub prose: String,
    pub signals: SegmentSignals,
}

/// data-model.md `Segment.signals`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SegmentSignals {
    /// Declared references from a node this segment holds: the target and the reference type.
    pub refs_out: Vec<RefSignal>,
    /// Declared references to a node this segment holds: the source and the reference type.
    pub refs_in: Vec<RefSignal>,
    /// The mentions located in the segment (any status), each distinct one once.
    pub mentions: Vec<MentionSignal>,
    /// The keys the segment cites or defines, as defined.
    pub keys: Vec<String>,
    /// The terms the segment cites or (the head segment) its document declares.
    pub terms: Vec<String>,
}

/// One reference end in [`SegmentSignals`].
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RefSignal {
    /// The other end's address.
    pub address: String,
    /// The reference type.
    #[serde(rename = "type")]
    pub ref_type: String,
}

/// One mention in [`SegmentSignals`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct MentionSignal {
    /// `address`, `key`, `name`, `term` or `path`.
    pub kind: String,
    /// The mentioned item's address.
    pub target: String,
    /// The matched text.
    pub text: String,
}

/// `plumb sections [<file|id>...]` (FR-040, FR-041): `targets` empty selects every document.
pub fn sections(corpus: &Corpus, targets: &[&str]) -> Run<SectionsResult> {
    if let Some(r) = early(corpus) {
        return r;
    }
    let parsed = corpus.parse();
    let docs = &parsed.documents;
    // The selected documents (indices), or the refusal of the first argument naming nothing.
    let mut selected: BTreeSet<usize> = BTreeSet::new();
    if targets.is_empty() {
        selected.extend(0..docs.len());
    }
    for &arg in targets {
        let by_path = RelPath::new(arg)
            .ok()
            .and_then(|p| docs.iter().position(|d| d.path == p));
        let by_id: Vec<usize> = (0..docs.len())
            .filter(|&di| docs[di].id.as_ref().is_some_and(|i| i.as_str() == arg))
            .collect();
        if by_path.is_none() && by_id.is_empty() {
            return Run {
                result: SectionsResult {
                    refused: Some(refusal(&parsed, arg)),
                    ..SectionsResult::default()
                },
                complete: true,
                errors: Vec::new(),
            };
        }
        selected.extend(by_path);
        selected.extend(by_id);
    }
    let mut skipped: Vec<RelPath> = selected
        .iter()
        .filter(|&&di| !usable(&parsed, &docs[di]))
        .map(|&di| docs[di].path.clone())
        .collect();
    skipped.sort();

    let (segs, (mentions, _)) = rayon::join(
        || segments(corpus, &parsed),
        || plumb_core::mentions::all(corpus, &parsed),
    );
    let signals = Signals::build(corpus, &parsed, &segs, &mentions, &[]);
    // Declared references: the source end on the segment holding the declaration line, the
    // target end on the segment holding the target node (FR-033; as US3's evidence).
    let nodes = SegmentNodes::new(&parsed, &segs);
    let mut refs_out: Vec<Vec<RefSignal>> = vec![Vec::new(); segs.len()];
    let mut refs_in: Vec<Vec<RefSignal>> = vec![Vec::new(); segs.len()];
    for (from, to, kind) in parsed.graph.edges() {
        let EdgeKind::Ref { ref_type, loc, .. } = kind else {
            continue;
        };
        if let Some(i) = nodes.at(loc.path.as_str(), loc.line) {
            refs_out[i as usize].push(RefSignal {
                address: to.to_string(),
                ref_type: ref_type.clone(),
            });
        }
        if let Some(i) = nodes.segment(to) {
            refs_in[i as usize].push(RefSignal {
                address: from.to_string(),
                ref_type: ref_type.clone(),
            });
        }
    }
    let segments: Vec<SectionSegment> = segs
        .par_iter()
        .zip(refs_out.into_par_iter().zip(refs_in))
        .enumerate()
        .filter(|(_, (seg, _))| selected.contains(&seg.doc))
        .map(|(i, (seg, (mut out, mut inn)))| {
            for v in [&mut out, &mut inn] {
                v.sort();
                v.dedup();
            }
            let mut seen: BTreeSet<(&str, String, &str)> = BTreeSet::new();
            let mentions = signals.occ_by_seg[i]
                .iter()
                .map(|&o| &signals.occurrences[o])
                .filter(|o| seen.insert((o.kind.as_str(), o.target.to_string(), o.text.as_str())))
                .map(|o| MentionSignal {
                    kind: o.kind.as_str().to_string(),
                    target: o.target.to_string(),
                    text: o.text.clone(),
                })
                .collect();
            let (mut keys, mut terms) = (Vec::new(), Vec::new());
            for &item in &signals.seg_items[i] {
                let name = signals.item_names[item as usize].clone();
                if signals.item_is_key[item as usize] {
                    keys.push(name);
                } else {
                    terms.push(name);
                }
            }
            SectionSegment {
                segment: Candidate::of(seg),
                prose: seg.prose.clone(),
                signals: SegmentSignals {
                    refs_out: out,
                    refs_in: inn,
                    mentions,
                    keys,
                    terms,
                },
            }
        })
        .collect();
    Run {
        result: SectionsResult {
            segments,
            skipped,
            refused: None,
        },
        complete: true,
        errors: Vec::new(),
    }
}

/// The `sections.unknown` refusal of `arg`, with the closest document ID when there is one.
fn refusal(parsed: &plumb_core::Parsed, arg: &str) -> RelatedRefusal {
    let ids: Vec<&str> = parsed
        .documents
        .iter()
        .filter(|d| usable(parsed, d))
        .filter_map(|d| d.id.as_ref().map(|i| i.as_str()))
        .collect();
    // An address inside a document (`<id>#<anchor>`, `<id>@<key>`) whose document part is a
    // usable ID names that document: `sections` exports whole documents.
    let doc = arg
        .split_once(['#', '@'])
        .map(|(d, _)| d)
        .filter(|d| ids.contains(d));
    let hint = match (doc, plumb_core::hints::closest(arg, ids.iter().copied())) {
        (Some(d), _) => format!(
            "`{arg}` is an address inside the document `{d}`; `plumb sections` exports whole documents: pass its document ID `{d}`"
        ),
        (None, Some(c)) => format!(
            "`{arg}` names no document with an ID or corpus file; did you mean `{c}`? Pass a document ID or a corpus file path"
        ),
        (None, None) => format!(
            "`{arg}` names no document with an ID or corpus file; pass a document ID or a corpus file path"
        ),
    };
    RelatedRefusal {
        rule: UNKNOWN.to_string(),
        value: arg.to_string(),
        hint,
    }
}
