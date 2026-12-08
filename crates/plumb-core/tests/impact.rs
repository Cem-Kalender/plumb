//! US2 impact against fixture corpora (T050). Every `expected-impact/*.json` under a fixture is
//! a hand-derived expectation (see the fixture's README); the list of cases is read from disk so
//! none can be forgotten.

mod common;

use common::{fixture_dir, load_fixture};
use plumb_core::impact::{ImpactEntry, ImpactRequest, ImpactResult, impact};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct ExpEntry {
    address: String,
    distance: u32,
    class: String,
    via: Vec<String>,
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
    changed: Vec<String>,
    #[serde(default)]
    direct: Vec<ExpEntry>,
    #[serde(default)]
    transitive: Vec<ExpEntry>,
    #[serde(default)]
    soft_entries: Vec<ExpEntry>,
    #[serde(default)]
    cycles: Vec<ExpCycle>,
    refused: Option<ExpRefused>,
    validation_findings: Option<usize>,
}

fn entries(name: &str, list: &str, want: &[ExpEntry], have: &[ImpactEntry]) {
    let w: Vec<(String, u32, String, Vec<String>)> = want
        .iter()
        .map(|e| {
            (
                e.address.clone(),
                e.distance,
                e.class.clone(),
                e.via.clone(),
            )
        })
        .collect();
    let h: Vec<(String, u32, String, Vec<String>)> = have
        .iter()
        .map(|e| {
            (
                e.address.to_string(),
                e.distance,
                e.class.to_string(),
                e.via
                    .iter()
                    .map(|l| format!("{}:{}", l.path, l.line))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(w, h, "{name}: {list}");
}

/// `a -> b` for a reference step, `a =contains=> b` for containment (same as the cycle finding).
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

fn check(name: &str, exp: &Expected, r: &ImpactResult) {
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
                r.changed.is_empty()
                    && r.direct.is_empty()
                    && r.transitive.is_empty()
                    && r.soft.is_empty()
                    && r.cycles.is_empty(),
                "{name}: a refused impact has no lists"
            );
        }
        None => {
            assert!(r.refused.is_none(), "{name}: refused: {:?}", r.refused);
            let changed: Vec<String> = r.changed.iter().map(ToString::to_string).collect();
            assert_eq!(changed, exp.changed, "{name}: changed");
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
            if let Some(n) = exp.validation_findings {
                assert_eq!(r.validation_findings, n, "{name}: validation_findings");
            }
        }
    }
}

/// Every `<fixture>/expected-impact/<case>.json`, sorted.
fn cases() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(fixture_dir("")).unwrap() {
        let dir = e.unwrap().path();
        let Ok(list) = std::fs::read_dir(dir.join("expected-impact")) else {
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

#[test]
fn every_impact_case_matches_its_expectation() {
    let cases = cases();
    for fixture in ["impact-graph", "impact-errors", "impact-cycles"] {
        assert!(
            cases.iter().any(|(f, _)| f == fixture),
            "no cases for {fixture}"
        );
    }
    for (fixture, case) in cases {
        let corpus = load_fixture(&fixture);
        let text =
            std::fs::read_to_string(fixture_dir(&fixture).join("expected-impact").join(&case))
                .unwrap();
        let exp: Expected = serde_json::from_str(&text).unwrap();
        let got = impact(
            &corpus,
            &ImpactRequest {
                target: &exp.target,
                soft: exp.soft,
            },
        );
        check(&format!("{fixture}/{case}"), &exp, &got.result);
    }
}

/// Story 2 scenario 6: the path of a file gives the same result as its ID.
#[test]
fn path_and_id_give_the_same_result() {
    let corpus = load_fixture("impact-graph");
    let by = |t: &str| {
        let mut r = impact(
            &corpus,
            &ImpactRequest {
                target: t,
                soft: true,
            },
        )
        .result;
        r.target = String::new();
        serde_json::to_string(&r).unwrap()
    };
    assert_eq!(by("rule-payment-terms"), by("rules/payment-terms.md"));
}

/// FR-015/FR-017: changed items (the target, its enclosing sections, its file) are never
/// listed as dependents, and each dependent is listed once (FR-018).
#[test]
fn changed_items_are_not_dependents_and_entries_are_unique() {
    for (fixture, target) in [
        ("impact-graph", "rule-payment-terms#grace-period"),
        ("impact-graph", "reg-late-payment#article-4"),
        ("impact-cycles", "rule-a"),
        ("impact-cycles", "rule-x#s"),
    ] {
        let r = impact(
            &load_fixture(fixture),
            &ImpactRequest { target, soft: true },
        )
        .result;
        let mut seen = std::collections::BTreeSet::new();
        for e in r.direct.iter().chain(&r.transitive).chain(&r.soft) {
            assert!(!r.changed.contains(&e.address), "{target}: {}", e.address);
            assert!(
                seen.insert(e.address.clone()),
                "{target}: {} twice",
                e.address
            );
        }
        assert!(r.direct.iter().all(|e| e.distance == 1));
        assert!(r.transitive.iter().all(|e| e.distance >= 2));
    }
}

/// An impact on a clean corpus is complete and reports no validation findings; on a corpus with
/// findings it says how many (their references may be missing from the graph).
#[test]
fn validation_findings_are_counted() {
    let clean = impact(
        &load_fixture("impact-graph"),
        &ImpactRequest {
            target: "rule-payment-terms",
            soft: false,
        },
    );
    assert!(clean.complete);
    assert_eq!(clean.result.validation_findings, 0);
    let broken = impact(
        &load_fixture("impact-errors"),
        &ImpactRequest {
            target: "rule-payment-terms",
            soft: false,
        },
    );
    assert_eq!(broken.result.validation_findings, 5);
}

/// 003 T009: with the default reference filter (`class:hard`, research R6) impact results do
/// not change. Every graph address of every fixture that existed before 003 (the 003 fixtures
/// `mentions-*`, `coverage-*` and `nist-slice*` are not part of the regression), with and
/// without `--soft`. One line per address: a digest of both JSON results. The snapshot was
/// recorded with the code before the filter was introduced (003 phase 1) and must stay
/// byte-identical; a changed line names the fixture and address to inspect.
#[test]
fn default_filter_keeps_every_impact_result() {
    let mut out = String::new();
    for (name, corpus) in common::corpora_with_schema() {
        // 004: the view fixtures are not part of this 001 regression either.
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
                let r = impact(&corpus, &ImpactRequest { target: &a, soft });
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
    insta::assert_snapshot!("impact_all_fixtures_default_filter", out);
}
