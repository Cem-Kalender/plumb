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
    assert_eq!(v["result"]["findings"].as_array().unwrap().len(), 34);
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

#[test]
fn non_utf8_content_is_file_encoding_and_exit_5() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("validate-clean"), dir.path());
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
    assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["complete"], false);
    let findings = v["result"]["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["rule"] == "file.encoding" && f["path"] == "rules/latin1.md"),
        "{}",
        out.stdout
    );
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
