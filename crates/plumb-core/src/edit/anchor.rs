//! 010 US1 `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]` (spec FR-001–FR-008,
//! research R8; data-model.md `AnchorResult`).

use serde::Serialize;

use super::EditPlan;
use crate::model::RelPath;
use crate::{Corpus, InputError};

/// What `plumb anchor` is asked to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnchorRequest<'a> {
    /// A corpus file path, a document ID or a section address (FR-001).
    pub scope: &'a str,
    /// The heading text, byte for byte (008/FR-030's rendered, collapsed, trimmed text).
    pub heading: &'a str,
    /// `--line`: the line the heading starts on.
    pub line: Option<u32>,
    /// `--anchor`: the anchor to use as given (FR-005).
    pub anchor: Option<&'a str>,
}

/// data-model.md `AnchorResult` (contracts/json.md `anchor`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorResult {
    /// `<id>#<anchor>`; `null` on refusal.
    pub address: Option<String>,
    /// The file of the heading (absent on refusal).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<RelPath>,
    /// The anchor marker's line (absent on refusal).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// `false` when the heading was already anchored (nothing written) or on refusal.
    pub created: bool,
    /// Why nothing was written (absent on success).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<AnchorRefusal>,
}

/// data-model.md `AnchorResult.refused`: the rule, the location (`null` for an argument that
/// names no place in a file), the value, what to do, and for `anchor.ambiguous-heading` the
/// command per candidate.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorRefusal {
    /// `anchor.no-document`, `anchor.no-heading`, `anchor.ambiguous-heading`,
    /// `anchor.not-a-section`, `anchor.name-required`, `anchor.exists` (010 FR-061, not
    /// validation rules), `anchor.format`, `anchor.duplicate`, `marker.level1` (001 meaning),
    /// or the rule of a finding the new anchor would introduce.
    pub rule: &'static str,
    pub path: Option<RelPath>,
    pub line: Option<u32>,
    pub value: String,
    pub hint: String,
    /// `anchor.ambiguous-heading`: every candidate heading, by line; empty otherwise.
    pub candidates: Vec<AnchorCandidate>,
}

/// One heading of an `anchor.ambiguous-heading` refusal and the command that anchors it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorCandidate {
    pub line: u32,
    pub command: String,
}

/// A run of `plumb anchor`: the result, the plan (one marker line, or empty), whether all input
/// was processed, and input errors (exit 5; nothing is planned then).
#[derive(Clone, Debug, Default)]
pub struct AnchorRun {
    pub result: AnchorResult,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Plan `plumb anchor` (FR-001–FR-006).
pub fn anchor(_corpus: &Corpus, _req: &AnchorRequest<'_>) -> AnchorRun {
    todo!("010 T008")
}
