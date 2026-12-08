//! `plumb mentions` through the CLI (003 T022; FR-009; contracts/cli.md "`mentions` text
//! output", contracts/output-json.md). Every expected line and JSON value is hand-written from
//! the invoicing fixture: `procedures/dunning.md` line 29 reads "From day 45 after the invoice
//! date (the term in rule-payment-terms#standard-term plus the grace", so the address starts in
//! column 49, in `proc-dunning#step-2`, whose references target `rule-late-interest#rate` and
//! `rule-payment-terms#grace-period` only. The schema has no `[mentions]`: no suggested type, the
//! placeholder names the hard and soft types (`requires`; `see-also`, `uses-term`).

mod common;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

fn copy_dir(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            std::fs::create_dir_all(&target).unwrap();
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn invoicing() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("invoicing"), dir.path());
    dir
}

fn replace(dir: &Path, rel: &str, from: &str, to: &str) {
    let p = dir.join(rel);
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "{rel} lacks {from:?}");
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

const ENTRY: &str = "procedures/dunning.md:29:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), no declared reference
  link:  plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term
  or mark as a plain mention:  <!-- plumb:mention rule-payment-terms#standard-term -->
  or record as not a link:  plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'
";
const ADVISORY: &str = "Mentions are advisory: they never fail validate, check, lock or CI.";

fn mention(line: u32, status: &str) -> Value {
    json!({
        "path": "procedures/dunning.md",
        "line": line,
        "column": 49,
        "source": "proc-dunning#step-2",
        "target": "rule-payment-terms#standard-term",
        "kind": "address",
        "text": "rule-payment-terms#standard-term",
        "status": status,
        "ref_type": null,
        "link_command": "plumb link proc-dunning#step-2 '<requires|see-also|uses-term>' rule-payment-terms#standard-term",
        "marker": "<!-- plumb:mention rule-payment-terms#standard-term -->",
        "notlink_command": "plumb notlink proc-dunning#step-2 rule-payment-terms#standard-term --text rule-payment-terms#standard-term --reason '<why it is not a link>'"
    })
}

fn result(targets: &[&str], touched: bool, all: bool, entries: Value, counts: [u64; 3]) -> Value {
    json!({
        "scope": {"targets": targets, "touched": touched, "all": all},
        "entries": entries,
        "unused_markers": [],
        "ambiguous_names": [],
        "counts": {"unlinked": counts[0], "linked": counts[1], "marked": counts[2], "dismissed": 0, "undefined": 0, "undefined_dismissed": 0},
        "config": {"addresses": null, "terms": null, "names": []},
        "graph_findings": 0,
        "refused": null,
        "unused_notlinks": [],
        "notlinks_problems": [],
        "undefined": [],
        "ambiguous_keys": []
    })
}

/// FR-009, US1 scenario 1: one unlinked mention with both resolutions; exit 0.
#[test]
fn default_text_and_json() {
    let dir = fixture_dir("invoicing");
    let out = assert_deterministic(&["mentions"], &dir);
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!("{ENTRY}1 unlinked mention (0 linked, 0 marked). {ADVISORY}\n")
    );
    let out = assert_deterministic(&["--format", "json", "mentions"], &dir);
    assert_eq!(out.code, 0);
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "mentions",
            "complete": true,
            "result": result(&[], false, false, json!([mention(29, "unlinked")]), [1, 0, 0]),
            "errors": []
        })
    );
    // `--all` lists the same (it is the only mention), with its status.
    let out = assert_deterministic(&["--format", "json", "mentions", "--all"], &dir);
    assert_eq!(
        json_of(&out)["result"],
        result(
            &[],
            false,
            true,
            json!([mention(29, "unlinked")]),
            [1, 0, 0]
        )
    );
}

/// Narrowing by path (corpus-relative or relative to the working directory), ID and address.
#[test]
fn narrowing_targets() {
    let dir = fixture_dir("invoicing");
    for target in [
        "procedures/dunning.md",
        "proc-dunning",
        "proc-dunning#step-2",
    ] {
        let out = assert_deterministic(&["--format", "json", "mentions", target], &dir);
        assert_eq!(out.code, 0, "{target}");
        assert_eq!(
            json_of(&out)["result"],
            result(
                &[target],
                false,
                false,
                json!([mention(29, "unlinked")]),
                [1, 0, 0]
            ),
            "{target}"
        );
    }
    // A sibling section, and another document: nothing.
    for target in ["proc-dunning#step-1", "rule-payment-terms"] {
        let out = assert_deterministic(&["mentions", target], &dir);
        assert_eq!(out.code, 0);
        assert_eq!(
            out.stdout,
            format!("0 unlinked mentions (0 linked, 0 marked). {ADVISORY}\n"),
            "{target}"
        );
    }
    // From `procedures/`: `dunning.md` is that file; the scope keeps the target as given.
    let out = plumb(
        &["--format", "json", "mentions", "dunning.md"],
        &dir.join("procedures"),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        result(
            &["dunning.md"],
            false,
            false,
            json!([mention(29, "unlinked")]),
            [1, 0, 0]
        )
    );
}

/// An unknown target is refused: exit 1, `refused` set, nothing listed.
#[test]
fn unknown_target_is_refused() {
    let dir = fixture_dir("invoicing");
    let out = assert_deterministic(&["mentions", "proc-dunnning"], &dir);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "error: ref.unknown-target: no document has the ID `proc-dunnning` [proc-dunnning] — fix: pass a document ID, `<id>#<anchor>`, or the corpus-relative path of a knowledge file (did you mean `proc-dunning`?)\nplumb mentions: target `proc-dunnning` refused\n"
    );
    let out = assert_deterministic(&["--format", "json", "mentions", "proc-dunnning"], &dir);
    assert_eq!(out.code, 1);
    let mut want = result(&["proc-dunnning"], false, false, json!([]), [0, 0, 0]);
    want["refused"] = json!({
        "rule": "ref.unknown-target",
        "value": "proc-dunnning",
        "message": "no document has the ID `proc-dunnning`",
        "fix": "pass a document ID, `<id>#<anchor>`, or the corpus-relative path of a knowledge file",
        "suggestion": "proc-dunning"
    });
    assert_eq!(json_of(&out)["result"], want);
}

/// `--touched`: only mentioning items in files changed since the lock. A new mention in the
/// edited `procedures/credit-note.md` (line 25, after `## Step 2`'s paragraph); the dunning
/// mention is in an untouched file.
#[test]
fn touched_only() {
    let dir = invoicing();
    replace(
        dir.path(),
        "procedures/credit-note.md",
        "needs no new approval.\n",
        "needs no new approval.\n\nTell rule-reminders about it.\n",
    );
    let out = assert_deterministic(&["mentions", "--touched"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!(
            "procedures/credit-note.md:25:6  proc-credit-note#step-2 names rule-reminders (address), no declared reference
  link:  plumb link proc-credit-note#step-2 '<requires|see-also|uses-term>' rule-reminders
  or mark as a plain mention:  <!-- plumb:mention rule-reminders -->
  or record as not a link:  plumb notlink proc-credit-note#step-2 rule-reminders --text rule-reminders --reason '<why it is not a link>'
1 unlinked mention (0 linked, 0 marked). {ADVISORY}\n"
        )
    );
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    let r = json_of(&out);
    assert_eq!(r["result"]["counts"]["unlinked"], 2);
    assert_eq!(r["result"]["scope"]["touched"], false);
}

/// US1 scenarios 5 and 6: `plumb link` makes the mention linked, a mention marker makes it
/// marked; `--all` shows the status and the unused markers. Exit codes of validate, check and
/// stale stay as they were.
#[test]
fn link_or_mark_resolves_it() {
    let codes = |d: &Path| {
        ["validate", "check", "stale"]
            .map(|c| plumb(&[c], d).code)
            .to_vec()
    };
    let before = codes(&fixture_dir("invoicing"));
    // Declared: the `link` marker goes into the marker block, so the text is on line 30.
    let dir = invoicing();
    let out = plumb(
        &[
            "link",
            "proc-dunning#step-2",
            "requires",
            "rule-payment-terms#standard-term",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        plumb(&["mentions"], dir.path()).stdout,
        format!("0 unlinked mentions (1 linked, 0 marked). {ADVISORY}\n")
    );
    let out = assert_deterministic(&["mentions", "--all"], dir.path());
    assert_eq!(
        out.stdout,
        format!(
            "procedures/dunning.md:30:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), linked\n0 unlinked mentions (1 linked, 0 marked). {ADVISORY}\n"
        )
    );
    assert_eq!(codes(dir.path()), before);
    // Marked inline instead, and an inline marker in `## Step 3` that covers nothing.
    let dir = invoicing();
    replace(
        dir.path(),
        "procedures/dunning.md",
        "rule-payment-terms#standard-term plus",
        "rule-payment-terms#standard-term<!-- plumb:mention rule-payment-terms#standard-term --> plus",
    );
    replace(
        dir.path(),
        "procedures/dunning.md",
        "finance lead, who",
        "finance lead<!-- plumb:mention rule-reminders -->, who",
    );
    assert_eq!(
        plumb(&["mentions"], dir.path()).stdout,
        format!("0 unlinked mentions (0 linked, 1 marked). {ADVISORY}\n")
    );
    let out = assert_deterministic(&["mentions", "--all"], dir.path());
    assert_eq!(
        out.stdout,
        format!(
            "procedures/dunning.md:29:49  proc-dunning#step-2 names rule-payment-terms#standard-term (address), marked\nunused mention marker procedures/dunning.md:35  rule-reminders (block scope): covers-nothing\n0 unlinked mentions (0 linked, 1 marked). {ADVISORY}\n"
        )
    );
    let out = plumb(&["--format", "json", "mentions", "--all"], dir.path());
    assert_eq!(
        json_of(&out)["result"]["unused_markers"],
        json!([{
            "path": "procedures/dunning.md",
            "line": 35,
            "target": "rule-reminders",
            "scope": "block",
            "reason": "covers-nothing"
        }])
    );
    assert_eq!(codes(dir.path()), before);
}

/// Declarations missing from the graph: `complete: false`, the 002 warning, still exit 0.
#[test]
fn graph_findings_make_it_incomplete() {
    let dir = fixture_dir("impact-errors");
    let out = assert_deterministic(&["--format", "json", "mentions"], &dir);
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    // The same count as `impact` reports on this fixture (5).
    assert_eq!(v["result"]["graph_findings"], 5);
    let out = assert_deterministic(&["mentions"], &dir);
    assert_eq!(
        out.stdout,
        format!(
            "plumb mentions: 5 declared documents, sections or references are missing from the graph, so mentions of them may be missing: run `plumb validate`\n0 unlinked mentions (0 linked, 0 marked). {ADVISORY}\n"
        )
    );
}

/// A `[mentions]` schema error: exit 3, no result.
#[test]
fn schema_error_exit_3() {
    let dir = invoicing();
    let toml = std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap()
        + "\n[mentions]\naddresses = \"requirez\"\n";
    std::fs::write(dir.path().join("plumb.toml"), toml).unwrap();
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    assert_eq!(out.code, 3);
    let v = json_of(&out);
    assert_eq!(v["result"], Value::Null);
    assert_eq!(v["errors"][0]["code"], "unknown-ref-type");
    assert_eq!(plumb(&["mentions"], dir.path()).code, 3);
}

/// 006 T026 (US2; FR-010–FR-014; contracts/syntax.md "Path mentions") on
/// `tests/fixtures/path-mentions`: every path mention, hand-written from the fixture text as
/// (path, line, column, source, target, text, status). Not listed, by design: the self mentions
/// (`CLAUDE.md` in `CLAUDE.md`, `retention.md` in `rules/retention.md`), every distractor of
/// `CLAUDE.md#distractors` (`:12` suffix, glob, trailing `/`, case mismatch, backslash,
/// sentence, URL, query, a last segment `.` or `..`, excluded `drafts/plan.md`, non-corpus `README.md` and `notes.txt`,
/// leaving the root, whitespace, a `plumb:` comment in a code span, an autolink), the fenced and indented code blocks, raw HTML, plumb's
/// managed block, the path in `rules/archive.md`'s frontmatter title, `missing.md`, the link
/// leaving the root and the unused reference definition `[unused]`.
#[test]
fn path_mentions_fixture() {
    let dir = fixture_dir("path-mentions");
    let out = plumb(&["--format", "json", "mentions", "--all"], &dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let got: Vec<(String, u64, u64, String, String, String, String)> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            assert_eq!(m["kind"], "path", "{m}");
            assert_eq!(m["ref_type"], "see-also", "{m}");
            let s = |k: &str| m[k].as_str().unwrap().to_string();
            (
                s("path"),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                s("source"),
                s("target"),
                s("text"),
                s("status"),
            )
        })
        .collect();
    let row = |p: &str, l: u64, c: u64, s: &str, t: &str, text: &str, st: &str| {
        (
            p.to_string(),
            l,
            c,
            s.to_string(),
            t.to_string(),
            text.to_string(),
            st.to_string(),
        )
    };
    let (lay, over, links) = ("agent-claude#layout", "def-overview", "def-overview#links");
    let want = vec![
        row(
            "CLAUDE.md",
            11,
            4,
            lay,
            "def-decisions",
            "docs/decisions.md",
            "unlinked",
        ),
        // Spaces around a code span's content are removed; the column is the content's.
        row(
            "CLAUDE.md",
            12,
            5,
            lay,
            "rule-retention",
            "rules/retention.md",
            "unlinked",
        ),
        row(
            "CLAUDE.md",
            13,
            4,
            lay,
            "rule-archive",
            "/rules/archive.md",
            "unlinked",
        ),
        // The list item's only content is the code span; its inline mention marker applies.
        row(
            "CLAUDE.md",
            14,
            4,
            lay,
            "rule-retention",
            "rules/retention.md",
            "marked",
        ),
        // 008 FR-001 (C1): `docs/my%20file.md` is decoded to `docs/my file.md`.
        row(
            "CLAUDE.md",
            35,
            13,
            "agent-claude#distractors",
            "def-my-file",
            "docs/my%20file.md",
            "unlinked",
        ),
        // Relative to `docs/` first.
        row(
            "docs/overview.md",
            11,
            4,
            over,
            "def-decisions",
            "decisions.md",
            "unlinked",
        ),
        row(
            "docs/overview.md",
            12,
            4,
            over,
            "def-checklist-docs",
            "checklist.md",
            "unlinked",
        ),
        // A leading `/`: the root only.
        row(
            "docs/overview.md",
            13,
            4,
            over,
            "def-checklist-root",
            "/checklist.md",
            "unlinked",
        ),
        // No `docs/CLAUDE.md`, no `docs/docs/decisions.md`: the corpus root.
        row(
            "docs/overview.md",
            14,
            4,
            over,
            "agent-claude",
            "CLAUDE.md",
            "unlinked",
        ),
        row(
            "docs/overview.md",
            16,
            4,
            over,
            "def-decisions",
            "docs/decisions.md",
            "unlinked",
        ),
        // A fragment equal to an anchor names the section; another fragment the file.
        row(
            "docs/overview.md",
            21,
            15,
            links,
            "def-decisions#adr-log",
            "decisions.md",
            "unlinked",
        ),
        row(
            "docs/overview.md",
            21,
            48,
            links,
            "def-decisions",
            "./decisions.md",
            "unlinked",
        ),
        // An image.
        row(
            "docs/overview.md",
            21,
            83,
            links,
            "rule-archive",
            "../rules/archive.md",
            "unlinked",
        ),
        // The frontmatter declares `see-also: rule-retention`: linked.
        row(
            "docs/overview.md",
            22,
            27,
            links,
            "rule-retention",
            "../rules/retention.md",
            "linked",
        ),
        // A reference-style link: located at the link, the definition's destination.
        row(
            "docs/overview.md",
            23,
            5,
            links,
            "rule-archive",
            "../rules/archive.md",
            "unlinked",
        ),
        // A table cell.
        row(
            "docs/overview.md",
            27,
            4,
            links,
            "rule-archive",
            "../rules/archive.md",
            "unlinked",
        ),
    ];
    assert_eq!(got, want);
    assert_eq!(
        v["result"]["counts"],
        json!({"unlinked": 14, "linked": 1, "marked": 1, "dismissed": 0, "undefined": 0, "undefined_dismissed": 0, "unresolved_paths": 2})
    );
    // 008 C4 (research R1): `Docs/Decisions.md` and `missing.md` name no file.
    let paths: Vec<(&str, &str, &Value)> = v["result"]["unresolved_paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["path"].as_str().unwrap(),
                u["text"].as_str().unwrap(),
                &u["hint"],
            )
        })
        .collect();
    assert_eq!(
        paths,
        [
            (
                "CLAUDE.md",
                "Docs/Decisions.md",
                &json!("docs/decisions.md")
            ),
            ("docs/overview.md", "missing.md", &Value::Null),
        ]
    );
    // FR-014: advisory; validate is clean and no path creates an edge.
    let validate = plumb(&["--format", "json", "validate"], &dir);
    assert_eq!(validate.code, 0, "{}", validate.stdout);
    let graph = json_of(&plumb(&["--format", "json", "graph"], &dir));
    let refs: Vec<&Value> = graph["result"]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] != "contains")
        .collect();
    assert_eq!(refs.len(), 1, "only the declared see-also: {refs:?}");
    // Text output: the kind is named.
    let text = plumb(&["mentions", "CLAUDE.md"], &dir);
    assert!(
        text.stdout.starts_with(
            "CLAUDE.md:11:4  agent-claude#layout names def-decisions (path), no declared reference\n  link:  plumb link agent-claude#layout see-also def-decisions\n"
        ),
        "{}",
        text.stdout
    );
}

/// 006 T026/T068 precondition: the pre-006 fixtures whose text names corpus files by link
/// destination gain exactly these path mentions (hand-written from the fixture text); nothing
/// else in their `mentions --all` output changes.
#[test]
fn path_mentions_in_pre_006_fixtures() {
    let paths = |fixture: &str| -> Vec<(String, u64, u64, String, String, String, String)> {
        let v = json_of(&plumb(
            &["--format", "json", "mentions", "--all"],
            &fixture_dir(fixture),
        ));
        v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["kind"] == "path")
            .map(|m| {
                let s = |k: &str| m[k].as_str().unwrap().to_string();
                (
                    s("path"),
                    m["line"].as_u64().unwrap(),
                    m["column"].as_u64().unwrap(),
                    s("source"),
                    s("target"),
                    s("text"),
                    s("status"),
                )
            })
            .collect()
    };
    let row = |p: &str, l: u64, c: u64, s: &str, t: &str, text: &str, st: &str| {
        (
            p.to_string(),
            l,
            c,
            s.to_string(),
            t.to_string(),
            text.to_string(),
            st.to_string(),
        )
    };
    // `See [the rule](../rules/target.md)` (line 8) and `[Reference-style][r]` (line 14, the
    // link's position, through `[r]: ../rules/target.md`); `[by id](rule-target)` and
    // `[section](rule-target#section)` name no file.
    assert_eq!(
        paths("ordinary-links"),
        [
            row(
                "procedures/links.md",
                8,
                16,
                "proc-links",
                "rule-target",
                "../rules/target.md",
                "unlinked"
            ),
            row(
                "procedures/links.md",
                14,
                1,
                "proc-links#step",
                "rule-target",
                "../rules/target.md",
                "unlinked"
            ),
        ]
    );
    assert_eq!(
        paths("validate-clean"),
        [row(
            "procedures/invoice-approval.md",
            31,
            46,
            "proc-invoice-approval#step-2",
            "rule-payment-terms",
            "../rules/payment-terms.md",
            "linked"
        )]
    );
}

/// 006 US3 scenarios 6 and 7 (FR-027, FR-028) on `tests/fixtures/names-scoped` (README there):
/// names are matched only in their scope; one value with disjoint scopes is matched in each
/// scope and is not ambiguous; a value ambiguous in one scope is matched in another; case
/// `ignore` matches every spelling, the default only the exact bytes.
#[test]
fn scoped_names() {
    let dir = fixture_dir("names-scoped");
    let out = assert_deterministic(&["--format", "json", "mentions", "--all"], &dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let got: Vec<(String, u64, u64, String, String)> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            assert_eq!(m["kind"], "name");
            assert_eq!(m["status"], "unlinked");
            (
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["target"].as_str().unwrap().to_string(),
                m["text"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let row = |p: &str, l: u64, c: u64, t: &str, x: &str| {
        (p.to_string(), l, c, t.to_string(), x.to_string())
    };
    assert_eq!(
        got,
        [
            // `Ledger` in policies: the label of def-ledger; `ledger` is no mention (exact).
            row("policies/payments.md", 8, 28, "def-ledger", "Ledger"),
            // Case `ignore`: three spellings, each as written.
            row("policies/payments.md", 10, 5, "def-glossary", "glossary"),
            row("policies/payments.md", 10, 19, "def-glossary", "Glossary"),
            row("policies/payments.md", 10, 36, "def-glossary", "GLOSSARY"),
            // In a rule: the short names of the registers.
            row("rules/payments.md", 8, 11, "register-ledger", "Ledger"),
            row("rules/payments.md", 9, 22, "register-vault", "Vault"),
            row("rules/payments.md", 10, 9, "def-glossary", "Glossary"),
        ]
    );
    // `Vault` is ambiguous in policies only: listed once.
    assert_eq!(
        v["result"]["ambiguous_names"],
        json!([{"name": "Vault", "field": "label", "documents": ["def-vault-a", "def-vault-b"]}])
    );
    // The inbound scan (impact) agrees with the full scan, scoped and folded.
    let v = json_of(&plumb(
        &["--format", "json", "impact", "def-glossary"],
        &dir,
    ));
    let at: Vec<(u64, u64)> = v["result"]["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["line"].as_u64().unwrap(), m["column"].as_u64().unwrap()))
        .collect();
    assert_eq!(at, [(10, 5), (10, 19), (10, 36), (10, 9)]);
    let v = json_of(&plumb(
        &["--format", "json", "impact", "register-ledger"],
        &dir,
    ));
    assert_eq!(v["result"]["mentions"].as_array().unwrap().len(), 1);
    assert_eq!(v["result"]["mentions"][0]["path"], "rules/payments.md");
}

/// FR-028 across case rules (US3 review): an `exact` name and a case-`ignore` name of different
/// documents that match the same text are candidates together, so the occurrence is ambiguous
/// (listed, never matched). `names-scoped` with `short` unscoped and `register-gl` carrying the
/// short name `Glossary`, while `def-glossary` has the case-`ignore` word `glossary`.
#[test]
fn exact_and_folded_names_resolve_together() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("names-scoped"), dir.path());
    replace(
        dir.path(),
        "plumb.toml",
        "{ field = \"short\", scope = [\"type:rule\"] }",
        "{ field = \"short\" }",
    );
    std::fs::write(
        dir.path().join("registers/gl.md"),
        "---\nid: register-gl\ntype: register\ntitle: GL register\nshort: Glossary\n---\n# GL register\n\nThe general ledger.\n",
    )
    .unwrap();
    let out = assert_deterministic(&["--format", "json", "mentions", "--all"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let got: Vec<(String, u64, u64, String)> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["path"].as_str().unwrap().to_string(),
                m["line"].as_u64().unwrap(),
                m["column"].as_u64().unwrap(),
                m["target"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let row = |p: &str, l: u64, c: u64, t: &str| (p.to_string(), l, c, t.to_string());
    assert_eq!(
        got,
        [
            // `short` is now matched everywhere: in the definitions and the notes.
            row("definitions/ledger.md", 7, 3, "register-ledger"),
            row("definitions/vault-a.md", 7, 3, "register-vault"),
            row("definitions/vault-b.md", 7, 3, "register-vault"),
            row("notes/payments.md", 8, 3, "register-ledger"),
            row("notes/payments.md", 8, 16, "register-vault"),
            // `glossary` and `GLOSSARY` only fold to the word; `Glossary` (10:19) is also the
            // exact short name of register-gl: ambiguous, not matched. `Ledger` and `Vault` in
            // policies are ambiguous between the label and the short name.
            row("policies/payments.md", 10, 5, "def-glossary"),
            row("policies/payments.md", 10, 36, "def-glossary"),
            // In the rule `Glossary` is ambiguous too.
            row("rules/payments.md", 8, 11, "register-ledger"),
            row("rules/payments.md", 9, 22, "register-vault"),
        ]
    );
    let amb = |name: &str, field: &str, docs: &[&str]| json!({"name": name, "field": field, "documents": docs});
    assert_eq!(
        v["result"]["ambiguous_names"],
        json!([
            amb("Glossary", "short", &["def-glossary", "register-gl"]),
            amb("Glossary", "word", &["def-glossary", "register-gl"]),
            amb("Ledger", "label", &["def-ledger", "register-ledger"]),
            amb("Ledger", "short", &["def-ledger", "register-ledger"]),
            amb(
                "Vault",
                "label",
                &["def-vault-a", "def-vault-b", "register-vault"]
            ),
            amb(
                "Vault",
                "short",
                &["def-vault-a", "def-vault-b", "register-vault"]
            ),
        ])
    );
    // The inbound scan agrees: impact of register-gl lists no mention, of def-glossary the two
    // unambiguous spellings.
    let v = json_of(&plumb(
        &["--format", "json", "impact", "register-gl"],
        dir.path(),
    ));
    assert_eq!(v["result"]["mentions"], json!([]));
    let v = json_of(&plumb(
        &["--format", "json", "impact", "def-glossary"],
        dir.path(),
    ));
    let at: Vec<(u64, u64)> = v["result"]["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["line"].as_u64().unwrap(), m["column"].as_u64().unwrap()))
        .collect();
    assert_eq!(at, [(10, 5), (10, 36)]);
}

/// FR-027: a case-`ignore` name whose first character lowercases to another or to two
/// characters (Kelvin sign, `İ`) matches every spelling, itself included.
#[test]
fn folded_names_with_special_first_characters() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("names-scoped"), dir.path());
    replace(
        dir.path(),
        "definitions/glossary.md",
        "word: glossary\n",
        "word: \"\u{212A}elvin\"\n",
    );
    replace(
        dir.path(),
        "definitions/ledger.md",
        "label: Ledger\n",
        "label: Ledger\nword: \u{130}zmir\n",
    );
    replace(
        dir.path(),
        "notes/payments.md",
        "A Ledger",
        "\u{212A}elvin, kelvin, KELVIN, \u{130}zmir and i\u{307}zmir. A Ledger",
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "notes/payments.md"],
        dir.path(),
    ));
    let got: Vec<(String, String)> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["text"].as_str().unwrap().to_string(),
                m["target"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let g = |t: &str| (t.to_string(), "def-glossary".to_string());
    let l = |t: &str| (t.to_string(), "def-ledger".to_string());
    assert_eq!(
        got,
        [
            g("\u{212A}elvin"),
            g("kelvin"),
            g("KELVIN"),
            l("\u{130}zmir"),
            l("i\u{307}zmir"),
        ]
    );
}

// ---- 007 T025 (US3; FR-020–FR-022, SC-004): path roots on the register-precision fixture ----

/// A temporary copy of `fixture` with `schema` (relative to the fixture) as its `plumb.toml`.
fn precision(fixture: &str, schema: Option<&str>) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(fixture), dir.path());
    if let Some(s) = schema {
        std::fs::copy(fixture_dir(fixture).join(s), dir.path().join("plumb.toml")).unwrap();
    }
    dir
}

/// (path, line, column, source, target, text) of every path mention of `mentions --all`.
fn path_rows(dir: &Path) -> Vec<Value> {
    let out = plumb(&["--format", "json", "mentions", "--all"], dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let mut rows: Vec<Value> = v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "path")
        .map(|m| {
            json!({
                "path": m["path"], "line": m["line"], "column": m["column"],
                "source": m["source"], "target": m["target"], "text": m["text"],
            })
        })
        .collect();
    rows.sort_by_key(row_key);
    rows
}

fn row_key(r: &Value) -> (String, u64, u64) {
    (
        r["path"].as_str().unwrap().to_string(),
        r["line"].as_u64().unwrap(),
        r["column"].as_u64().unwrap(),
    )
}

/// The truth set's path mentions with the target for one schema (`target_with_root` or
/// `target_without_root`; `null`: no mention).
fn truth(target_key: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(
        fixture_dir("register-precision").join("expected/path-mentions.json"),
    )
    .unwrap();
    let all: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut rows: Vec<Value> = all
        .iter()
        .filter(|e| !e[target_key].is_null())
        .map(|e| {
            json!({
                "path": e["path"], "line": e["line"], "column": e["column"],
                "source": e["source"], "target": e[target_key], "text": e["text"],
            })
        })
        .collect();
    rows.sort_by_key(row_key);
    rows
}

/// SC-004: with the declared root (`us3.toml`, `plumb.toml`) every path mention of the truth
/// set is found with its expected target and no other exists (0 wrong targets); without it
/// (`none.toml`) the 006 targets.
#[test]
fn path_roots_resolve_sub_project_paths() {
    for (schema, key) in [
        (Some("variants/us3.toml"), "target_with_root"),
        (None, "target_with_root"),
        (Some("variants/none.toml"), "target_without_root"),
    ] {
        let dir = precision("register-precision", schema);
        let got = path_rows(dir.path());
        let want = truth(key);
        let wrong: Vec<&Value> = got.iter().filter(|r| !want.contains(r)).collect();
        let missing: Vec<&Value> = want.iter().filter(|r| !got.contains(r)).collect();
        assert!(
            wrong.is_empty() && missing.is_empty(),
            "{schema:?}: wrong {wrong:#?}\nmissing {missing:#?}"
        );
        if schema == Some("variants/us3.toml") {
            insta::assert_json_snapshot!("register_precision_path_mentions_us3", got);
        }
    }
}

/// FR-022: `path-root.unknown` on the broken fixture equals its truth-set entry, hint included.
#[test]
fn path_root_unknown_on_the_errors_fixture() {
    let dir = precision("register-precision-errors", None);
    let out = plumb(&["--format", "json", "validate"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v = json_of(&out);
    let expected: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(
            fixture_dir("register-precision-errors").join("expected/findings.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let want: Vec<&Value> = expected
        .iter()
        .filter(|f| f["rule"] == "path-root.unknown")
        .collect();
    let got: Vec<&Value> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule"] == "path-root.unknown")
        .collect();
    assert_eq!(want.len(), 1);
    assert_eq!(got.len(), 1, "{got:#?}");
    for (k, w) in want[0].as_object().unwrap() {
        assert_eq!(&got[0][k], w, "{k}");
    }
}

/// FR-022: on the clean fixture with the root misspelled, that finding is the only one,
/// `validate` exits 1 and `plumb lock` refuses.
#[test]
fn misspelled_path_root_blocks_lock() {
    let dir = precision("register-precision", Some("variants/us3.toml"));
    replace(
        dir.path(),
        "plumb.toml",
        "{ dir = \"services/billing\"",
        "{ dir = \"services/biling\"",
    );
    let out = plumb(&["--format", "json", "validate"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v = json_of(&out);
    let findings = v["result"]["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0]["rule"], "path-root.unknown");
    assert_eq!(findings[0]["value"], "services/biling");
    assert_eq!(findings[0]["suggestion"], "services/billing");
    let lock = plumb(&["lock"], dir.path());
    assert_ne!(lock.code, 0, "{}", lock.stdout);
    assert!(!dir.path().join("plumb.lock").exists());
    // Spelled right, the same corpus validates and locks.
    replace(
        dir.path(),
        "plumb.toml",
        "{ dir = \"services/biling\"",
        "{ dir = \"services/billing\"",
    );
    assert_eq!(plumb(&["validate"], dir.path()).code, 0);
    assert_eq!(plumb(&["lock"], dir.path()).code, 0);
}
