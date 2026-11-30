//! 0.1.4 (spec 007 FR-010 (b) and FR-012 amendments, contracts/syntax.md "Title-line layout"):
//! `emphasis-line` definitions whose key line sits under a bold title line, on the synthetic
//! `register-precision-titles` fixture (the truth set in `expected/` is hand-written, see the
//! fixture's README).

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

fn titles() -> PathBuf {
    fixture_dir("register-precision-titles")
}

/// A temporary copy of the fixture with `variants/<variant>.toml` (or `plumb.toml` for
/// `plumb`) as its schema.
fn variant(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&titles(), dir.path());
    if name != "plumb" {
        std::fs::copy(
            titles().join(format!("variants/{name}.toml")),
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

const REGISTER: &str = "docs/decisions.md";

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn replace_in(root: &Path, rel: &str, from: &str, to: &str) {
    let t = read(root, rel);
    assert!(t.contains(from), "{rel}: {from}");
    std::fs::write(root.join(rel), t.replacen(from, to, 1)).unwrap();
}

fn expected(rel: &str) -> Vec<Value> {
    serde_json::from_str(&std::fs::read_to_string(titles().join("expected").join(rel)).unwrap())
        .unwrap()
}

/// Truth-set items that hold for `variant`, without their `variants` and `note`.
fn holding(rel: &str, variant: &str) -> Vec<Value> {
    expected(rel)
        .into_iter()
        .filter(|e| {
            e["variants"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == variant)
        })
        .map(|mut e| {
            let o = e.as_object_mut().unwrap();
            o.remove("variants");
            o.remove("note");
            o.remove("numbering");
            e
        })
        .collect()
}

fn findings(v: &Value) -> &Vec<Value> {
    v["result"]["findings"].as_array().unwrap()
}

/// The undefined `rfc` citations of `mentions --all` as the truth set writes them.
fn undefined(v: &Value) -> Vec<Value> {
    v["result"]["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["numbering"] == "rfc")
        .map(|u| {
            json!({
                "path": u["path"], "line": u["line"], "column": u["column"],
                "source": u["source"], "key": u["key"], "text": u["text"],
            })
        })
        .collect()
}

/// The `key` mentions of `RFC-` keys.
fn key_mentions(v: &Value) -> Vec<Value> {
    v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key" && m["text"].as_str().unwrap().starts_with("RFC-"))
        .map(|m| {
            json!({
                "path": m["path"], "line": m["line"], "column": m["column"],
                "source": m["source"], "text": m["text"], "target": m["target"],
            })
        })
        .collect()
}

/// Without `emphasis-line` every `RFC-` token is an undefined citation (0.1.3 behaviour).
#[test]
fn none_every_rfc_citation_is_undefined() {
    let dir = variant("none");
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let want = holding("undefined.json", "none");
    assert_eq!(want.len(), 15);
    assert_eq!(undefined(&v), want);
    assert_eq!(key_mentions(&v), Vec::<Value>::new());
}

/// FR-010 (b) rule 2: the title-line paragraphs define their keys; the key on a third line
/// (`RFC-5`) and the key after a plain first line (`RFC-6`) stay undefined citations; every
/// other guide citation names its entry; validation is clean.
#[test]
fn title_line_definitions() {
    let dir = variant("plumb");
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let want = holding("undefined.json", "plumb");
    assert_eq!(want.len(), 4);
    assert_eq!(undefined(&v), want);
    let want = holding("key-mentions.json", "plumb");
    assert_eq!(want.len(), 6);
    assert_eq!(key_mentions(&v), want);
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!((code, findings(&v)), (0, &Vec::new()), "{v}");
}

/// FR-012: the entries (address, path, first line, key line, last non-blank line, parent) equal
/// `expected/entries.json`; a title line belongs to its own entry and never to the previous one.
#[test]
fn entries_match_the_truth_set() {
    let dir = variant("plumb");
    let root = dir.path();
    let refs: String = [1, 2, 3, 4, 7, 8]
        .iter()
        .map(|n| format!("    - decisions-log@RFC-{n}\n"))
        .collect();
    replace_in(
        root,
        "docs/guide.md",
        "type: doc\n",
        &format!("type: doc\nrefs:\n  requires:\n{refs}"),
    );
    let register = read(root, REGISTER);
    let (_, g) = json_of(&["graph"], root);
    let (code, r) = json_of(&["requirements", "doc-guide"], root);
    assert_eq!(code, 0, "{r}");
    let texts: std::collections::BTreeMap<String, String> = r["result"]["direct"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| {
            (
                d["address"].as_str().unwrap().to_string(),
                d["text"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        texts["decisions-log@RFC-1"],
        "**Invoices are numbered without gaps.**\n*RFC-1 · accepted · 2026-03-01*\n\nEvery invoice number follows the previous one.\n\n"
    );
    assert_eq!(
        texts["decisions-log@RFC-2"],
        "**Retention rules** (who may delete what)\n*RFC-2 · accepted*\\\nRecords may be deleted by their owner only.\n\n"
    );
    let mut got: Vec<Value> = g["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "entry")
        .map(|n| {
            let a = n["address"].as_str().unwrap();
            let t = &texts[a];
            let start = register
                .find(t.as_str())
                .expect("entry text in the register");
            let first = register[..start].matches('\n').count() as u64 + 1;
            let lines = t.trim_end_matches('\n').lines().count() as u64;
            json!({
                "address": a, "path": n["path"], "first_line": first, "line": n["line"],
                "last_line": first + lines - 1, "parent": n["parent"],
            })
        })
        .collect();
    got.sort_by_key(|e| e["line"].as_u64().unwrap());
    assert_eq!(got, expected("entries.json"));
}

/// FR-013: `plumb link` from a title-line entry writes the marker at the end of the key line
/// (the second line), before a backslash hard break; validation accepts it, the graph has the
/// edges, `plumb lock` succeeds, and a second run changes nothing.
#[test]
fn link_from_a_title_line_entry_and_lock() {
    let dir = variant("plumb");
    let root = dir.path();
    for (src, target) in [
        ("decisions-log@RFC-1", "doc-guide"),
        ("decisions-log@RFC-2", "doc-guide"),
        ("decisions-log@RFC-3", "doc-guide"),
    ] {
        let (code, out) = text(&["link", src, "see-also", target], root);
        assert_eq!(code, 0, "{out}");
    }
    let register = read(root, REGISTER);
    for want in [
        "\n**Invoices are numbered without gaps.**\n*RFC-1 · accepted · 2026-03-01* <!-- plumb:see-also doc-guide -->\n\n",
        "\n**Retention rules** (who may delete what)\n*RFC-2 · accepted* <!-- plumb:see-also doc-guide -->\\\nRecords may be deleted by their owner only.\n",
        "\n**Exports run monthly.**  \n_RFC-3 · accepted · 2026-04-12_ <!-- plumb:see-also doc-guide -->\nExports cover the previous calendar month.\n",
    ] {
        assert!(register.contains(want), "{want}\n---\n{register}");
    }
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, findings(&v)), (0, &Vec::new()), "{v}");
    let (_, g) = json_of(&["graph"], root);
    for n in [1, 2, 3] {
        let from = format!("decisions-log@RFC-{n}");
        assert!(
            g["result"]["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["from"] == from.as_str() && e["to"] == "doc-guide"),
            "{from}: {g}"
        );
    }
    let (code, out) = text(
        &["link", "decisions-log@RFC-1", "see-also", "doc-guide"],
        root,
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(read(root, REGISTER), register);
    let (code, out) = text(&["lock"], root);
    assert_eq!(code, 0, "{out}");
    let lock = read(root, "plumb.lock");
    for n in [1, 2, 3, 4, 7, 8] {
        assert!(
            lock.contains(&format!("\"node\":\"decisions-log@RFC-{n}\"")),
            "{lock}"
        );
    }
    assert!(!lock.contains("decisions-log@RFC-5"), "{lock}");
    assert!(!lock.contains("decisions-log@RFC-6"), "{lock}");
}

/// FR-012: with `doc-guide` requiring `RFC-2` and locked, an edit of `RFC-1`'s body makes
/// nothing stale; an edit of `RFC-2`'s title line makes exactly its dependent stale.
#[test]
fn the_title_line_belongs_to_its_own_entry() {
    let dir = variant("plumb");
    let root = dir.path();
    let (code, out) = text(
        &["link", "doc-guide", "requires", "decisions-log@RFC-2"],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(&["lock"], root);
    assert_eq!(code, 0, "{out}");
    replace_in(
        root,
        REGISTER,
        "Every invoice number follows the previous one.\n",
        "Every invoice number follows the previous one without exception.\n",
    );
    let (code, v) = json_of(&["stale"], root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["entries"], json!([]), "{v}");
    replace_in(
        root,
        REGISTER,
        "**Retention rules** (who may delete what)\n",
        "**Retention rules** (who may delete or archive what)\n",
    );
    let (_, v) = json_of(&["stale"], root);
    let e = v["result"]["entries"].as_array().unwrap();
    assert_eq!(e.len(), 1, "{v}");
    assert_eq!(e[0]["dependent"], "doc-guide");
    assert_eq!(e[0]["dependency"], "decisions-log@RFC-2");
}

/// The outputs are independent of the listing order and the thread count.
#[test]
fn title_outputs_are_deterministic() {
    let dir = variant("plumb");
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "graph"],
    ] {
        common::assert_deterministic(args, dir.path());
    }
}

/// 0.1.4 review: a line ending inside an inline construct of the first line (an HTML comment, a
/// code span inside the title, a link or image destination, title or label) puts the emphasized
/// key on the third line: a citation, no entry.
#[test]
fn hidden_line_ending_on_the_first_line_is_no_title() {
    let dir = variant("plumb");
    let root = dir.path();
    let mut register = read(root, REGISTER);
    register.push_str("\n**Hidden** <!-- a\nb -->\n*RFC-9 · third line*\n");
    register.push_str("\n**Title `code\nspan`**\n*RFC-10 · third line*\n");
    // Round 2: links and images whose destination, title or label spans a line ending.
    register.push_str("\n**T** [x](\n/u)\n*RFC-15*\n");
    register.push_str("\n**T** [x](/u \"a\nb\")\n*RFC-16*\n");
    register.push_str("\n**T [x](\n/u)**\n*RFC-17*\n");
    register.push_str("\n**T** ![x](\n/u.png)\n*RFC-18*\n");
    register.push_str("\n**T** [x][\nr]\n*RFC-32*\n\n[r]: /u\n");
    // Round 3: the second line's emphasis opens with a hard break or blank content.
    register.push_str("\n**T**\n*\\\nRFC-89*\n");
    register.push_str("\n**T**\n*&#32;\nRFC-92*\n");
    register.push_str("\n**T**\n*&nbsp;\nRFC-93*\n");
    std::fs::write(root.join(REGISTER), register).unwrap();
    let (code, v) = json_of(&["mentions", "--all"], root);
    assert_eq!(code, 0, "{v}");
    let keys: Vec<(Value, Value)> = undefined(&v)
        .iter()
        .filter(|u| u["path"] == REGISTER)
        .map(|u| (u["key"].clone(), u["line"].clone()))
        .collect();
    assert_eq!(
        keys,
        [
            (json!("RFC-5"), json!(31)),
            (json!("RFC-6"), json!(34)),
            (json!("RFC-9"), json!(45)),
            (json!("RFC-10"), json!(49)),
            (json!("RFC-15"), json!(53)),
            (json!("RFC-16"), json!(57)),
            (json!("RFC-17"), json!(61)),
            (json!("RFC-18"), json!(65)),
            (json!("RFC-32"), json!(69)),
            (json!("RFC-89"), json!(75)),
            (json!("RFC-92"), json!(79)),
            (json!("RFC-93"), json!(83)),
        ]
    );
    let (_, g) = json_of(&["graph"], root);
    let entries = g["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "entry")
        .count();
    assert_eq!(entries, 6, "{g}");
}
