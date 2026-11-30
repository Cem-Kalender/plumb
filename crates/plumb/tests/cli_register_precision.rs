//! 007 register precision on the synthetic `register-precision` fixture and its broken twin
//! `register-precision-errors` (spec 007; the truth set in `expected/` is hand-written, see the
//! fixture's README).
//!
//! US1 (T011; spec FR-001–FR-007, SC-001, SC-002): declared definition forms and sections.
//! Polish (T035): the broken fixture's full findings after US1–US3.

mod common;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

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

fn precision() -> PathBuf {
    fixture_dir("register-precision")
}

/// A temporary copy of the fixture with `variants/<variant>.toml` (or `plumb.toml` for
/// `plumb`) as its schema, edited by `edit`.
fn variant_with(variant: &str, edit: impl Fn(&str) -> String) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&precision(), dir.path());
    let src = if variant == "plumb" {
        "plumb.toml".to_string()
    } else {
        format!("variants/{variant}.toml")
    };
    let schema = std::fs::read_to_string(precision().join(src)).unwrap();
    std::fs::write(dir.path().join("plumb.toml"), edit(&schema)).unwrap();
    dir
}

fn variant(name: &str) -> tempfile::TempDir {
    variant_with(name, str::to_string)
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

fn expected(rel: &str) -> Vec<Value> {
    serde_json::from_str(&std::fs::read_to_string(precision().join("expected").join(rel)).unwrap())
        .unwrap()
}

/// Truth-set items that hold for `variant` (and `numbering`, when given).
fn holding(rel: &str, variant: &str, numbering: Option<&str>) -> Vec<Value> {
    expected(rel)
        .into_iter()
        .filter(|e| {
            e["variants"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == variant)
                && numbering.is_none_or(|n| e["numbering"] == n)
        })
        .collect()
}

/// A finding as the truth sets write it: `related` as `path:line`.
fn finding_view(f: &Value, keys: &[&str]) -> Value {
    let mut o = serde_json::Map::new();
    for k in keys {
        let v = if *k == "related" {
            Value::Array(
                f["related"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| {
                        Value::String(format!("{}:{}", r["path"].as_str().unwrap(), r["line"]))
                    })
                    .collect(),
            )
        } else {
            f[*k].clone()
        };
        o.insert((*k).to_string(), v);
    }
    Value::Object(o)
}

fn findings(v: &Value) -> &Vec<Value> {
    v["result"]["findings"].as_array().unwrap()
}

/// The undefined citations of `mentions --all` as the truth set writes them.
fn undefined(v: &Value, numbering: &str) -> Vec<Value> {
    v["result"]["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["numbering"] == numbering)
        .map(|u| {
            json!({
                "path": u["path"], "line": u["line"], "column": u["column"],
                "source": u["source"], "numbering": u["numbering"], "key": u["key"],
                "text": u["text"],
            })
        })
        .collect()
}

fn truth_undefined(variant: &str, numbering: &str) -> Vec<Value> {
    holding("undefined.json", variant, Some(numbering))
        .into_iter()
        .map(|u| {
            json!({
                "path": u["path"], "line": u["line"], "column": u["column"],
                "source": u["source"], "numbering": u["numbering"], "key": u["key"],
                "text": u["text"],
            })
        })
        .collect()
}

/// The `key` mentions of `prefix` keys (`ADR-`, `RFC-`) as (path, line, column, text, target).
fn key_mentions(v: &Value, prefix: &str) -> Vec<Value> {
    v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key" && m["text"].as_str().unwrap().starts_with(prefix))
        .map(|m| {
            json!({
                "path": m["path"], "line": m["line"], "column": m["column"],
                "source": m["source"], "text": m["text"], "target": m["target"],
            })
        })
        .collect()
}

fn truth_key_mentions(variant: &str, numbering: &str) -> Vec<Value> {
    holding("key-mentions.json", variant, Some(numbering))
        .into_iter()
        .map(|m| {
            json!({
                "path": m["path"], "line": m["line"], "column": m["column"],
                "source": m["source"], "text": m["text"], "target": m["target"],
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// US1 (T011)

/// 0.1.2 behaviour (`none.toml`): the open-question rows define their keys a second time, so
/// `validate` reports exactly `expected/duplicates-0.1.2.json` and `plumb lock` refuses.
#[test]
fn none_reports_the_false_duplicates_and_lock_refuses() {
    let dir = variant("none");
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = findings(&v)
        .iter()
        .map(|f| finding_view(f, &["rule", "path", "line", "value", "related"]))
        .collect();
    assert_eq!(got, expected("duplicates-0.1.2.json"));
    let (code, out) = text(&["lock"], dir.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("plumb lock: refused"), "{out}");
    assert!(!dir.path().join("plumb.lock").exists());
}

/// SC-001, SC-002 (`us1.toml`: `forms = ["table-row"]`, `sections = ["decisions-log#adr-log"]`):
/// no `numbering.duplicate`, no finding at all, `plumb lock` exits 0 and `lock --check` matches.
#[test]
fn us1_has_no_duplicates_and_locks() {
    let dir = variant("us1");
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 0, "{v}");
    assert_eq!(findings(&v), &Vec::<Value>::new());
    let (code, out) = text(&["lock"], dir.path());
    assert_eq!(code, 0, "{out}");
    assert!(dir.path().join("plumb.lock").exists());
    let (code, out) = text(&["lock", "--check"], dir.path());
    assert_eq!(code, 0, "{out}");
}

/// FR-004, FR-007: under `us1.toml` the open-question keys cite the register's own definitions
/// (no mention, nothing undefined); `ADR-40` (a list item under `forms = ["table-row"]`) is an
/// undefined citation, in the register and in the policies; every other `ADR-` citation is the
/// truth set's `key` mention. Under `none.toml` `ADR-40` is defined by the list item.
#[test]
fn us1_mentions_match_the_truth_set() {
    for variant_name in ["none", "us1"] {
        let dir = variant(variant_name);
        let (code, v) = json_of(&["mentions", "--all"], dir.path());
        assert_eq!(code, 0, "{v}");
        assert_eq!(
            undefined(&v, "adr"),
            truth_undefined(variant_name, "adr"),
            "{variant_name}"
        );
        assert_eq!(
            key_mentions(&v, "ADR-"),
            truth_key_mentions(variant_name, "adr"),
            "{variant_name}"
        );
        // The open-question rows (lines 50–54) produce no mention of any kind.
        let in_open_questions = v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| {
                m["path"] == "docs/decisions.md" && (50..=54).contains(&m["line"].as_u64().unwrap())
            })
            .count();
        assert_eq!(in_open_questions, 0, "{variant_name}");
        if variant_name == "us1" {
            insta::assert_json_snapshot!("us1_undefined_adr", undefined(&v, "adr"));
        }
    }
}

/// FR-004 with `undefined = "finding"`: the undefined `ADR-` citations under `us1.toml` (the
/// four `ADR-40` and the three planted keys) are `citation.undefined` findings.
#[test]
fn us1_strict_adr40_is_citation_undefined() {
    let dir = variant_with("us1", |s| {
        s.replace(
            "pattern = \"ADR-[1-9][0-9]*\"\n",
            "pattern = \"ADR-[1-9][0-9]*\"\nundefined = \"finding\"\n",
        )
    });
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<(String, u64, String, String)> = findings(&v)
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
    let mut want: Vec<(String, u64, String, String)> = truth_undefined("us1", "adr")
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
    assert_eq!(got.iter().filter(|g| g.3 == "ADR-40").count(), 4, "{got:?}");
}

/// US1 scenario 7 (FR-006): with `entries = true` on `adr`, only the 30 rows of the definition
/// section are entries; `decisions-log@ADR-40` (no counting definition) is an unknown target
/// whose fix names no containing address; `decisions-log@ADR-2` resolves.
#[test]
fn us1_entries_only_inside_the_section() {
    let dir = variant_with("us1", |s| {
        s.replace(
            "sections = [\"decisions-log#adr-log\"]\n",
            "sections = [\"decisions-log#adr-log\"]\nentries = true\n",
        )
    });
    let p = dir.path().join("policies/vendors.md");
    let t = std::fs::read_to_string(&p).unwrap();
    let t = t.replacen(
        "type: policy\n",
        "type: policy\nrefs:\n  requires:\n    - decisions-log@ADR-2\n    - decisions-log@ADR-40\n",
        1,
    );
    assert!(t.contains("decisions-log@ADR-40"));
    std::fs::write(&p, t).unwrap();
    let (code, v) = json_of(&["graph"], dir.path());
    assert_eq!(code, 1, "{v}");
    // Incomplete (the unknown target is a finding), but the register and its entries are in it.
    let entries: Vec<String> = v["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "entry")
        .map(|n| n["address"].as_str().unwrap().to_string())
        .collect();
    let mut want: Vec<String> = (1..=30).map(|n| format!("decisions-log@ADR-{n}")).collect();
    want.sort();
    let mut sorted = entries.clone();
    sorted.sort();
    assert_eq!(sorted, want);
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = findings(&v)
        .iter()
        .map(|f| {
            finding_view(
                f,
                &["rule", "path", "line", "value", "message", "fix", "related"],
            )
        })
        .collect();
    insta::assert_json_snapshot!("us1_entries_unknown_adr40", got);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["rule"], "ref.unknown-target");
    assert_eq!(got[0]["value"], "decisions-log@ADR-40");
    assert_eq!(
        got[0]["fix"],
        "use an existing entry key, or `decisions-log`; only table-row and list-item definitions of a numbering with `entries = true` are entries, and only where its `forms` and `sections` in plumb.toml let a block define a key"
    );
    assert!(findings(&v)[0]["suggestion"].is_null());
}

/// The broken fixture, US1 part (FR-003, FR-005): the `ADR-7` pair inside the definition section
/// and the three `numbering.unknown-section` findings (with their per-reason hints) equal their
/// entries of `expected/findings.json`; the anchor declared twice is only `anchor.duplicate`
/// (no `numbering.unknown-section` for `decisions-archive#log`, and its `ADR-50` rows define
/// nothing).
#[test]
fn errors_fixture_us1_findings() {
    let root = fixture_dir("register-precision-errors");
    let (code, v) = json_of(&["validate"], &root);
    assert_eq!(code, 1, "{v}");
    let keys = [
        "rule",
        "path",
        "line",
        "value",
        "message",
        "fix",
        "related",
        "suggestion",
    ];
    let us1 = |f: &Value| {
        let rule = f["rule"].as_str().unwrap();
        rule == "numbering.unknown-section"
            || rule == "anchor.duplicate"
            || (rule == "numbering.duplicate" && f["path"] == "docs/decisions.md")
    };
    let got: Vec<Value> = findings(&v)
        .iter()
        .filter(|f| us1(f))
        .map(|f| finding_view(f, &keys))
        .collect();
    let want: Vec<Value> = serde_json::from_str::<Vec<Value>>(
        &std::fs::read_to_string(root.join("expected/findings.json")).unwrap(),
    )
    .unwrap()
    .into_iter()
    .filter(|f| us1(f))
    .collect();
    assert_eq!(got, want);
    assert!(
        !findings(&v)
            .iter()
            .any(|f| f["rule"] == "numbering.unknown-section"
                && f["value"] == "decisions-archive#log")
    );
    assert!(
        !findings(&v)
            .iter()
            .any(|f| f["rule"] == "numbering.duplicate" && f["value"] == "ADR-50")
    );
    let unknown: Vec<&Value> = findings(&v)
        .iter()
        .filter(|f| f["rule"] == "numbering.unknown-section")
        .collect();
    insta::assert_json_snapshot!("errors_unknown_section", unknown);
}

/// The "Numbered items" section of the guide `plumb guide` writes for the corpus in `root`.
fn numbered_items(root: &Path) -> String {
    let (code, out) = text(&["guide"], root);
    assert_eq!(code, 0, "{out}");
    let guide = std::fs::read_to_string(root.join(".claude/skills/plumb/SKILL.md")).unwrap();
    let start = guide.find("\n## Numbered items\n").expect("numbered items");
    let rest = &guide[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |e| e + 4);
    rest[..end].to_string()
}

/// T014 (contracts/cli.md "Guide text"): with `plumb.toml`, `adr` gets the `Defined by:` line
/// for `table-row` and the `Definitions only in:` line, `rfc` the `Defined by:` line for
/// `emphasis-line`; every other line is 0.1.2's.
#[test]
fn guide_names_forms_and_sections() {
    let dir = variant("plumb");
    let section = numbered_items(dir.path());
    assert!(section.contains(
        "- Defined by: `table-row` (a table row whose first cell starts with the key). A key at the start of any other block is a citation.\n\
         - Definitions only in: `decisions-log#adr-log`. A key elsewhere in those registers is a citation.\n"
    ), "{section}");
    insta::assert_snapshot!("guide_numbered_items_plumb", section);
    // All four forms, in contract order whatever the TOML order; several sections sorted.
    let dir = variant_with("us1", |s| {
        s.replace(
            "forms = [\"table-row\"]\nsections = [\"decisions-log#adr-log\"]\n",
            "forms = [\"emphasis-line\", \"heading\", \"table-row\", \"list-item\"]\nsections = [\"decisions-log#zeta\", \"decisions-log#adr-log\"]\n",
        )
    });
    let section = numbered_items(dir.path());
    assert!(section.contains(
        "- Defined by: `table-row` (a table row whose first cell starts with the key); `list-item` (a top-level list item that starts with it); `heading` (a heading of level 2 to 6 that starts with it); `emphasis-line` (a paragraph that starts with emphasized text that starts with it, or whose first line is a bold title and whose second line starts with such emphasized text). A key at the start of any other block is a citation.\n\
         - Definitions only in: `decisions-log#adr-log`, `decisions-log#zeta`. A key elsewhere in those registers is a citation.\n"
    ), "{section}");
    // The default forms written out: no `Defined by:` line; no `sections`: no `Definitions
    // only in:` line.
    let dir = variant_with("us1", |s| {
        s.replace(
            "forms = [\"table-row\"]\nsections = [\"decisions-log#adr-log\"]\n",
            "forms = [\"heading\", \"table-row\", \"list-item\"]\n",
        )
    });
    let section = numbered_items(dir.path());
    assert!(!section.contains("- Defined by:"), "{section}");
    assert!(!section.contains("- Definitions only in:"), "{section}");
}

/// US1 outputs are independent of the listing order and the thread count (the full sweep is
/// `sweep_007` in `determinism.rs`).
#[test]
fn us1_outputs_are_deterministic() {
    for name in ["none", "us1"] {
        let dir = variant(name);
        for args in [
            &["--format", "json", "validate"][..],
            &["--format", "json", "mentions", "--all"],
            &["--format", "json", "graph"],
        ] {
            common::assert_deterministic(args, dir.path());
        }
    }
    common::assert_deterministic(
        &["--format", "json", "validate"],
        &fixture_dir("register-precision-errors"),
    );
}

/// Every file below `root` (relative path → bytes).
fn snapshot_files(root: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// `none.toml` with `sections = ["decisions-log#adr-log"]` and `entries = true` on `adr`
/// (`by_type`: the register named by `register_types` instead of `registers`), a reference to
/// `decisions-log@ADR-3` and a lock.
fn sections_corpus(by_type: bool) -> tempfile::TempDir {
    let dir = variant_with("none", |s| {
        let s = s.replace(
            "registers = [\"decisions-log\"]\n",
            "registers = [\"decisions-log\"]\nsections = [\"decisions-log#adr-log\"]\nentries = true\n",
        );
        if by_type {
            s.replace(
                "registers = [\"decisions-log\"]\n",
                "register_types = [\"register\"]\n",
            )
        } else {
            s
        }
    });
    let (code, out) = text(
        &["link", "policy-vendors", "see-also", "decisions-log@ADR-3"],
        dir.path(),
    );
    assert_eq!(code, 0, "{out}");
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!(code, 0, "{v}");
    let (code, out) = text(&["lock"], dir.path());
    assert_eq!(code, 0, "{out}");
    dir
}

/// Review of US1 (lead decision): rename-id never edits plumb.toml, so it refuses, changing
/// nothing, to rename a section address named in `sections` (A) or the ID of a document named
/// by a `sections` address, also when the register is named by type (B).
#[test]
fn rename_id_refuses_what_sections_names() {
    let cases = [
        (
            false,
            "decisions-log#adr-log",
            "decisions-log#adr-table",
            "`decisions-log#adr-log` is named in `sections` of [numberings.adr] in plumb.toml (it is a section address); with a new anchor that address would name no section; nothing was changed",
            "change the anchor in the document and in `sections` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references",
        ),
        (
            true,
            "decisions-log",
            "decisions-main",
            "`decisions-log` is named in `sections` of [numberings.adr] in plumb.toml (its ID is the document of a section address); with a new ID that address would name no section; nothing was changed",
            "change the ID in the document and in `sections` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references",
        ),
        (
            false,
            "decisions-log",
            "decisions-main",
            "`decisions-log` is named in `sections` of [numberings.adr] in plumb.toml (its ID is the document of a section address); with a new ID that address would name no section; nothing was changed",
            "change the ID in the document and in `sections` of plumb.toml by hand, then run plumb rename-id <old> <new> to rewrite the references",
        ),
    ];
    for (by_type, old, new, message, fix) in cases {
        let dir = sections_corpus(by_type);
        let before = snapshot_files(dir.path());
        let (code, v) = json_of(&["rename-id", old, new], dir.path());
        assert_eq!(code, 1, "{v}");
        let refusal = &v["result"]["refused"];
        let r = if refusal.is_array() {
            &refusal[0]
        } else {
            refusal
        };
        if by_type || old.contains('#') {
            assert_eq!(r["rule"], "numbering.unknown-section", "{v}");
            assert_eq!(r["message"], message, "{v}");
            assert_eq!(r["fix"], fix, "{v}");
        } else {
            // `registers` with entries: 006's guard, checked first, refuses already.
            assert_eq!(r["rule"], "numbering.unknown-register", "{v}");
        }
        assert_eq!(snapshot_files(dir.path()), before, "{old}");
        let (code, _) = text(&["validate"], dir.path());
        assert_eq!(code, 0);
    }
}

/// T035 (quickstart section 5, after US1–US3): `validate` on the broken fixture reports exactly
/// `expected/findings.json` — both `numbering.duplicate` pairs (`ADR-7`, `RFC-5`), the three
/// `numbering.unknown-section`, `anchor.duplicate` without a `numbering.unknown-section` for the
/// anchor declared twice, and `path-root.unknown` — in validate's order, nothing else.
#[test]
fn errors_fixture_full_findings() {
    let root = fixture_dir("register-precision-errors");
    let (code, v) = json_of(&["validate"], &root);
    assert_eq!(code, 1, "{v}");
    let keys = [
        "rule",
        "path",
        "line",
        "value",
        "message",
        "fix",
        "related",
        "suggestion",
    ];
    let got: Vec<Value> = findings(&v)
        .iter()
        .map(|f| finding_view(f, &keys))
        .collect();
    let want: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected/findings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(want.len(), 10);
    assert_eq!(got, want);
}
