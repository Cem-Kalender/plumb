//! 012 T009 (US1; spec FR-001–FR-007, rows D1–D23 and D26 except D13, SC-001;
//! data-model.md "Record coverage", `MentionChanges`; research R1, R2): one test per row of the
//! spec's US1 table, named after the row, on in-memory copies of `tests/fixtures/ab012-anchor`
//! (the variants built here as the spec's fixture paragraph lists them). Every expectation is
//! written by hand from the spec table and the fixture's line numbers (its README).
//!
//! Rows D13 and D25 are in `crates/plumb-related/tests/related_012.rs` (plumb-core cannot
//! depend on plumb-related); D24 (MCP), the text output and the CLI side of D9–D11, D19 and D20
//! in `crates/plumb/tests/cli_anchor_report.rs`.
//!
//! Records are written with `notlinks::notlink` (the 0.1.10 `plumb notlink`) before the anchor,
//! unless the row says the record is an existing (0.1.9) one, written as a file line.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{corpus_from_files, layered_files};
use plumb_core::Corpus;
use plumb_core::edit::anchor::{AnchorRequest, AnchorRun, anchor};
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::notlinks::{NotlinkRequest, notlink, prune};
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-anchor";
const FERRY: &str = "notes/ferry.md";
const QUAY: &str = "notes/quay.md";
const PIER: &str = "notes/pier.md";
const DEC: &str = "regs/decisions.md";

/// The fixture's files (corpus-relative path → text), `plumb.toml` included.
struct Fx(BTreeMap<String, String>);

impl Fx {
    fn base() -> Fx {
        Fx(layered_files(FIXTURE, None))
    }

    /// `from` replaced by `to` in `path`, where `from` occurs exactly once.
    fn edit(mut self, path: &str, from: &str, to: &str) -> Fx {
        let text = self.0.get_mut(path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        *text = text.replacen(from, to, 1);
        self
    }

    /// D9–D11: the base without the `## Crossing` occurrence of `note-quay`.
    fn d9() -> Fx {
        Fx::base().edit(
            FERRY,
            "Boarding waits for note-quay and decision B2.",
            "Boarding waits for the harbour master and decision B2.",
        )
    }

    /// D15, D16, D19, D24: `names` as given; `note-quay` writes "Crossing" twice (7:12, 8:5).
    fn names(names: &str) -> Fx {
        Fx::base()
            .edit(
                "plumb.toml",
                "addresses = \"see-also\"\n",
                &format!("addresses = \"see-also\"\nnames = {names}\n"),
            )
            .edit(
                QUAY,
                "The quay opens at six.\nBoats moor at the east wall.\n",
                "The quay's Crossing is short.\nSee Crossing for the timetable.\n",
            )
    }

    fn d15() -> Fx {
        Fx::names("[{ headings = true }]")
    }

    /// D16: D15 with `code` among the names and `note-pier` carrying `code: Crossing`.
    fn d16() -> Fx {
        Fx::names("[\"code\", { headings = true }]").edit(
            PIER,
            "title: Pier notes\n",
            "title: Pier notes\ncode: Crossing\n",
        )
    }

    /// D18: `note-quay` declares `see-also reg-dec#rules` (its lines 9 and below unchanged).
    fn d18() -> Fx {
        Fx::base().edit(QUAY, "The quay opens at six.\n", "").edit(
            QUAY,
            "title: Quay notes\n",
            "title: Quay notes\nrefs: {see-also: [reg-dec#rules]}\n",
        )
    }

    /// D21: a second unanchored `## Crossing` after the first.
    fn d21() -> Fx {
        Fx::base().edit(
            FERRY,
            "## Fares\n",
            "## Crossing\n\nA second boat runs at noon.\n\n## Fares\n",
        )
    }

    /// D22: `dec` with `sections = ["reg-dec#log"]`, `## Pending` with `B3` after `## Log`;
    /// only `note-quay` cites `dec` keys outside `reg-dec` (`B1`, `B2`, `B3`).
    fn d22() -> Fx {
        Fx::base()
            .edit(
                "plumb.toml",
                "registers = [\"reg-dec\"]\n",
                "registers = [\"reg-dec\"]\nsections = [\"reg-dec#log\"]\n",
            )
            .edit(
                DEC,
                "## Rules\n",
                "## Pending\n\n| Key | Decision |\n|-----|----------|\n| B3 | Night boats sail with two crew. |\n\n## Rules\n",
            )
            .edit(
                FERRY,
                "note-quay and decision B2.",
                "note-quay and the last decision.",
            )
            .edit(FERRY, "Decision B9 is still open", "One decision is still open")
            .edit(QUAY, "Quay terms B1 and B2 hold.", "Quay terms B1, B2 and B3 hold.")
    }

    /// D26: a reference marker as the line directly under the unanchored `## Crossing`.
    fn d26() -> Fx {
        Fx::base().edit(
            FERRY,
            "## Crossing\n",
            "## Crossing\n<!-- plumb:see-also note-quay -->\n",
        )
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

/// A record line of `plumb.notlinks`.
fn line(from: &str, to: &str, text: &str) -> String {
    json!({"from": from, "to": to, "text": text, "reason": "r"}).to_string()
}

/// `plumb.notlinks` with existing (file) records.
fn file_records(c: &mut Corpus, records: &[(&str, &str, &str)]) {
    let mut text = String::from("{\"plumb_notlinks\":1}\n");
    for (f, t, x) in records {
        text.push_str(&line(f, t, x));
        text.push('\n');
    }
    c.set_notlinks(&text, false);
}

/// `plumb notlink <from> <to> --text <text> --reason r`: the refusal code, or `None` when the
/// record was written (then `c` holds the new file).
fn try_notlink(c: &mut Corpus, from: &str, to: &str, text: &str) -> Option<&'static str> {
    let run = notlink(
        c,
        &NotlinkRequest {
            from,
            to,
            text,
            reason: "r",
        },
    );
    if let Some(r) = run.result.refused {
        return Some(r.code);
    }
    c.notlinks = run.text;
    None
}

/// `plumb notlink` that must write the record.
fn record(c: &mut Corpus, from: &str, to: &str, text: &str) {
    assert_eq!(try_notlink(c, from, to, text), None, "{from} {to} {text}");
}

fn request<'a>(scope: &'a str, heading: &'a str) -> AnchorRequest<'a> {
    AnchorRequest {
        scope,
        heading,
        ..AnchorRequest::default()
    }
}

/// `plumb anchor <scope> <heading>`, which must not be refused: the run and the corpus after
/// the write.
fn anchored(c: &Corpus, scope: &str, heading: &str) -> (AnchorRun, Corpus) {
    let run = anchor(c, &request(scope, heading));
    assert!(
        run.result.refused.is_none(),
        "{scope} {heading}: {:?}",
        run.result.refused
    );
    let after = run.plan.apply(c);
    (run, after)
}

/// The result of the run as JSON.
fn result(run: &AnchorRun) -> Value {
    serde_json::to_value(&run.result).unwrap()
}

/// `mention_changes` of the run.
fn report(run: &AnchorRun) -> Value {
    let r = result(run);
    assert!(
        r.get("mention_changes").is_some(),
        "no mention_changes in {r}"
    );
    r["mention_changes"].clone()
}

/// `plumb mentions --all` as JSON.
fn all(c: &Corpus) -> Value {
    let run = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    );
    serde_json::to_value(&run.result).unwrap()
}

/// The element of list `list` at (`path`, `line`, `column`).
fn at(m: &Value, list: &str, path: &str, line: u64, column: u64) -> Value {
    m[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == path && e["line"] == line && e["column"] == column)
        .unwrap_or_else(|| panic!("no {list} element at {path}:{line}:{column} in {m}"))
        .clone()
}

/// The status of the entry at (`path`, `line`, `column`).
fn status(c: &Corpus, list: &str, path: &str, line: u64, column: u64) -> String {
    at(&all(c), list, path, line, column)["status"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The keys `(from, to, text)` of `unused_notlinks`.
fn unused(c: &Corpus) -> Vec<(String, String, String)> {
    all(c)["unused_notlinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["from"].as_str().unwrap().to_string(),
                u["to"].as_str().unwrap().to_string(),
                u["text"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// `plumb notlink --prune` prunes nothing.
fn prunes_nothing(c: &Corpus) {
    let run = prune(c);
    assert!(run.result.refused.is_none(), "{:?}", run.result.refused);
    assert!(
        run.result.pruned.is_empty(),
        "pruned {:?}",
        run.result.pruned
    );
    assert_eq!(run.text, None);
}

/// The members in which two elements differ (a member absent from both is equal).
fn differing(before: &Value, after: &Value) -> BTreeSet<String> {
    let (b, a) = (before.as_object().unwrap(), after.as_object().unwrap());
    b.keys()
        .chain(a.keys())
        .filter(|k| b.get(*k) != a.get(*k))
        .cloned()
        .collect()
}

fn set(members: &[&str]) -> BTreeSet<String> {
    members.iter().map(|s| s.to_string()).collect()
}

/// The members of a move: the mentioning item and the commands built from it (FR-004).
fn moved_members(list: &str) -> BTreeSet<String> {
    match list {
        "entries" => set(&["source", "link_command", "notlink_command"]),
        _ => set(&["source", "notlink_command"]),
    }
}

/// The changed pair of `list` whose `after` is at (`path`, `line`, `column`).
fn pair(r: &Value, list: &str, path: &str, line: u64, column: u64) -> (Value, Value) {
    let p = r["changed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p["list"] == list
                && p["after"]["path"] == path
                && p["after"]["line"] == line
                && p["after"]["column"] == column
        })
        .unwrap_or_else(|| panic!("no changed {list} pair at {path}:{line}:{column} in {r}"))
        .clone();
    (p["before"].clone(), p["after"].clone())
}

/// The places (list, path, line, column) of the `after` of every changed pair.
fn changed_places(r: &Value) -> Vec<(String, String, u64, u64)> {
    r["changed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["list"].as_str().unwrap().to_string(),
                p["after"]["path"].as_str().unwrap().to_string(),
                p["after"]["line"].as_u64().unwrap(),
                p["after"]["column"].as_u64().unwrap(),
            )
        })
        .collect()
}

fn place(list: &str, path: &str, line: u64, column: u64) -> (String, String, u64, u64) {
    (list.to_string(), path.to_string(), line, column)
}

/// The four occurrences under `## Crossing` after D1's anchor (marker line 11): each one line
/// below its line in the file before the write.
fn crossing_four() -> Vec<(String, String, u64, u64)> {
    vec![
        place("entries", FERRY, 13, 20),
        place("entries", FERRY, 13, 43),
        place("undefined", FERRY, 14, 10),
        place("unresolved_paths", FERRY, 14, 50),
    ]
}

/// Every changed pair is a move (only `source` and its commands differ) and `before`'s place
/// equals `after`'s.
fn all_moves(r: &Value) {
    for p in r["changed"].as_array().unwrap() {
        let list = p["list"].as_str().unwrap();
        assert_eq!(
            differing(&p["before"], &p["after"]),
            moved_members(list),
            "{p}"
        );
        for k in ["path", "line", "column"] {
            assert_eq!(p["before"][k], p["after"][k], "{p}");
        }
        assert_eq!(p["before"]["source"], "note-ferry", "{p}");
        assert_eq!(p["after"]["source"], "note-ferry#crossing", "{p}");
    }
}

fn counts(r: &Value) -> Value {
    r["counts"].clone()
}

fn added_counts(unlinked: u64, linked: u64, marked: u64, dismissed: u64, other: u64) -> Value {
    json!({"unlinked": unlinked, "linked": linked, "marked": marked, "dismissed": dismissed,
           "other": other})
}

/// The number of dismissed occurrences (mentions, undefined citations, unresolved paths).
fn dismissed_count(c: &Corpus) -> u64 {
    let m = all(c);
    ["dismissed", "undefined_dismissed", "unresolved_dismissed"]
        .iter()
        .map(|k| m["counts"][k].as_u64().unwrap_or(0))
        .sum()
}

fn expected(name: &str) -> Value {
    let path = common::fixture_dir(FIXTURE).join("expected").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn d01_document_record_keeps_dismissing_in_new_section() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry", "note-quay", "note-quay");
    assert_eq!(status(&c, "entries", FERRY, 12, 20), "dismissed");
    let (run, after) = anchored(&c, "note-ferry", "Crossing");
    let e = at(&all(&after), "entries", FERRY, 13, 20);
    assert_eq!(e["source"], "note-ferry#crossing");
    assert_eq!(e["target"], "note-quay");
    assert_eq!(e["status"], "dismissed");
    assert!(unused(&after).is_empty(), "{:?}", unused(&after));
    prunes_nothing(&after);
    let r = report(&run);
    let (b, a) = pair(&r, "entries", FERRY, 13, 20);
    assert_eq!(b["source"], "note-ferry");
    assert_eq!(a["source"], "note-ferry#crossing");
    assert_eq!(
        (&b["status"], &a["status"]),
        (&json!("dismissed"), &json!("dismissed"))
    );
    assert_eq!(result(&run), expected("d01.json"));
}

#[test]
fn d02_target_record_keeps_dismissing_in_new_section() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-quay", "reg-dec", "B2");
    let (run, after) = anchored(&c, "reg-dec", "Log");
    let e = at(&all(&after), "entries", QUAY, 9, 19);
    assert_eq!(e["target"], "reg-dec#log");
    assert_eq!(e["status"], "dismissed");
    assert!(unused(&after).is_empty());
    prunes_nothing(&after);
    let (b, a) = pair(&report(&run), "entries", QUAY, 9, 19);
    assert_eq!(
        (&b["target"], &a["target"]),
        (&json!("reg-dec"), &json!("reg-dec#log"))
    );
    assert_eq!(
        (&b["status"], &a["status"]),
        (&json!("dismissed"), &json!("dismissed"))
    );
}

#[test]
fn d03_record_survives_both_anchors() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry", "reg-dec", "B2");
    let (_, one) = anchored(&c, "note-ferry", "Crossing");
    assert_eq!(status(&one, "entries", FERRY, 13, 43), "dismissed");
    let (_, two) = anchored(&one, "reg-dec", "Log");
    let e = at(&all(&two), "entries", FERRY, 13, 43);
    assert_eq!(e["source"], "note-ferry#crossing");
    assert_eq!(e["target"], "reg-dec#log");
    assert_eq!(e["status"], "dismissed");
    assert!(unused(&two).is_empty());
    prunes_nothing(&two);
}

#[test]
fn d04_section_record_contains_its_subsection() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry#fares", "note-quay", "note-quay");
    let (_, after) = anchored(&c, "note-ferry", "Night fares");
    let e = at(&all(&after), "entries", FERRY, 23, 13);
    assert_eq!(e["source"], "note-ferry#night-fares");
    assert_eq!(e["status"], "dismissed");
    assert!(unused(&after).is_empty());
    prunes_nothing(&after);
}

#[test]
fn d05_sibling_section_is_not_contained() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry#fares", "note-quay", "note-quay");
    assert_eq!(status(&c, "entries", FERRY, 12, 20), "unlinked");
    let (_, after) = anchored(&c, "note-ferry", "Crossing");
    let e = at(&all(&after), "entries", FERRY, 13, 20);
    assert_eq!(e["source"], "note-ferry#crossing");
    assert_eq!(e["status"], "unlinked");
}

#[test]
fn d06_existing_document_record_covers_anchored_section() {
    let mut c = Fx::base().corpus();
    file_records(&mut c, &[("note-ferry", "note-quay", "note-quay")]);
    let e = at(&all(&c), "entries", FERRY, 22, 13);
    assert_eq!(e["source"], "note-ferry#fares");
    assert_eq!(e["status"], "dismissed");
}

#[test]
fn d07_undefined_citation_record_survives_anchor() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry", "dec:B9", "B9");
    assert_eq!(status(&c, "undefined", FERRY, 13, 10), "dismissed");
    let (run, after) = anchored(&c, "note-ferry", "Crossing");
    let u = at(&all(&after), "undefined", FERRY, 14, 10);
    assert_eq!(u["source"], "note-ferry#crossing");
    assert_eq!(u["status"], "dismissed");
    assert!(unused(&after).is_empty());
    prunes_nothing(&after);
    let (b, a) = pair(&report(&run), "undefined", FERRY, 14, 10);
    assert_eq!(
        (&b["source"], &a["source"]),
        (&json!("note-ferry"), &json!("note-ferry#crossing"))
    );
    assert_eq!(
        (&b["status"], &a["status"]),
        (&json!("dismissed"), &json!("dismissed"))
    );
}

#[test]
fn d08_unresolved_path_record_survives_anchor() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry", "path:", "old.md");
    assert_eq!(status(&c, "unresolved_paths", FERRY, 13, 50), "dismissed");
    let (_, after) = anchored(&c, "note-ferry", "Crossing");
    let u = at(&all(&after), "unresolved_paths", FERRY, 14, 50);
    assert_eq!(u["source"], "note-ferry#crossing");
    assert_eq!(u["status"], "dismissed");
    assert!(unused(&after).is_empty());
    prunes_nothing(&after);
}

#[test]
fn d09_notlink_from_containing_document() {
    let mut c = Fx::d9().corpus();
    assert_eq!(
        try_notlink(&mut c, "note-ferry", "note-quay", "note-quay"),
        None
    );
    let text = c.notlinks.clone().unwrap();
    assert!(
        text.contains("\"from\":\"note-ferry\",\"to\":\"note-quay\""),
        "{text}"
    );
    let e = at(&all(&c), "entries", FERRY, 22, 13);
    assert_eq!(e["source"], "note-ferry#fares");
    assert_eq!(e["status"], "dismissed");
}

#[test]
fn d10_notlink_again_is_already_dismissed() {
    let mut c = Fx::d9().corpus();
    record(&mut c, "note-ferry", "note-quay", "note-quay");
    assert_eq!(
        try_notlink(&mut c, "note-ferry", "note-quay", "note-quay"),
        Some("notlink.already-dismissed")
    );
}

#[test]
fn d11_notlink_from_section_without_occurrence_is_no_mention() {
    let c = Fx::d9().corpus();
    let (_, mut after) = anchored(&c, "note-ferry", "Crossing");
    assert_eq!(
        try_notlink(&mut after, "note-ferry#crossing", "note-quay", "note-quay"),
        Some("notlink.no-mention")
    );
}

#[test]
fn d12_document_record_contains_its_entry() {
    let mut c = Fx::base()
        .edit(
            "plumb.toml",
            "registers = [\"reg-dec\"]\n",
            "registers = [\"reg-dec\"]\nentries = true\n",
        )
        .corpus();
    file_records(&mut c, &[("note-quay", "reg-dec", "B1")]);
    let e = at(&all(&c), "entries", QUAY, 9, 12);
    assert_eq!(e["target"], "reg-dec@B1");
    assert_eq!(e["status"], "dismissed");
    assert!(unused(&c).is_empty());
}

#[test]
fn d14_only_moves_without_headings() {
    let c = Fx::base().corpus();
    let (run, _) = anchored(&c, "note-ferry", "Crossing");
    let r = report(&run);
    assert_eq!(r["added"], json!([]));
    assert_eq!(r["removed"], json!([]));
    assert_eq!(changed_places(&r), crossing_four());
    all_moves(&r);
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(0, 0, 0, 0, 0), "removed": 0, "changed": 4, "moved": 4})
    );
}

#[test]
fn d15_new_title_name_adds_its_mentions() {
    let c = Fx::d15().corpus();
    let (run, _) = anchored(&c, "note-ferry", "Crossing");
    let r = report(&run);
    let added = r["added"].as_array().unwrap();
    assert_eq!(added.len(), 2, "{r}");
    for (e, (line, column)) in added.iter().zip([(7, 12), (8, 5)]) {
        assert_eq!(e["list"], "entries");
        let m = &e["element"];
        assert_eq!(
            (&m["path"], &m["line"], &m["column"]),
            (&json!(QUAY), &json!(line), &json!(column))
        );
        assert_eq!(m["source"], "note-quay");
        assert_eq!(m["target"], "note-ferry#crossing");
        assert_eq!(m["kind"], "name");
        assert_eq!(m["text"], "Crossing");
        assert_eq!(m["status"], "unlinked");
    }
    assert_eq!(r["removed"], json!([]));
    assert_eq!(changed_places(&r), crossing_four());
    all_moves(&r);
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(2, 0, 0, 0, 0), "removed": 0, "changed": 4, "moved": 4})
    );
    assert_eq!(result(&run), expected("d15.json"));
}

#[test]
fn d16_new_title_makes_code_name_ambiguous() {
    let c = Fx::d16().corpus();
    let (run, _) = anchored(&c, "note-ferry", "Crossing");
    let r = report(&run);
    let removed: Vec<(Value, Value, Value, Value, Value)> = r["removed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            assert_eq!(e["list"], "entries", "{e}");
            let m = &e["element"];
            assert_eq!(m["target"], "note-pier", "{e}");
            assert_eq!(m["kind"], "name", "{e}");
            assert_eq!(m["text"], "Crossing", "{e}");
            (
                m["path"].clone(),
                m["line"].clone(),
                m["column"].clone(),
                m["source"].clone(),
                m["status"].clone(),
            )
        })
        .collect();
    assert_eq!(
        removed,
        vec![
            (
                json!(FERRY),
                json!(10),
                json!(4),
                json!("note-ferry"),
                json!("unlinked")
            ),
            (
                json!(QUAY),
                json!(7),
                json!(12),
                json!("note-quay"),
                json!("unlinked")
            ),
            (
                json!(QUAY),
                json!(8),
                json!(5),
                json!("note-quay"),
                json!("unlinked")
            ),
        ]
    );
    let added: Vec<&Value> = r["added"].as_array().unwrap().iter().collect();
    assert_eq!(added.len(), 2, "{r}");
    let mut fields = Vec::new();
    for e in added {
        assert_eq!(e["list"], "ambiguous_names", "{e}");
        assert_eq!(e["element"]["name"], "Crossing", "{e}");
        fields.push(e["element"]["field"].as_str().unwrap().to_string());
    }
    fields.sort();
    assert_eq!(fields, vec!["#heading", "code"]);
    assert_eq!(counts(&r)["removed"], 3);
    assert_eq!(counts(&r)["added"], added_counts(0, 0, 0, 0, 2));
    // T021 (US2, FR-010, FR-013): the title is unique among headings, so it carries a name; the
    // name is ambiguous with `note-pier`'s `code` (008 rule 3), so no open mention names it.
    assert_eq!(
        result(&run)["title_name"],
        json!({"title": "Crossing", "carries_name": true, "headings": 1,
            "documents": 0, "scanned": 4, "common": false})
    );
}

#[test]
fn d17_key_mentions_change_target() {
    let c = Fx::base().corpus();
    let (run, _) = anchored(&c, "reg-dec", "Log");
    let r = report(&run);
    assert_eq!(r["added"], json!([]));
    assert_eq!(r["removed"], json!([]));
    assert_eq!(
        changed_places(&r),
        vec![
            place("entries", FERRY, 12, 43),
            place("entries", QUAY, 9, 12),
            place("entries", QUAY, 9, 19),
        ]
    );
    for p in r["changed"].as_array().unwrap() {
        let (b, a) = (&p["before"], &p["after"]);
        assert_eq!(
            (&b["target"], &a["target"]),
            (&json!("reg-dec"), &json!("reg-dec#log"))
        );
        assert_eq!(
            (&b["status"], &a["status"]),
            (&json!("unlinked"), &json!("unlinked"))
        );
        assert_eq!(
            differing(b, a),
            set(&["target", "link_command", "marker", "notlink_command"]),
            "{p}"
        );
    }
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(0, 0, 0, 0, 0), "removed": 0, "changed": 3, "moved": 0})
    );
}

#[test]
fn d18_linked_key_mentions_become_unlinked() {
    let c = Fx::d18().corpus();
    assert_eq!(status(&c, "entries", QUAY, 9, 12), "linked");
    let (run, _) = anchored(&c, "reg-dec", "Log");
    let r = report(&run);
    assert_eq!(
        changed_places(&r),
        vec![
            place("entries", FERRY, 12, 43),
            place("entries", QUAY, 9, 12),
            place("entries", QUAY, 9, 19),
        ]
    );
    for column in [12, 19] {
        let (b, a) = pair(&r, "entries", QUAY, 9, column);
        assert_eq!(
            (&b["target"], &a["target"]),
            (&json!("reg-dec"), &json!("reg-dec#log"))
        );
        assert_eq!(
            (&b["status"], &a["status"]),
            (&json!("linked"), &json!("unlinked"))
        );
    }
    let (b, a) = pair(&r, "entries", FERRY, 12, 43);
    assert_eq!(
        (&b["status"], &a["status"]),
        (&json!("unlinked"), &json!("unlinked"))
    );
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(0, 0, 0, 0, 0), "removed": 0, "changed": 3, "moved": 0})
    );
}

#[test]
fn d21_ambiguous_heading_has_no_report() {
    let c = Fx::d21().corpus();
    let run = anchor(&c, &request("note-ferry", "Crossing"));
    let r = result(&run);
    assert_eq!(r["refused"]["rule"], "anchor.ambiguous-heading");
    assert!(r.get("mention_changes").is_none(), "{r}");
    assert!(run.plan.is_empty());
}

#[test]
fn d22_sections_naming_the_new_address_reach_the_whole_corpus() {
    let c = Fx::d22().corpus();
    let (run, _) = anchored(&c, "reg-dec", "Log");
    let r = report(&run);
    let removed: Vec<(String, String, u64, String, String)> = r["removed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let m = &e["element"];
            (
                e["list"].as_str().unwrap().to_string(),
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["source"].as_str().unwrap().to_string(),
                m["key"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let u = |path: &str, line: u64, source: &str, key: &str| {
        (
            "undefined".to_string(),
            path.to_string(),
            line,
            source.to_string(),
            key.to_string(),
        )
    };
    // reg-dec's rows after the marker (line 9) are one line down.
    assert_eq!(
        removed,
        vec![
            u(QUAY, 9, "note-quay", "B1"),
            u(QUAY, 9, "note-quay", "B2"),
            u(DEC, 13, "reg-dec", "B1"),
            u(DEC, 14, "reg-dec", "B2"),
        ]
    );
    let added: Vec<(String, u64, u64, String, String, String)> = r["added"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            assert_eq!(e["list"], "entries", "{e}");
            let m = &e["element"];
            assert_eq!(m["kind"], "key", "{e}");
            assert_eq!(m["status"], "unlinked", "{e}");
            (
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["source"].as_str().unwrap().to_string(),
                m["target"].as_str().unwrap().to_string(),
                m["text"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let k = |column: u64, text: &str| {
        (
            QUAY.to_string(),
            9,
            column,
            "note-quay".to_string(),
            "reg-dec#log".to_string(),
            text.to_string(),
        )
    };
    assert_eq!(added, vec![k(12, "B1"), k(16, "B2")]);
    assert_eq!(
        changed_places(&r),
        vec![
            place("undefined", QUAY, 9, 23),
            place("undefined", DEC, 20, 3)
        ]
    );
    for p in r["changed"].as_array().unwrap() {
        assert_eq!(differing(&p["before"], &p["after"]), set(&["hint"]), "{p}");
        assert_eq!(p["before"]["hint"], json!([]));
        assert_eq!(p["after"]["hint"], json!(["B1", "B2"]));
    }
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(2, 0, 0, 0, 0), "removed": 4, "changed": 2, "moved": 0})
    );
}

#[test]
fn d23_malformed_notlinks_line_makes_the_report_incomplete() {
    let mut c = Fx::base().corpus();
    record(&mut c, "note-ferry", "note-quay", "note-quay");
    let text = format!("{}{{\"from\":\"note-ferry\"\n", c.notlinks.clone().unwrap());
    c.set_notlinks(&text, false);
    let run = anchor(&c, &request("note-ferry", "Crossing"));
    assert!(run.result.refused.is_none());
    assert!(!run.plan.is_empty(), "the marker is still written");
    assert!(!run.complete);
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    let r = result(&run);
    assert_eq!(r["created"], true);
    let problems = r["notlinks_problems"].as_array().unwrap();
    assert!(
        problems
            .iter()
            .any(|p| p["code"] == "notlinks.malformed" && p["line"] == 3),
        "{r}"
    );
    assert!(r.get("mention_changes").is_some(), "{r}");
}

#[test]
fn d26_reference_counts_after_the_anchor() {
    let c = Fx::d26().corpus();
    let rules: Vec<String> = validate(&c)
        .result
        .findings
        .iter()
        .map(|f| f.rule.as_str().to_string())
        .collect();
    assert_eq!(rules, vec!["anchor.required"]);
    assert_eq!(status(&c, "entries", FERRY, 13, 20), "unlinked");
    let (run, after) = anchored(&c, "note-ferry", "Crossing");
    assert_eq!(result(&run)["line"], 11);
    let text = &after.files()[&plumb_core::model::RelPath::new(FERRY).unwrap()];
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[10], "<!-- plumb:anchor crossing -->");
    assert_eq!(lines[11], "<!-- plumb:see-also note-quay -->");
    assert!(validate(&after).result.findings.is_empty());
    let r = report(&run);
    let (b, a) = pair(&r, "entries", FERRY, 14, 20);
    assert_eq!(
        (&b["source"], &a["source"]),
        (&json!("note-ferry"), &json!("note-ferry#crossing"))
    );
    assert_eq!(
        (&b["status"], &a["status"]),
        (&json!("unlinked"), &json!("linked"))
    );
    assert_eq!(
        differing(&b, &a),
        set(&["source", "status", "link_command", "notlink_command"])
    );
    for (list, line, column) in [
        ("entries", 14, 43),
        ("undefined", 15, 10),
        ("unresolved_paths", 15, 50),
    ] {
        let (b, a) = pair(&r, list, FERRY, line, column);
        assert_eq!(differing(&b, &a), moved_members(list), "{list}");
    }
    assert_eq!(
        counts(&r),
        json!({"added": added_counts(0, 0, 0, 0, 0), "removed": 0, "changed": 4, "moved": 3})
    );
}

/// SC-001: with the distinct records of rows D1–D8, anchoring every unanchored heading one by
/// one keeps the number of dismissed occurrences and of records, and prunes nothing.
#[test]
fn sc001_anchoring_every_heading_keeps_decisions() {
    let records = [
        ("note-ferry", "note-quay", "note-quay"),
        ("note-quay", "reg-dec", "B2"),
        ("note-ferry", "reg-dec", "B2"),
        ("note-ferry#fares", "note-quay", "note-quay"),
        ("note-ferry", "dec:B9", "B9"),
        ("note-ferry", "path:", "old.md"),
    ];
    let mut c = Fx::base().corpus();
    file_records(&mut c, &records);
    assert!(unused(&c).is_empty(), "{:?}", unused(&c));
    let dismissed = dismissed_count(&c);
    assert_eq!(dismissed, 6, "D1–D8's occurrences");
    for (scope, heading) in [
        ("note-ferry", "Crossing"),
        ("note-ferry", "Night fares"),
        ("reg-dec", "Log"),
    ] {
        let (_, after) = anchored(&c, scope, heading);
        assert_eq!(dismissed_count(&after), dismissed, "after {heading}");
        assert!(
            unused(&after).is_empty(),
            "after {heading}: {:?}",
            unused(&after)
        );
        prunes_nothing(&after);
        assert_eq!(after.notlinks, c.notlinks, "anchor writes no record");
        c = after;
    }
}

#[test]
fn d19_dry_run_reports_d15_and_writes_nothing() {
    let c = Fx::d15().corpus();
    let run = anchor(
        &c,
        &AnchorRequest {
            dry_run: true,
            ..request("note-ferry", "Crossing")
        },
    );
    assert_eq!(result(&run), expected("d19.json"));
    let (write, _) = anchored(&c, "note-ferry", "Crossing");
    assert_eq!(report(&run), report(&write));
}

#[test]
fn d20_dry_run_of_an_anchored_heading_reports_nothing() {
    let c = Fx::base().corpus();
    let run = anchor(
        &c,
        &AnchorRequest {
            dry_run: true,
            ..request("note-ferry", "Fares")
        },
    );
    assert!(run.plan.is_empty());
    let r = result(&run);
    assert_eq!(
        (
            &r["address"],
            &r["created"],
            &r["already_anchored"],
            &r["dry_run"],
            &r["line"]
        ),
        (
            &json!("note-ferry#fares"),
            &json!(false),
            &json!(true),
            &json!(true),
            &json!(16)
        )
    );
    // Review 012-us1-1: the JSON itself tells a dry run on a new heading from one on an
    // anchored heading (the text's "would anchor" versus "already anchored").
    let new = result(&anchor(
        &c,
        &AnchorRequest {
            dry_run: true,
            ..request("note-ferry", "Crossing")
        },
    ));
    assert_eq!(
        (&new["created"], &new["already_anchored"], &new["dry_run"]),
        (&json!(false), &json!(false), &json!(true))
    );
    let m = report(&run);
    assert_eq!(
        (&m["added"], &m["removed"], &m["changed"]),
        (&json!([]), &json!([]), &json!([]))
    );
    assert_eq!(
        counts(&m),
        json!({"added": added_counts(0, 0, 0, 0, 0), "removed": 0, "changed": 0, "moved": 0})
    );
}
