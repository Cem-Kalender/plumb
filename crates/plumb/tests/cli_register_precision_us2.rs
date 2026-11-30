//! 007 US2 (T018; spec FR-010–FR-015, SC-003, SC-005): emphasis-line definitions and entries on
//! the synthetic `register-precision` fixture (the truth set in `expected/` is hand-written, see
//! the fixture's README).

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

const REGISTER: &str = "services/billing/docs/decisions.md";

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn replace_in(root: &Path, rel: &str, from: &str, to: &str) {
    let t = read(root, rel);
    assert!(t.contains(from), "{rel}: {from}");
    std::fs::write(root.join(rel), t.replacen(from, to, 1)).unwrap();
}

fn expected(rel: &str) -> Vec<Value> {
    serde_json::from_str(&std::fs::read_to_string(precision().join("expected").join(rel)).unwrap())
        .unwrap()
}

/// Truth-set items of numbering `rfc` that hold for `variant`.
fn holding(rel: &str, variant: &str) -> Vec<Value> {
    expected(rel)
        .into_iter()
        .filter(|e| {
            e["variants"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == variant)
                && e["numbering"] == "rfc"
        })
        .collect()
}

fn findings(v: &Value) -> &Vec<Value> {
    v["result"]["findings"].as_array().unwrap()
}

fn undefined_view(u: &Value) -> Value {
    json!({
        "path": u["path"], "line": u["line"], "column": u["column"],
        "source": u["source"], "numbering": u["numbering"], "key": u["key"],
        "text": u["text"],
    })
}

/// The undefined `rfc` citations of `mentions --all` as the truth set writes them.
fn undefined(v: &Value) -> Vec<Value> {
    v["result"]["undefined"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["numbering"] == "rfc")
        .map(undefined_view)
        .collect()
}

fn key_view(m: &Value) -> Value {
    json!({
        "path": m["path"], "line": m["line"], "column": m["column"],
        "source": m["source"], "text": m["text"], "target": m["target"],
    })
}

/// The `key` mentions of `RFC-` keys.
fn key_mentions(v: &Value) -> Vec<Value> {
    v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "key" && m["text"].as_str().unwrap().starts_with("RFC-"))
        .map(key_view)
        .collect()
}

/// Without the `emphasis-line` form (`none.toml`), every `RFC-` citation is undefined: the 40
/// register lines and the 19 guide citations; no `RFC-` key mention.
#[test]
fn none_every_rfc_citation_is_undefined() {
    let dir = variant("none");
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let want: Vec<Value> = holding("undefined.json", "none")
        .iter()
        .map(undefined_view)
        .collect();
    assert_eq!(want.len(), 62);
    assert_eq!(undefined(&v), want);
    assert_eq!(key_mentions(&v), Vec::<Value>::new());
}

/// SC-003 (`us2.toml`): the undefined `RFC-` citations are exactly the three planted dangling
/// keys, and every other guide citation is the truth set's `key` mention of its entry.
#[test]
fn us2_undefined_are_the_planted_keys() {
    let dir = variant("us2");
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let want: Vec<Value> = holding("undefined.json", "us2")
        .iter()
        .map(undefined_view)
        .collect();
    assert!(
        holding("undefined.json", "us2")
            .iter()
            .all(|u| u["planted"] == true)
    );
    assert_eq!(undefined(&v), want);
    insta::assert_json_snapshot!("us2_undefined_rfc", undefined(&v));
    let want: Vec<Value> = holding("key-mentions.json", "us2")
        .iter()
        .map(key_view)
        .collect();
    assert_eq!(want.len(), 19);
    assert_eq!(key_mentions(&v), want);
    let (code, v) = json_of(&["validate"], dir.path());
    assert_eq!((code, findings(&v)), (0, &Vec::new()), "{v}");
}

/// FR-015: without `entries`, the same citations name the section that contains the
/// definitions (`billing-decisions#rfc-log`; the `### Rollout notes` heading has no anchor).
#[test]
fn us2_without_entries_names_the_section() {
    let dir = variant_with("us2", |s| s.replace("entries = true\n", ""));
    let (code, v) = json_of(&["mentions", "--all"], dir.path());
    assert_eq!(code, 0, "{v}");
    let want: Vec<Value> = holding("key-mentions.json", "us2")
        .iter()
        .map(|m| {
            let mut m = key_view(m);
            m["target"] = json!("billing-decisions#rfc-log");
            m
        })
        .collect();
    assert_eq!(key_mentions(&v), want);
    assert_eq!(undefined(&v).len(), 3);
    let (_, g) = json_of(&["graph"], dir.path());
    assert!(
        !g["result"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["kind"] == "entry")
    );
}

/// FR-012: the 40 entries (address, path, line, last non-blank line, parent) equal
/// `expected/entries.json`, under `us2.toml` and `plumb.toml`. The text of each comes from
/// `requirements` of a document that requires every entry.
#[test]
fn entries_match_the_truth_set() {
    for name in ["us2", "plumb"] {
        let dir = variant(name);
        let root = dir.path();
        let refs: String = (1..=40)
            .map(|n| format!("    - billing-decisions@RFC-{n}\n"))
            .collect();
        replace_in(
            root,
            "policies/vendors.md",
            "type: policy\n",
            &format!("type: policy\nrefs:\n  requires:\n{refs}"),
        );
        let (_, g) = json_of(&["graph"], root);
        let (code, r) = json_of(&["requirements", "policy-vendors"], root);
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
        let mut got: Vec<Value> = g["result"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "entry")
            .map(|n| {
                let a = n["address"].as_str().unwrap();
                let line = n["line"].as_u64().unwrap();
                let lines = texts[a].trim_end_matches('\n').lines().count() as u64;
                json!({
                    "address": a, "path": n["path"], "line": line,
                    "last_line": line + lines - 1, "parent": n["parent"],
                })
            })
            .collect();
        got.sort_by_key(|e| e["line"].as_u64().unwrap());
        assert_eq!(got, expected("entries.json"), "{name}");
    }
}

/// A `us2.toml` copy where `policy-retention` requires `billing-decisions@RFC-12`, locked.
fn locked_dependent() -> tempfile::TempDir {
    let dir = variant("us2");
    let root = dir.path();
    let (code, out) = text(
        &[
            "link",
            "policy-retention",
            "requires",
            "billing-decisions@RFC-12",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(&["lock"], root);
    assert_eq!(code, 0, "{out}");
    dir
}

/// SC-005: a change to entry `RFC-13` makes nothing stale; a change to `RFC-12` makes exactly
/// its dependent stale, with the entry's old and new text; `requirements` of the dependent
/// shows only `RFC-12`'s text.
#[test]
fn only_the_changed_emphasis_line_entry_is_stale() {
    let dir = locked_dependent();
    let root = dir.path();
    replace_in(
        root,
        REGISTER,
        "Invoice templates are versioned.\n",
        "Invoice templates are versioned per year.\n",
    );
    let (code, v) = json_of(&["stale"], root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["entries"], json!([]), "{v}");
    replace_in(
        root,
        REGISTER,
        "Invoices are sent on the first working day of the month.\n",
        "Invoices are sent on the second working day of the month.\n",
    );
    let (_, v) = json_of(&["stale"], root);
    let e = v["result"]["entries"].as_array().unwrap();
    assert_eq!(e.len(), 1, "{v}");
    assert_eq!(e[0]["dependent"], "policy-retention");
    assert_eq!(e[0]["dependency"], "billing-decisions@RFC-12");
    assert_eq!(
        e[0]["change"]["old"]["text"],
        "*RFC-12 · accepted*\nInvoices are sent on the first working day of the month.\n\n"
    );
    assert_eq!(
        e[0]["change"]["new"]["text"],
        "*RFC-12 · accepted*\nInvoices are sent on the second working day of the month.\n\n"
    );
    let (_, v) = json_of(&["requirements", "policy-retention"], root);
    let direct = v["result"]["direct"].as_array().unwrap();
    assert_eq!(direct.len(), 1, "{v}");
    assert_eq!(direct[0]["address"], "billing-decisions@RFC-12");
    assert_eq!(
        direct[0]["text"],
        "*RFC-12 · accepted*\nInvoices are sent on the second working day of the month.\n\n"
    );
}

/// FR-013: `plumb link` from an emphasis-line entry writes the marker at the end of the
/// defining paragraph's first line (exact bytes), validation accepts it there, and the graph
/// has the entry's edge; a first line ending in a backslash hard break keeps it.
#[test]
fn link_from_an_emphasis_line_entry() {
    let dir = variant("us2");
    let root = dir.path();
    let (code, out) = text(
        &[
            "link",
            "billing-decisions@RFC-12",
            "requires",
            "policy-retention",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(
        &[
            "link",
            "billing-decisions@RFC-16",
            "see-also",
            "policy-archive",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let register = read(root, REGISTER);
    assert!(
        register.contains(
            "\n*RFC-12 · accepted* <!-- plumb:requires policy-retention -->\nInvoices are sent on the first working day of the month.\n"
        ),
        "{register}"
    );
    assert!(
        register.contains(
            "\n*RFC-16 · accepted* <!-- plumb:see-also policy-archive -->\\\nPartial refunds need a reason code.\n"
        ),
        "{register}"
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, findings(&v)), (0, &Vec::new()), "{v}");
    let (_, g) = json_of(&["graph"], root);
    let has = |from: &str, to: &str| {
        g["result"]["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == from && e["to"] == to)
    };
    assert!(has("billing-decisions@RFC-12", "policy-retention"), "{g}");
    assert!(has("billing-decisions@RFC-16", "policy-archive"), "{g}");
    // Idempotent.
    let (code, _) = text(
        &[
            "link",
            "billing-decisions@RFC-12",
            "requires",
            "policy-retention",
        ],
        root,
    );
    assert_eq!(code, 0);
    assert_eq!(read(root, REGISTER), register);
}

/// FR-013: an inline marker in a later paragraph of an entry is the entry's; a marker on a line
/// of its own inside the entry stays `marker.misplaced`, as does an inline marker outside every
/// entry (under `### Rollout notes`); both fixes name emphasized-line entries (contracts/cli.md
/// "Fix texts").
#[test]
fn markers_inside_an_emphasis_line_entry() {
    let dir = variant("us2");
    let root = dir.path();
    replace_in(
        root,
        REGISTER,
        "A corrected invoice is a new invoice that cancels the old one.\n",
        "A corrected invoice is a new invoice that cancels the old one. <!-- plumb:see-also policy-archive -->\n",
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, findings(&v)), (0, &Vec::new()), "{v}");
    let (_, g) = json_of(&["graph"], root);
    assert!(
        g["result"]["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == "billing-decisions@RFC-4" && e["to"] == "policy-archive"),
        "{g}"
    );
    replace_in(
        root,
        REGISTER,
        "| JPY | 0 |\n",
        "| JPY | 0 |\n\n<!-- plumb:see-also policy-retention -->\n",
    );
    replace_in(
        root,
        REGISTER,
        "Tariff changes are announced in the customer portal first.\n",
        "Tariff changes are announced in the customer portal first. <!-- plumb:see-also policy-vendors -->\n",
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = findings(&v)
        .iter()
        .map(|f| {
            json!({
                "rule": f["rule"], "path": f["path"], "line": f["line"],
                "value": f["value"], "message": f["message"], "fix": f["fix"],
            })
        })
        .collect();
    insta::assert_json_snapshot!("us2_misplaced_marker", got);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0]["rule"], "marker.misplaced");
    assert_eq!(got[0]["line"], 39);
    assert_eq!(got[1]["rule"], "marker.misplaced");
    assert_eq!(got[1]["line"], 87);
    assert_eq!(got[0]["fix"], got[1]["fix"]);
    assert_eq!(
        got[1]["fix"],
        "move the marker into the row, list item or emphasized-line entry it belongs to (inline, within the entry's text), or directly under the heading of its section"
    );
}

/// research R5: the unknown-entry fix names emphasized-line entries only for a register of an
/// entries numbering with `emphasis-line`; otherwise it is 0.1.2's.
#[test]
fn unknown_entry_fix_names_emphasized_lines() {
    let dir = variant("us2");
    let root = dir.path();
    replace_in(
        root,
        "policies/vendors.md",
        "type: policy\n",
        "type: policy\nrefs:\n  requires:\n    - billing-decisions@RFC-99\n",
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!(code, 1, "{v}");
    let got: Vec<Value> = findings(&v)
        .iter()
        .map(|f| {
            json!({
                "rule": f["rule"], "path": f["path"], "line": f["line"],
                "value": f["value"], "message": f["message"], "fix": f["fix"],
            })
        })
        .collect();
    insta::assert_json_snapshot!("us2_unknown_entry", got);
    assert_eq!(
        got[0]["fix"],
        "use an existing entry key, or `billing-decisions`; only table-row, list-item and emphasized-line definitions of a numbering with `entries = true` are entries, and only where its `forms` and `sections` in plumb.toml let a block define a key"
    );
    // Default forms (`none.toml` with entries on `rfc`): 0.1.2's text.
    let dir = variant_with("none", |s| {
        s.replace(
            "registers = [\"billing-decisions\"]\n",
            "registers = [\"billing-decisions\"]\nentries = true\n",
        )
    });
    let root = dir.path();
    replace_in(
        root,
        "policies/vendors.md",
        "type: policy\n",
        "type: policy\nrefs:\n  requires:\n    - billing-decisions@RFC-12\n",
    );
    let (_, v) = json_of(&["validate"], root);
    let f = findings(&v)
        .iter()
        .find(|f| f["rule"] == "ref.unknown-target")
        .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(
        f["fix"],
        "use an existing entry key, or `billing-decisions`; only table-row and list-item definitions of a numbering with `entries = true` are entries"
    );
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

/// contracts/cli.md "Guide text": with `emphasis-line` and `entries`, the `Entries:` line lists
/// the entry forms of the numbering and the entries paragraph says where an emphasized-line
/// entry's marker goes.
#[test]
fn guide_names_emphasized_line_entries() {
    let marker_sentence = " For an entry defined by an emphasized line (under a bold title line, the line after it), write the marker inline on that line or anywhere inline in the entry's text; plumb link writes it at the end of the emphasized line.";
    let dir = variant("us2");
    let section = numbered_items(dir.path());
    assert!(
        section.contains(
            "- Entries: emphasized lines (each with its bold title line, if any, and its text up to the next heading or definition), addressed as `billing-decisions@<key>`\n"
        ),
        "{section}"
    );
    assert!(section.contains(marker_sentence), "{section}");
    insta::assert_snapshot!("guide_numbered_items_us2", section);
    let dir = variant_with("us2", |s| {
        s.replace(
            "forms = [\"emphasis-line\"]\n",
            "forms = [\"emphasis-line\", \"heading\", \"list-item\", \"table-row\"]\n",
        )
    });
    let section = numbered_items(dir.path());
    assert!(
        section.contains(
            "- Entries: table rows, list items and emphasized lines (each with its bold title line, if any, and its text up to the next heading or definition), addressed as `billing-decisions@<key>`\n"
        ),
        "{section}"
    );
    let dir = variant_with("us2", |s| {
        s.replace(
            "forms = [\"emphasis-line\"]\n",
            "forms = [\"table-row\", \"emphasis-line\"]\n",
        )
    });
    let section = numbered_items(dir.path());
    assert!(
        section.contains(
            "- Entries: table rows and emphasized lines (each with its bold title line, if any, and its text up to the next heading or definition), addressed as `billing-decisions@<key>`\n"
        ),
        "{section}"
    );
    // Without `emphasis-line`: 0.1.2's texts.
    let dir = variant_with("us2", |s| {
        s.replace("forms = [\"emphasis-line\"]\n", "forms = [\"table-row\"]\n")
    });
    let section = numbered_items(dir.path());
    assert!(
        section.contains("- Entries: table rows and list items, addressed as"),
        "{section}"
    );
    assert!(!section.contains(marker_sentence), "{section}");
}

/// US2 outputs are independent of the listing order and the thread count.
#[test]
fn us2_outputs_are_deterministic() {
    let dir = variant("us2");
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "graph"],
    ] {
        common::assert_deterministic(args, dir.path());
    }
}

/// The broken fixture, US2 part (FR-014, US2 scenario 7): `RFC-5` as an emphasized line and as
/// a table row of `billing-decisions` is `numbering.duplicate` at both lines, equal to its
/// entries of `expected/findings.json`.
#[test]
fn errors_fixture_us2_findings() {
    let root = fixture_dir("register-precision-errors");
    let (code, v) = json_of(&["validate"], &root);
    assert_eq!(code, 1, "{v}");
    let ours = |f: &Value| f["path"] == REGISTER;
    let view = |f: &Value| {
        json!({
            "rule": f["rule"], "path": f["path"], "line": f["line"], "value": f["value"],
            "message": f["message"], "fix": f["fix"],
            "related": f["related"].as_array().unwrap().iter().map(|r| match r {
                Value::String(s) => s.clone(),
                r => format!("{}:{}", r["path"].as_str().unwrap(), r["line"]),
            }).collect::<Vec<_>>(),
        })
    };
    let got: Vec<Value> = findings(&v).iter().filter(|f| ours(f)).map(view).collect();
    let want: Vec<Value> = serde_json::from_str::<Vec<Value>>(
        &std::fs::read_to_string(root.join("expected/findings.json")).unwrap(),
    )
    .unwrap()
    .iter()
    .filter(|f| ours(f))
    .map(view)
    .collect();
    assert_eq!(want.len(), 2);
    assert_eq!(got, want);
}

/// Final review (FR-012, SC-005): with `rfc` defined by table rows and emphasized lines, an
/// emphasis-line entry that ends at a table row (`RFC-8`, followed by `padding` paragraphs and a
/// table defining `RFC-50`) is unaffected by an edit of that row: `plumb stale` reports nothing
/// for a dependent of `RFC-8` and `plumb lock` succeeds; an edit of `RFC-8`'s own text makes the
/// dependent stale.
#[test]
fn emphasis_line_entry_ending_at_a_table_row_is_not_stale() {
    for padding in 0..=8 {
        let dir = variant_with("plumb", |s| {
            s.replace(
                "forms = [\"emphasis-line\"]\nentries = true",
                "forms = [\"table-row\", \"emphasis-line\"]\nentries = true",
            )
        });
        let root = dir.path();
        let anchor = "Credit notes reference the original invoice.\n";
        let mut insert = String::from(anchor);
        for i in 1..=padding {
            insert.push_str(&format!("\nNote {i}.\n"));
        }
        insert.push_str("\n| Key | Rule |\n|---|---|\n| RFC-50 | Credits expire. |\n");
        replace_in(root, REGISTER, anchor, &insert);
        let (code, out) = text(
            &[
                "link",
                "policy-retention",
                "requires",
                "billing-decisions@RFC-8",
            ],
            root,
        );
        assert_eq!(code, 0, "{out}");
        let (code, out) = text(&["lock"], root);
        assert_eq!(code, 0, "padding {padding}: {out}");
        replace_in(root, REGISTER, "Credits expire.", "Credits expire yearly.");
        let (code, v) = json_of(&["stale"], root);
        assert_eq!(code, 0, "padding {padding}: {v}");
        assert_eq!(v["result"]["entries"], json!([]), "padding {padding}: {v}");
        let (code, out) = text(&["lock"], root);
        assert_eq!(code, 0, "padding {padding}: {out}");
        replace_in(
            root,
            REGISTER,
            anchor,
            "Credit notes reference the first invoice.\n",
        );
        let (_, v) = json_of(&["stale"], root);
        let e = v["result"]["entries"].as_array().unwrap();
        assert_eq!(e.len(), 1, "padding {padding}: {v}");
        assert_eq!(e[0]["dependency"], "billing-decisions@RFC-8", "{v}");
    }
}
