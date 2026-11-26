//! The JSON output envelope (contracts/output-json.md, Principle IV). Field order is fixed by
//! the struct definitions; no timestamps, absolute paths or environment data.

use serde::Serialize;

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
