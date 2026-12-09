//! 012 T010 (US1; spec FR-003–FR-007, rows D9–D11, D15–D16, D18–D24; contracts/cli.md and
//! contracts/json.md `anchor`; T021 (US2, FR-013) added the title line and `title_name` by hand to
//! D15, D16, D19 and D24): `plumb anchor`'s
//! mention report through the CLI and MCP on temporary copies of `tests/fixtures/ab012-anchor`
//! (the variants written as the spec's fixture paragraph lists them). Text and JSON written by
//! hand from the contracts and the fixture's line numbers (its README); D15's and D19's JSON are
//! the fixture's `expected/d15.json` and `expected/d19.json`.

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const FERRY: &str = "notes/ferry.md";
const QUAY: &str = "notes/quay.md";

/// A temporary directory with the fixture at `kb/`, `edits` applied as (path, from, to), each
/// `from` occurring exactly once.
fn project(edits: &[(&str, &str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().join("kb");
    mcp_session::copy_dir(&fixture_dir("ab012-anchor"), &kb);
    for (path, from, to) in edits {
        let p = kb.join(path);
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    }
    (tmp, kb)
}

/// The D15 variant: headings are names; `note-quay` writes "Crossing" twice.
const D15: [(&str, &str, &str); 2] = [
    (
        "plumb.toml",
        "addresses = \"see-also\"\n",
        "addresses = \"see-also\"\nnames = [{ headings = true }]\n",
    ),
    (
        QUAY,
        "The quay opens at six.\nBoats moor at the east wall.\n",
        "The quay's Crossing is short.\nSee Crossing for the timetable.\n",
    ),
];

/// The D18 variant: `note-quay` declares `see-also reg-dec#rules`.
const D18: [(&str, &str, &str); 2] = [
    (QUAY, "The quay opens at six.\n", ""),
    (
        QUAY,
        "title: Quay notes\n",
        "title: Quay notes\nrefs: {see-also: [reg-dec#rules]}\n",
    ),
];

/// The D9–D11 variant: no `note-quay` under `## Crossing`.
const D9: [(&str, &str, &str); 1] = [(
    FERRY,
    "Boarding waits for note-quay and decision B2.",
    "Boarding waits for the harbour master and decision B2.",
)];

fn plumb(kb: &Path, json: bool, args: &[&str]) -> common::Output {
    let mut full: Vec<&str> = Vec::new();
    if json {
        full.extend(["--format", "json"]);
    }
    full.extend_from_slice(args);
    run_cli(&full, kb, &WalkdirLister, Some(1))
}

fn json_of(o: &common::Output) -> Value {
    serde_json::from_str(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}{}", o.stdout, o.stderr))
}

fn expected(name: &str) -> Value {
    let p = fixture_dir("ab012-anchor").join("expected").join(name);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// Every file of `kb` (relative path → bytes).
fn snapshot(kb: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut files = Vec::new();
    common_walk(kb, &mut files);
    files.sort();
    for p in files {
        let rel = p.strip_prefix(kb).unwrap().to_str().unwrap().to_string();
        out.push((rel, std::fs::read(&p).unwrap()));
    }
    out
}

fn common_walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            common_walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

const D15_TEXT: &str = "\
anchored note-ferry#crossing (notes/ferry.md:11)
Mention changes: 2 added (2 unlinked), 0 removed, 4 changed (4 moved: decisions kept)
  added: 2 unlinked name mentions of note-ferry#crossing in 1 document
Title `Crossing` is a name of note-ferry#crossing (1 heading): open mentions in 1 of 4 documents.
";

#[test]
fn d15_text_and_json() {
    let (_t, kb) = project(&D15);
    let o = plumb(&kb, false, &["anchor", "note-ferry", "Crossing"]);
    assert_eq!(
        (o.code, o.stdout.as_str(), o.stderr.as_str()),
        (0, D15_TEXT, "")
    );
    let (_t, kb) = project(&D15);
    let o = plumb(&kb, true, &["anchor", "note-ferry", "Crossing"]);
    assert_eq!(o.code, 0);
    let v = json_of(&o);
    assert_eq!(v["complete"], true);
    assert_eq!(v["errors"], json!([]));
    assert_eq!(v["result"], expected("d15.json"));
}

#[test]
fn d16_text_lists_removed_and_added_elements() {
    let mut edits = D15.to_vec();
    edits[0].2 = "addresses = \"see-also\"\nnames = [\"code\", { headings = true }]\n";
    edits.push((
        "notes/pier.md",
        "title: Pier notes\n",
        "title: Pier notes\ncode: Crossing\n",
    ));
    let (_t, kb) = project(&edits);
    let o = plumb(&kb, false, &["anchor", "note-ferry", "Crossing"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "\
anchored note-ferry#crossing (notes/ferry.md:11)
Mention changes: 2 added (2 other), 3 removed, 4 changed (4 moved: decisions kept)
  added: ambiguous name Crossing (#heading)
  added: ambiguous name Crossing (code)
  removed: notes/ferry.md:10:4 Crossing (unlinked name mention of note-pier)
  removed: notes/quay.md:7:12 Crossing (unlinked name mention of note-pier)
  removed: notes/quay.md:8:5 Crossing (unlinked name mention of note-pier)
Title `Crossing` is a name of note-ferry#crossing (1 heading): open mentions in 0 of 4 documents.
"
    );
}

#[test]
fn d18_changed_lines() {
    let (_t, kb) = project(&D18);
    let o = plumb(&kb, false, &["anchor", "reg-dec", "Log"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "\
anchored reg-dec#log (regs/decisions.md:9)
Mention changes: 0 added, 0 removed, 3 changed
  changed: notes/ferry.md:12:43 B2 reg-dec → reg-dec#log
  changed: notes/quay.md:9:12 B1 reg-dec → reg-dec#log, linked → unlinked
  changed: notes/quay.md:9:19 B2 reg-dec → reg-dec#log, linked → unlinked
"
    );
}

#[test]
fn d19_dry_run_writes_nothing_and_reports_d15() {
    let (_t, kb) = project(&D15);
    let before = snapshot(&kb);
    let o = plumb(
        &kb,
        true,
        &["anchor", "--dry-run", "note-ferry", "Crossing"],
    );
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(snapshot(&kb), before, "--dry-run writes nothing");
    let v = json_of(&o);
    assert_eq!(v["complete"], true);
    assert_eq!(v["result"], expected("d19.json"));
    // The report equals the write's (D15).
    let (_t2, kb2) = project(&D15);
    let w = json_of(&plumb(&kb2, true, &["anchor", "note-ferry", "Crossing"]));
    assert_eq!(
        v["result"]["mention_changes"],
        w["result"]["mention_changes"]
    );

    let o = plumb(
        &kb,
        false,
        &["anchor", "--dry-run", "note-ferry", "Crossing"],
    );
    assert_eq!(o.code, 0);
    assert_eq!(
        o.stdout,
        D15_TEXT.replace(
            "anchored note-ferry#crossing",
            "would anchor note-ferry#crossing"
        )
    );
    assert_eq!(snapshot(&kb), before, "--dry-run writes nothing");
}

#[test]
fn d20_dry_run_of_an_anchored_heading() {
    let (_t, kb) = project(&[]);
    let before = snapshot(&kb);
    let o = plumb(&kb, true, &["anchor", "note-ferry", "Fares", "--dry-run"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let empty = json!({"added": [], "removed": [], "changed": [],
        "counts": {"added": {"unlinked": 0, "linked": 0, "marked": 0, "dismissed": 0, "other": 0},
                   "removed": 0, "changed": 0, "moved": 0}});
    assert_eq!(
        json_of(&o)["result"],
        json!({"address": "note-ferry#fares", "path": FERRY, "line": 16, "created": false,
               "already_anchored": true, "dry_run": true, "mention_changes": empty})
    );
    let o = plumb(&kb, false, &["anchor", "note-ferry", "Fares", "--dry-run"]);
    assert_eq!(
        o.stdout,
        "already anchored: note-ferry#fares\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    let o = plumb(&kb, false, &["anchor", "note-ferry", "Fares"]);
    assert_eq!(
        o.stdout,
        "already anchored: note-ferry#fares\nMention changes: 0 added, 0 removed, 0 changed\n"
    );
    // Review 012-us1-1: the JSON says it too, dry run or not; a new heading's dry run says
    // `already_anchored: false`.
    let o = plumb(&kb, true, &["anchor", "note-ferry", "Fares"]);
    let r = &json_of(&o)["result"];
    assert_eq!(
        (&r["created"], &r["already_anchored"]),
        (&json!(false), &json!(true))
    );
    let o = plumb(
        &kb,
        true,
        &["anchor", "note-ferry", "Crossing", "--dry-run"],
    );
    let r = &json_of(&o)["result"];
    assert_eq!(
        (&r["created"], &r["already_anchored"], &r["dry_run"]),
        (&json!(false), &json!(false), &json!(true))
    );
    assert_eq!(snapshot(&kb), before);
}

#[test]
fn d21_refusal_has_no_report() {
    let (_t, kb) = project(&[(
        FERRY,
        "## Fares\n",
        "## Crossing\n\nA second boat runs at noon.\n\n## Fares\n",
    )]);
    for dry in [false, true] {
        let mut args = vec!["anchor", "note-ferry", "Crossing"];
        if dry {
            args.push("--dry-run");
        }
        let o = plumb(&kb, true, &args);
        assert_eq!(o.code, 1, "{}", o.stdout);
        let r = &json_of(&o)["result"];
        assert_eq!(r["refused"]["rule"], "anchor.ambiguous-heading");
        assert!(r.get("mention_changes").is_none(), "{r}");
        let o = plumb(&kb, false, &args);
        assert!(
            o.stdout.starts_with("refused: anchor.ambiguous-heading"),
            "{}",
            o.stdout
        );
        assert!(!o.stdout.contains("Mention changes"), "{}", o.stdout);
    }
}

#[test]
fn d22_text_lists_removed_added_and_changed() {
    let (_t, kb) = project(&[
        (
            "plumb.toml",
            "registers = [\"reg-dec\"]\n",
            "registers = [\"reg-dec\"]\nsections = [\"reg-dec#log\"]\n",
        ),
        (
            "regs/decisions.md",
            "## Rules\n",
            "## Pending\n\n| Key | Decision |\n|-----|----------|\n| B3 | Night boats sail with two crew. |\n\n## Rules\n",
        ),
        (
            FERRY,
            "note-quay and decision B2.",
            "note-quay and the last decision.",
        ),
        (
            FERRY,
            "Decision B9 is still open",
            "One decision is still open",
        ),
        (
            QUAY,
            "Quay terms B1 and B2 hold.",
            "Quay terms B1, B2 and B3 hold.",
        ),
    ]);
    let o = plumb(&kb, false, &["anchor", "reg-dec", "Log"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(
        o.stdout,
        "\
anchored reg-dec#log (regs/decisions.md:9)
Mention changes: 2 added (2 unlinked), 4 removed, 2 changed
  added: 2 unlinked key mentions of reg-dec#log in 1 document
  removed: notes/quay.md:9:12 B1 (undefined key of dec)
  removed: notes/quay.md:9:16 B2 (undefined key of dec)
  removed: regs/decisions.md:13:3 B1 (undefined key of dec)
  removed: regs/decisions.md:14:3 B2 (undefined key of dec)
  changed: notes/quay.md:9:23 B3 hint [] → [B1, B2]
  changed: regs/decisions.md:20:3 B3 hint [] → [B1, B2]
"
    );
}

#[test]
fn d23_malformed_notlinks_line_exit_unchanged() {
    let (_t, kb) = project(&[]);
    std::fs::write(
        kb.join("plumb.notlinks"),
        "{\"plumb_notlinks\":1}\n{\"from\":\"note-ferry\",\"to\":\"note-quay\",\"text\":\"note-quay\",\"reason\":\"r\"}\n{\"from\":\"note-ferry\"\n",
    )
    .unwrap();
    let o = plumb(&kb, true, &["anchor", "note-ferry", "Crossing"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let v = json_of(&o);
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"], json!([]));
    assert_eq!(v["result"]["created"], true);
    assert!(
        v["result"]["notlinks_problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["code"] == "notlinks.malformed" && p["line"] == 3),
        "{v}"
    );
    assert!(v["result"].get("mention_changes").is_some());
    let text = std::fs::read_to_string(kb.join(FERRY)).unwrap();
    assert_eq!(text.lines().nth(10), Some("<!-- plumb:anchor crossing -->"));
}

fn mcp_anchor(dir: &Path, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": "anchor", "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(&["--root", "kb"], dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

#[test]
fn d24_mcp_dry_run_equals_the_cli() {
    let (tmp, kb) = project(&D15);
    let before = snapshot(&kb);
    let r = mcp_anchor(
        tmp.path(),
        json!({"scope": "note-ferry", "heading": "Crossing", "dry_run": true}),
    );
    let sc = &r["structuredContent"];
    assert_eq!(sc["exit_code"], 0, "{r}");
    assert_eq!(sc["result"], expected("d19.json"));
    let cli = json_of(&plumb(
        &kb,
        true,
        &["anchor", "--dry-run", "note-ferry", "Crossing"],
    ));
    assert_eq!(sc["result"], cli["result"]);
    assert_eq!(snapshot(&kb), before, "dry_run writes nothing");
    // Review 012-us1-1: the next-step sentence follows `already_anchored`.
    let msg = sc["guidance"]["message"].as_str().unwrap().to_string();
    assert!(msg.contains("without `dry_run`"), "{msg}");
    let r = mcp_anchor(
        tmp.path(),
        json!({"scope": "note-ferry", "heading": "Fares", "dry_run": true}),
    );
    let sc = &r["structuredContent"];
    assert_eq!(sc["result"]["already_anchored"], true, "{r}");
    let other = sc["guidance"]["message"].as_str().unwrap();
    assert!(other.contains("already anchored"), "{other}");
    assert_ne!(other, msg);
}

/// D9–D11 through the CLI: the record is written from the containing document, a second one is
/// `notlink.already-dismissed`, and a section holding no occurrence is `notlink.no-mention`.
#[test]
fn d09_d11_notlink_refusals() {
    let (_t, kb) = project(&D9);
    let args = [
        "notlink",
        "note-ferry",
        "note-quay",
        "--text",
        "note-quay",
        "--reason",
        "r",
    ];
    let o = plumb(&kb, true, &args);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    assert_eq!(json_of(&o)["result"]["added"][0]["from"], "note-ferry");
    let o = plumb(&kb, true, &args);
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert_eq!(
        json_of(&o)["result"]["refused"]["code"],
        "notlink.already-dismissed"
    );
    let o = plumb(&kb, false, &["anchor", "note-ferry", "Crossing"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let o = plumb(
        &kb,
        true,
        &[
            "notlink",
            "note-ferry#crossing",
            "note-quay",
            "--text",
            "note-quay",
            "--reason",
            "r",
        ],
    );
    assert_eq!(o.code, 1, "{}", o.stdout);
    assert_eq!(
        json_of(&o)["result"]["refused"]["code"],
        "notlink.no-mention"
    );
}
