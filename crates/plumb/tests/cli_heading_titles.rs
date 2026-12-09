//! 012 T018 (US2; spec FR-010–FR-014, rows H1, H10, H12, H13, H15–H20; contracts/cli.md
//! "`plumb mentions`" and "`plumb anchor`", contracts/json.md): heading titles, common names and
//! `quiet_names` through the CLI and MCP on temporary copies of `tests/fixtures/ab012-titles`
//! (the variants written as its README lists them) and on `tests/fixtures/ab012-titles-errors/*`.
//! The text lines are written by hand from contracts/cli.md and the fixture's counts; the JSON
//! oracles are the hand-written `expected/*.json` and the members the spec names (the insta
//! goldens pin the whole outputs).

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const HARBOUR: &str = "Common name `Harbour` (code of note-f): open mentions in 4 of 9 documents (4 mentions); too common to review one by one.";
const LAYOUT: &str = "Common name `Layout` (#heading of note-a#layout): open mentions in 4 of 9 documents (5 mentions); too common to review one by one.";
const HEAD: &str = "To stop reporting their mentions, set in plumb.toml under [mentions]:";

/// The H19 variant: `note-a`'s `## Layout` without its anchor marker.
const H19: (&str, &str, &str) = (
    "notes/a.md",
    "## Layout\n<!-- plumb:anchor layout -->\n",
    "## Layout\n",
);
/// The H20 variant: one "Layout" in `note-c`.
const H20: (&str, &str, &str) = (
    "notes/c.md",
    "The Requirements are short.",
    "The Requirements are short. The Layout is tall.",
);

/// A temporary directory with the fixture at `kb/`, `edits` applied as (path, from, to), each
/// `from` occurring exactly once, and `tail` appended to plumb.toml (its last table is
/// `[mentions]`).
fn project(edits: &[(&str, &str, &str)], tail: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().join("kb");
    mcp_session::copy_dir(&fixture_dir("ab012-titles"), &kb);
    for (path, from, to) in edits {
        let p = kb.join(path);
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
    }
    if !tail.is_empty() {
        let p = kb.join("plumb.toml");
        let mut text = std::fs::read_to_string(&p).unwrap();
        assert!(text.ends_with("names = [\"code\", { headings = true }]\n"));
        text.push_str(tail);
        std::fs::write(&p, text).unwrap();
    }
    (tmp, kb)
}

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

/// The common-name lines and the two setting lines of a text output (contracts/cli.md).
fn common_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("Common name ") || *l == HEAD || l.starts_with("quiet_names = "))
        .collect()
}

/// The base: `result` equals the hand-written `expected/mentions.json`; the text ends with the
/// counts line, the two common-name lines (D descending, then name) and the setting; the
/// ambiguous-name lines hold `Ferry` only (`Use one database` is no name, H4).
#[test]
fn h10_h12_mentions_text_and_json() {
    let (_t, kb) = project(&[], "");
    let o = plumb(&kb, true, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("ab012-titles").join("expected/mentions.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(json_of(&o)["result"], want);
    insta::assert_snapshot!("ab012_titles_mentions_json", o.stdout);
    let o = plumb(&kb, false, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want = [
        HARBOUR,
        LAYOUT,
        HEAD,
        "quiet_names = [\"Harbour\", \"Layout\"]",
    ];
    assert_eq!(common_lines(&o.stdout), want, "{}", o.stdout);
    let lines: Vec<&str> = o.stdout.lines().collect();
    assert_eq!(lines[lines.len() - 4..], want);
    assert!(
        lines[lines.len() - 5].starts_with("12 unlinked mentions (0 linked, 0 marked)."),
        "{}",
        o.stdout
    );
    let ambiguous: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| l.starts_with("ambiguous name "))
        .collect();
    assert_eq!(
        ambiguous,
        [
            "ambiguous name `Ferry` (field #heading): carried by note-a#ferry and, through another name source, by note-b; never matched",
            "ambiguous name `Ferry` (field code): carried by note-b and, through another name source, by note-a#ferry; never matched",
        ]
    );
    insta::assert_snapshot!("ab012_titles_mentions_text", o.stdout);
    // `--all` carries the same lines.
    let o = plumb(&kb, false, &["mentions", "--all"]);
    assert_eq!(common_lines(&o.stdout), want, "{}", o.stdout);
}

/// H13 on the CLI: with `quiet_names = ["Layout"]` the setting line keeps the existing entry
/// first; `config.quiet_names` shows the setting; validate is clean.
#[test]
fn h13_setting_line_keeps_existing_entries_first() {
    let (_t, kb) = project(&[], "quiet_names = [\"Layout\"]\n");
    let o = plumb(&kb, false, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        common_lines(&o.stdout),
        [HARBOUR, HEAD, "quiet_names = [\"Layout\", \"Harbour\"]"],
        "{}",
        o.stdout
    );
    let v = json_of(&plumb(&kb, true, &["mentions", "--all"]));
    assert_eq!(v["result"]["config"]["quiet_names"], json!(["Layout"]));
    assert!(
        v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["target"] != "note-a#layout"),
        "{}",
        v["result"]["entries"]
    );
    let val = plumb(&kb, true, &["validate"]);
    assert_eq!(val.code, 0, "{}", val.stdout);
    assert_eq!(json_of(&val)["result"]["findings"], json!([]));
}

/// H20: a narrowed run lists a common name only when it holds an open mention of it, with
/// corpus-wide `documents` and `scanned`.
#[test]
fn h20_narrowed_runs_list_only_their_common_names() {
    let (_t, kb) = project(&[], "");
    let o = plumb(&kb, false, &["mentions", "notes/c.md"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(common_lines(&o.stdout), Vec::<&str>::new(), "{}", o.stdout);
    let v = json_of(&plumb(&kb, true, &["mentions", "notes/c.md"]));
    assert!(v["result"].get("common_names").is_none(), "{}", v["result"]);
    let (_t, kb) = project(&[H20], "");
    let o = plumb(&kb, false, &["mentions", "notes/c.md"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        common_lines(&o.stdout),
        [
            "Common name `Layout` (#heading of note-a#layout): open mentions in 5 of 9 documents (6 mentions); too common to review one by one.",
            HEAD,
            "quiet_names = [\"Layout\"]",
        ],
        "{}",
        o.stdout
    );
    let v = json_of(&plumb(&kb, true, &["mentions", "note-c"]));
    assert_eq!(
        v["result"]["common_names"],
        json!([{"name": "Layout", "field": "#heading", "names": "note-a#layout",
            "documents": 5, "scanned": 9, "mentions": 6}])
    );
    insta::assert_snapshot!("ab012_titles_h20_mentions_c_text", o.stdout);
}

/// H19: `plumb anchor note-a Layout --dry-run` before `Layout` is anchored: `title_name` says it
/// carries a name, common (4 of 9); the text adds the title line and the setting.
#[test]
fn h19_dry_run_reports_the_common_title() {
    let (_t, kb) = project(&[H19], "");
    let o = plumb(&kb, false, &["anchor", "note-a", "Layout", "--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stdout,
        "\
would anchor note-a#layout (notes/a.md:30)
Mention changes: 5 added (5 unlinked), 0 removed, 0 changed
  added: 5 unlinked name mentions of note-a#layout in 4 documents
Title `Layout` is a name of note-a#layout (1 heading): open mentions in 4 of 9 documents.
To stop reporting their mentions, set in plumb.toml under [mentions]:
quiet_names = [\"Layout\"]
",
        "{}",
        o.stdout
    );
    let v = json_of(&plumb(
        &kb,
        true,
        &["anchor", "note-a", "Layout", "--dry-run"],
    ));
    assert_eq!(
        v["result"]["title_name"],
        json!({"title": "Layout", "carries_name": true, "headings": 1,
            "documents": 4, "scanned": 9, "common": true, "quiet_names": ["Layout"]})
    );
    assert_eq!(
        v["result"]["mention_changes"]["counts"]["added"]["unlinked"],
        5
    );
    // MCP: the same `result`.
    let r = mcp_call(
        &kb,
        "anchor",
        json!({"scope": "note-a", "heading": "Layout", "dry_run": true}),
    );
    assert_eq!(r["structuredContent"]["result"], v["result"]);
}

/// H1 on the CLI: a title two headings have is no name; the dry run says so in one line.
#[test]
fn h01_dry_run_reports_the_shared_title() {
    let (_t, kb) = project(&[], "");
    let o = plumb(
        &kb,
        false,
        &["anchor", "note-a", "Requirements", "--dry-run"],
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        o.stdout,
        "\
would anchor note-a#requirements (notes/a.md:16)
Mention changes: 0 added, 0 removed, 0 changed
Title `Requirements` is no name: 2 headings have it.
",
        "{}",
        o.stdout
    );
    let v = json_of(&plumb(
        &kb,
        true,
        &["anchor", "note-a", "Requirements", "--dry-run"],
    ));
    assert_eq!(
        v["result"]["title_name"],
        json!({"title": "Requirements", "carries_name": false, "headings": 2})
    );
}

/// H17 on the CLI: two `quiet-name.unknown` findings at the line of `quiet_names`, exit 1.
#[test]
fn h17_validate_reports_unknown_quiet_names() {
    let (_t, kb) = project(&[], "quiet_names = [\"Layuot\", \"Nope\"]\n");
    let line = std::fs::read_to_string(kb.join("plumb.toml"))
        .unwrap()
        .lines()
        .count();
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    let got: Vec<Value> = json_of(&o)["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            json!([
                f["rule"],
                f["path"],
                f["line"],
                f["value"],
                f.get("suggestion")
            ])
        })
        .collect();
    assert_eq!(
        got,
        [
            json!(["quiet-name.unknown", "plumb.toml", line, "Layuot", "Layout"]),
            json!(["quiet-name.unknown", "plumb.toml", line, "Nope", null]),
        ]
    );
    let o = plumb(&kb, false, &["validate"]);
    assert_eq!(o.code, 1, "{}", o.stdout);
    insta::assert_snapshot!("ab012_titles_h17_validate_text", o.stdout);
}

/// H15, H16, H18 on the CLI: exit 3, `errors` as the hand-written `expected/errors.json`.
#[test]
fn h15_h16_h18_schema_errors_exit_3() {
    for dir in [
        "without-names",
        "empty-names",
        "duplicate",
        "not-a-list",
        "number-entry",
        "empty-entry",
        "blank-entry",
    ] {
        let root = fixture_dir("ab012-titles-errors").join(dir);
        let o = plumb(&root, true, &["validate"]);
        assert_eq!(o.code, 3, "{dir}: {}{}", o.stdout, o.stderr);
        let want: Value = serde_json::from_str(
            &std::fs::read_to_string(root.join("expected/errors.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(json_of(&o)["errors"], want, "{dir}");
    }
}

/// One `tools/call` in a fresh session on `dir`; the `result` object.
fn mcp_call(dir: &Path, tool: &str, arguments: Value) -> Value {
    let steps = vec![Step::Send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
               "params": {"name": tool, "arguments": arguments}})
        .to_string(),
    )];
    let s = serve(&["--root", "."], dir, steps, None, &WalkdirLister);
    assert_eq!(s.code, 0, "{}", s.stderr);
    let v: Value = serde_json::from_str(s.stdout.trim_end()).unwrap();
    v["result"].clone()
}

/// The MCP `mentions` tool gives the CLI's result, `common_names` and `config.quiet_names`
/// included.
#[test]
fn mcp_mentions_equals_the_cli() {
    for tail in ["", "quiet_names = [\"Layout\"]\n"] {
        let (_t, kb) = project(&[], tail);
        let cli = json_of(&plumb(&kb, true, &["mentions"]));
        let r = mcp_call(&kb, "mentions", json!({}));
        assert_eq!(r["structuredContent"]["result"], cli["result"], "{tail}");
        assert!(
            r["structuredContent"]["result"]
                .get("common_names")
                .is_some()
        );
        let text = r["content"][0]["text"].as_str().unwrap();
        let cli_text = plumb(&kb, false, &["mentions"]).stdout;
        assert_eq!(common_lines(text), common_lines(&cli_text), "{tail}");
        assert!(!common_lines(text).is_empty());
    }
}

/// FR-014: the guide's mentions section states FR-010 with `{ headings = true }` and lists the
/// quiet names when set.
#[test]
fn guide_states_the_title_rule_and_the_quiet_names() {
    const RULE: &str = "A section title names its section only when no other heading of the corpus (anchored or not) has the same title; a title that several headings share names nothing.";
    for (tail, quiet) in [
        ("", None),
        (
            "quiet_names = [\"Layout\"]\n",
            Some(
                "Mentions of the name `Layout` are not reported (`[mentions] quiet_names`); it remains a name.",
            ),
        ),
        (
            "quiet_names = [\"Layout\", \"Harbour\", \"Scope\"]\n",
            Some(
                "Mentions of the names `Layout`, `Harbour` and `Scope` are not reported (`[mentions] quiet_names`); they remain names.",
            ),
        ),
    ] {
        let (_t, kb) = project(&[], tail);
        let out = kb.join("guide.md");
        let o = plumb(&kb, false, &["guide", "--out", out.to_str().unwrap()]);
        assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
        let text = std::fs::read_to_string(&out).unwrap();
        assert_eq!(text.matches(RULE).count(), 1, "{tail}");
        match quiet {
            Some(q) => assert_eq!(text.matches(q).count(), 1, "{tail}"),
            None => assert!(!text.contains("quiet_names"), "{tail}"),
        }
    }
}

/// H19 with an entry already in force (review 012-us2-1, Principle IV): `title_name.quiet_names`
/// holds the setting the text prints, the existing entry first; MCP gives the same result.
#[test]
fn h19_setting_keeps_the_entries_in_force() {
    let (_t, kb) = project(&[H19], "quiet_names = [\"Harbour\"]\n");
    let o = plumb(&kb, false, &["anchor", "note-a", "Layout", "--dry-run"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let lines: Vec<&str> = o.stdout.lines().collect();
    assert_eq!(
        lines[lines.len() - 3..],
        [
            "Title `Layout` is a name of note-a#layout (1 heading): open mentions in 4 of 9 documents.",
            HEAD,
            "quiet_names = [\"Harbour\", \"Layout\"]",
        ],
        "{}",
        o.stdout
    );
    let v = json_of(&plumb(
        &kb,
        true,
        &["anchor", "note-a", "Layout", "--dry-run"],
    ));
    assert_eq!(
        v["result"]["title_name"],
        json!({"title": "Layout", "carries_name": true, "headings": 1,
            "documents": 4, "scanned": 9, "common": true,
            "quiet_names": ["Harbour", "Layout"]})
    );
    let r = mcp_call(
        &kb,
        "anchor",
        json!({"scope": "note-a", "heading": "Layout", "dry_run": true}),
    );
    assert_eq!(r["structuredContent"]["result"], v["result"]);
    assert_eq!(
        r["content"][0]["text"]
            .as_str()
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("quiet_names = "))
            .collect::<Vec<_>>(),
        ["quiet_names = [\"Harbour\", \"Layout\"]"]
    );
}

/// H9 through discovery: a file the corpus includes but without frontmatter (no usable ID)
/// holding `## Scope` is not counted, so `Scope` stays a name of `note-a#scope`.
#[test]
fn h09_file_without_usable_id_read_from_disk() {
    let (_t, kb) = project(&[], "");
    std::fs::create_dir_all(kb.join("misc")).unwrap();
    std::fs::write(kb.join("misc/x.md"), "# Draft\n\n## Scope\n\nA draft.\n").unwrap();
    let v = json_of(&plumb(&kb, true, &["validate"]));
    assert!(
        v["result"]["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == "misc/x.md"),
        "{}",
        v["result"]["findings"]
    );
    let m = json_of(&plumb(&kb, true, &["mentions", "--all"]));
    assert!(
        m["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["path"] == "notes/h.md" && e["line"] == 12 && e["target"] == "note-a#scope"),
        "{}",
        m["result"]["entries"]
    );
}
