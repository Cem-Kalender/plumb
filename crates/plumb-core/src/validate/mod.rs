//! Validation (US1): every rule over the parsed corpus, findings sorted, hints attached last
//! (FR-009–FR-013b, FR-018a/b; research R14).

pub mod constraints;
pub mod cycles;
pub mod fields;
pub mod finding;
pub mod markers;
pub mod refs;
pub mod suggest;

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
    /// The closest document ID for an unknown target, written as `<id>#<anchor>` when that is
    /// an acceptable target, otherwise as `<id>`.
    ClosestTarget {
        doc_id: String,
        candidates: Vec<String>,
        anchor: Option<String>,
    },
}

/// A finding plus its pending hint, and what a suggestion would be written as (every candidate
/// is checked against that slot's rules, [`suggest::Checker`]).
#[derive(Clone, Debug)]
pub struct Pending {
    pub finding: Finding,
    pub hint: Hint,
    pub slot: suggest::Slot,
}

impl Pending {
    pub fn new(finding: Finding, hint: Hint) -> Pending {
        Pending {
            finding,
            hint,
            slot: suggest::Slot::default(),
        }
    }

    /// The slot the suggestion would be written in.
    pub fn in_slot(mut self, slot: suggest::Slot) -> Pending {
        self.slot = slot;
        self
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

    // Findings are final here; only now are hints computed and attached. Every candidate is
    // checked against the rules it would face in its slot, so a suggestion is never an error.
    let checker = suggest::Checker::new(docs, schema, &parsed.graph);
    let mut findings: Vec<Finding> = pending
        .into_iter()
        .map(|p| {
            let ok = |s: &str| checker.accepts(&p.slot, s);
            let mut f = p.finding;
            f.suggestion = match p.hint {
                Hint::None => None,
                Hint::Exact(s) => ok(&s).then_some(s),
                Hint::Closest {
                    value,
                    candidates,
                    prefix,
                    suffix,
                } => hints::closest(
                    &value,
                    candidates
                        .iter()
                        .filter(|c| ok(&format!("{prefix}{c}{suffix}")))
                        .map(String::as_str),
                )
                .map(|c| format!("{prefix}{c}{suffix}")),
                Hint::ClosestTarget {
                    doc_id,
                    candidates,
                    anchor,
                } => {
                    let written = |id: &str| {
                        anchor
                            .as_ref()
                            .map(|a| format!("{id}#{a}"))
                            .filter(|t| ok(t))
                            .or_else(|| ok(id).then(|| id.to_string()))
                    };
                    let usable: BTreeMap<&str, String> = candidates
                        .iter()
                        .filter_map(|c| written(c).map(|w| (c.as_str(), w)))
                        .collect();
                    hints::closest(&doc_id, usable.keys().copied())
                        .and_then(|c| usable.get(c.as_str()).cloned())
                }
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
    use crate::Corpus;
    use crate::model::RelPath;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../../examples/schema/plumb.toml");

    fn corpus(files: Vec<(String, String)>) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for (p, s) in files {
            c.insert_file(RelPath::new(&p).unwrap(), &s);
        }
        c
    }

    /// Work recorded by the instrumented loops (crate::work) while validating `c`.
    fn work(c: &Corpus) -> (u64, super::Validation) {
        crate::work::take();
        let v = super::validate(c);
        (crate::work::take(), v)
    }

    /// Four times the input may cost at most 5× the counted work (linear is 4×, quadratic
    /// 16×). Deterministic: steps are counted, not timed.
    fn assert_linear(name: &str, small: u64, large: u64) {
        assert!(small > 0, "{name}: nothing counted");
        assert!(
            large <= small * 5,
            "{name}: work {small} → {large} for 4× the input ({:.1}×)",
            large as f64 / small as f64
        );
    }

    /// One cyclic component: `n` rules in a ring, each `requires` the next five.
    fn ring(n: usize) -> Corpus {
        corpus(
            (0..n)
                .map(|i| {
                    let refs: String = (1..=5)
                        .map(|k| format!("    - rule-r{:06}\n", (i + k) % n))
                        .collect();
                    (
                        format!("rules/r{i:06}.md"),
                        format!("---\nid: rule-r{i:06}\ntype: rule\ntitle: R\nrefs:\n  requires:\n{refs}---\n# R\n"),
                    )
                })
                .collect(),
        )
    }

    /// FR-018b: the cycle path (SCC, disallowed references, example BFS, `related`) does work
    /// linear in the component (review round 2 fix 1; replaces a wall-clock ratio test).
    #[test]
    fn cycle_reporting_work_is_linear() {
        let (small, v) = work(&ring(500));
        assert_eq!(v.result.findings.len(), 1);
        assert_eq!(v.result.findings[0].related.len(), 5 * 500);
        let (large, _) = work(&ring(2000));
        assert_linear("cycle", small, large);
    }

    /// One file with `n` sections, each `requires` the next section of the same file.
    fn sections(n: usize) -> Corpus {
        let mut s = String::from("---\nid: rule-big\ntype: rule\ntitle: T\n---\n# T\n");
        for i in 0..n {
            s.push_str(&format!(
                "\n## S{i}\n<!-- plumb:anchor s{i} -->\n<!-- plumb:requires rule-big#s{} -->\n",
                (i + 1) % n
            ));
        }
        corpus(vec![("rules/big.md".into(), s)])
    }

    /// Self-reference checks (graph build, reference rules, constraints) are not linear scans
    /// of the file's sections (review round 3 item B).
    #[test]
    fn sections_per_file_work_is_linear() {
        let (small, v) = work(&sections(500));
        // The sections form one ring: one cycle finding and nothing else.
        assert_eq!(v.result.findings.len(), 1, "{:#?}", v.result.findings);
        let (large, _) = work(&sections(2000));
        assert_linear("sections", small, large);
    }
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
