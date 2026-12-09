//! 008 T011 (US2; spec FR-010–FR-014, edge-case rows U1–U15, US2 acceptance scenarios;
//! contracts/cli.md "US2: unresolved paths"; contracts/syntax.md "US2: corpus domain"): one test
//! per row of the spec's US2 table, on the synthetic fixture `tests/fixtures/resolution-paths/`
//! (its `README.md` locates every row). Every expectation is written by hand from the spec table
//! and contracts, not from the implementation.
//!
//! M is `docs/missing.md`, F is `services/billing/docs/guide/invoicing.md`.

mod common;

use std::sync::OnceLock;

use plumb_core::Corpus;
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::model::RelPath;
use plumb_core::notlinks::{NotlinkRequest, notlink};
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const M: &str = "docs/missing.md";
const F: &str = "services/billing/docs/guide/invoicing.md";
const RETIRED: &str = "doc-missing#retired";
const TWICE: &str = "doc-missing#twice";

fn fixture() -> Corpus {
    common::load_fixture("resolution-paths")
}

/// The fixture under `variants/strict.toml` (`unresolved_paths = "finding"`).
fn strict() -> Corpus {
    let mut c = fixture();
    c.schema = parse_schema(
        &std::fs::read_to_string(
            common::fixture_dir("resolution-paths").join("variants/strict.toml"),
        )
        .unwrap(),
    )
    .unwrap();
    c
}

fn run(c: &Corpus, all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all,
        },
    );
    serde_json::to_value(&r.result).unwrap()
}

/// `plumb mentions --all` on the fixture, as JSON.
fn result() -> &'static Value {
    static R: OnceLock<Value> = OnceLock::new();
    R.get_or_init(|| run(&fixture(), true))
}

/// The unresolved path at `path:line:column` as (source, text, status, hint), if any.
fn unresolved_in(r: &Value, path: &str, line: u64, column: u64) -> Option<Value> {
    let found: Vec<&Value> = r["unresolved_paths"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|v| v["path"] == path && v["line"] == line && v["column"] == column)
                .collect()
        })
        .unwrap_or_default();
    assert!(found.len() <= 1, "{found:?}");
    found
        .first()
        .map(|v| json!([v["source"], v["text"], v["status"], v["hint"]]))
}

fn unresolved(path: &str, line: u64, column: u64) -> Option<Value> {
    unresolved_in(result(), path, line, column)
}

fn open(source: &str, text: &str, hint: Option<&str>) -> Option<Value> {
    Some(json!([source, text, "open", hint]))
}

/// Nothing at all at the position: no mention, no ambiguous or unresolved path.
fn nothing_at(path: &str, line: u64, column: u64) {
    let r = result();
    for member in ["entries", "ambiguous_paths", "unresolved_paths"] {
        if let Some(a) = r[member].as_array() {
            assert!(
                !a.iter()
                    .any(|v| v["path"] == path && v["line"] == line && v["column"] == column),
                "{member} has {path}:{line}:{column}"
            );
        }
    }
}

#[test]
fn u01_missing_file_is_unresolved_without_hint() {
    assert_eq!(
        unresolved(M, 11, 18),
        open(RETIRED, "docs/retired.md", None)
    );
    // The not-a-link command of contracts/cli.md.
    let u = result()["unresolved_paths"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["line"] == 11 && v["path"] == M)
        .unwrap();
    assert_eq!(
        u["notlink_command"],
        "plumb notlink doc-missing#retired path: --text docs/retired.md --reason '<why>'"
    );
}

#[test]
fn u02_excluded_file_reading_is_silent() {
    nothing_at(M, 13, 16);
}

#[test]
fn u03_path_outside_include_is_silent() {
    nothing_at(M, 14, 21);
}

#[test]
fn u04_path_leaving_the_root_is_silent() {
    nothing_at(F, 43, 24);
}

#[test]
fn u05_case_difference_is_unresolved_with_hint() {
    assert_eq!(
        unresolved(M, 15, 17),
        open(RETIRED, "Docs/Decisions.md", Some("docs/decisions.md"))
    );
}

#[test]
fn u06_decoded_percent_is_unresolved() {
    assert_eq!(unresolved(M, 16, 13), open(RETIRED, "100%25.md", None));
}

#[test]
fn u07_decoded_slash_names_nothing() {
    nothing_at(M, 17, 19);
}

#[test]
fn u08_dot_slash_reads_the_file_directory_only() {
    assert_eq!(
        unresolved(F, 44, 29),
        open(
            "doc-billing-invoicing#missing",
            "./docs/policies.md",
            Some("docs/policies.md")
        )
    );
}

#[test]
fn u09_two_occurrences_two_entries_one_record_dismisses_both() {
    assert_eq!(unresolved(M, 24, 8), open(TWICE, "docs/retired.md", None));
    assert_eq!(unresolved(M, 24, 32), open(TWICE, "docs/retired.md", None));
    let mut c = fixture();
    c.set_notlinks(
        "{\"plumb_notlinks\":1}\n{\"from\":\"doc-missing#twice\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"reason\":\"the log was retired on purpose\"}\n",
        true,
    );
    let r = run(&c, true);
    assert_eq!(
        unresolved_in(&r, M, 24, 8),
        Some(json!([TWICE, "docs/retired.md", "dismissed", null]))
    );
    assert_eq!(
        unresolved_in(&r, M, 24, 32),
        Some(json!([TWICE, "docs/retired.md", "dismissed", null]))
    );
    // The other section's occurrences have another key and stay open.
    assert_eq!(
        unresolved_in(&r, M, 11, 18),
        open(RETIRED, "docs/retired.md", None)
    );
    assert_eq!(r["counts"]["unresolved_dismissed"], 2);
    assert_eq!(r["counts"]["unresolved_paths"], 5);
    assert!(r["unused_notlinks"].as_array().unwrap().is_empty());
    // Without `all` the dismissed ones are not listed, but still counted.
    let r = run(&c, false);
    assert_eq!(unresolved_in(&r, M, 24, 8), None);
    assert_eq!(r["counts"]["unresolved_dismissed"], 2);
}

/// U10, replaced by 012 FR-033: the marker names `doc-policies`, no suffix match of
/// `docs/retired.md` (no candidate), so the path stays unresolved and the marker is
/// `not-a-candidate` with the path and no candidate.
#[test]
fn u10_marker_never_rescues_an_unresolved_path() {
    assert_eq!(
        unresolved(M, 19, 12),
        open(RETIRED, "docs/retired.md", None)
    );
    let unused: Vec<(String, u64, String, Value)> = result()["unused_markers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap().into(),
                u["line"].as_u64().unwrap(),
                u["reason"].as_str().unwrap().into(),
                u["paths"].clone(),
            )
        })
        .collect();
    assert!(
        unused.contains(&(
            M.into(),
            19,
            "not-a-candidate".into(),
            json!([{ "text": "docs/retired.md", "candidates": [] }])
        )),
        "{unused:?}"
    );
}

#[test]
fn u11_id_less_corpus_file_exists() {
    nothing_at(M, 18, 19);
}

#[test]
fn u12_file_without_usable_id_reports_nothing() {
    nothing_at("services/billing/docs/notes.md", 5, 18);
}

#[test]
fn u13_strict_unresolved_path_is_a_finding_and_cannot_be_recorded() {
    let c = strict();
    let v = validate(&c);
    let at: Vec<(String, u32, String)> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "path.unresolved")
        .map(|f| (f.path.as_str().to_string(), f.line, f.value.clone()))
        .collect();
    assert!(
        at.contains(&(M.into(), 11, "docs/retired.md".into())),
        "{at:?}"
    );
    let run = notlink(
        &c,
        &NotlinkRequest {
            from: RETIRED,
            to: "path:",
            text: "docs/retired.md",
            reason: "kept on purpose",
        },
    );
    assert_eq!(run.result.refused.unwrap().code, "notlink.strict-paths");
    assert!(run.text.is_none());
    // Listed without a not-a-link command, and a record is never applied.
    let mut c = strict();
    c.set_notlinks(
        "{\"plumb_notlinks\":1}\n{\"from\":\"doc-missing#retired\",\"to\":\"path:\",\"text\":\"docs/retired.md\",\"reason\":\"r\"}\n",
        true,
    );
    let r = run_all(&c);
    assert_eq!(
        unresolved_in(&r, M, 11, 18),
        open(RETIRED, "docs/retired.md", None)
    );
    assert!(
        r["unresolved_paths"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["notlink_command"].is_null())
    );
    assert_eq!(r["unused_notlinks"].as_array().unwrap().len(), 1);
}

fn run_all(c: &Corpus) -> Value {
    run(c, true)
}

#[test]
fn u14_strict_self_tie_is_path_ambiguous() {
    let v = validate(&strict());
    let at: Vec<(String, u32, String)> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "path.ambiguous")
        .map(|f| (f.path.as_str().to_string(), f.line, f.value.clone()))
        .collect();
    assert_eq!(
        at,
        [
            ("services/billing/CLAUDE.md".into(), 11, "CLAUDE.md".into()),
            ("services/billing/CLAUDE.md".into(), 13, "CLAUDE.md".into()),
            (F.into(), 16, "docs/guide/invoicing.md".into()),
        ]
    );
}

#[test]
fn u15_bare_number_with_include_all_is_unresolved() {
    let schema = std::fs::read_to_string(common::fixture_dir("resolution-paths/plumb.toml"))
        .unwrap()
        .replace("include = [\"**/*.md\"]", "include = [\"**\"]");
    let mut c = Corpus::new(parse_schema(&schema).unwrap());
    c.insert_file(
        RelPath::new("notes.md").unwrap(),
        "---\nid: doc-notes\ntype: doc\ntitle: Notes\n---\n# Notes\n\nSee `8.2` for limits.\n",
    );
    let r = run(&c, true);
    assert_eq!(
        unresolved_in(&r, "notes.md", 8, 6),
        open("doc-notes", "8.2", None)
    );
    // With `**/*.md` the reading `8.2` is outside the domain: silent.
    let mut c2 = Corpus::new(
        parse_schema(
            &std::fs::read_to_string(common::fixture_dir("resolution-paths/plumb.toml")).unwrap(),
        )
        .unwrap(),
    );
    c2.insert_file(
        RelPath::new("notes.md").unwrap(),
        "---\nid: doc-notes\ntype: doc\ntitle: Notes\n---\n# Notes\n\nSee `8.2` for limits.\n",
    );
    assert!(run(&c2, true).get("unresolved_paths").is_none());
}

/// The truth set is complete: the unresolved paths are exactly the `unresolved` rows of
/// `expected/outcomes.json`, with their source, text, status and hint, sorted; the counts follow.
#[test]
fn outcomes_json_lists_every_unresolved_path() {
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(
            common::fixture_dir("resolution-paths").join("expected/outcomes.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let mut want: Vec<Value> = want["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["outcome"] == "unresolved")
        .map(|r| {
            json!([
                r["file"],
                r["line"],
                r["column"],
                r["source"],
                r["text"],
                "open",
                r["hint"]
            ])
        })
        .collect();
    want.sort_by_key(|v| {
        (
            v[0].as_str().unwrap().to_string(),
            v[1].as_u64(),
            v[2].as_u64(),
        )
    });
    let got: Vec<Value> = result()["unresolved_paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            json!([
                v["path"],
                v["line"],
                v["column"],
                v["source"],
                v["text"],
                v["status"],
                v["hint"]
            ])
        })
        .collect();
    let mut sorted = got.clone();
    sorted.sort_by_key(|v| {
        (
            v[0].as_str().unwrap().to_string(),
            v[1].as_u64(),
            v[2].as_u64(),
        )
    });
    assert_eq!(got, sorted, "sorted by (path, line, column)");
    assert_eq!(got, want);
    assert_eq!(result()["counts"]["unresolved_paths"], 7);
    assert!(result()["counts"].get("unresolved_dismissed").is_none());
}

/// Acceptance scenario 4 and `expected/findings-strict.json`: with `"finding"` the `path.*`
/// findings are exactly the listed ones (every unresolved path and every self tie), and every
/// other finding is the main schema's; the main schema has no `path.*` finding.
#[test]
fn strict_findings_are_exactly_the_listed_ones() {
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(
            common::fixture_dir("resolution-paths").join("expected/findings-strict.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let want: Vec<Value> = want["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            json!([
                f["rule"],
                f["path"],
                f["line"],
                f["value"],
                f.get("suggestion").cloned().unwrap_or(Value::Null)
            ])
        })
        .collect();
    let paths = |c: &Corpus| -> (Vec<Value>, Vec<Value>) {
        let (mut p, mut o) = (Vec::new(), Vec::new());
        for f in validate(c).result.findings {
            let v = json!([
                f.rule.as_str(),
                f.path.as_str(),
                f.line,
                f.value,
                f.suggestion
            ]);
            if f.rule.as_str().starts_with("path.") {
                p.push(v);
            } else {
                o.push(v);
            }
        }
        (p, o)
    };
    let (strict_paths, strict_other) = paths(&strict());
    let (main_paths, main_other) = paths(&fixture());
    assert_eq!(strict_paths, want);
    assert!(main_paths.is_empty());
    assert_eq!(strict_other, main_other);
}

/// Schema errors of `[mentions] unresolved_paths` (`errors/`, `expected/schema-errors.json`),
/// and the accepted values.
#[test]
fn unresolved_paths_schema_values() {
    let root = common::fixture_dir("resolution-paths");
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected/schema-errors.json")).unwrap(),
    )
    .unwrap();
    let mut files: Vec<String> = std::fs::read_dir(root.join("errors"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let keys: Vec<String> = expected.as_object().unwrap().keys().cloned().collect();
    assert_eq!(files, keys);
    for file in files {
        let errors =
            parse_schema(&std::fs::read_to_string(root.join("errors").join(&file)).unwrap())
                .unwrap_err();
        let got: Vec<Value> = errors
            .iter()
            .map(|e| json!({"key": e.key, "code": e.code}))
            .collect();
        assert_eq!(Value::from(got), expected[&file], "{file}");
    }
    use plumb_core::schema::PathRule;
    assert_eq!(
        fixture().schema.mentions.unresolved_paths,
        PathRule::Advisory
    );
    assert_eq!(strict().schema.mentions.unresolved_paths, PathRule::Finding);
    let advisory = std::fs::read_to_string(root.join("plumb.toml"))
        .unwrap()
        .replace(
            "addresses = \"see-also\"",
            "addresses = \"see-also\"\nunresolved_paths = \"advisory\"",
        );
    assert_eq!(parse_schema(&advisory).unwrap(), fixture().schema);
}
