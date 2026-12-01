//! `plumb validate` through the CLI layer (T037): exit codes 0, 1, 3 and 5, the JSON envelope,
//! and `file.encoding` for content that is not UTF-8 (only discovery can see that).

mod common;

use common::{fixture_dir, generated_broken_corpus, run_cli};
use plumb::fs::WalkdirLister;

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

#[test]
fn clean_corpus_exits_0() {
    let out = run_cli(
        &["validate"],
        &fixture_dir("validate-clean"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

#[test]
fn findings_exit_1_with_json_envelope() {
    let out = run_cli(
        &["--format", "json", "validate"],
        &fixture_dir("validate-broken"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1, "{}", out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["plumb_format"], 1);
    assert_eq!(v["command"], "validate");
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["findings"].as_array().unwrap().len(), 36);
    assert_eq!(v["result"]["counts"]["anchor.duplicate"], 2);
    let findings = v["result"]["findings"].as_array().unwrap();
    for f in findings {
        for key in ["rule", "path", "line", "value", "message", "fix", "related"] {
            assert!(f.get(key).is_some(), "finding lacks `{key}`: {f}");
        }
    }
    // `suggestion` is present only when there is one (contracts/output-json.md).
    assert!(findings.iter().any(|f| f["suggestion"] == "rule-base"));
    assert!(
        findings
            .iter()
            .any(|f| f["rule"] == "ref.self" && f.get("suggestion").is_none())
    );
}

#[test]
fn text_output_lists_findings() {
    let out = run_cli(
        &["validate"],
        &fixture_dir("validate-broken"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("procedures/refs.md:14: ref.unknown-target: "),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("(did you mean `rule-base`?)"),
        "{}",
        out.stdout
    );
}

#[test]
fn schema_error_exits_3() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plumb.toml"),
        "schema_version = 1\n[doc_types.rule]\n",
    )
    .unwrap();
    let out = run_cli(
        &["--format", "json", "validate"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    assert!(!v["errors"].as_array().unwrap().is_empty());
}

/// 003 T005: a `[mentions]` schema error is a schema error like any other: exit 3, the
/// hand-written error in the JSON envelope.
#[test]
fn mentions_schema_error_exits_3() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        fixture_dir("mentions-schema-errors/reserved-name").join("plumb.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    let out = run_cli(
        &["--format", "json", "validate"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let errors = v["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["code"], "reserved-name");
    assert_eq!(errors[0]["key"], "ref_types.mention");
    assert_eq!(
        errors[0]["message"],
        "`mention` is reserved for mention markers"
    );
    let text = run_cli(&["validate"], dir.path(), &WalkdirLister, None);
    assert_eq!(text.code, 3);
}

/// T029: `file.encoding` asserted exactly, like every other code. A non-UTF-8 file cannot sit
/// in a git-committed fixture comfortably, so the test builds it: the validate-broken corpus
/// plus one Latin-1 file. The full finding list must be the fixture's hand-written
/// expectations plus exactly one hand-written `file.encoding` finding.
#[test]
fn non_utf8_content_is_file_encoding_and_exit_5() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("validate-broken"), dir.path());
    std::fs::write(
        dir.path().join("rules/latin1.md"),
        b"---\nid: rule-x\n\xe9t\xe9\n---\n",
    )
    .unwrap();
    let out = run_cli(
        &["--format", "json", "validate"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    // Input errors (5) take precedence over findings (1).
    assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let key = |f: &serde_json::Value| {
        (
            f["path"].as_str().unwrap().to_string(),
            f["line"].as_u64().unwrap(),
            f["rule"].as_str().unwrap().to_string(),
            f["value"].as_str().unwrap().to_string(),
            f.get("suggestion")
                .and_then(|s| s.as_str())
                .map(str::to_string),
        )
    };
    let expected_text =
        std::fs::read_to_string(fixture_dir("validate-broken").join("expected-errors.json"))
            .unwrap();
    let expected: Vec<serde_json::Value> = serde_json::from_str(&expected_text).unwrap();
    let mut want: Vec<_> = expected.iter().map(key).collect();
    // Hand-written: no position inside unreadable content, so line 1 and an empty value.
    want.push((
        "rules/latin1.md".into(),
        1,
        "file.encoding".into(),
        String::new(),
        None,
    ));
    want.sort();
    let mut have: Vec<_> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(key)
        .collect();
    have.sort();
    assert_eq!(have, want);
    let enc = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule"] == "file.encoding")
        .unwrap();
    assert_eq!(enc["message"], "file content is not valid UTF-8");
    assert_eq!(enc["related"], serde_json::json!([]));
}

/// SC-001 end to end: the CLI on a generated broken corpus reports exactly the manifest.
#[test]
fn generated_broken_matches_manifest_via_cli() {
    let dir = generated_broken_corpus(3, 1000);
    let out = run_cli(
        &["--format", "json", "validate"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1, "{}", out.stderr);
    let manifest: Vec<plumb_fixtures::Expected> =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("manifest.json")).unwrap())
            .unwrap();
    let (missing, unexpected) = plumb_fixtures::compare(&manifest, &out.stdout);
    assert!(
        missing.is_empty() && unexpected.is_empty(),
        "missing: {missing:#?}\nunexpected: {unexpected:#?}"
    );
}

// ---- 009: draft entries (spec FR-007, US1-3, US1-5; contracts/schema-toml.md) -------------

/// `tests/fixtures/draft-schema/base/` with `drafts/plumb.toml` (four draft entries) in place.
fn draft_schema() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("draft-schema/base"), dir.path());
    std::fs::copy(
        fixture_dir("draft-schema/drafts/plumb.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    dir
}

const DRAFT_FIX: &str = "decide, edit the table, then delete its draft line";

fn draft_line(line: u32, question: &str, table: &str) -> String {
    format!("plumb.toml:{line}: schema.draft: {question} [{table}] — fix: {DRAFT_FIX}\n")
}

/// The decided schema has no draft finding; each draft entry is one `schema.draft` finding with
/// the key's line, the table as value and the question as message.
#[test]
fn draft_entries_are_findings() {
    let base = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("draft-schema/base"), base.path());
    let out = run_cli(&["validate"], base.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stdout);

    let dir = draft_schema();
    let out = run_cli(&["validate"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        [
            draft_line(6, "Confirm the scope of the knowledge base.", "corpus"),
            draft_line(29, "Say when a document is a rule.", "doc_types.rule"),
            draft_line(
                34,
                "Say what the title records.",
                "doc_types.rule.fields.title"
            ),
            draft_line(75, "Keep see-also or remove it.", "ref_types.see-also"),
            "plumb validate: 4 findings in 2 files\n".to_string(),
        ]
        .concat()
    );

    let out = run_cli(
        &["validate", "--format", "json"],
        dir.path(),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let f = |line: u32, value: &str, message: &str| {
        serde_json::json!({
            "rule": "schema.draft",
            "path": "plumb.toml",
            "line": line,
            "value": value,
            "message": message,
            "fix": DRAFT_FIX,
            "related": [],
            "escalation_question": null
        })
    };
    assert_eq!(
        v["result"]["findings"],
        serde_json::json!([
            f(6, "corpus", "Confirm the scope of the knowledge base."),
            f(29, "doc_types.rule", "Say when a document is a rule."),
            f(
                34,
                "doc_types.rule.fields.title",
                "Say what the title records."
            ),
            f(75, "ref_types.see-also", "Keep see-also or remove it."),
        ])
    );
    assert_eq!(
        v["result"]["counts"],
        serde_json::json!({"schema.draft": 4})
    );
    assert_eq!(v["complete"], true);
}

/// US1-5: removing one draft line removes exactly that finding; only the lines of the draft
/// keys below it shift.
#[test]
fn removing_a_draft_line_removes_its_finding() {
    let dir = draft_schema();
    let path = dir.path().join("plumb.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    let removed = text.replacen("draft = \"Say when a document is a rule.\"\n", "", 1);
    assert_ne!(removed, text);
    std::fs::write(&path, removed).unwrap();
    let out = run_cli(&["validate"], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        [
            draft_line(6, "Confirm the scope of the knowledge base.", "corpus"),
            draft_line(
                33,
                "Say what the title records.",
                "doc_types.rule.fields.title"
            ),
            draft_line(74, "Keep see-also or remove it.", "ref_types.see-also"),
            "plumb validate: 3 findings in 2 files\n".to_string(),
        ]
        .concat()
    );
}

/// contracts/schema-toml.md: an empty or whitespace-only `draft` (or one that is not a string)
/// is a schema error `invalid-value` at `<table>.draft` (exit 3).
#[test]
fn empty_draft_is_a_schema_error() {
    for (bad, key) in [
        ("draft = \"\"", "corpus.draft"),
        ("draft = \"   \"", "corpus.draft"),
        ("draft = 3", "corpus.draft"),
    ] {
        let dir = draft_schema();
        let path = dir.path().join("plumb.toml");
        let text = std::fs::read_to_string(&path).unwrap().replacen(
            "draft = \"Confirm the scope of the knowledge base.\"",
            bad,
            1,
        );
        std::fs::write(&path, text).unwrap();
        let out = run_cli(
            &["validate", "--format", "json"],
            dir.path(),
            &WalkdirLister,
            None,
        );
        assert_eq!(out.code, 3, "{bad}: {}", out.stdout);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["errors"].as_array().unwrap().len(), 1, "{bad}: {v}");
        assert_eq!(v["errors"][0]["key"], key);
        assert_eq!(v["errors"][0]["code"], "invalid-value");
    }
}
