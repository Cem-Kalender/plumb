//! 008 US4 (spec FR-030–FR-033, US4 acceptance scenarios) through the CLI, on the synthetic
//! `tests/fixtures/resolution-titles` fixture: `mentions --all` JSON against the hand-written
//! truth set and the text output (golden), the must-fail scenario (an undefined key in a code
//! span with `undefined = "finding"` is `citation.undefined` and `lock` refuses; `see ADR-12` in
//! a code span is no mention), and the `guide` lines.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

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

/// A temporary copy of the fixture with `variants/<name>.toml` (`plumb`: its own schema).
fn variant(name: &str) -> tempfile::TempDir {
    let src = fixture_dir("resolution-titles");
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&src, dir.path());
    if name != "plumb" {
        std::fs::copy(
            src.join(format!("variants/{name}.toml")),
            dir.path().join("plumb.toml"),
        )
        .unwrap();
    }
    dir
}

fn text(args: &[&str], root: &Path) -> (i32, String) {
    let o = run_cli(args, root, &WalkdirLister, Some(1));
    (o.code, format!("{}{}", o.stdout, o.stderr))
}

fn json_of(args: &[&str], root: &Path) -> (i32, Value) {
    let mut full = vec!["--format", "json"];
    full.extend_from_slice(args);
    let o = run_cli(&full, root, &WalkdirLister, Some(1));
    let v =
        serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}{}", o.stdout, o.stderr));
    (o.code, v)
}

fn expected(rel: &str) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("resolution-titles").join("expected").join(rel))
            .unwrap(),
    )
    .unwrap()
}

/// `mentions --all` lists exactly the truth set's mentions and ambiguous names, per variant.
#[test]
fn mentions_json_equals_the_truth_set() {
    let outcomes = expected("outcomes.json");
    let names = expected("ambiguous-names.json");
    for v in ["plumb", "no-spans", "none"] {
        let dir = variant(v);
        let (code, out) = json_of(&["mentions", "--all"], dir.path());
        assert_eq!(code, 0, "{v}: {out}");
        let r = &out["result"];
        let mut want: Vec<(String, u64, u64, String, String)> = outcomes
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| {
                let o = i[v].as_object()?;
                Some((
                    i["file"].as_str()?.into(),
                    i["line"].as_u64()?,
                    i["column"].as_u64()?,
                    o["kind"].as_str()?.into(),
                    o["target"].as_str()?.into(),
                ))
            })
            .collect();
        want.sort();
        let got: Vec<(String, u64, u64, String, String)> = r["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["path"].as_str().unwrap().into(),
                    e["line"].as_u64().unwrap(),
                    e["column"].as_u64().unwrap(),
                    e["kind"].as_str().unwrap().into(),
                    e["target"].as_str().unwrap().into(),
                )
            })
            .collect();
        assert_eq!(got, want, "{v}");
        let want_names = if v == "none" {
            &names["none"]
        } else {
            &names["plumb"]
        };
        assert_eq!(&r["ambiguous_names"], want_names, "{v}");
    }
}

/// The text output of `plumb mentions` (unlinked mentions, ambiguous names and keys).
#[test]
fn mentions_text_golden() {
    let dir = variant("plumb");
    let (code, out) = text(&["mentions"], dir.path());
    assert_eq!(code, 0, "{out}");
    insta::assert_snapshot!("resolution_titles_mentions_text", out);
}

/// Acceptance scenario 4 (must fail): with `code_spans = true` and `undefined = "finding"` on
/// `adr`, `` `ADR-404` `` is `citation.undefined` and `lock` refuses; `` `see ADR-12` `` is no
/// mention.
#[test]
fn undefined_key_in_a_code_span_blocks_the_lock() {
    let dir = variant("plumb");
    let root = dir.path();
    let schema = std::fs::read_to_string(root.join("plumb.toml")).unwrap();
    let from = "registers = [\"register-decisions\"]\nforms = [\"heading\"]\n";
    assert!(schema.contains(from));
    std::fs::write(
        root.join("plumb.toml"),
        schema.replacen(from, &format!("{from}undefined = \"finding\"\n"), 1),
    )
    .unwrap();
    std::fs::write(
        root.join("notes/strict.md"),
        "---\nid: note-strict\ntype: note\ntitle: Strict\n---\n# Strict\n\n\
         We cite `ADR-404` here.\nDo not write `see ADR-12`.\n",
    )
    .unwrap();
    let (code, out) = json_of(&["validate"], root);
    assert_eq!(code, 1, "{out}");
    let findings: Vec<(String, String, u64, String)> = out["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["rule"].as_str().unwrap().into(),
                f["path"].as_str().unwrap().into(),
                f["line"].as_u64().unwrap(),
                f["value"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        findings,
        [(
            "citation.undefined".to_string(),
            "notes/strict.md".to_string(),
            8,
            "ADR-404".to_string()
        )]
    );
    let (code, out) = text(&["lock"], root);
    assert_ne!(code, 0, "{out}");
    assert!(!root.join("plumb.lock").exists(), "{out}");
    let (_, m) = json_of(&["mentions", "--all"], root);
    assert!(
        m["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["path"] != "notes/strict.md"),
        "{m}"
    );
}

/// contracts/cli.md "Guide text": `section title` among the mention kinds and the code-span
/// sentence, only with the keys.
#[test]
fn guide_lines() {
    let span =
        "A code span that holds exactly an ID, a key, a name or a term counts as text naming it.";
    for (v, titles, spans) in [
        ("plumb", true, true),
        ("no-spans", true, false),
        ("none", false, false),
    ] {
        let dir = variant(v);
        let (code, out) = text(&["guide"], dir.path());
        assert_eq!(code, 0, "{v}: {out}");
        let g = std::fs::read_to_string(dir.path().join(".claude/skills/plumb/SKILL.md")).unwrap();
        assert_eq!(
            g.contains("a document, section, configured name, section title or numbered key"),
            titles,
            "{v}"
        );
        assert_eq!(g.contains(span), spans, "{v}");
    }
}
