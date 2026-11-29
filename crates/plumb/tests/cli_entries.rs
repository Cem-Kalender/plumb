//! 006 US6 (T060, T061; spec FR-050–FR-055, SC-008, contracts/syntax.md "Entries"): entry
//! addresses `<doc-id>@<key>` on the `entries` fixture (table, list and heading registers), the
//! `entries-errors` fixture (a marker in a non-entry row, entry addresses that name no entry
//! node), and the 10,000-line register of the onboarding fixture with `entries = true`.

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

fn copy(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(name), dir.path());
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

fn read(root: &Path, rel: &str) -> String {
    std::fs::read_to_string(root.join(rel)).unwrap()
}

fn replace_in(root: &Path, rel: &str, from: &str, to: &str) {
    let t = read(root, rel);
    assert!(t.contains(from), "{rel}: `{from}`");
    std::fs::write(root.join(rel), t.replacen(from, to, 1)).unwrap();
}

fn entries() -> PathBuf {
    fixture_dir("entries")
}

// ---------------------------------------------------------------------------------------------
// The `entries` fixture (T060)

/// The fixture is clean and its committed lock and snapshot are what `plumb lock` writes.
#[test]
fn entries_fixture_is_clean_and_locked() {
    let (code, v) = json_of(&["validate"], &entries());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["findings"], json!([]));
    let (code, out) = text(&["lock", "--check"], &entries());
    assert_eq!(code, 0, "{out}");
}

/// `graph`: entry nodes of kind `entry` with their owner as `parent` and the key's line; the
/// committed expectation (`expected/graph.json`) checked by hand against the fixture.
#[test]
fn graph_has_entry_nodes() {
    let (code, v) = json_of(&["graph"], &entries());
    assert_eq!(code, 0);
    let want: Value =
        serde_json::from_str(&read(&entries(), "expected/graph.json")).expect("expected graph");
    assert_eq!(v, want);
    let node = |a: &str| {
        v["result"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["address"] == a)
            .cloned()
    };
    let e = node("register-decisions@ADR-12").expect("table-row entry");
    assert_eq!(
        (&e["kind"], &e["parent"], &e["line"], &e["path"]),
        (
            &json!("entry"),
            &json!("register-decisions#log"),
            &json!(19),
            &json!("docs/decisions.md")
        )
    );
    let e = node("register-checks@CHK-2").expect("list-item entry");
    assert_eq!(
        (&e["kind"], &e["parent"]),
        (&json!("entry"), &json!("register-checks#daily"))
    );
    // Headings never define entries (FR-051), also with `entries = true`.
    for gone in [
        "register-decisions@ADR-7",
        "register-standards@STD-1",
        "register-standards@STD-2",
    ] {
        assert!(node(gone).is_none(), "{gone}");
    }
    // The anchored register heading keeps its section and edges.
    assert_eq!(node("register-standards#std-1").unwrap()["kind"], "section");
    let edges: Vec<String> = v["result"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| format!("{} {} {}", e["from"], e["type"], e["to"]).replace('"', ""))
        .collect();
    assert_eq!(
        edges,
        [
            "pol-retention requires register-checks@CHK-2",
            "pol-retention#scope requires register-decisions@ADR-12",
            "register-checks@CHK-2 requires rule-logging",
            "register-decisions#retired see-also rule-logging",
            "register-decisions@ADR-3 requires rule-logging",
            "rule-logging#scope requires register-standards#std-1",
        ]
    );
}

/// Lock: one node line per entry without `src`; snapshot: entry lines with the row's or item's
/// text for the hard-reference targets (FR-051, contracts/syntax.md).
#[test]
fn lock_and_snapshot_have_entry_lines() {
    let lock = read(&entries(), "plumb.lock");
    let entry_lines: Vec<&str> = lock.lines().filter(|l| l.contains("@")).collect();
    assert_eq!(entry_lines.len(), 9 + 4, "{lock}"); // 9 entry nodes, 4 edges touching entries
    let adr12 = lock
        .lines()
        .find(|l| l.starts_with("{\"node\":\"register-decisions@ADR-12\""))
        .unwrap();
    let v: Value = serde_json::from_str(adr12).unwrap();
    assert_eq!(v["path"], "docs/decisions.md");
    assert!(v.get("src").is_none());
    assert_eq!(v.as_object().unwrap().len(), 3);
    let snap = read(&entries(), "plumb.snapshot");
    let fp = v["fp"].as_str().unwrap();
    assert!(
        snap.contains(&format!(
            "@ register-decisions@ADR-12 {fp}\n| | ADR-12 | Keep access logs seven years | accepted |\n@ "
        )),
        "{snap}"
    );
    assert!(
        snap.contains(
            "| - CHK-2 Compare the access log size with yesterday's. <!-- plumb:requires rule-logging -->\n|   - Investigate a drop of more than half.\n|   - Record the result in the operations log.\n@ "
        ),
        "{snap}"
    );
}

/// The `entries-errors` fixture: a reference marker in a row that is no entry is
/// `marker.misplaced`; an entry address naming no entry node is `ref.unknown-target` in
/// frontmatter and markers, with the address that contains the key as suggestion (a heading's
/// anchored section, or the file for an unanchored heading); 001's `anchor.required` is
/// unchanged.
#[test]
fn entry_addresses_without_entry_are_unknown_targets() {
    let (code, v) = json_of(&["validate"], &fixture_dir("entries-errors"));
    assert_eq!(code, 1);
    let got: Vec<Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["rule"], f["path"], f["line"], f["value"], f["suggestion"]]))
        .collect();
    assert_eq!(
        got,
        [
            json!([
                "marker.misplaced",
                "docs/decisions.md",
                21,
                "<!-- plumb:requires rule-logging -->",
                null
            ]),
            json!([
                "ref.unknown-target",
                "policies/archive.md",
                7,
                "register-decisions@ADR-7",
                "register-decisions#retired"
            ]),
            json!([
                "ref.unknown-target",
                "policies/archive.md",
                13,
                "register-standards@STD-1",
                "register-standards#std-1"
            ]),
            json!([
                "ref.unknown-target",
                "policies/archive.md",
                14,
                "register-standards@STD-2",
                "register-standards"
            ]),
            json!([
                "ref.unknown-target",
                "policies/archive.md",
                15,
                "register-decisions@ADR-99",
                null
            ]),
            json!([
                "anchor.required",
                "policies/archive.md",
                19,
                "Unanchored",
                null
            ]),
        ]
    );
}

/// Citations of heading-defined keys resolve to the innermost addressable item containing the
/// heading (FR-051): `ADR-7` to the anchored `retired` section, `STD-2` (unanchored heading) to
/// the file. `register-decisions@ADR-7` in prose is no address mention of an entry.
#[test]
fn heading_keys_resolve_to_their_containing_item() {
    let (_, v) = json_of(&["mentions", "--all"], &fixture_dir("entries-errors"));
    let got: Vec<String> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["path"] == "policies/archive.md")
        .map(|m| format!("{} {} {}", m["text"], m["kind"], m["target"]).replace('"', ""))
        .collect();
    assert_eq!(
        got,
        [
            "ADR-7 key register-decisions#retired",
            "STD-1 key register-standards#std-1",
            "STD-2 key register-standards",
            "register-decisions address register-decisions",
            "ADR-7 key register-decisions#retired",
        ]
    );
}

/// `plumb link`, `impact`, `requirements`, `rename-id`, `ack` and `escalate` refuse an entry
/// address that names no entry node, naming the address that contains the key (FR-054).
#[test]
fn heading_key_address_is_refused_everywhere() {
    let dir = copy("entries");
    let root = dir.path();
    let refused = |args: &[&str]| {
        let (code, v) = json_of(args, root);
        assert_ne!(code, 0, "{args:?}: {v}");
        v
    };
    for (args, key) in [
        (
            &[
                "link",
                "pol-retention#scope",
                "requires",
                "register-decisions@ADR-7",
            ][..],
            "refused",
        ),
        (
            &[
                "link",
                "register-decisions@ADR-7",
                "requires",
                "rule-logging",
            ],
            "refused",
        ),
        (
            &[
                "rename-id",
                "register-decisions@ADR-7",
                "register-decisions@ADR-8",
            ],
            "refused",
        ),
    ] {
        let v = refused(args);
        let r = &v["result"][key];
        assert_eq!(r["rule"], "ref.unknown-target", "{args:?}: {v}");
        assert_eq!(
            r["suggestion"], "register-decisions#retired",
            "{args:?}: {v}"
        );
    }
    for cmd in ["impact", "requirements"] {
        let (_, v) = json_of(&[cmd, "register-standards@STD-1"], root);
        let r = &v["result"]["refused"];
        assert_eq!(r["rule"], "ref.unknown-target", "{cmd}: {v}");
        assert_eq!(r["suggestion"], "register-standards#std-1", "{cmd}: {v}");
    }
    let (code, out) = text(
        &[
            "ack",
            "pol-retention#scope",
            "--on",
            "register-decisions@ADR-7",
            "--reason",
            "r",
        ],
        root,
    );
    assert_ne!(code, 0);
    assert!(out.contains("use `register-decisions#retired`"), "{out}");
    let (code, out) = text(
        &[
            "escalate",
            "pol-retention#scope",
            "--on",
            "register-decisions@ADR-7",
            "--question",
            "q?",
        ],
        root,
    );
    assert_ne!(code, 0);
    assert!(out.contains("use `register-decisions#retired`"), "{out}");
    // Nothing was written.
    assert_eq!(
        read(root, "docs/decisions.md"),
        read(&entries(), "docs/decisions.md")
    );
    assert!(!root.join("plumb.acks").exists() && !root.join("plumb.escalations").exists());
}

/// Switching `entries` on for a heading register changes nothing: no entry node, the anchored
/// section keeps its edges, lock lines and acknowledgements (FR-051, research R12).
#[test]
fn entries_on_a_heading_register_keep_edges_and_acks() {
    let off = copy("entries");
    let p = off.path();
    let schema = read(p, "plumb.toml");
    let (std_on, std_off) = (
        "registers = [\"register-standards\"]\nentries = true\n",
        "registers = [\"register-standards\"]\n",
    );
    assert!(schema.contains(std_on));
    std::fs::write(p.join("plumb.toml"), schema.replace(std_on, std_off)).unwrap();
    let (code, out) = text(&["lock", "--check"], p);
    assert_eq!(
        code, 0,
        "same lock without entries for the heading register: {out}"
    );
    // A stale pair on the heading's section, acknowledged with entries off ...
    replace_in(
        p,
        "docs/standards.md",
        "outside the storage system",
        "in a separate vault",
    );
    let (code, out) = text(
        &[
            "ack",
            "rule-logging#scope",
            "--on",
            "register-standards#std-1",
            "--reason",
            "still holds",
        ],
        p,
    );
    assert_eq!(code, 0, "{out}");
    let (_, off_stale) = json_of(&["stale"], p);
    // ... stays acknowledged with entries on.
    std::fs::write(p.join("plumb.toml"), &schema).unwrap();
    let (_, on_stale) = json_of(&["stale"], p);
    assert_eq!(on_stale, off_stale);
    assert_eq!(on_stale["result"]["counts"]["acknowledged"], 1);
}

/// `plumb link` with an entry source writes an inline marker at the end of the row's first
/// cell or the item's first line (FR-053); validation accepts it there, the reference is an
/// edge from the entry, and a second identical call changes nothing.
#[test]
fn link_from_an_entry_writes_an_inline_marker() {
    let dir = copy("entries");
    let root = dir.path();
    let (code, out) = text(
        &[
            "link",
            "register-decisions@ADR-12",
            "requires",
            "rule-logging#scope",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(
        &["link", "register-checks@CHK-1", "see-also", "rule-logging"],
        root,
    );
    assert_eq!(code, 0, "{out}");
    assert!(read(root, "docs/decisions.md").contains(
        "| ADR-12 <!-- plumb:requires rule-logging#scope --> | Keep access logs seven years | accepted |\n"
    ));
    assert!(read(root, "docs/checks.md").contains(
        "- CHK-1 Confirm the nightly backup finished. <!-- plumb:see-also rule-logging -->\n- CHK-2"
    ));
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, &v["result"]["findings"]), (0, &json!([])));
    let (_, g) = json_of(&["graph"], root);
    let has = |from: &str, to: &str| {
        g["result"]["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"] == from && e["to"] == to)
    };
    assert!(has("register-decisions@ADR-12", "rule-logging#scope"));
    assert!(has("register-checks@CHK-1", "rule-logging"));
    // Idempotent.
    let before = read(root, "docs/decisions.md");
    let (code, _) = text(
        &[
            "link",
            "register-decisions@ADR-12",
            "requires",
            "rule-logging#scope",
        ],
        root,
    );
    assert_eq!(code, 0);
    assert_eq!(read(root, "docs/decisions.md"), before);
    // An entry referencing its own section or file is a self reference.
    let (code, v) = json_of(
        &[
            "link",
            "register-decisions@ADR-12",
            "requires",
            "register-decisions#log",
        ],
        root,
    );
    assert_ne!(code, 0);
    assert_eq!(v["result"]["refused"]["rule"], "ref.self", "{v}");
}

/// `coverage` with entry selectors (node kind `entry`).
#[test]
fn coverage_selects_entries() {
    let (code, v) = json_of(
        &[
            "coverage",
            "--from=register",
            "--from-kind=entry",
            "--to=rule",
            "--covered",
        ],
        &entries(),
    );
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    assert_eq!(
        (&r["covered_count"], &r["uncovered_count"]),
        (&json!(2), &json!(7))
    );
    let covered: Vec<&str> = r["covered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            assert_eq!(c["kind"], "entry");
            c["address"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        covered,
        ["register-checks@CHK-2", "register-decisions@ADR-3"]
    );
    let (code, v) = json_of(
        &[
            "coverage",
            "--from=policy",
            "--to=register",
            "--to-kind=entry",
        ],
        &entries(),
    );
    assert_eq!(code, 0);
    assert_eq!(v["result"]["uncovered_count"], 0, "{v}");
}

/// `view`: entry references are links between their documents (an entry end maps to its
/// register, as a section end does).
#[test]
fn view_shows_entry_references() {
    let dir = copy("entries");
    let root = dir.path();
    let (code, v) = json_of(&["view", "--out", "view.html"], root);
    assert_eq!(code, 0, "{v}");
    let html = read(root, "view.html");
    let start = html.find("<script type=\"application/json\" id=\"plumb-view-data\">");
    let data: Value = match start {
        Some(s) => {
            let s = html[s..].find('>').map(|i| s + i + 1).unwrap();
            let e = html[s..].find("</script>").map(|i| s + i).unwrap();
            serde_json::from_str(&html[s..e]).unwrap()
        }
        None => panic!("no data block"),
    };
    let docs: Vec<&str> = data["docs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    let links: Vec<(String, String, String)> = data["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                docs[l["s"].as_u64().unwrap() as usize].to_string(),
                docs[l["t"].as_u64().unwrap() as usize].to_string(),
                l["type"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    for (s, t, ty) in [
        ("pol-retention", "register-checks", "requires"),
        ("pol-retention", "register-decisions", "requires"),
        ("register-checks", "rule-logging", "requires"),
        ("register-decisions", "rule-logging", "requires"),
    ] {
        assert!(
            links.contains(&(s.into(), t.into(), ty.into())),
            "{s} -> {t}: {links:?}"
        );
    }
    assert_eq!(data["not_shown"]["references"], 0, "{}", data["not_shown"]);
}

/// The key alphabet: a numbering with `entries = true` whose pattern can match other characters
/// is a schema error (`entries-key-alphabet`).
#[test]
fn entries_need_the_key_alphabet() {
    let dir = copy("entries");
    let root = dir.path();
    replace_in(
        root,
        "plumb.toml",
        "pattern = \"CHK-[1-9][0-9]*\"",
        "pattern = \"CHK/[1-9][0-9]*\"",
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!(code, 3, "{v}");
    assert!(v.to_string().contains("entries-key-alphabet"), "{v}");
}

// ---------------------------------------------------------------------------------------------
// The 10,000-line register of the onboarding fixture (T061, SC-008)

const POLICY: &str = "policies-access-invoice-0010";

/// A copy of the onboarding fixture with `entries = true` for `adr` and the policy's `scope`
/// section requiring `register-decisions@ADR-12`, locked.
fn register() -> tempfile::TempDir {
    let dir = copy("onboarding");
    let root = dir.path();
    replace_in(
        root,
        "plumb.toml",
        "registers = [\"register-decisions\"]\n",
        "registers = [\"register-decisions\"]\nentries = true\n",
    );
    let (code, out) = text(
        &[
            "link",
            &format!("{POLICY}#scope"),
            "requires",
            "register-decisions@ADR-12",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(&["lock"], root);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        read(root, "plumb.lock")
            .matches("{\"node\":\"register-decisions@")
            .count(),
        1999
    );
    dir
}

const ROW_12: &str = "| ADR-12 | Replaces ADR-9 for retention | superseded |";
const ROW_13: &str = "| ADR-13 | Customer expense purchase | proposed |";

/// Changing row `ADR-13` makes nothing stale; changing row `ADR-12` makes exactly the policy
/// stale, with the row's old and new text only; `requirements` shows the row only (SC-008).
#[test]
fn only_the_changed_entry_makes_its_dependents_stale() {
    let dir = register();
    let root = dir.path();
    replace_in(
        root,
        "docs/decisions.md",
        ROW_13,
        "| ADR-13 | Customer expense purchase | accepted |",
    );
    let (code, v) = json_of(&["stale"], root);
    assert_eq!(code, 0);
    assert_eq!(v["result"]["entries"], json!([]), "{v}");
    let new_12 = "| ADR-12 | Replaces ADR-9 for retention | withdrawn |";
    replace_in(root, "docs/decisions.md", ROW_12, new_12);
    let (_, v) = json_of(&["stale"], root);
    let e = v["result"]["entries"].as_array().unwrap();
    assert_eq!(e.len(), 1, "{v}");
    assert_eq!(e[0]["dependent"], format!("{POLICY}#scope"));
    assert_eq!(e[0]["dependency"], "register-decisions@ADR-12");
    assert_eq!(e[0]["change"]["old"]["text"], format!("{ROW_12}\n"));
    assert_eq!(e[0]["change"]["new"]["text"], format!("{new_12}\n"));
    let (_, v) = json_of(&["requirements", &format!("{POLICY}#scope")], root);
    let direct = v["result"]["direct"].as_array().unwrap();
    assert_eq!(direct.len(), 1, "{v}");
    assert_eq!(direct[0]["address"], "register-decisions@ADR-12");
    assert_eq!(direct[0]["text"], format!("{new_12}\n"));
    // ack and escalate take the entry address (FR-054).
    let (code, out) = text(
        &[
            "escalate",
            &format!("{POLICY}#scope"),
            "--on",
            "register-decisions@ADR-12",
            "--question",
            "Is withdrawn right?",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(
        &[
            "ack",
            &format!("{POLICY}#scope"),
            "--on",
            "register-decisions@ADR-12",
            "--reason",
            "withdrawn still covers it",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, v) = json_of(&["check"], root);
    assert_eq!(code, 0, "{v}");
}

/// `impact` of an entry lists the dependents of the entry, of its enclosing section and of the
/// register file, as for a section (001/FR-015).
#[test]
fn impact_of_an_entry_includes_owner_dependents() {
    let dir = register();
    let root = dir.path();
    let (code, out) = text(
        &[
            "link",
            "policies-access-reporting-0002#scope",
            "requires",
            "register-decisions",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, v) = json_of(&["impact", "register-decisions@ADR-12"], root);
    assert_eq!(code, 0);
    let mut got: Vec<&str> = v["result"]["direct"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["address"].as_str().unwrap())
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            &format!("{POLICY}#scope")[..],
            "policies-access-reporting-0002#scope"
        ]
    );
    // ADR-13's impact has the file's dependent, not ADR-12's.
    let (_, v) = json_of(&["impact", "register-decisions@ADR-13"], root);
    let got: Vec<&str> = v["result"]["direct"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["address"].as_str().unwrap())
        .collect();
    assert_eq!(got, ["policies-access-reporting-0002#scope"]);
}

/// `rename-id` of an entry rewrites the key in the row and every reference, ack and lock entry,
/// in one step; a rename alone makes nothing stale and keeps `lock --check` passing.
#[test]
fn rename_id_of_an_entry() {
    let dir = register();
    let root = dir.path();
    let (code, out) = text(
        &[
            "rename-id",
            "register-decisions@ADR-12",
            "register-decisions@ADR-2000",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let reg = read(root, "docs/decisions.md");
    assert!(reg.contains("| ADR-2000 | Replaces ADR-9 for retention | superseded |\n"));
    assert!(!reg.contains(ROW_12));
    assert!(
        read(
            root,
            &format!("policies/{}.md", &POLICY["policies-".len()..])
        )
        .contains("<!-- plumb:requires register-decisions@ADR-2000 -->")
    );
    let lock = read(root, "plumb.lock");
    assert!(lock.contains("{\"node\":\"register-decisions@ADR-2000\""));
    assert!(!lock.contains("register-decisions@ADR-12\""));
    let (code, out) = text(&["lock", "--check"], root);
    assert_eq!(code, 0, "{out}");
    let (_, v) = json_of(&["stale"], root);
    assert_eq!(v["result"]["entries"], json!([]), "{v}");
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, &v["result"]["findings"]), (0, &json!([])));
}

/// A key renumbered by hand: the reference reports the deleted target with its old location
/// (FR-009a), and `rename-id` accepts the entry addresses (US6 scenario 6).
#[test]
fn renumbered_entry_is_a_deleted_target() {
    let dir = register();
    let root = dir.path();
    replace_in(
        root,
        "docs/decisions.md",
        ROW_12,
        "| ADR-2001 | Replaces ADR-9 for retention | superseded |",
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!(code, 1);
    let f = &v["result"]["findings"][0];
    assert_eq!(
        (&f["rule"], &f["value"]),
        (
            &json!("ref.deleted-target"),
            &json!("register-decisions@ADR-12")
        )
    );
    assert!(
        f["message"].as_str().unwrap().contains("docs/decisions.md"),
        "{f}"
    );
    let (code, out) = text(
        &[
            "rename-id",
            "register-decisions@ADR-12",
            "register-decisions@ADR-2001",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, &v["result"]["findings"]), (0, &json!([])));
}

/// `rename-id` of a register named by ID in plumb.toml with entries is refused (its entries
/// would be gone); after the ID is changed by hand in the document and plumb.toml, the moved
/// form rewrites every reference to its entries (`<old>@<key>` → `<new>@<key>`).
#[test]
fn rename_id_of_a_register_with_entries() {
    let dir = copy("entries");
    let root = dir.path();
    let (code, v) = json_of(&["rename-id", "register-decisions", "register-log"], root);
    assert_ne!(code, 0);
    assert_eq!(
        v["result"]["refused"]["rule"], "numbering.unknown-register",
        "{v}"
    );
    assert_eq!(
        read(root, "docs/decisions.md"),
        read(&entries(), "docs/decisions.md")
    );
    replace_in(
        root,
        "docs/decisions.md",
        "id: register-decisions",
        "id: register-log",
    );
    replace_in(
        root,
        "plumb.toml",
        "registers = [\"register-decisions\"]",
        "registers = [\"register-log\"]",
    );
    let (code, out) = text(&["rename-id", "register-decisions", "register-log"], root);
    assert_eq!(code, 0, "{out}");
    assert!(
        read(root, "policies/retention.md").contains("<!-- plumb:requires register-log@ADR-12 -->")
    );
    assert!(read(root, "plumb.lock").contains("{\"node\":\"register-log@ADR-12\""));
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, &v["result"]["findings"]), (0, &json!([])));
    let (_, v) = json_of(&["stale"], root);
    assert_eq!(v["result"]["entries"], json!([]), "{v}");
}

/// CRLF registers keep their line endings when `link` writes an inline marker into an entry
/// and when `rename-id` rewrites an entry's key.
#[test]
fn crlf_registers_keep_their_line_endings() {
    let dir = copy("entries");
    let root = dir.path();
    let crlf = read(root, "docs/decisions.md").replace('\n', "\r\n");
    std::fs::write(root.join("docs/decisions.md"), &crlf).unwrap();
    let (code, out) = text(
        &[
            "link",
            "register-decisions@ADR-12",
            "requires",
            "rule-logging#scope",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = text(
        &[
            "rename-id",
            "register-decisions@ADR-12",
            "register-decisions@ADR-14",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    let after = read(root, "docs/decisions.md");
    assert_eq!(after.matches("\r\n").count(), after.matches('\n').count());
    assert!(after.contains(
        "| ADR-14 <!-- plumb:requires rule-logging#scope --> | Keep access logs seven years | accepted |\r\n"
    ));
}

/// `link` from entries whose key is written in a code span or with emphasis, in a row (with an
/// escaped pipe in the first cell) and in a list item: the marker lands at the end of the first
/// cell or line, the parse reads it as the entry's reference, and a second call changes nothing.
#[test]
fn link_from_code_span_and_emphasis_keys() {
    let dir = copy("entries");
    let root = dir.path();
    replace_in(root, "docs/decisions.md", "| ADR-11 |", "| `ADR-11` |");
    replace_in(
        root,
        "docs/decisions.md",
        "| ADR-2 |",
        "| **ADR-2** `x\\|y` |",
    );
    replace_in(root, "docs/checks.md", "- CHK-3 ", "- `CHK-3` ");
    let links = [
        (
            "register-decisions@ADR-11",
            "| `ADR-11` <!-- plumb:requires rule-logging --> | Back up nightly |",
        ),
        (
            "register-decisions@ADR-2",
            "| **ADR-2** `x\\|y` <!-- plumb:requires rule-logging --> | Review every change |",
        ),
        (
            "register-checks@CHK-3",
            "- `CHK-3` Rotate the on-call phone. <!-- plumb:requires rule-logging -->\n",
        ),
    ];
    for _ in 0..2 {
        for (src, _) in links {
            let (code, out) = text(&["link", src, "requires", "rule-logging"], root);
            assert_eq!(code, 0, "{src}: {out}");
        }
    }
    let all = read(root, "docs/decisions.md") + &read(root, "docs/checks.md");
    for (src, line) in links {
        assert_eq!(all.matches(line).count(), 1, "{src}:\n{all}");
    }
    assert_eq!(
        all.matches("<!-- plumb:requires rule-logging -->").count(),
        5
    );
    let (code, v) = json_of(&["validate"], root);
    assert_eq!((code, &v["result"]["findings"]), (0, &json!([])));
    let (_, g) = json_of(&["graph"], root);
    for (src, _) in links {
        assert!(
            g["result"]["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["from"] == src && e["to"] == "rule-logging"),
            "{src}"
        );
    }
}

/// `rename-id` of an entry keeps acknowledged and escalated pairs on the entry, on its owner
/// section and on its file as they were (their recorded fingerprints follow the rename).
#[test]
fn rename_id_of_an_entry_keeps_acks_and_escalations() {
    let dir = copy("entries");
    let root = dir.path();
    for (src, to) in [
        ("pol-retention#scope", "register-decisions#log"),
        ("pol-retention", "register-decisions"),
    ] {
        let (code, out) = text(&["link", src, "requires", to], root);
        assert_eq!(code, 0, "{out}");
    }
    let (code, out) = text(&["lock"], root);
    assert_eq!(code, 0, "{out}");
    replace_in(root, "docs/decisions.md", "seven years", "ten years");
    for (verb, dependent, dependency, extra) in [
        (
            "ack",
            "pol-retention#scope",
            "register-decisions@ADR-12",
            ["--reason", "holds"],
        ),
        (
            "ack",
            "pol-retention",
            "register-decisions",
            ["--reason", "holds"],
        ),
        (
            "escalate",
            "pol-retention#scope",
            "register-decisions#log",
            ["--question", "Ten?"],
        ),
    ] {
        let mut args = vec![verb, dependent, "--on", dependency];
        args.extend(extra);
        let (code, out) = text(&args, root);
        assert_eq!(code, 0, "{out}");
    }
    let statuses = |root: &Path| {
        let (_, v) = json_of(&["stale"], root);
        let mut s: Vec<String> = v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                format!("{} {} {}", e["dependent"], e["dependency"], e["status"]).replace('"', "")
            })
            .collect();
        s.sort();
        s
    };
    let before = statuses(root);
    assert_eq!(
        before,
        [
            "pol-retention register-decisions acknowledged",
            "pol-retention#scope register-decisions#log escalated",
            "pol-retention#scope register-decisions@ADR-12 acknowledged",
        ]
    );
    let (check_before, _) = text(&["check"], root);
    let (code, out) = text(
        &[
            "rename-id",
            "register-decisions@ADR-12",
            "register-decisions@ADR-120",
        ],
        root,
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        statuses(root),
        before
            .iter()
            .map(|s| s.replace("@ADR-12 ", "@ADR-120 "))
            .collect::<Vec<_>>()
    );
    assert_eq!(text(&["check"], root).0, check_before);
}
