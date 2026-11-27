//! 003 US3 `plumb ref-profile` (T054; FR-021–FR-024; contracts/cli.md, output-json.md,
//! syntax.md). Every expected output is written by hand from the fixtures
//! (tests/fixtures/nist-slice/README.md and its `expected/`, nist-slice-wrong-enhances/README.md)
//! and the contracts.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// Every file under `dir`, path → bytes.
fn tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

const FORBID: &str = "(observed by plumb ref-profile).";

/// The text of a forbid suggestion over `enhances` (contracts/syntax.md key order).
fn forbid_block(from: &str, to: &str) -> String {
    format!(
        "[[constraints]]\ndescription = \"No document of type {from} has a reference of type enhances to a document of type {to} {FORBID}\"\nfrom = \"{from}\"\nto = \"{to}\"\nselector = \"enhances\"\nforbid = true\n"
    )
}

/// Acceptance 1 (contracts/cli.md "ref-profile text output"): `control -> control 2` with
/// both wrong links as examples; the five forbid suggestions of `enhances` on this fixture.
fn wrong_enhances_text() -> String {
    let mut s = String::from(
        "enhances (hard): 16 references
  control -> control  2  (1 document; per control 0..2)
    controls/qx/qx-17.md:14  ctl-qx-17 -> ctl-qx-18
    controls/qx/qx-17.md:15  ctl-qx-17 -> ctl-qx-19
  enhancement -> control  14  (14 documents; per enhancement 1..1)  constraints: \"Every enhancement enhances exactly one control (at least one).\", \"Every enhancement enhances exactly one control (at most one).\"
    controls/qx/qx-17-1.md:11  enh-qx-17-1 -> ctl-qx-17
    controls/qx/qx-17-2.md:11  enh-qx-17-2 -> ctl-qx-17
    controls/qx/qx-17-3.md:11  enh-qx-17-3 -> ctl-qx-17
Suggested constraints (copy into plumb.toml if they state your intent; never applied by plumb):
",
    );
    for (from, to) in [
        ("control", "enhancement"),
        ("control", "family"),
        ("enhancement", "enhancement"),
        ("enhancement", "family"),
        ("family", "control"),
    ] {
        s.push_str(&forbid_block(from, to));
    }
    s.push_str("plumb ref-profile: 1 reference type, 5 suggested constraints\n");
    s
}

#[test]
fn text_golden_wrong_enhances() {
    let out = plumb(
        &["ref-profile", "--ref-type", "enhances"],
        &fixture_dir("nist-slice-wrong-enhances"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stderr, "");
    let (got, want) = (out.stdout, wrong_enhances_text());
    for (i, (a, b)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(a, b, "line {}", i + 1);
    }
    assert_eq!(got, want);
}

fn suggestion_json(from: &str, to: &str) -> String {
    let description = format!(
        "No document of type {from} has a reference of type enhances to a document of type {to} {FORBID}"
    );
    let toml = forbid_block(from, to)
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!(
        r#"      {{
        "rule": "forbid",
        "ref_type": "enhances",
        "from": "{from}",
        "to": "{to}",
        "description": "{description}",
        "toml": "{toml}"
      }}"#
    )
}

/// The JSON golden (003 contracts/output-json.md `ProfileResult`, data-model.md key order).
fn wrong_enhances_json() -> String {
    let suggestions: Vec<String> = [
        ("control", "enhancement"),
        ("control", "family"),
        ("enhancement", "enhancement"),
        ("enhancement", "family"),
        ("family", "control"),
    ]
    .iter()
    .map(|(f, t)| suggestion_json(f, t))
    .collect();
    format!(
        r#"{{
  "plumb_format": 1,
  "command": "ref-profile",
  "complete": true,
  "result": {{
    "ref_types": [
      {{
        "ref_type": "enhances",
        "class": "hard",
        "total": 16,
        "pairs": [
          {{
            "from_type": "control",
            "to_type": "control",
            "count": 2,
            "sources": 1,
            "per_document": {{
              "min": 0,
              "max": 2
            }},
            "by_kind": {{
              "file_to_file": 2,
              "file_to_section": 0,
              "section_to_file": 0,
              "section_to_section": 0
            }},
            "examples": [
              {{
                "from": "ctl-qx-17",
                "to": "ctl-qx-18",
                "path": "controls/qx/qx-17.md",
                "line": 14
              }},
              {{
                "from": "ctl-qx-17",
                "to": "ctl-qx-19",
                "path": "controls/qx/qx-17.md",
                "line": 15
              }}
            ],
            "constraints": []
          }},
          {{
            "from_type": "enhancement",
            "to_type": "control",
            "count": 14,
            "sources": 14,
            "per_document": {{
              "min": 1,
              "max": 1
            }},
            "by_kind": {{
              "file_to_file": 14,
              "file_to_section": 0,
              "section_to_file": 0,
              "section_to_section": 0
            }},
            "examples": [
              {{
                "from": "enh-qx-17-1",
                "to": "ctl-qx-17",
                "path": "controls/qx/qx-17-1.md",
                "line": 11
              }},
              {{
                "from": "enh-qx-17-2",
                "to": "ctl-qx-17",
                "path": "controls/qx/qx-17-2.md",
                "line": 11
              }},
              {{
                "from": "enh-qx-17-3",
                "to": "ctl-qx-17",
                "path": "controls/qx/qx-17-3.md",
                "line": 11
              }}
            ],
            "constraints": [
              "Every enhancement enhances exactly one control (at least one).",
              "Every enhancement enhances exactly one control (at most one)."
            ]
          }}
        ]
      }}
    ],
    "suggestions": [
{}
    ],
    "graph_findings": 0,
    "refused": null
  }},
  "errors": []
}}
"#,
        suggestions.join(",\n")
    )
}

#[test]
fn json_golden_wrong_enhances() {
    let out = plumb(
        &["--format", "json", "ref-profile", "--ref-type", "enhances"],
        &fixture_dir("nist-slice-wrong-enhances"),
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let (got, want) = (out.stdout, wrong_enhances_json());
    for (i, (a, b)) in got.lines().zip(want.lines()).enumerate() {
        assert_eq!(a, b, "line {}", i + 1);
    }
    assert_eq!(got, want);
}

/// The whole profile of the clean slice equals the hand-written `expected/`.
#[test]
fn json_clean_slice_equals_expected() {
    let dir = fixture_dir("nist-slice");
    let out = plumb(&["--format", "json", "ref-profile"], &dir);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    let read = |f: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join("expected").join(f)).unwrap())
            .unwrap()
    };
    assert_eq!(v["result"]["ref_types"], read("profile.json")["ref_types"]);
    assert_eq!(v["result"]["suggestions"], read("suggestions.json"));
    assert_eq!(v["complete"], json!(true));
}

/// FR-024: exit 1 with the closest name; nothing computed.
#[test]
fn unknown_ref_type_is_refused() {
    let dir = fixture_dir("nist-slice");
    let out = plumb(&["ref-profile", "--ref-type", "enhance"], &dir);
    assert_eq!(out.code, 1, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        "error: ref.unknown-type: no reference type `enhance` in the schema [enhance] — fix: pass a reference type of the schema: enhances, incorporated-into, part-of, related (did you mean `enhances`?)
plumb ref-profile: reference type `enhance` refused
"
    );
    let out = plumb(
        &["--format", "json", "ref-profile", "--ref-type", "enhance"],
        &dir,
    );
    assert_eq!(out.code, 1);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["result"],
        json!({
            "ref_types": [],
            "suggestions": [],
            "graph_findings": 0,
            "refused": {
                "rule": "ref.unknown-type",
                "value": "enhance",
                "message": "no reference type `enhance` in the schema",
                "fix": "pass a reference type of the schema: enhances, incorporated-into, part-of, related",
                "suggestion": "enhances"
            }
        })
    );
}

/// Acceptance 5 / FR-024: the run writes nothing; `plumb.toml` keeps its bytes.
#[test]
fn writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("nist-slice"), dir.path());
    let before = tree(dir.path());
    for args in [
        &["ref-profile"][..],
        &["--format", "json", "ref-profile"],
        &["ref-profile", "--ref-type", "related"],
        &["ref-profile", "--ref-type", "nope"],
    ] {
        plumb(args, dir.path());
    }
    assert_eq!(tree(dir.path()), before);
}

/// Acceptance 3 and the eval acceptance shape through the CLI (quickstart.md §3): the
/// suggestions of the clean slice, copied into the schema of the clean slice, keep validate
/// clean; copied into the slice with the two wrong links, validate reports exactly those two
/// links as `constraint.forbid` at the references.
#[test]
fn copied_suggestions_catch_the_wrong_links() {
    let out = plumb(
        &["--format", "json", "ref-profile"],
        &fixture_dir("nist-slice"),
    );
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    let blocks: String = v["result"]["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| format!("\n{}", s["toml"].as_str().unwrap()))
        .collect();
    for (fixture, want) in [
        ("nist-slice", vec![]),
        (
            "nist-slice-wrong-enhances",
            vec![
                ("controls/qx/qx-17.md", 14, "ctl-qx-18"),
                ("controls/qx/qx-17.md", 15, "ctl-qx-19"),
            ],
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&fixture_dir(fixture), dir.path());
        let before = plumb(&["--format", "json", "validate"], dir.path());
        assert_eq!(before.code, 0, "{fixture}: {}", before.stdout);
        let toml = dir.path().join("plumb.toml");
        let mut text = std::fs::read_to_string(&toml).unwrap();
        text.push_str(&blocks);
        std::fs::write(&toml, text).unwrap();
        let out = plumb(&["--format", "json", "validate"], dir.path());
        let r: Value = serde_json::from_str(&out.stdout).unwrap();
        let got: Vec<(String, u64, String)> = r["result"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                assert_eq!(f["rule"], "constraint.forbid", "{fixture}: {f}");
                (
                    f["path"].as_str().unwrap().to_string(),
                    f["line"].as_u64().unwrap(),
                    f["value"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let want: Vec<(String, u64, String)> = want
            .into_iter()
            .map(|(p, l, v)| (p.to_string(), l, v.to_string()))
            .collect();
        assert_eq!(got, want, "{fixture}");
        assert_eq!(out.code, if want.is_empty() { 0 } else { 1 }, "{fixture}");
    }
}

/// Review round 1: a pair from untyped documents says `per untyped document`. nist-slice plus
/// `note-review` (related → ctl-qx-17) and `note-index` (related → note-review), both untyped.
#[test]
fn untyped_sources_are_named_in_words() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("nist-slice"), dir.path());
    std::fs::create_dir_all(dir.path().join("notes")).unwrap();
    std::fs::write(
        dir.path().join("notes/review.md"),
        "---\nid: note-review\ntitle: Review note\nrefs:\n  related: [ctl-qx-17]\n---\n\n# Review note\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("notes/index.md"),
        "---\nid: note-index\ntitle: Index\nrefs:\n  related: [note-review]\n---\n\n# Index\n",
    )
    .unwrap();
    let out = plumb(&["ref-profile", "--ref-type", "related"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines[..5],
        [
            "related (soft): 9 references",
            "  (none) -> (none)  1  (1 document; per untyped document 0..1)",
            "    notes/index.md:5  note-index -> note-review",
            "  (none) -> control  1  (1 document; per untyped document 0..1)",
            "    notes/review.md:5  note-review -> ctl-qx-17",
        ]
    );
}
