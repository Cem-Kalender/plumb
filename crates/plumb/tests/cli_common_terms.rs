//! 011 T019 (US3; spec FR-020–FR-024, row T19; contracts/cli.md "`plumb mentions`: common
//! terms" and "`[mentions] quiet_terms`", contracts/json.md): common terms and the quiet-terms
//! setting through the CLI, the MCP tool and `validate` on the synthetic fixtures
//! `tests/fixtures/followups-terms/` (its `README.md` locates rows T1–T3, T5 and T14) and
//! `tests/fixtures/followups-terms-errors/*` (rows T11, T12, T15, T20, T21). The JSON oracles are
//! the hand-written `expected/*.json`, compared structurally; the text lines are written by hand
//! from contracts/cli.md (the insta goldens pin the whole outputs).

mod common;
mod mcp_session;

use std::path::Path;

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const BATCH: &str = "Common term `Batch` (defined in def-batch): open mentions in 4 of 9 documents (5 mentions); too common to review one by one.";
const LEDGER: &str = "Common term `Ledger` (defined in def-ledger): open mentions in 4 of 9 documents (6 mentions); too common to review one by one.";
const HEAD: &str = "To stop reporting their mentions, set in plumb.toml under [mentions]:";

/// A copy of `followups-terms`, with `quiet` appended to its `[mentions]` table (the table is the
/// last of its plumb.toml).
fn corpus(quiet: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    mcp_session::copy_dir(&fixture_dir("followups-terms"), dir.path());
    if !quiet.is_empty() {
        let toml = dir.path().join("plumb.toml");
        let mut text = std::fs::read_to_string(&toml).unwrap();
        assert!(text.trim_end().ends_with("terms = \"uses-term\""));
        text.push_str(quiet);
        std::fs::write(&toml, text).unwrap();
    }
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

/// The common-term lines and the two setting lines of a text output (contracts/cli.md).
fn common_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("Common term ") || *l == HEAD || l.starts_with("quiet_terms = "))
        .collect()
}

/// The `result` of `plumb --format json mentions` equals the hand-written
/// `expected/mentions.json` (structural `Value` equality).
#[test]
fn expected_mentions_match_the_hand_written_file() {
    let dir = corpus("");
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("followups-terms").join("expected/mentions.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(json_of(&out)["result"], want);
    insta::assert_snapshot!("followups_terms_mentions_json", out.stdout);
}

/// contracts/cli.md: after the counts line, one line per common term (D descending, then term:
/// T5), the line naming `[mentions]` and the setting; the same lines with `--all`.
#[test]
fn text_lines_name_the_common_terms_and_the_setting() {
    let dir = corpus("");
    let want = [BATCH, LEDGER, HEAD, "quiet_terms = [\"Batch\", \"Ledger\"]"];
    let out = plumb(&["mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(common_lines(&out.stdout), want, "{}", out.stdout);
    // The four lines end the output, after the counts line.
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(lines[lines.len() - 4..], want);
    assert!(
        lines[lines.len() - 5]
            .starts_with("14 unlinked mentions (2 linked, 0 marked, 4 not a link).")
    );
    insta::assert_snapshot!("followups_terms_mentions_text", out.stdout);
    let out = plumb(&["mentions", "--all"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(common_lines(&out.stdout), want, "{}", out.stdout);
    insta::assert_snapshot!("followups_terms_mentions_all_text", out.stdout);
    let all = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert_eq!(
        all["result"]["common_terms"],
        json!([
            {"term": "Batch", "defined_in": "def-batch", "documents": 4, "scanned": 9, "mentions": 5},
            {"term": "Ledger", "defined_in": "def-ledger", "documents": 4, "scanned": 9, "mentions": 6}
        ])
    );
}

/// Row T19: with `quiet_terms = ["Batch"]` set and `Ledger` common, the setting line holds the
/// existing entry, then the common term. Row T14 on the CLI: `rules/elm.md`'s `uses-term`
/// reference to the quiet term's definition stays valid.
#[test]
fn t19_setting_line_keeps_existing_entries_first() {
    let dir = corpus("quiet_terms = [\"Batch\"]\n");
    let out = plumb(&["mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        common_lines(&out.stdout),
        [LEDGER, HEAD, "quiet_terms = [\"Batch\", \"Ledger\"]"],
        "{}",
        out.stdout
    );
    // No Batch mention in any status (the linked one in rules/elm.md included).
    let all = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert!(
        all["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["target"] != "def-batch"),
        "{}",
        all["result"]["entries"]
    );
    assert_eq!(all["result"]["config"]["quiet_terms"], json!(["Batch"]));
    insta::assert_snapshot!("followups_terms_quiet_batch_mentions_text", out.stdout);
    let v = plumb(&["--format", "json", "validate"], dir.path());
    assert_eq!(v.code, 0, "{}", v.stdout);
    assert_eq!(json_of(&v)["result"]["findings"], json!([]));
}

/// Rows T6 and T7: a narrowed run lists a common term only when it holds an open mention of it,
/// with corpus-wide `documents` and `scanned`.
#[test]
fn narrowed_runs_list_only_their_common_terms() {
    let dir = corpus("");
    // rule-elm: Batch linked, Weir linked, Sluice open (not common).
    let out = plumb(&["mentions", "rule-elm"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        common_lines(&out.stdout),
        Vec::<&str>::new(),
        "{}",
        out.stdout
    );
    let out = plumb(&["mentions", "rule-damson"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        common_lines(&out.stdout),
        [BATCH, HEAD, "quiet_terms = [\"Batch\"]"],
        "{}",
        out.stdout
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "rules/damson.md"],
        dir.path(),
    ));
    assert_eq!(
        v["result"]["common_terms"],
        json!([{"term": "Batch", "defined_in": "def-batch", "documents": 4, "scanned": 9, "mentions": 5}])
    );
}

/// `--touched`: the common terms with an open mention in the touched files only; `documents` and
/// `scanned` corpus-wide.
#[test]
fn touched_run_lists_the_common_terms_of_touched_files() {
    let dir = corpus("");
    let lock = plumb(&["lock"], dir.path());
    assert_eq!(lock.code, 0, "{}{}", lock.stdout, lock.stderr);
    let damson = dir.path().join("rules/damson.md");
    let mut text = std::fs::read_to_string(&damson).unwrap();
    text.push_str("\nCalm water.\n");
    std::fs::write(&damson, text).unwrap();
    let out = plumb(&["mentions", "--touched"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        common_lines(&out.stdout),
        [BATCH, HEAD, "quiet_terms = [\"Batch\"]"],
        "{}",
        out.stdout
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--touched"],
        dir.path(),
    ));
    assert_eq!(
        v["result"]["common_terms"],
        json!([{"term": "Batch", "defined_in": "def-batch", "documents": 4, "scanned": 9, "mentions": 5}])
    );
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

/// The MCP `mentions` tool gives the CLI's result, `common_terms` and `config.quiet_terms`
/// included, and its text carries the same lines.
#[test]
fn mcp_mentions_equals_the_cli() {
    for quiet in ["", "quiet_terms = [\"Batch\"]\n"] {
        let dir = corpus(quiet);
        let cli = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
        let r = mcp_call(dir.path(), "mentions", json!({}));
        let mut sc = r["structuredContent"].clone();
        for k in ["exit_code", "guidance", "truncation"] {
            sc.as_object_mut().unwrap().remove(k);
        }
        assert_eq!(sc, cli, "{quiet}");
        assert!(sc["result"]["common_terms"].is_array(), "{quiet}");
        let text = r["content"][0]["text"].as_str().unwrap();
        let cli_text = plumb(&["mentions"], dir.path()).stdout;
        assert_eq!(common_lines(text), common_lines(&cli_text), "{quiet}");
        assert!(!common_lines(text).is_empty());
    }
}

/// Rows T11, T12, T15, T20, T21: `validate` on each `followups-terms-errors/*` fixture equals its
/// hand-written `expected/errors.json` (the `findings` with exit 1 for `undeclared`, the
/// `errors` with exit 3 for the others).
#[test]
fn validate_errors_match_the_hand_written_files() {
    for (case, code, member) in [
        ("undeclared", 1, "findings"),
        ("without-terms", 3, "errors"),
        ("duplicate", 3, "errors"),
        ("empty-entry", 3, "errors"),
        ("not-a-list", 3, "errors"),
    ] {
        let src = fixture_dir(&format!("followups-terms-errors/{case}"));
        let dir = tempfile::tempdir().unwrap();
        mcp_session::copy_dir(&src, dir.path());
        let out = plumb(&["--format", "json", "validate"], dir.path());
        assert_eq!(out.code, code, "{case}: {}", out.stdout);
        let v = json_of(&out);
        let got = if member == "findings" {
            v["result"]["findings"].clone()
        } else {
            v["errors"].clone()
        };
        let want: Value = serde_json::from_str(
            &std::fs::read_to_string(src.join("expected/errors.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(got, want, "{case}");
        // `lock` refuses the finding as every error.
        if case == "undeclared" {
            let lock = plumb(&["lock"], dir.path());
            assert_eq!(lock.code, 1, "{}{}", lock.stdout, lock.stderr);
            assert!(!dir.path().join("plumb.lock").exists());
        }
    }
}

/// The guide written for `dir`.
fn guide(dir: &Path) -> String {
    let out = plumb(&["guide", "--out", "guide.md"], dir);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    std::fs::read_to_string(dir.join("guide.md")).unwrap()
}

/// contracts/cli.md "`[mentions] quiet_terms`": the guide names the quiet terms, only when the
/// list is non-empty, at the end of the first paragraph of "What plumb's results cover"; the
/// rest of the guide is byte-identical.
#[test]
fn guide_names_the_quiet_terms_only_when_set() {
    let without = guide(corpus("").path());
    assert!(!without.contains("quiet_terms"));
    let end = "never tell the user that plumb will flag an undeclared dependent.\n";
    assert_eq!(without.matches(end).count(), 1, "{without}");
    for (quiet, sentence) in [
        (
            "quiet_terms = [\"Batch\"]\n",
            " Mentions of the term `Batch` are not reported (`[mentions] quiet_terms`); it remains a defined term.",
        ),
        (
            "quiet_terms = [\"Batch\", \"ledger \"]\n",
            " Mentions of the terms `Batch` and `ledger ` are not reported (`[mentions] quiet_terms`); they remain defined terms.",
        ),
        (
            "quiet_terms = [\"Batch\", \"Ledger\", \"Weir\"]\n",
            " Mentions of the terms `Batch`, `Ledger` and `Weir` are not reported (`[mentions] quiet_terms`); they remain defined terms.",
        ),
    ] {
        let with = guide(corpus(quiet).path());
        let want = without.replace(end, &format!("{}{sentence}\n", end.trim_end_matches('\n')));
        assert_eq!(with, want, "{quiet}");
    }
}
