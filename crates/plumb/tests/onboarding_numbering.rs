//! 006 T053: onboarding acceptance for numberings (spec US5, SC-003, SC-005). The synthetic
//! onboarding fixture (`tests/fixtures/onboarding/`, research R15) declares the numberings `adr`,
//! `b-policies` and `b-procedures`; its hand-written truth set lists every undefined citation
//! (`expected/undefined.json`) and every defined `B` citation with the register it resolves to
//! (`expected/b-numbering.json`).

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

fn onboarding() -> std::path::PathBuf {
    fixture_dir("onboarding")
}

fn json(args: &[&str], root: &Path) -> (i32, Value) {
    let mut full = vec!["--format", "json"];
    full.extend_from_slice(args);
    let o = run_cli(&full, root, &WalkdirLister, Some(1));
    let v = serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", o.stdout));
    (o.code, v)
}

fn read_json(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(onboarding().join(rel)).unwrap()).unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &t);
        } else {
            std::fs::copy(&p, &t).unwrap();
        }
    }
}

/// A temporary copy of the onboarding fixture whose `plumb.toml` is `edit(plumb.toml)`.
fn copy_with_schema(edit: impl Fn(&str) -> String) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&onboarding(), dir.path());
    let schema = std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
    std::fs::write(dir.path().join("plumb.toml"), edit(&schema)).unwrap();
    dir
}

/// The schema without its `[numberings.*]` tables (they are the last tables of the file).
fn without_numberings(schema: &str) -> String {
    let at = schema.find("\n[numberings.").expect("numberings declared");
    format!("{}\n", schema[..at].trim_end())
}

/// The fixture declares the three numberings its README names, and they define keys without
/// a finding: no duplicate key, no unknown register.
#[test]
fn onboarding_declares_its_numberings() {
    let schema = std::fs::read_to_string(onboarding().join("plumb.toml")).unwrap();
    let s = plumb_core::schema::parse_schema(&schema).unwrap();
    let names: Vec<&str> = s.numberings.keys().map(String::as_str).collect();
    assert_eq!(names, ["adr", "b-policies", "b-procedures"]);
    let (code, v) = json(&["validate"], &onboarding());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["findings"], serde_json::json!([]));
}

/// Invariance (FR-034): advisory citations change no exit code. Every command exits as it does
/// for the same corpus without numberings.
#[test]
fn advisory_citations_change_no_exit_code() {
    let plain = copy_with_schema(without_numberings);
    for args in [
        &["validate"][..],
        &["stale"],
        &["lock", "--check"],
        &["status"],
        &["mentions", "--all"],
    ] {
        let (with, _) = json(args, &onboarding());
        let (without, _) = json(args, plain.path());
        assert_eq!(with, without, "{args:?}");
    }
}

/// SC-005: exactly the planted undefined citations are reported (`ADR-7a` is no citation; every
/// defined citation is not in the list).
#[test]
#[ignore = "needs T056/T057 (citations in mentions, `undefined` in the mentions result)"]
fn undefined_citations_match_the_truth_set() {
    let (code, v) = json(&["mentions", "--all"], &onboarding());
    assert_eq!(code, 0);
    let got: Vec<Value> = v["result"]["undefined"]
        .as_array()
        .expect("`undefined` in the mentions result")
        .iter()
        .map(|u| {
            let mut u = u.clone();
            let o = u.as_object_mut().unwrap();
            assert!(o.remove("notlink_command").is_some(), "{u}");
            u
        })
        .collect();
    assert_eq!(Value::Array(got), read_json("expected/undefined.json"));
}

/// SC-003: every defined `B` citation is a `key` mention of the register its numbering's scope
/// selects (a policy's `B1` the policy register's, a procedure's the procedure register's).
#[test]
#[ignore = "needs T056/T057 (`key` mentions)"]
fn b_citations_resolve_per_scope() {
    let (code, v) = json(&["mentions", "--all"], &onboarding());
    assert_eq!(code, 0);
    let is_b_key = |t: &str| {
        t.strip_prefix('B')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut got: Vec<Value> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key" && is_b_key(m["text"].as_str().unwrap()))
        .map(|m| {
            let path = m["path"].as_str().unwrap();
            let numbering = if path.starts_with("policies/") {
                "b-policies"
            } else {
                assert!(path.starts_with("procedures/"), "{m}");
                "b-procedures"
            };
            let target = m["target"].as_str().unwrap();
            serde_json::json!({
                "path": path,
                "line": m["line"],
                "column": m["column"],
                "source": m["source"],
                "numbering": numbering,
                "key": m["text"],
                "target": target.split('#').next().unwrap(),
            })
        })
        .collect();
    got.sort_by_key(|m| {
        (
            m["path"].as_str().unwrap().to_string(),
            m["line"].as_u64(),
            m["column"].as_u64(),
        )
    });
    assert_eq!(Value::Array(got), read_json("expected/b-numbering.json"));
}

/// FR-034: with `undefined = "finding"` on every numbering, `validate` exits 1 with exactly one
/// `citation.undefined` finding per planted undefined citation (validate never reads
/// `plumb.notlinks`).
#[test]
#[ignore = "needs T056 (`citation.undefined` findings)"]
fn strict_numberings_make_exactly_those_findings() {
    let strict = copy_with_schema(|s| {
        s.replace(
            "pattern = \"ADR-[1-9][0-9]*\"\n",
            "pattern = \"ADR-[1-9][0-9]*\"\nundefined = \"finding\"\n",
        )
        .replace(
            "pattern = \"B[1-9][0-9]*\"\n",
            "pattern = \"B[1-9][0-9]*\"\nundefined = \"finding\"\n",
        )
    });
    let schema = std::fs::read_to_string(strict.path().join("plumb.toml")).unwrap();
    assert_eq!(schema.matches("undefined = \"finding\"").count(), 3);
    let (code, v) = json(&["validate"], strict.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<(String, u64, String, String)> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
                f["rule"].as_str().unwrap().to_string(),
                f["value"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let mut want: Vec<(String, u64, String, String)> = read_json("expected/undefined.json")
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap().to_string(),
                u["line"].as_u64().unwrap(),
                "citation.undefined".to_string(),
                u["key"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    want.sort();
    assert_eq!(got, want);
}
