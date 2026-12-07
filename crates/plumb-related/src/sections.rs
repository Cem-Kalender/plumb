//! 010 US4: the section export (`plumb sections`).

use plumb_core::Corpus;
use plumb_core::model::RelPath;
use serde::Serialize;

use crate::rank::{Candidate, RelatedRefusal, Run};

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

/// `plumb sections [<file|id>...]` (FR-040, FR-041). Stub until T024.
pub fn sections(_corpus: &Corpus, _targets: &[&str]) -> Run<SectionsResult> {
    Run {
        result: SectionsResult::default(),
        complete: true,
        errors: Vec::new(),
    }
}
