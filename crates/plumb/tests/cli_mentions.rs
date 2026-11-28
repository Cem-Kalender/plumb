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
        "marker": "<!-- plumb:mention rule-payment-terms#standard-term -->"
    })
}

fn result(targets: &[&str], touched: bool, all: bool, entries: Value, counts: [u64; 3]) -> Value {
    json!({
        "scope": {"targets": targets, "touched": touched, "all": all},
        "entries": entries,
        "unused_markers": [],
        "ambiguous_names": [],
        "counts": {"unlinked": counts[0], "linked": counts[1], "marked": counts[2]},
        "config": {"addresses": null, "terms": null, "names": []},
        "graph_findings": 0,
        "refused": null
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
