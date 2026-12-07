//! 002 US4 requirements (upstream view) against fixture corpora (T052). Every
//! `expected-requirements/*.json` is a hand-derived expectation (see the fixture's README); the
//! list of cases is read from disk so none can be forgotten.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::output::RequirementEntry;
use plumb_core::requirements::{RequirementsRequest, RequirementsResult, requirements};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ExpEntry {
    address: String,
    distance: u32,
    class: String,
    /// `<from> <type> <path>:<line>`.
    via: Vec<String>,
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ExpCycle {
    members: Vec<String>,
    example: String,
}

#[derive(Debug, Deserialize)]
struct ExpRefused {
    rule: String,
    value: String,
    suggestion: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Expected {
    target: String,
    soft: bool,
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    direct: Vec<ExpEntry>,
    #[serde(default)]
    transitive: Vec<ExpEntry>,
    #[serde(default)]
    soft_entries: Vec<ExpEntry>,
    #[serde(default)]
    cycles: Vec<ExpCycle>,
    refused: Option<ExpRefused>,
}

type Row = (String, u32, String, Vec<String>, Option<String>);

fn rows(have: &[RequirementEntry]) -> Vec<Row> {
    have.iter()
        .map(|e| {
            (
                e.address.to_string(),
                e.distance,
                e.class.as_str().to_string(),
                e.via
                    .iter()
                    .map(|v| format!("{} {} {}:{}", v.from, v.ref_type, v.path, v.line))
                    .collect(),
                e.text.clone(),
            )
        })
        .collect()
}

fn entries(name: &str, list: &str, want: &[ExpEntry], have: &[RequirementEntry]) {
    let w: Vec<Row> = want
        .iter()
        .map(|e| {
            (
                e.address.clone(),
                e.distance,
                e.class.clone(),
                e.via.clone(),
                e.text.clone(),
            )
        })
        .collect();
    assert_eq!(w, rows(have), "{name}: {list}");
}

fn chain(c: &plumb_core::graph::CycleComponent) -> String {
    let mut s = c
        .example
        .first()
        .map(|x| x.from.to_string())
        .unwrap_or_default();
    for step in &c.example {
        s.push_str(if step.kind == "contains" {
            " =contains=> "
        } else {
            " -> "
        });
        s.push_str(step.to.as_str());
    }
    s
}

fn check(name: &str, exp: &Expected, r: &RequirementsResult) {
    assert_eq!(r.target, exp.target, "{name}: target");
    assert_eq!(r.soft_requested, exp.soft, "{name}: soft_requested");
    match &exp.refused {
        Some(want) => {
            let got = r
                .refused
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: not refused"));
            assert_eq!(got.rule.as_str(), want.rule, "{name}: rule");
            assert_eq!(got.value, want.value, "{name}: value");
            assert_eq!(got.suggestion, want.suggestion, "{name}: suggestion");
            assert!(!got.fix.is_empty(), "{name}: a refusal always has a fix");
            assert!(
                r.items.is_empty()
                    && r.direct.is_empty()
                    && r.transitive.is_empty()
                    && r.soft.is_empty()
                    && r.cycles.is_empty(),
                "{name}: a refused query has no lists"
            );
        }
        None => {
            assert!(r.refused.is_none(), "{name}: refused: {:?}", r.refused);
            let items: Vec<String> = r.items.iter().map(ToString::to_string).collect();
            assert_eq!(items, exp.items, "{name}: items");
            entries(name, "direct", &exp.direct, &r.direct);
            entries(name, "transitive", &exp.transitive, &r.transitive);
            entries(name, "soft", &exp.soft_entries, &r.soft);
            let cycles: Vec<(Vec<String>, String)> = r
                .cycles
                .iter()
                .map(|c| {
                    (
                        c.members.iter().map(ToString::to_string).collect(),
                        chain(c),
                    )
                })
                .collect();
            let want: Vec<(Vec<String>, String)> = exp
                .cycles
                .iter()
                .map(|c| (c.members.clone(), c.example.clone()))
                .collect();
            assert_eq!(cycles, want, "{name}: cycles");
        }
    }
}

/// Every `<fixture>/expected-requirements/<case>.json`, sorted.
fn cases() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(fixture_dir("")).unwrap() {
        let dir = e.unwrap().path();
        let Ok(list) = std::fs::read_dir(dir.join("expected-requirements")) else {
            continue;
        };
        let fixture = dir.file_name().unwrap().to_str().unwrap().to_string();
        for c in list {
            let p = c.unwrap().path();
            out.push((
                fixture.clone(),
                p.file_name().unwrap().to_str().unwrap().to_string(),
            ));
        }
    }
    out.sort();
    out
}

fn run(fixture: &str, target: &str, soft: bool) -> RequirementsResult {
    let corpus = load_fixture(fixture);
    requirements(&corpus, &RequirementsRequest { target, soft }).result
}

#[test]
fn every_requirements_case_matches_its_expectation() {
    let cases = cases();
    assert!(
        cases.iter().filter(|(f, _)| f == "requirements").count() >= 8,
        "{cases:?}"
    );
    for (fixture, case) in cases {
        let text = std::fs::read_to_string(
            fixture_dir(&fixture)
                .join("expected-requirements")
                .join(&case),
        )
        .unwrap();
        let exp: Expected = serde_json::from_str(&text).unwrap();
        let got = run(&fixture, &exp.target, exp.soft);
        check(&format!("{fixture}/{case}"), &exp, &got);
    }
}

/// A file's path and its ID give the same result.
#[test]
fn path_and_id_give_the_same_result() {
    let by_path = run("requirements", "rules/terms.md", true);
    let by_id = run("requirements", "rule-terms", true);
    assert_eq!(rows(&by_path.direct), rows(&by_id.direct));
    assert_eq!(rows(&by_path.transitive), rows(&by_id.transitive));
    assert_eq!(rows(&by_path.soft), rows(&by_id.soft));
    assert_eq!(by_path.items, by_id.items);
}

/// Soft targets are listed only on request and never followed: without `--soft` nothing soft
/// appears anywhere, and with it the hard lists are unchanged.
#[test]
fn soft_only_on_request_and_not_followed() {
    let hard = run("requirements", "rule-terms#late", false);
    let soft = run("requirements", "rule-terms#late", true);
    assert!(hard.soft.is_empty() && !hard.soft_requested);
    assert!(soft.soft_requested && !soft.soft.is_empty());
    assert_eq!(rows(&hard.direct), rows(&soft.direct));
    assert_eq!(rows(&hard.transitive), rows(&soft.transitive));
    // `reg-act` is a soft target; its sections' requirements (reg-base#s1 via article-2) are
    // not reached through it: article-2 is reached only through #detail.
    assert!(
        soft.soft
            .iter()
            .all(|e| e.class.as_str() == "soft" && e.distance == 1)
    );
}

/// Text is given for distance-1 entries (hard and soft) and never for transitive ones.
#[test]
fn text_only_at_distance_one() {
    let r = run("requirements", "rules/terms.md", true);
    assert!(r.direct.iter().all(|e| e.text.is_some()));
    assert!(r.soft.iter().all(|e| e.text.is_some()));
    assert!(!r.transitive.is_empty());
    assert!(r.transitive.iter().all(|e| e.text.is_none()));
}

/// Eval S3: the regulation article that the standard term must respect is a direct requirement
/// with its current text.
#[test]
fn invoicing_standard_term_requires_article_3() {
    let r = run("invoicing", "rule-payment-terms#standard-term", false);
    assert!(r.refused.is_none());
    let items: Vec<&str> = r.items.iter().map(|a| a.as_str()).collect();
    assert_eq!(
        items,
        ["rule-payment-terms", "rule-payment-terms#standard-term"]
    );
    let direct: Vec<Row> = rows(&r.direct);
    assert_eq!(
        direct,
        [(
            "reg-late-payment-act#article-3".to_string(),
            1,
            "hard".to_string(),
            vec!["rule-payment-terms#standard-term requires rules/payment-terms.md:17".to_string()],
            Some(
                "## Article 3 — Maximum payment term\n<!-- plumb:anchor article-3 -->\n\nA payment term agreed between businesses shall not exceed 60 calendar days from the invoice\ndate. A longer term in a contract or in general terms and conditions is void.\n\n"
                    .to_string()
            ),
        )]
    );
}

/// Eval S5: `rule-retention#period` requires the retention article ("7 years").
#[test]
fn invoicing_retention_period_requires_article_2() {
    let r = run("invoicing", "rule-retention#period", false);
    let direct: Vec<Row> = rows(&r.direct);
    assert_eq!(
        direct,
        [(
            "reg-record-retention#article-2".to_string(),
            1,
            "hard".to_string(),
            vec!["rule-retention#period requires rules/retention.md:11".to_string()],
            Some(
                "## Article 2 — Retention period for invoices\n<!-- plumb:anchor article-2 -->\n\nEvery business shall keep copies of the invoices it issues and receives for 7 years from the end\nof the financial year in which they were issued.\n\n"
                    .to_string()
            ),
        )]
    );
    assert!(r.transitive.is_empty() && r.cycles.is_empty());
}

/// FR-027: a stale pair carries the direct requirements of its changed dependency with text.
/// Eval S5: `rule-retention#period` changes from 7 to 5 years; `proc-archiving#step-1` is stale
/// on it and lists `reg-record-retention#article-2`.
#[test]
fn stale_entry_lists_the_dependency_requirements() {
    let mut corpus = load_fixture("invoicing");
    let path = plumb_core::model::RelPath::new("rules/retention.md").unwrap();
    let text = corpus.files()[&path].replace("for 7 years", "for 5 years");
    corpus.insert_file(path, &text);
    let s = plumb_core::stale::stale(&corpus);
    let e = s
        .result
        .entries
        .iter()
        .find(|e| e.dependent.as_str() == "proc-archiving#step-1")
        .expect("step-1 is stale");
    assert_eq!(e.dependency.as_str(), "rule-retention#period");
    let reqs = rows(&e.requirements);
    assert_eq!(reqs.len(), 1, "{reqs:?}");
    assert_eq!(reqs[0].0, "reg-record-retention#article-2");
    assert_eq!(reqs[0].1, 1);
    assert!(reqs[0].4.as_deref().unwrap().contains("for 7 years"));
    // The same list as the requirements query's direct entries.
    let q = requirements(
        &corpus,
        &RequirementsRequest {
            target: "rule-retention#period",
            soft: false,
        },
    );
    assert_eq!(e.requirements, q.result.direct);
    // The completion check (lock refusal, stop hook) carries the same requirements.
    let c = plumb_core::completion::completion(&corpus);
    let u = c
        .unresolved
        .iter()
        .find(|u| u.dependent.as_str() == "proc-archiving#step-1")
        .unwrap();
    assert_eq!(u.requirements, e.requirements);
}

/// A stale pair on a deleted dependency has no requirements (nothing to read them from).
#[test]
fn deleted_dependency_has_no_requirements() {
    let corpus = load_fixture("invoicing");
    let mut c = corpus.clone();
    let path = plumb_core::model::RelPath::new("rules/retention.md").unwrap();
    let text =
        corpus.files()[&path].replace("<!-- plumb:anchor period -->", "<!-- plumb:anchor term -->");
    c.insert_file(path, &text);
    let s = plumb_core::stale::stale(&c);
    let e = s
        .result
        .entries
        .iter()
        .find(|e| e.dependency.as_str() == "rule-retention#period")
        .expect("pair on the deleted section");
    assert_eq!(e.current_fp, plumb_core::stale::DELETED);
    assert!(e.requirements.is_empty());
}

/// 003 T009: with the default reference filter (`class:hard`, research R6) requirements results do
/// not change. Every graph address of every fixture that existed before 003 (the 003 fixtures
/// `mentions-*`, `coverage-*` and `nist-slice*` are not part of the regression), with and
/// without `--soft`. One line per address: a digest of both JSON results. The snapshot was
/// recorded with the code before the filter was introduced (003 phase 1) and must stay
/// byte-identical; a changed line names the fixture and address to inspect.
#[test]
fn default_filter_keeps_every_requirements_result() {
    let mut out = String::new();
    for (name, corpus) in common::corpora_with_schema() {
        // 004: the view fixtures are not part of this regression either.
        if [
            // 006 US5: the numbering fixtures are not part of this regression.
            "numbering",
            "mentions-",
            "coverage-",
            "nist-slice",
            "terms/mentions",
            "view-",
            // 006: its fixtures are not part of this regression either.
            "instruction-files",
            "managed-block-broken",
            "new-root-dir",
            "onboarding",
            "review-apply",
            "entries",
            // 007: neither are its fixtures.
            "register-precision",
            // 008: nor are its fixtures.
            "resolution-",
            // 010: nor are its fixtures.
            "semantic-",
        ]
        .iter()
        .any(|p| name.starts_with(p))
        {
            continue;
        }
        let parsed = corpus.parse();
        let addrs: Vec<String> = parsed.graph.addresses().map(|a| a.to_string()).collect();
        for a in addrs {
            let mut both = String::new();
            for soft in [false, true] {
                let r = requirements(&corpus, &RequirementsRequest { target: &a, soft });
                // 003: the advisory `mentions` list and the constant `covers` (US4) are not part
                // of the regression (T009 covers the reference filter; SC-007's test covers
                // mentions).
                let mut v = serde_json::to_value(&r.result).unwrap();
                v.as_object_mut().unwrap().remove("mentions");
                v.as_object_mut().unwrap().remove("covers");
                both.push_str(&serde_json::to_string(&v).unwrap());
                both.push('\n');
            }
            let digest = blake3::hash(both.as_bytes()).to_hex();
            out.push_str(&format!("{name} {a} {}\n", &digest[..16]));
        }
    }
    insta::assert_snapshot!("requirements_all_fixtures_default_filter", out);
}
