//! Validation (US1): every rule over the parsed corpus, findings sorted, hints attached last
//! (FR-009–FR-013b, FR-018a/b; research R14).

pub mod acks;
pub mod constraints;
pub mod cycles;
pub mod escalations;
pub mod fields;
pub mod finding;
pub mod generated;
pub mod markers;
pub mod names;
pub mod numbering;
pub mod path_roots;
pub mod paths;
pub mod refs;
pub mod suggest;
pub mod superseded;
pub mod terms;

use std::collections::BTreeMap;

use serde::Serialize;

use self::finding::{Finding, Issue, RuleCode, sort_findings};
use crate::graph::CycleComponent;
use crate::model::RelPath;
use crate::{Corpus, InputError, InputErrorKind, Parsed, hints};

/// How a finding's suggestion is computed once the finding list is final (Principle I: hints
/// never influence which findings exist). Large candidate sets (all IDs, the anchors of a file)
/// are named, not copied, and indexed once per validation.
#[derive(Clone, Debug)]
pub enum Hint {
    None,
    /// The closest of these candidates (R14; small sets from plumb.toml).
    Closest {
        value: String,
        candidates: Vec<String>,
    },
    /// The closest anchor of document `doc_id` for an unknown anchor, written `<doc_id>#<a>`.
    ClosestAnchor {
        doc_id: String,
        anchor: String,
    },
    /// A suggestion that is computed exactly (corrected format, rename command).
    Exact(String),
    /// 012 FR-052: the first of these (in order) that is acceptable in the slot.
    FirstOf(Vec<String>),
    /// The closest document ID for an unknown target, written as `<id>#<anchor>` when that is
    /// an acceptable target, otherwise as `<id>`.
    ClosestTarget {
        doc_id: String,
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
    /// 006 FR-006: corpus files holding only plumb's managed block and whitespace; skipped as
    /// plumb-owned (not documents, not counted in `files`).
    pub plumb_owned_files: usize,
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
    validate_parsed(corpus, &corpus.parse())
}

/// Validate a corpus that is already parsed (`parsed` must come from `corpus.parse()`), so
/// other commands (impact) can reuse the parse and graph.
pub fn validate_parsed(corpus: &Corpus, parsed: &Parsed) -> Validation {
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
            // Reported as `acks.malformed` / `escalations.malformed` findings below (still
            // exit 5: an input error).
            (InputErrorKind::Acks | InputErrorKind::Escalations, _) => {}
            _ => errors.push(e.clone()),
        }
    }
    for d in docs {
        pending.extend(d.findings.iter().cloned().map(Pending::plain));
    }
    fields::check(docs, schema, &mut pending);
    markers::check(docs, schema, &mut pending);
    // 012 FR-043, FR-044.
    generated::check_markers(corpus, docs, &mut pending);
    generated::check_unknown(corpus, &mut pending);
    refs::check(
        docs,
        schema,
        corpus.lock.as_ref(),
        &parsed.graph,
        &mut pending,
    );
    constraints::check(docs, schema, &parsed.graph, &mut pending);
    // 012 FR-052.
    superseded::check(parsed, schema, &mut pending);
    acks::check(corpus.acks.as_deref(), &mut pending);
    escalations::check(corpus.escalations.as_deref(), &mut pending);
    let cycles = parsed.graph.cycle_components(schema);
    cycles::check(docs, &cycles, &mut pending);
    terms::check(docs, &mut pending);
    terms::check_quiet(docs, schema, &mut pending);
    names::check_quiet(corpus, parsed, &mut pending);
    // The strict checks of numberings and paths share one scan (Principle VI, FR-044).
    let strict = crate::mentions::strict_findings(corpus, parsed);
    numbering::check(corpus, parsed, &strict, &mut pending);
    path_roots::check(corpus, &mut pending);
    paths::check(&strict, &mut pending);
    // 009 FR-007: every open draft entry of plumb.toml (path `plumb.toml`, always touched).
    if let Ok(path) = RelPath::new(crate::SCHEMA_FILE) {
        for d in &schema.drafts {
            pending.push(Pending::plain(
                Issue::new(
                    RuleCode::SchemaDraft,
                    d.line,
                    d.table.clone(),
                    d.question.clone(),
                    "decide, edit the table, then delete its draft line",
                )
                .at(&path),
            ));
        }
    }

    // Findings are final here; only now are hints computed and attached. Candidates come from
    // an index that yields only those within the hint distance, best first; each is checked
    // against the local rule for its slot (suggest.rs) and the first acceptable one is used.
    // Cost: O(log n) index lookups plus the near candidates per finding (research R14).
    let checker = suggest::Checker::new(docs, schema, &parsed.graph, &parsed.superseded);
    let mut ids: Option<hints::NearIndex> = None;
    let mut anchors: BTreeMap<String, hints::NearIndex> = BTreeMap::new();
    let mut findings: Vec<Finding> = pending
        .into_iter()
        .map(|p| {
            let fin = |s: &str| checker.finalize(&p.slot, s);
            let mut f = p.finding;
            f.suggestion = match &p.hint {
                Hint::None => None,
                Hint::Exact(s) => fin(s),
                Hint::FirstOf(c) => c.iter().find_map(|s| fin(s)),
                Hint::Closest { value, candidates } => {
                    hints::NearIndex::new(candidates.iter().cloned())
                        .near(value)
                        .into_iter()
                        .find_map(fin)
                }
                Hint::ClosestAnchor { doc_id, anchor } => anchors
                    .entry(doc_id.clone())
                    .or_insert_with(|| hints::NearIndex::new(checker.anchors_of(doc_id)))
                    .near(anchor)
                    .into_iter()
                    .find_map(|a| fin(&format!("{doc_id}#{a}"))),
                Hint::ClosestTarget { doc_id, anchor } => ids
                    .get_or_insert_with(|| hints::NearIndex::new(checker.ids()))
                    .near(doc_id)
                    .into_iter()
                    .find_map(|id| {
                        anchor
                            .as_ref()
                            .and_then(|a| fin(&format!("{id}#{a}")))
                            .or_else(|| fin(id))
                    }),
            };
            f
        })
        .collect();
    sort_findings(&mut findings);
    crate::escalations::annotate_findings(&mut findings, &crate::escalations::entries(corpus));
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
            plumb_owned_files: parsed.plumb_owned_files,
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

    /// Four times the input may cost at most 6× the counted work: linear is 4×, n·log n about
    /// 5× at these sizes, quadratic 16×. Deterministic: items touched are counted, not timed.
    fn assert_linear(name: &str, small: u64, large: u64) {
        eprintln!(
            "{name}: work {small} → {large} ({:.2}×)",
            large as f64 / small as f64
        );
        assert!(small > 0, "{name}: nothing counted");
        assert!(
            large <= small * 6,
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

    /// `n` files, each with a reference to an unknown ID (all IDs are candidates for the hint).
    fn unknown_targets(n: usize) -> Corpus {
        corpus(
            (0..n)
                .map(|i| {
                    (
                        format!("rules/r{i:06}.md"),
                        format!("---\nid: rule-r{i:06}\ntype: rule\ntitle: R\nrefs:\n  see-also:\n    - rule-q{i:06}\n---\n# R\n"),
                    )
                })
                .collect(),
        )
    }

    /// One file with `n` sections, each with a reference to an unknown anchor of that file.
    fn unknown_anchors(n: usize) -> Corpus {
        let mut s = String::from("---\nid: rule-big\ntype: rule\ntitle: T\n---\n# T\n");
        for i in 0..n {
            s.push_str(&format!(
                "\n## S{i}\n<!-- plumb:anchor s{i:06} -->\n<!-- plumb:see-also rule-big#t{i:06} -->\n"
            ));
        }
        corpus(vec![("rules/big.md".into(), s)])
    }

    /// Hint resolution examines candidates near the value only (review round 4, item 5).
    #[test]
    fn hint_resolution_work_is_linear() {
        let (small, v) = work(&unknown_targets(500));
        assert_eq!(v.result.findings.len(), 500);
        assert!(
            v.result
                .findings
                .iter()
                .all(|f| f.rule.as_str() == "ref.unknown-target")
        );
        let (large, _) = work(&unknown_targets(2000));
        assert_linear("unknown targets", small, large);
        let (small, v) = work(&unknown_anchors(500));
        assert_eq!(v.result.findings.len(), 500);
        assert!(v.result.findings.iter().all(|f| f.suggestion.is_some()));
        let (large, _) = work(&unknown_anchors(2000));
        assert_linear("unknown anchors", small, large);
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
