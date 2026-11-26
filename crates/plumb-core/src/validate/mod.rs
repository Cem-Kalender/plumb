//! Validation (US1): every rule over the parsed corpus, findings sorted, hints attached last
//! (FR-009–FR-013b, FR-018a/b; research R14).

pub mod constraints;
pub mod cycles;
pub mod fields;
pub mod finding;
pub mod markers;
pub mod refs;

use std::collections::BTreeMap;

use serde::Serialize;

use self::finding::{Finding, Issue, RuleCode, sort_findings};
use crate::graph::CycleComponent;
use crate::model::RelPath;
use crate::{Corpus, InputError, InputErrorKind, hints};

/// How a finding's suggestion is computed once the finding list is final (Principle I: hints
/// never influence which findings exist).
#[derive(Clone, Debug)]
pub enum Hint {
    None,
    /// The closest of these candidates (R14), written with `prefix`/`suffix` around it.
    Closest {
        value: String,
        candidates: Vec<String>,
        prefix: String,
        suffix: String,
    },
    /// A suggestion that is computed exactly (corrected format, rename command).
    Exact(String),
    /// The closest document ID for an unknown target; the target's anchor is kept only if the
    /// suggested document declares it (`with_anchor`), otherwise only the ID is suggested.
    ClosestTarget {
        doc_id: String,
        candidates: Vec<String>,
        anchor: Option<String>,
        with_anchor: std::collections::BTreeSet<String>,
    },
}

/// A finding plus its pending hint.
#[derive(Clone, Debug)]
pub struct Pending {
    pub finding: Finding,
    pub hint: Hint,
}

impl Pending {
    pub fn new(finding: Finding, hint: Hint) -> Pending {
        Pending { finding, hint }
    }

    pub fn plain(finding: Finding) -> Pending {
        Pending::new(finding, Hint::None)
    }

    pub fn closest(value: &str, candidates: impl IntoIterator<Item = String>) -> Hint {
        Hint::Closest {
            value: value.to_string(),
            candidates: candidates.into_iter().collect(),
            prefix: String::new(),
            suffix: String::new(),
        }
    }
}

/// The `result` object of `validate` (contracts/output-json.md).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ValidateResult {
    pub findings: Vec<Finding>,
    pub cycles: Vec<CycleComponent>,
    /// Findings per rule code, keyed by code string in byte (alphabetical) order.
    pub counts: BTreeMap<String, usize>,
    /// Number of corpus files that were validated.
    pub files: usize,
}

/// A validation run: the result, whether every input was fully processed, and the input
/// errors that are not findings (unreadable files, malformed lock).
#[derive(Clone, Debug)]
pub struct Validation {
    pub result: ValidateResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// Validate the whole corpus.
pub fn validate(corpus: &Corpus) -> Validation {
    let parsed = corpus.parse();
    let docs = &parsed.documents;
    let schema = &corpus.schema;
    let mut pending: Vec<Pending> = Vec::new();
    let mut errors = Vec::new();

    for e in &corpus.input_errors {
        match (e.kind, RelPath::new(&e.path)) {
            (InputErrorKind::Encoding, Ok(path)) => pending.push(Pending::plain(
                Issue::new(
                    RuleCode::FileEncoding,
                    e.line.unwrap_or(1),
                    "",
                    e.message.clone(),
                    "save the file as UTF-8, or exclude it from the corpus in plumb.toml",
                )
                .at(&path),
            )),
            _ => errors.push(e.clone()),
        }
    }
    for d in docs {
        pending.extend(d.findings.iter().cloned().map(Pending::plain));
    }
    fields::check(docs, schema, &mut pending);
    markers::check(docs, schema, &mut pending);
    refs::check(
        docs,
        schema,
        corpus.lock.as_ref(),
        &parsed.graph,
        &mut pending,
    );
    constraints::check(docs, schema, &parsed.graph, &mut pending);
    let cycles = parsed.graph.cycle_components(schema);
    cycles::check(docs, &cycles, &mut pending);

    // Findings are final here; only now are hints computed and attached.
    let mut findings: Vec<Finding> = pending
        .into_iter()
        .map(|p| {
            let mut f = p.finding;
            f.suggestion = match p.hint {
                Hint::None => None,
                Hint::Exact(s) => Some(s),
                Hint::Closest {
                    value,
                    candidates,
                    prefix,
                    suffix,
                } => hints::closest(&value, candidates.iter().map(String::as_str))
                    .map(|c| format!("{prefix}{c}{suffix}")),
                Hint::ClosestTarget {
                    doc_id,
                    candidates,
                    anchor,
                    with_anchor,
                } => hints::closest(&doc_id, candidates.iter().map(String::as_str)).map(|c| {
                    match &anchor {
                        Some(a) if with_anchor.contains(&c) => format!("{c}#{a}"),
                        _ => c,
                    }
                }),
            };
            f
        })
        .collect();
    sort_findings(&mut findings);
    let mut counts = BTreeMap::new();
    for f in &findings {
        *counts.entry(f.rule.as_str().to_string()).or_insert(0) += 1;
    }
    let complete = corpus.input_errors.is_empty() && docs.iter().all(|d| d.complete);
    Validation {
        result: ValidateResult {
            findings,
            cycles,
            counts,
            files: docs.len(),
        },
        complete,
        errors,
    }
}

#[cfg(test)]
mod tests {
    /// The validate result type (findings, cycle components with example and disallowed
    /// steps, counts, files) has a JSON Schema; run with `--features json-schema`.
    #[cfg(feature = "json-schema")]
    #[test]
    fn validate_result_has_a_json_schema() {
        use crate::output::Envelope;
        let schema = schemars::schema_for!(Envelope<super::ValidateResult>);
        let json = serde_json::to_string(&schema).unwrap();
        for needle in [
            "\"findings\"",
            "\"cycles\"",
            "\"counts\"",
            "\"files\"",
            "CycleComponent",
            "CycleStep",
            "\"allowed\"",
            "\"disallowed\"",
            "\"example\"",
            "\"type\"",
        ] {
            assert!(json.contains(needle), "{needle} missing in {json}");
        }
    }
}
