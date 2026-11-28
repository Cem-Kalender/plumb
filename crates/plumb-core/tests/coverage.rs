//! 003 US2 coverage (T041) against fixture corpora. Every expectation is written by hand: the
//! invoicing Q4 shape (spec US2 scenario 1), `tests/fixtures/coverage-containment/expected/`
//! (T040; read from disk so no case is forgotten), the four NIST cov-* shapes in
//! `tests/fixtures/nist-slice/expected/coverage.json` (T016), field conditions, kinds, the counts
//! invariant and the refusals.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::coverage::{
    Condition, CoverageRequest, CoverageResult, Direction, NodeKind, Op, RefusalRule, coverage,
    coverage_or_refused, invalid_selector,
};
use plumb_core::graph::CycleStep;
use serde::Deserialize;

/// The arguments after `plumb coverage` as a request (contracts/cli.md), with `covered` set so
/// witnesses can be checked. A test helper: the CLI's own parsing is tested in `cli_coverage.rs`.
fn request(args: &[&str]) -> CoverageRequest {
    let mut r = CoverageRequest {
        covered: true,
        ..CoverageRequest::default()
    };
    let mut via = Vec::new();
    let mut it = args.iter();
    let types = |v: &str| -> Vec<String> {
        v.split(',')
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect()
    };
    let kind = |v: &str| match v {
        "file" => NodeKind::File,
        "section" => NodeKind::Section,
        "any" => NodeKind::Any,
        other => panic!("kind {other}"),
    };
    while let Some(a) = it.next() {
        if *a == "--covered" {
            continue;
        }
        let v = *it.next().expect("option value");
        match *a {
            "--from" => r.from.doc_types = types(v),
            "--to" => r.to.doc_types = types(v),
            "--from-kind" => r.from.kind = kind(v),
            "--to-kind" => r.to.kind = kind(v),
            "--from-where" => r.from.where_.push(Condition::parse(v).expect("condition")),
            "--to-where" => r.to.where_.push(Condition::parse(v).expect("condition")),
            "--via" => via.push(v.to_string()),
            "--direction" => {
                r.direction = match v {
                    "upstream" => Direction::Upstream,
                    "downstream" => Direction::Downstream,
                    other => panic!("direction {other}"),
                }
            }
            "--max-depth" => r.max_depth = Some(v.parse().unwrap()),
            other => panic!("option {other}"),
        }
    }
    if !via.is_empty() {
        r.via = via;
    }
    r
}

/// Run a query; assert the data-model.md `CoverageResult` invariants on every result.
fn run(fixture: &str, args: &[&str]) -> CoverageResult {
    let c = coverage(&load_fixture(fixture), &request(args));
    let r = c.result;
    assert!(r.refused.is_none(), "{fixture} {args:?}: {:?}", r.refused);
    assert_eq!(
        r.covered_count + r.uncovered_count,
        r.from_count,
        "{args:?}"
    );
    assert_eq!(r.uncovered.len(), r.uncovered_count, "{args:?}");
    let covered = r.covered.as_ref().expect("covered requested");
    assert_eq!(covered.len(), r.covered_count, "{args:?}");
    assert!(r.uncovered.windows(2).all(|w| w[0].address < w[1].address));
    assert!(covered.windows(2).all(|w| w[0].address < w[1].address));
    assert_eq!(r.covers, "declared");
    for e in covered {
        // The witness is never in the X node's own document; the path starts at the X node or
        // a node of its document and ends at the witness, with `distance` references.
        assert_ne!(e.witness.doc_id(), e.address.doc_id(), "{args:?}");
        assert!(e.distance >= 1);
        let refs = e.witness_path.iter().filter(|s| s.kind == "ref").count();
        assert_eq!(refs as u32, e.distance, "{args:?} {}", e.address);
    }
    r
}

fn uncovered(r: &CoverageResult) -> Vec<String> {
    r.uncovered.iter().map(|e| e.address.to_string()).collect()
}

fn covered(r: &CoverageResult) -> Vec<String> {
    r.covered
        .as_ref()
        .unwrap()
        .iter()
        .map(|e| e.address.to_string())
        .collect()
}

fn step_text(s: &CycleStep) -> String {
    match s.kind {
        "contains" => format!("{} contains {}", s.from, s.to),
        _ => format!(
            "{} -{}-> {} ({}:{})",
            s.from,
            s.ref_type.as_deref().unwrap(),
            s.to,
            s.path.as_ref().unwrap(),
            s.line.unwrap()
        ),
    }
}

/// Spec US2 scenario 1 (invoicing Q4 shape): procedure sections with no upstream path over
/// `class:hard` to any regulation node. 14 procedure sections (archiving 2, credit-note 2,
/// customer-onboarding 3, dunning 3, invoice-approval 2, invoice-issuing 2); 10 regulation nodes
/// (3 files, 7 articles). Every other step requires a rule section that requires a regulation
/// article.
#[test]
fn invoicing_procedure_steps_without_a_regulation() {
    let r = run(
        "invoicing",
        &[
            "--from",
            "procedure",
            "--from-kind",
            "section",
            "--to",
            "regulation",
        ],
    );
    assert_eq!(
        uncovered(&r),
        [
            "proc-credit-note#step-2",
            "proc-dunning#step-3",
            "proc-invoice-issuing#step-2"
        ]
    );
    assert_eq!(
        (r.from_count, r.to_count, r.covered_count, r.uncovered_count),
        (14, 10, 11, 3)
    );
    let lines: Vec<(String, String, u32)> = r
        .uncovered
        .iter()
        .map(|e| (e.path.to_string(), e.doc_type.clone().unwrap(), e.line))
        .collect();
    assert_eq!(
        lines,
        [
            (
                "procedures/credit-note.md".to_string(),
                "procedure".to_string(),
                19
            ),
            (
                "procedures/dunning.md".to_string(),
                "procedure".to_string(),
                32
            ),
            (
                "procedures/invoice-issuing.md".to_string(),
                "procedure".to_string(),
                19
            ),
        ]
    );
    assert!(r.uncovered.iter().all(|e| e.kind == "section"));
    // proc-dunning#step-2 requires rule-late-interest#rate, which requires article 4.
    let step2 = r
        .covered
        .as_ref()
        .unwrap()
        .iter()
        .find(|e| e.address.as_str() == "proc-dunning#step-2")
        .unwrap();
    assert_eq!(step2.witness.as_str(), "reg-late-payment-act#article-4");
    assert_eq!(step2.distance, 2);
    let path: Vec<String> = step2.witness_path.iter().map(step_text).collect();
    assert_eq!(
        path,
        [
            "proc-dunning#step-2 -requires-> rule-late-interest#rate (procedures/dunning.md:26)",
            "rule-late-interest#rate -requires-> reg-late-payment-act#article-4 (rules/late-interest.md:14)"
        ]
    );
    assert_eq!(r.graph_findings, 0);
}

#[derive(Debug, Deserialize)]
struct ExpCovered {
    address: String,
    witness: String,
    distance: u32,
    path: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Expected {
    args: Vec<String>,
    from_count: usize,
    to_count: usize,
    uncovered: Vec<String>,
    covered: Vec<ExpCovered>,
}

/// T040: every expectation of `coverage-containment`.
#[test]
fn containment_fixture_expectations() {
    let dir = fixture_dir("coverage-containment").join("expected");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    assert!(names.len() >= 11, "{names:?}");
    for p in names {
        let e: Expected = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let args: Vec<&str> = e.args.iter().map(String::as_str).collect();
        let r = run("coverage-containment", &args);
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(
            (r.from_count, r.to_count),
            (e.from_count, e.to_count),
            "{name}"
        );
        assert_eq!(uncovered(&r), e.uncovered, "{name}");
        let got: Vec<(String, String, u32, Vec<String>)> = r
            .covered
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c.address.to_string(),
                    c.witness.to_string(),
                    c.distance,
                    c.witness_path.iter().map(step_text).collect(),
                )
            })
            .collect();
        let want: Vec<(String, String, u32, Vec<String>)> = e
            .covered
            .into_iter()
            .map(|c| (c.address, c.witness, c.distance, c.path))
            .collect();
        assert_eq!(got, want, "{name}");
    }
}

#[derive(Debug, Deserialize)]
struct NistCall {
    args: Vec<String>,
    from_count: usize,
    to_count: usize,
    covered: Vec<String>,
    uncovered: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct NistQuestion {
    answer: Vec<String>,
    calls: Vec<NistCall>,
}

/// T016/T041: the four NIST cov-* shapes on `nist-slice`, each call and the combined answer
/// (spec US2 scenario 3; the two-call answers use `--covered`, assumptions in spec.md).
#[test]
fn nist_cov_shapes() {
    let text =
        std::fs::read_to_string(fixture_dir("nist-slice").join("expected/coverage.json")).unwrap();
    let questions: std::collections::BTreeMap<String, NistQuestion> =
        serde_json::from_str(&text).unwrap();
    assert_eq!(questions.len(), 4);
    for (name, q) in questions {
        let mut results = Vec::new();
        for (i, call) in q.calls.iter().enumerate() {
            let args: Vec<&str> = call.args.iter().map(String::as_str).collect();
            let r = run("nist-slice", &args);
            assert_eq!(
                (r.from_count, r.to_count),
                (call.from_count, call.to_count),
                "{name} call {}",
                i + 1
            );
            assert_eq!(covered(&r), call.covered, "{name} call {}", i + 1);
            assert_eq!(uncovered(&r), call.uncovered, "{name} call {}", i + 1);
            results.push(r);
        }
        let answer: Vec<String> = match name.as_str() {
            "cov-controls-never-related" => uncovered(&results[0]),
            "cov-enh-baseline-without-base" => {
                let mut all: Vec<String> = results.iter().flat_map(uncovered).collect();
                all.sort();
                all.dedup();
                all
            }
            "cov-high-controls-no-high-enh" => covered(&results[0])
                .into_iter()
                .filter(|a| uncovered(&results[1]).contains(a))
                .collect(),
            "cov-isolated-controls" => uncovered(&results[0])
                .into_iter()
                .filter(|a| uncovered(&results[1]).contains(a))
                .collect(),
            other => panic!("unknown question {other}"),
        };
        assert_eq!(answer, q.answer, "{name}");
    }
}

/// FR-015: `=` / `!=` on a scalar, a list (membership) and a missing field (never `=`, always
/// `!=`); sections inherit their file's fields; all conditions must hold. coverage-containment:
/// need-a tags [alpha, beta], active; need-b [beta], active; need-c no tags, withdrawn; need-d
/// [gamma], active.
#[test]
fn field_conditions() {
    let x = |wheres: &[&str], kind: &str| -> Vec<String> {
        let mut args = vec!["--from", "need", "--from-kind", kind, "--to", "src"];
        for w in wheres {
            args.extend(["--from-where", w]);
        }
        let r = run("coverage-containment", &args);
        let mut all = uncovered(&r);
        all.extend(covered(&r));
        all.sort();
        assert_eq!(all.len(), r.from_count);
        all
    };
    assert_eq!(x(&["tags=beta"], "file"), ["need-a", "need-b"]);
    assert_eq!(x(&["tags!=beta"], "file"), ["need-c", "need-d"]);
    assert_eq!(x(&["tags=alpha"], "file"), ["need-a"]);
    assert_eq!(x(&["status=withdrawn"], "file"), ["need-c"]);
    assert_eq!(
        x(&["status!=withdrawn"], "file"),
        ["need-a", "need-b", "need-d"]
    );
    assert_eq!(x(&["tags=gamma", "status=active"], "file"), ["need-d"]);
    assert_eq!(
        x(&["tags=gamma", "status=withdrawn"], "file"),
        [] as [&str; 0]
    );
    // Byte-exact: no case folding, no trimming.
    assert_eq!(x(&["status=Active"], "file"), [] as [&str; 0]);
    assert_eq!(
        x(&["tags=beta"], "section"),
        [
            "need-a#s1",
            "need-a#s1a",
            "need-a#s2",
            "need-a#s3",
            "need-b#s1"
        ]
    );
    // No condition: nothing excluded (withdrawn included).
    assert_eq!(x(&[], "file"), ["need-a", "need-b", "need-c", "need-d"]);
}

/// Node kinds and type lists: 12 need nodes (4 files, 8 sections); the empty type list selects
/// all 25 nodes; two types are a union.
#[test]
fn kinds_and_type_lists() {
    let count = |args: &[&str]| run("coverage-containment", args).from_count;
    assert_eq!(count(&["--from", "need", "--to", "src"]), 12);
    assert_eq!(
        count(&["--from", "need", "--from-kind", "any", "--to", "src"]),
        12
    );
    assert_eq!(
        count(&["--from", "need", "--from-kind", "file", "--to", "src"]),
        4
    );
    assert_eq!(
        count(&["--from", "need", "--from-kind", "section", "--to", "src"]),
        8
    );
    assert_eq!(count(&["--from", "", "--to", "src"]), 25);
    assert_eq!(count(&["--from", "mid,src", "--to", "src"]), 13);
    assert_eq!(count(&["--from", "src,mid,src", "--to", "src"]), 13);
    let r = run(
        "coverage-containment",
        &["--from", "src,mid,src", "--to", "need"],
    );
    assert_eq!(r.request.from.doc_types, ["mid", "src"]);
    assert_eq!(r.request.via, ["class:hard"]);
    assert_eq!(r.request.via_types, ["requires"]);
    let r = run(
        "coverage-containment",
        &[
            "--from",
            "need",
            "--to",
            "src",
            "--via",
            "relates",
            "--via",
            "class:hard",
            "--via",
            "relates",
        ],
    );
    assert_eq!(r.request.via, ["class:hard", "relates"]);
    assert_eq!(r.request.via_types, ["relates", "requires"]);
}

/// FR-017: unknown document type, reference type or field, with the closest name as
/// suggestion; an empty field name or a condition without `=` is `invalid-selector`.
#[test]
fn refusals() {
    let refused = |args: &[&str]| {
        let c = coverage(&load_fixture("coverage-containment"), &request(args));
        let r = c.result;
        assert_eq!((r.from_count, r.to_count, r.covered_count), (0, 0, 0));
        assert!(r.uncovered.is_empty());
        assert_eq!(r.covered.as_ref().map(Vec::len), Some(0));
        r.refused.expect("refused")
    };
    let r = refused(&["--from", "nedd", "--to", "src"]);
    assert_eq!(r.rule, RefusalRule::UnknownDocType);
    assert_eq!(
        (r.value.as_str(), r.suggestion.as_deref()),
        ("nedd", Some("need"))
    );
    let r = refused(&["--from", "need", "--to", "srcs,mid"]);
    assert_eq!(r.rule, RefusalRule::UnknownDocType);
    assert_eq!(
        (r.value.as_str(), r.suggestion.as_deref()),
        ("srcs", Some("src"))
    );
    let r = refused(&["--from", "need", "--to", "src", "--via", "relate"]);
    assert_eq!(r.rule, RefusalRule::UnknownRefType);
    assert_eq!(
        (r.value.as_str(), r.suggestion.as_deref()),
        ("relate", Some("relates"))
    );
    // An unknown reference type is 001's `ref.unknown-type`, as in every command.
    assert_eq!(serde_json::to_value(r.rule).unwrap(), "ref.unknown-type");
    let r = refused(&["--from", "need", "--to", "src", "--via", "class:hrd"]);
    assert_eq!(r.rule, RefusalRule::UnknownRefType);
    assert_eq!(r.suggestion.as_deref(), Some("class:hard"));
    let r = refused(&[
        "--from",
        "need",
        "--from-where",
        "stauts=active",
        "--to",
        "src",
    ]);
    assert_eq!(r.rule, RefusalRule::UnknownField);
    assert_eq!(
        (r.value.as_str(), r.suggestion.as_deref()),
        ("stauts", Some("status"))
    );
    // `status` is declared, but not by `mid`: refused, no close field of `mid`.
    let r = refused(&[
        "--from",
        "mid",
        "--from-where",
        "status=active",
        "--to",
        "src",
    ]);
    assert_eq!(r.rule, RefusalRule::UnknownField);
    assert_eq!((r.value.as_str(), r.suggestion), ("status", None));
    // Any type declares it: accepted with no type selected.
    assert!(
        coverage(
            &load_fixture("coverage-containment"),
            &request(&["--from", "", "--from-where", "status=active", "--to", "src"])
        )
        .result
        .refused
        .is_none()
    );
    let r = refused(&["--from", "need", "--to", "src", "--to-where", "=active"]);
    assert_eq!(r.rule, RefusalRule::InvalidSelector);
    assert_eq!(r.value, "=active");
    // Without `=` the CLI cannot form a condition; the core refuses it with the same rule.
    assert_eq!(Condition::parse("status"), None);
    let c = coverage_or_refused(
        &load_fixture("coverage-containment"),
        &request(&["--from", "need", "--to", "src"]),
        Some(invalid_selector("status")),
    );
    let r = c.result.refused.unwrap();
    assert_eq!(
        (r.rule, r.value.as_str()),
        (RefusalRule::InvalidSelector, "status")
    );
    assert!(!r.fix.is_empty() && !r.message.is_empty());
}

/// contracts/cli.md: the first `!=` splits, else the first `=`; a value may contain `=`.
#[test]
fn condition_parsing() {
    let c = |f: &str, op, v: &str| {
        Some(Condition {
            field: f.into(),
            op,
            value: v.into(),
        })
    };
    assert_eq!(Condition::parse("a=b"), c("a", Op::Eq, "b"));
    assert_eq!(Condition::parse("a!=b"), c("a", Op::Ne, "b"));
    assert_eq!(Condition::parse("a=b=c"), c("a", Op::Eq, "b=c"));
    assert_eq!(Condition::parse("a!=b=c"), c("a", Op::Ne, "b=c"));
    assert_eq!(Condition::parse("a="), c("a", Op::Eq, ""));
    assert_eq!(Condition::parse("=b"), c("", Op::Eq, "b"));
    assert_eq!(Condition::parse("ab"), None);
}

/// Spec US2 scenario 7 / FR-019: a corpus with findings is computed on the graph as built and
/// counts what is missing from it (impact-errors: as impact's `graph_findings`).
#[test]
fn graph_findings_are_counted() {
    let corpus = load_fixture("impact-errors");
    let r = coverage(&corpus, &request(&["--from", "", "--to", ""])).result;
    assert!(r.refused.is_none());
    let impact = plumb_core::impact::impact(
        &corpus,
        &plumb_core::impact::ImpactRequest {
            target: r
                .uncovered
                .first()
                .map_or_else(
                    || r.covered.as_ref().unwrap()[0].address.to_string(),
                    |e| e.address.to_string(),
                )
                .as_str(),
            soft: false,
        },
    );
    assert!(r.graph_findings > 0);
    assert_eq!(r.graph_findings, impact.result.graph_findings);
}

/// 004 T014: the field-condition match is public for `[view] exclude` (research R7) with 003's
/// meaning: `=` equals or a list contains; a missing field never satisfies `=` and always `!=`.
#[test]
fn condition_matches_fields() {
    use std::collections::BTreeMap;

    use plumb_core::coverage::Condition;
    use plumb_core::export::FieldValue;
    let fields: BTreeMap<String, FieldValue> = [
        ("status".to_string(), FieldValue::One("withdrawn".into())),
        (
            "tags".to_string(),
            FieldValue::Many(vec!["a".into(), "core".into()]),
        ),
    ]
    .into_iter()
    .collect();
    let c = |t: &str| Condition::parse(t).unwrap();
    assert!(c("status=withdrawn").matches_fields(&fields));
    assert!(!c("status!=withdrawn").matches_fields(&fields));
    assert!(!c("status=active").matches_fields(&fields));
    assert!(c("tags=core").matches_fields(&fields));
    assert!(!c("tags=cor").matches_fields(&fields));
    assert!(!c("missing=x").matches_fields(&fields));
    assert!(c("missing!=x").matches_fields(&fields));
}
