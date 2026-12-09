//! The JSON output envelope (contracts/output-json.md, Principle IV). Field order is fixed by
//! the struct definitions; no timestamps, absolute paths or environment data.

use serde::Serialize;

use crate::model::{Address, RelPath};
use crate::schema::RefClass;

/// 003 data-model.md `CoverageEntry`, `CoveredEntry`, `CoverageResult` (defined with the
/// computation in [`crate::coverage`], as impact and requirements define theirs).
pub use crate::coverage::{CoverageEntry, CoverageResult, CoveredEntry};

/// 004 data-model.md `ViewReport`: the `result` of `plumb view` (contracts/output-json.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ViewReport {
    /// `ViewReport.written`: `false` when the write failed or was refused.
    pub written: bool,
    /// `ViewReport.path`: the view file relative to the corpus root (`..` segments allowed).
    pub path: String,
    /// `ViewReport.bytes`: size of the written file; 0 when not written.
    pub bytes: u64,
    /// `ViewReport.title`.
    #[cfg_attr(feature = "json-schema", schemars(length(min = 1)))]
    pub title: String,
    /// `ViewReport.documents`: shown documents.
    pub documents: u32,
    /// `ViewReport.links`: shown links.
    pub links: u32,
    /// `ViewReport.groups`.
    pub groups: u32,
    /// `ViewReport.grouping`: the keys as resolved (default `["dir"]`).
    #[cfg_attr(feature = "json-schema", schemars(length(min = 1)))]
    pub grouping: Vec<String>,
    /// `ViewReport.text`: whether bodies are included.
    pub text: bool,
    /// `ViewReport.excluded`.
    pub excluded: Excluded,
    /// `ViewReport.hidden_ref_types`.
    pub hidden_ref_types: Vec<String>,
    /// `ViewReport.ungrouped`: one entry per `(no <key>)` group, sorted by key.
    pub ungrouped: Vec<UngroupedEntry>,
    /// `ViewReport.not_shown`.
    pub not_shown: crate::view::NotShown,
    /// `ViewReport.findings`: the export's findings, sorted as 001.
    pub findings: Vec<crate::validate::finding::Finding>,
}

/// `ViewReport.excluded`: hidden documents (each counted once) and the documents matching each
/// `[view] exclude` selector, in configuration order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Excluded {
    pub documents: u32,
    pub by: Vec<crate::view::ExcludedBy>,
}

/// `ViewReport.ungrouped`: a `(no <key>)` group and its size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct UngroupedEntry {
    pub key: String,
    pub group: String,
    #[cfg_attr(feature = "json-schema", schemars(range(min = 1)))]
    pub documents: u32,
}

/// Major output format version. Changes within a version are additive only.
pub const PLUMB_FORMAT: u32 = 1;

/// An input or schema error that is not a finding (exit codes 3–5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct OutputError {
    /// `schema`, `input`, `lock`, `no-corpus`, `usage`.
    pub kind: String,
    pub path: Option<String>,
    pub line: Option<u32>,
    /// Dotted key in `plumb.toml`, for schema errors.
    pub key: Option<String>,
    /// Stable machine-readable category, for schema errors (e.g. `missing-description`).
    pub code: Option<String>,
    pub message: String,
    /// 002 (FR-030, research R9): the working directory, absolute, on every path error — kind
    /// `no-corpus`, and `input` or `lock` errors about a path that cannot be found or read (a
    /// corpus file or directory, `plumb.acks`, `plumb.escalations`, `plumb.lock`,
    /// `plumb.snapshot`, an explicit `--baseline` or baseline snapshot); otherwise `null`.
    pub cwd: Option<String>,
    /// 002: the path as resolved (absolute) for the same errors, when a path was given or derived.
    pub resolved: Option<String>,
}

impl OutputError {
    /// An error without location, key, code or resolved paths.
    pub fn new(kind: &str, message: String) -> OutputError {
        OutputError {
            kind: kind.to_string(),
            path: None,
            line: None,
            key: None,
            code: None,
            message,
            cwd: None,
            resolved: None,
        }
    }
}

/// 002 data-model.md `TextChange` (FR-016, FR-018): old and new text of a changed address.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct TextChange {
    pub address: Address,
    pub old: OldText,
    pub new: NewText,
}

/// `{ "text": … }` or `{ "unavailable": <reason>, "fix": … }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum OldText {
    Text {
        text: String,
    },
    Unavailable {
        unavailable: Unavailable,
        fix: String,
    },
}

/// Why the old text is unavailable (FR-018).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum Unavailable {
    NoSnapshot,
    NoEntry,
    FingerprintMismatch,
    Malformed,
}

/// `{ "text": … }` or `{ "deleted": true }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum NewText {
    Text { text: String },
    Deleted { deleted: bool },
}

/// 002 data-model.md `RequirementEntry` (FR-025–FR-028).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RequirementEntry {
    pub address: Address,
    pub distance: u32,
    pub class: RefClass,
    /// The references that reached it at its shortest distance.
    pub via: Vec<RefSite>,
    /// Current normalized source text, for distance-1 entries only: a section from its heading,
    /// a file without its frontmatter (from the first non-blank line after it).
    pub text: Option<String>,
    /// 012 FR-053 (additive): the replacements of this item when it is superseded (a
    /// `replaces = true` reference to it or to a node containing it), sorted; omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub superseded_by: Vec<Address>,
}

/// A reference that reached a requirement entry.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RefSite {
    pub from: Address,
    #[serde(rename = "type")]
    pub ref_type: String,
    pub path: RelPath,
    pub line: u32,
}

/// The `result` of `hook claude post-edit` / `hook claude stop` with `--format json`
/// (contracts/output-json.md): the Claude Code payload (`null` when the adapter prints nothing)
/// and whether, and by how many entries, it was truncated.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct HookResult {
    pub claude: Option<serde_json::Value>,
    pub truncated: bool,
    pub omitted: usize,
    /// 002: `hook claude stop` only: the completion outcome (as `check`); absent for post-edit
    /// and when the check could not run (errors).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<crate::completion::Outcome>,
    /// Spec 005 (FR-013): `true` when `hook claude stop` stayed silent because the host running
    /// it (Cursor, Copilot) has its own plumb stop hook; absent otherwise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
}

/// The `result` of `hook <host> <event>` for the hosts added in spec 005 with `--format json`
/// (data-model.md "Unchanged"): 002's shape with the host's payload in `output` (`null` when
/// the hook prints nothing).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct HostHookResult {
    pub output: Option<serde_json::Value>,
    pub truncated: bool,
    pub omitted: usize,
    /// Stop only: the completion outcome; absent for post-edit and on errors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<crate::completion::Outcome>,
}

/// The envelope shared by all commands.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Envelope<T: Serialize> {
    pub plumb_format: u32,
    pub command: String,
    pub complete: bool,
    pub result: T,
    pub errors: Vec<OutputError>,
}

impl<T: Serialize> Envelope<T> {
    pub fn new(command: &str, complete: bool, result: T, mut errors: Vec<OutputError>) -> Self {
        errors.sort();
        Envelope {
            plumb_format: PLUMB_FORMAT,
            command: command.to_string(),
            complete,
            result,
            errors,
        }
    }

    /// Pretty JSON with a trailing newline.
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("output types always serialize");
        s.push('\n');
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_field_order() {
        let e = Envelope::new("validate", true, serde_json::Value::Null, vec![]);
        let json = e.to_json();
        let keys: Vec<usize> = ["plumb_format", "command", "complete", "result", "errors"]
            .iter()
            .map(|k| json.find(&format!("\"{k}\"")).unwrap())
            .collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{json}");
    }

    /// Generating the schemas fails to compile if any output type lacks `JsonSchema`
    /// (run with `--features json-schema`; part of the gate and CI).
    #[cfg(feature = "json-schema")]
    #[test]
    fn output_types_have_json_schemas() {
        use crate::validate::finding::Finding;
        let impact = serde_json::to_string(&schemars::schema_for!(
            Envelope<crate::impact::ImpactResult>
        ))
        .unwrap();
        for needle in [
            "ImpactEntry",
            "TargetError",
            "CycleComponent",
            "soft_requested",
        ] {
            assert!(impact.contains(needle), "impact schema lacks {needle}");
        }
        let stale =
            serde_json::to_string(&schemars::schema_for!(Envelope<crate::stale::StaleResult>))
                .unwrap();
        for needle in ["StaleEntry", "unresolved", "baseline_fp"] {
            assert!(stale.contains(needle), "stale schema lacks {needle}");
        }
        let lock = serde_json::to_string(&schemars::schema_for!(
            Envelope<crate::lockfile::LockResult>
        ))
        .unwrap();
        for needle in ["RefusedBy", "untouched_findings", "Finding"] {
            assert!(lock.contains(needle), "lock schema lacks {needle}");
        }
        let ack = serde_json::to_string(&schemars::schema_for!(Envelope<crate::acks::AckResult>))
            .unwrap();
        for needle in ["AckRefusal", "normalized", "\"Ack\""] {
            assert!(ack.contains(needle), "ack schema lacks {needle}");
        }
        let req = serde_json::to_string(&schemars::schema_for!(
            Envelope<crate::requirements::RequirementsResult>
        ))
        .unwrap();
        for needle in ["RequirementEntry", "RefSite", "CycleComponent", "items"] {
            assert!(req.contains(needle), "requirements schema lacks {needle}");
        }
        let schema = schemars::schema_for!(Envelope<Vec<Finding>>);
        let json = serde_json::to_string(&schema).unwrap();
        for needle in [
            "plumb_format",
            "Finding",
            "RuleCode",
            "ref.unknown-target",
            "OutputError",
            "Location",
        ] {
            assert!(json.contains(needle), "schema lacks {needle}");
        }
    }
}
