//! 012 T030 (US4; spec FR-030–FR-034, rows PA1–PA19, PA23; data-model.md `Mention.other_candidates`,
//! "Marker selection", `UnusedReason::NotACandidate`; research R6, R7): one test per row of the
//! spec's US4 table, named after the row, on in-memory copies of `tests/fixtures/ab012-paths`
//! loaded as discovery loads them (its `[corpus]` patterns: `ROWS.md` excluded, `README.md` in
//! the corpus as `doc-root`'s file). The variants are built here as `ROWS.md` lists them. Every
//! expectation is written by hand from the spec table and the fixture's positions (`ROWS.md`).
//!
//! Rows PA20 and PA21 (post-edit hook), the text lines and PA17's `lock` are in
//! `crates/plumb/tests/cli_paths_012.rs`; PA22 in `crates/plumb-related/tests/related_012.rs`.
//!
//! Every result is read as JSON (`serde_json::Value`), so the file compiles against the 0.1.9
//! API and the rows that change fail on their assertions.

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::graph::EdgeKind;
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::review::review;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "ab012-paths";
const GUIDE: &str = "svc/guide.md";
const OPS: &str = "docs/ops.md";
/// PA1's paragraph in `svc/guide.md` (line 8).
const PA1: &str = "Agents read `CLAUDE.md` before they change the service.\n";
/// PA10's row in `docs/ops.md` (line 10).
const PA10: &str = "| `README.md` | deploy notes | <!-- plumb:mention dep-readme -->\n";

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

    /// `text` appended to `path`.
    fn append(mut self, path: &str, text: &str) -> Fx {
        self.0.get_mut(path).unwrap().push_str(text);
        self
    }

    /// A new file `path` with `text`.
    fn add(mut self, path: &str, text: &str) -> Fx {
        assert!(
            self.0.insert(path.to_string(), text.to_string()).is_none(),
            "{path}"
        );
        self
    }

    /// `lines` appended to `[mentions]` (the last table of `plumb.toml`).
    fn mentions_config(self, lines: &str) -> Fx {
        self.append("plumb.toml", lines)
    }

    /// PA1's paragraph followed by `markers` (same paragraph).
    fn pa1_with(self, markers: &str) -> Fx {
        let to = format!("{}{markers}\n", PA1.trim_end());
        self.edit(GUIDE, PA1, &to)
    }

    /// PA10's row with `row` instead.
    fn pa10_as(self, row: &str) -> Fx {
        self.edit(OPS, PA10, row)
    }

    fn corpus(&self) -> Corpus {
        corpus_from_files(&self.0)
    }
}

/// A document's file with frontmatter (`id`, `type`, `title`) and `body`.
fn doc(id: &str, ty: &str, title: &str, body: &str) -> String {
    format!("---\nid: {id}\ntype: {ty}\ntitle: {title}\n---\n# {title}\n\n{body}")
}

/// `plumb mentions` (with `all`) as JSON.
fn run_all(c: &Corpus, all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    serde_json::to_value(&r.result).unwrap()
}

fn run(c: &Corpus) -> Value {
    run_all(c, true)
}

/// The entry of `entries` at `path:line:column` (there must be exactly one).
fn entry(r: &Value, path: &str, line: u64, column: u64) -> Value {
    let found: Vec<&Value> = r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["path"] == path && e["line"] == line && e["column"] == column)
        .collect();
    assert_eq!(found.len(), 1, "{path}:{line}:{column} in {}", r["entries"]);
    found[0].clone()
}

/// Whether `entries` holds an element at `path:line:column`.
fn has_entry(r: &Value, path: &str, line: u64, column: u64) -> bool {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["path"] == path && e["line"] == line && e["column"] == column)
}

/// (kind, target, status, text) of an entry.
fn what(e: &Value) -> (String, String, String, String) {
    let s = |k: &str| e[k].as_str().unwrap().to_string();
    (s("kind"), s("target"), s("status"), s("text"))
}

fn path_mention(target: &str, status: &str, text: &str) -> (String, String, String, String) {
    (
        "path".to_string(),
        target.to_string(),
        status.to_string(),
        text.to_string(),
    )
}

/// `other_candidates` of an entry (`Value::Null` when the member is omitted).
fn others(e: &Value) -> &Value {
    e.get("other_candidates").unwrap_or(&Value::Null)
}

fn cand(path: &str, address: &str) -> Value {
    json!({ "path": path, "address": address })
}

/// The elements of list `list` at `path`.
fn list_at(r: &Value, list: &str, path: &str) -> Vec<Value> {
    r[list]
        .as_array()
        .map(|a| a.iter().filter(|e| e["path"] == path).cloned().collect())
        .unwrap_or_default()
}

/// The unused markers at `path:line`.
fn unused_at(r: &Value, path: &str, line: u64) -> Vec<Value> {
    list_at(r, "unused_markers", path)
        .into_iter()
        .filter(|u| u["line"] == line)
        .collect()
}

fn findings(c: &Corpus) -> Vec<Value> {
    let v = validate(c);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    v.result
        .findings
        .iter()
        .map(|f| serde_json::to_value(f).unwrap())
        .collect()
}

/// (path, line) of the findings of `rule`.
fn findings_of(c: &Corpus, rule: &str) -> Vec<(String, u64)> {
    findings(c)
        .into_iter()
        .filter(|f| f["rule"] == rule)
        .map(|f| {
            (
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect()
}

/// The base: `plumb mentions` (no `--all`) equals the hand-written `expected/mentions.json`.
#[test]
fn base_matches_the_hand_written_mentions() {
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/mentions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(run_all(&Fx::base().corpus(), false), want);
}

/// The fixture loads as discovery loads it: `ROWS.md` is no corpus file, `README.md` is
/// `doc-root`'s.
#[test]
fn fixture_loads_through_its_corpus_patterns() {
    let c = Fx::base().corpus();
    let files: Vec<&str> = c.files().keys().map(|p| p.as_str()).collect();
    assert_eq!(
        files,
        [
            "CLAUDE.md",
            "README.md",
            "deploy/README.md",
            "deploy/runbook.md",
            "docs/ops.md",
            "notes/ferry.md",
            "svc/CLAUDE.md",
            "svc/guide.md",
        ]
    );
}

/// PA1: `CLAUDE.md` in `svc/guide.md` names `agent-svc` (as 0.1.9) and lists the root file;
/// its `--review` line carries the same `other_candidates`.
#[test]
fn pa01_nearest_reading_lists_the_other_candidate() {
    let c = Fx::base().corpus();
    let e = entry(&run(&c), GUIDE, 8, 14);
    assert_eq!(what(&e), path_mention("agent-svc", "unlinked", "CLAUDE.md"));
    assert_eq!(others(&e), &json!([cand("CLAUDE.md", "agent-root")]));
    let lines = serde_json::to_value(&review(&c, &[], false).result).unwrap()["lines"].clone();
    let line: Vec<&Value> = lines
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["from"] == "svc-guide" && l["to"] == "agent-svc" && l["text"] == "CLAUDE.md")
        .collect();
    assert_eq!(line.len(), 1, "{lines}");
    // The key covers PA1 and PA4 (the same text): the union of their other candidates.
    assert_eq!(
        line[0]["locations"],
        json!([
            { "path": GUIDE, "line": 8, "column": 14 },
            { "path": GUIDE, "line": 14, "column": 17 },
        ])
    );
    assert_eq!(
        line[0]["other_candidates"],
        json!([cand("CLAUDE.md", "agent-root")])
    );
}

/// PA2: `/CLAUDE.md` reads the corpus root only: a mention of `agent-root`, nothing else.
#[test]
fn pa02_leading_slash_is_the_corpus_root() {
    let e = entry(&run(&Fx::base().corpus()), GUIDE, 10, 30);
    assert_eq!(
        what(&e),
        path_mention("agent-root", "unlinked", "/CLAUDE.md")
    );
    assert_eq!(others(&e), &Value::Null);
}

/// PA3: `./CLAUDE.md` reads the file's directory only.
#[test]
fn pa03_dot_slash_is_the_files_directory() {
    let e = entry(&run(&Fx::base().corpus()), GUIDE, 12, 27);
    assert_eq!(
        what(&e),
        path_mention("agent-svc", "unlinked", "./CLAUDE.md")
    );
    assert_eq!(others(&e), &Value::Null);
}

/// PA4: a link destination is read like a code span (008 P18), with the same other candidate.
#[test]
fn pa04_link_destination_lists_the_other_candidate() {
    let e = entry(&run(&Fx::base().corpus()), GUIDE, 14, 17);
    assert_eq!(what(&e), path_mention("agent-svc", "unlinked", "CLAUDE.md"));
    assert_eq!(others(&e), &json!([cand("CLAUDE.md", "agent-root")]));
}

/// The PA5/PA6 corpus: `path_roots = [{ dir = "svc" }]`, `svc/a/guide.md` writing `body`,
/// `svc/docs/x.md` and (with `root_x`) `docs/x.md`.
fn roots(body: &str, root_x: bool) -> Corpus {
    let mut fx = Fx::base()
        .mentions_config(
            "path_roots = [\n  { dir = \"svc\", description = \"Service sub-project; its documents write paths relative to svc.\" },\n]\n",
        )
        .add(
            "svc/a/guide.md",
            &doc("svc-a-guide", "service", "Area guide", body),
        )
        .add(
            "svc/docs/x.md",
            &doc("svc-docs-x", "service", "Service x", "Service x.\n"),
        );
    if root_x {
        fx = fx.add("docs/x.md", &doc("doc-x", "doc", "Root x", "Root x.\n"));
    }
    fx.corpus()
}

/// PA5: the path root's reading wins (007, as 0.1.9); the corpus root's file is listed.
#[test]
fn pa05_path_root_reading_lists_the_corpus_root_file() {
    let c = roots("See [x](docs/x.md).\n", true);
    let e = entry(&run(&c), "svc/a/guide.md", 8, 9);
    assert_eq!(
        what(&e),
        path_mention("svc-docs-x", "unlinked", "docs/x.md")
    );
    assert_eq!(others(&e), &json!([cand("docs/x.md", "doc-x")]));
}

/// PA6: PA5 without `docs/x.md`: one candidate, no `other_candidates`.
#[test]
fn pa06_one_candidate_lists_nothing() {
    let c = roots("See `docs/x.md`.\n", false);
    let e = entry(&run(&c), "svc/a/guide.md", 8, 6);
    assert_eq!(
        what(&e),
        path_mention("svc-docs-x", "unlinked", "docs/x.md")
    );
    assert_eq!(others(&e), &Value::Null);
}

/// PA7: `CLAUDE.md` in `svc/CLAUDE.md` stays an ambiguous path (008's self tie); no mention.
#[test]
fn pa07_self_tie_stays_ambiguous() {
    let r = run(&Fx::base().corpus());
    assert!(!has_entry(&r, "svc/CLAUDE.md", 8, 28), "{}", r["entries"]);
    let a = list_at(&r, "ambiguous_paths", "svc/CLAUDE.md");
    assert_eq!(a.len(), 1, "{}", r["ambiguous_paths"]);
    assert_eq!((&a[0]["line"], &a[0]["column"]), (&json!(8), &json!(28)));
    assert_eq!(
        a[0]["candidates"],
        json!([
            { "path": "CLAUDE.md", "address": "agent-root", "link_command": "plumb link agent-svc see-also agent-root" },
            { "path": "svc/CLAUDE.md", "address": "agent-svc", "link_command": null },
        ])
    );
}

/// PA8: with `svc/svc/guide.md`, `svc/guide.md` in `svc/guide.md` names that file (the
/// directory reading) and lists the mentioning file itself; a marker naming `svc-guide` makes it
/// a self mention, nothing reported, the marker used.
#[test]
fn pa08_mentioning_file_is_listed_and_a_marker_selects_it() {
    let fx = Fx::base()
        .add(
            "svc/svc/guide.md",
            &doc("svc-svc-guide", "service", "Nested guide", "Nested.\n"),
        )
        .append(GUIDE, "\nThis page is `svc/guide.md`.\n");
    let r = run(&fx.corpus());
    let e = entry(&r, GUIDE, 16, 15);
    assert_eq!(
        what(&e),
        path_mention("svc-svc-guide", "unlinked", "svc/guide.md")
    );
    assert_eq!(others(&e), &json!([cand("svc/guide.md", "svc-guide")]));
    let r = run(&fx
        .edit(
            GUIDE,
            "This page is `svc/guide.md`.\n",
            "This page is `svc/guide.md`. <!-- plumb:mention svc-guide -->\n",
        )
        .corpus());
    assert!(!has_entry(&r, GUIDE, 16, 15), "{}", r["entries"]);
    assert_eq!(list_at(&r, "ambiguous_paths", GUIDE), Vec::<Value>::new());
    assert_eq!(unused_at(&r, GUIDE, 16), Vec::<Value>::new());
}

/// PA9: a marker naming `agent-root` in PA1's paragraph selects it (008, as 0.1.9): a marked
/// mention of `agent-root`, no `other_candidates` (a marker chose).
#[test]
fn pa09_marker_selects_the_other_candidate() {
    let c = Fx::base()
        .pa1_with(" <!-- plumb:mention agent-root -->")
        .corpus();
    let e = entry(&run(&c), GUIDE, 8, 14);
    assert_eq!(what(&e), path_mention("agent-root", "marked", "CLAUDE.md"));
    assert_eq!(others(&e), &Value::Null);
}

/// PA10: the marker after the row's closing `|` is read (FR-032) and selects the suffix match
/// `deploy/README.md` (FR-031): a marked mention of `dep-readme`.
#[test]
fn pa10_marker_after_the_row_selects_a_suffix_match() {
    let r = run(&Fx::base().corpus());
    let e = entry(&r, OPS, 10, 4);
    assert_eq!(what(&e), path_mention("dep-readme", "marked", "README.md"));
    assert_eq!(others(&e), &Value::Null);
    assert_eq!(unused_at(&r, OPS, 10), Vec::<Value>::new());
}

/// PA11: the same marker inside the row's last cell: the same outcome.
#[test]
fn pa11_marker_inside_the_last_cell() {
    let c = Fx::base()
        .pa10_as("| `README.md` | deploy notes <!-- plumb:mention dep-readme --> |\n")
        .corpus();
    let r = run(&c);
    let e = entry(&r, OPS, 10, 4);
    assert_eq!(what(&e), path_mention("dep-readme", "marked", "README.md"));
    assert_eq!(unused_at(&r, OPS, 10), Vec::<Value>::new());
}

/// PA12: a marker naming `note-ferry` (no candidate, no suffix match): the path is the unlinked
/// mention of `doc-root` (no `other_candidates`); the marker is `not-a-candidate` with `paths`,
/// listed without `--all`.
#[test]
fn pa12_marker_naming_no_candidate_is_reported() {
    let c = Fx::base()
        .pa10_as("| `README.md` | deploy notes | <!-- plumb:mention note-ferry -->\n")
        .corpus();
    let want = json!({
        "path": OPS,
        "line": 10,
        "target": "note-ferry",
        "scope": "block",
        "reason": "not-a-candidate",
        "paths": [{ "text": "README.md", "candidates": ["README.md"] }],
    });
    for all in [false, true] {
        let r = run_all(&c, all);
        let e = entry(&r, OPS, 10, 4);
        assert_eq!(what(&e), path_mention("doc-root", "unlinked", "README.md"));
        assert_eq!(others(&e), &Value::Null);
        assert_eq!(
            unused_at(&r, OPS, 10),
            std::slice::from_ref(&want),
            "all = {all}"
        );
    }
}

/// PA13: a reference marker after a table row's last cell in a document without entries is
/// `marker.misplaced` at its line (0.1.9: ignored).
#[test]
fn pa13_reference_marker_after_a_row_is_misplaced() {
    assert_eq!(
        findings_of(&Fx::base().corpus(), "marker.misplaced"),
        [(OPS.to_string(), 14)]
    );
}

/// PA14: in a register (`reg-log`, the example schema's `regulation` type, `id_prefix =
/// "reg"`) with `entries = true`, a reference marker after an entry row's last cell
/// is a reference of that entry.
#[test]
fn pa14_reference_marker_after_an_entry_row() {
    let c = Fx::base()
        .edit(
            "plumb.toml",
            "[ref_types.see-also]",
            "[numberings.log]\ndescription = \"Log items, one table row each.\"\npattern = \"B[1-9]\"\nregisters = [\"reg-log\"]\nforms = [\"table-row\"]\nentries = true\n\n[ref_types.see-also]",
        )
        .add(
            "regs/log.md",
            &doc(
                "reg-log",
                "regulation",
                "Log",
                "| Key | Text |\n|-----|------|\n| B1 | text | <!-- plumb:see-also note-ferry -->\n",
            ),
        )
        .corpus();
    let parsed = c.parse();
    let refs: Vec<(String, String, String)> = parsed
        .graph
        .edges()
        .into_iter()
        .filter_map(|(from, to, kind)| match kind {
            EdgeKind::Ref { ref_type, .. } => Some((
                from.as_str().to_string(),
                to.as_str().to_string(),
                ref_type.clone(),
            )),
            EdgeKind::Contains => None,
        })
        .collect();
    assert!(
        refs.contains(&(
            "reg-log@B1".to_string(),
            "note-ferry".to_string(),
            "see-also".to_string()
        )),
        "{refs:?}"
    );
    assert_eq!(findings_of(&c, "marker.misplaced"), [(OPS.to_string(), 14)]);
}

/// PA15: `runbook.md` with a marker naming `dep-runbook`: the suffix match is selected, a
/// marked mention; the path is no longer unresolved.
#[test]
fn pa15_marker_resolves_an_unresolved_path() {
    let r = run(&Fx::base().corpus());
    let e = entry(&r, OPS, 16, 29);
    assert_eq!(
        what(&e),
        path_mention("dep-runbook", "marked", "runbook.md")
    );
    assert_eq!(list_at(&r, "unresolved_paths", OPS), Vec::<Value>::new());
    assert_eq!(unused_at(&r, OPS, 16), Vec::<Value>::new());
}

/// PA16: markers naming `agent-root` and `agent-svc` in one paragraph select none (008 P25):
/// the `agent-svc` one marks the mention (003), which keeps its `other_candidates`; the
/// `agent-root` one covers nothing, listed only with `--all`.
#[test]
fn pa16_two_selecting_markers_select_none() {
    let c = Fx::base()
        .pa1_with(" <!-- plumb:mention agent-root --> <!-- plumb:mention agent-svc -->")
        .corpus();
    let r = run(&c);
    let e = entry(&r, GUIDE, 8, 14);
    assert_eq!(what(&e), path_mention("agent-svc", "marked", "CLAUDE.md"));
    assert_eq!(others(&e), &json!([cand("CLAUDE.md", "agent-root")]));
    let u = unused_at(&r, GUIDE, 8);
    assert_eq!(
        u,
        [json!({
            "path": GUIDE,
            "line": 8,
            "target": "agent-root",
            "scope": "block",
            "reason": "covers-nothing",
        })]
    );
    assert_eq!(
        unused_at(&run_all(&c, false), GUIDE, 8),
        Vec::<Value>::new()
    );
}

/// PA17: with `unresolved_paths = "finding"`, `other_candidates` is no finding (PA1), the self
/// tie is `path.ambiguous` (PA7, as 0.1.9).
#[test]
fn pa17_strict_paths_findings_unchanged() {
    let c = Fx::base()
        .mentions_config("unresolved_paths = \"finding\"\n")
        .corpus();
    let path_findings: Vec<(String, String, u64)> = findings(&c)
        .into_iter()
        .filter(|f| f["rule"].as_str().unwrap().starts_with("path."))
        .map(|f| {
            (
                f["rule"].as_str().unwrap().to_string(),
                f["path"].as_str().unwrap().to_string(),
                f["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        path_findings,
        [("path.ambiguous".to_string(), "svc/CLAUDE.md".to_string(), 8)]
    );
}

/// PA18: a marker naming a section of the suffix match (`dep-readme#steps`, a node inside the
/// file) selects nothing (008 FR-003): the path is the unlinked mention of `doc-root`; the marker
/// covers nothing (its node is in a suffix match, so it is no `not-a-candidate`), listed only
/// with `--all`.
#[test]
fn pa18_marker_naming_a_node_inside_the_file_selects_nothing() {
    let c = Fx::base()
        .pa10_as("| `README.md` | deploy notes | <!-- plumb:mention dep-readme#steps -->\n")
        .corpus();
    let r = run(&c);
    let e = entry(&r, OPS, 10, 4);
    assert_eq!(what(&e), path_mention("doc-root", "unlinked", "README.md"));
    assert_eq!(
        unused_at(&r, OPS, 10),
        [json!({
            "path": OPS,
            "line": 10,
            "target": "dep-readme#steps",
            "scope": "block",
            "reason": "covers-nothing",
        })]
    );
    assert_eq!(unused_at(&run_all(&c, false), OPS, 10), Vec::<Value>::new());
}

/// PA19: a marker in a paragraph with no path and no mention covers nothing (unchanged), listed
/// only with `--all`.
#[test]
fn pa19_marker_without_a_path_covers_nothing() {
    let c = Fx::base().corpus();
    assert_eq!(
        unused_at(&run(&c), OPS, 18),
        [json!({
            "path": OPS,
            "line": 18,
            "target": "note-ferry",
            "scope": "block",
            "reason": "covers-nothing",
        })]
    );
    assert_eq!(unused_at(&run_all(&c, false), OPS, 18), Vec::<Value>::new());
}

/// PA23: one paragraph with a marker naming candidate `agent-root` and another naming a suffix
/// match (`deploy/CLAUDE.md`, `dep-agent`, added; no reading names it) of the same path: the
/// marker naming the candidate selects it, as in 0.1.9 (008 FR-003); the suffix match's marker
/// selects only when no marker of the block names a candidate (FR-031), so it covers nothing.
#[test]
fn pa23_marker_naming_a_candidate_wins_over_a_suffix_match() {
    let c = Fx::base()
        .add(
            "deploy/CLAUDE.md",
            &doc(
                "dep-agent",
                "deploy",
                "Deploy agent notes",
                "What agents do in deploy.\n",
            ),
        )
        .pa1_with(" <!-- plumb:mention agent-root --> <!-- plumb:mention dep-agent -->")
        .corpus();
    let r = run(&c);
    let e = entry(&r, GUIDE, 8, 14);
    assert_eq!(what(&e), path_mention("agent-root", "marked", "CLAUDE.md"));
    assert_eq!(others(&e), &Value::Null);
    assert_eq!(
        unused_at(&r, GUIDE, 8),
        [json!({
            "path": GUIDE,
            "line": 8,
            "target": "dep-agent",
            "scope": "block",
            "reason": "covers-nothing",
        })]
    );
}

/// FR-030: `other_candidates` never changes a status, a count or a finding: the base's counts.
#[test]
fn other_candidates_change_no_count() {
    let r = run_all(&Fx::base().corpus(), false);
    assert_eq!(
        r["counts"],
        json!({
            "unlinked": 4, "linked": 0, "marked": 2, "dismissed": 0,
            "undefined": 0, "undefined_dismissed": 0, "ambiguous_paths": 1,
        })
    );
}
