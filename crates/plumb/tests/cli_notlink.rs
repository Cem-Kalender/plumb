//! 006 US3 (T035): not-a-link records through the CLI (spec FR-020–FR-026, contracts/files.md,
//! contracts/cli.md). Fixtures `notlinks-basic`, `notlinks-union-merge`, `notlinks-malformed`;
//! every expectation is hand-written from the spec.

mod common;

use std::path::Path;

use common::{assert_deterministic, fixture_dir, run_cli};
use plumb::Env;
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

fn corpus(fixture: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(fixture), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

fn replace(dir: &Path, rel: &str, from: &str, to: &str) {
    let text = read(dir, rel);
    assert!(text.contains(from), "{rel} lacks {from:?}");
    std::fs::write(dir.join(rel), text.replacen(from, to, 1)).unwrap();
}

const H: &str = "{\"plumb_notlinks\":1}";
const ACCESS_PATH: &str = "{\"from\":\"policies-access#scope\",\"to\":\"def-ledger\",\"text\":\"../definitions/ledger.md\",\"reason\":\"where payments are kept, not a dependency\"}";
const ACCESS_LEDGER: &str = "{\"from\":\"policies-access#scope\",\"to\":\"def-ledger\",\"text\":\"Ledger\",\"reason\":\"the book, not the definition\"}";
const RETENTION_GLOSSARY: &str = "{\"from\":\"policies-retention#scope\",\"to\":\"def-glossary\",\"text\":\"Glossary\",\"reason\":\"the word, not the document\"}";
const ACCESS_GLOSSARY: &str = "{\"from\":\"policies-access#scope\",\"to\":\"def-glossary\",\"text\":\"Glossary\",\"reason\":\"the page, not the document\"}";

fn lines(ls: &[&str]) -> String {
    ls.iter().map(|l| format!("{l}\n")).collect()
}

/// (path, line, source, target, kind, text, status) of each listed mention.
fn listed(v: &Value) -> Vec<(String, u64, String, String, String, String, String)> {
    v["result"]["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let s = |k: &str| m[k].as_str().unwrap().to_string();
            (
                s("path"),
                m["line"].as_u64().unwrap(),
                s("source"),
                s("target"),
                s("kind"),
                s("text"),
                s("status"),
            )
        })
        .collect()
}

fn row(
    path: &str,
    line: u64,
    source: &str,
    target: &str,
    kind: &str,
    text: &str,
    status: &str,
) -> (String, u64, String, String, String, String, String) {
    (
        path.into(),
        line,
        source.into(),
        target.into(),
        kind.into(),
        text.into(),
        status.into(),
    )
}

/// The unlinked mentions of `notlinks-basic` with its committed records.
fn basic_unlinked() -> Vec<(String, u64, String, String, String, String, String)> {
    vec![
        row(
            "policies/access.md",
            11,
            "policies-access#scope",
            "def-glossary",
            "name",
            "Glossary",
            "unlinked",
        ),
        row(
            "policies/retention.md",
            12,
            "policies-retention#scope",
            "def-ledger",
            "name",
            "Ledger",
            "unlinked",
        ),
        row(
            "policies/retention.md",
            17,
            "policies-retention#terms",
            "def-glossary",
            "address",
            "def-glossary",
            "unlinked",
        ),
    ]
}

/// FR-022, FR-023: a name mention and a path mention with records are dismissed (listed only
/// with `--all`, counted apart), the record for text that no longer occurs is unused.
#[test]
fn records_dismiss_mentions_and_unused_ones_are_listed() {
    let dir = fixture_dir("notlinks-basic");
    let out = assert_deterministic(&["--format", "json", "mentions"], &dir);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(listed(&v), basic_unlinked());
    assert_eq!(
        v["result"]["counts"],
        json!({"unlinked": 3, "linked": 1, "marked": 0, "dismissed": 2, "undefined": 0, "undefined_dismissed": 0})
    );
    assert_eq!(v["result"]["unused_notlinks"], json!([]));
    assert_eq!(v["result"]["notlinks_problems"], json!([]));
    assert_eq!(
        v["result"]["entries"][0]["notlink_command"],
        "plumb notlink policies-access#scope def-glossary --text Glossary --reason '<why it is not a link>'"
    );

    let out = assert_deterministic(&["--format", "json", "mentions", "--all"], &dir);
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    let mut want = basic_unlinked();
    want.insert(
        1,
        row(
            "policies/access.md",
            12,
            "policies-access#scope",
            "def-ledger",
            "path",
            "../definitions/ledger.md",
            "dismissed",
        ),
    );
    want.insert(
        2,
        row(
            "policies/backup.md",
            11,
            "policies-backup",
            "def-glossary",
            "name",
            "Glossary",
            "linked",
        ),
    );
    want.insert(
        3,
        row(
            "policies/retention.md",
            11,
            "policies-retention#scope",
            "def-glossary",
            "name",
            "Glossary",
            "dismissed",
        ),
    );
    assert_eq!(listed(&v), want);
    assert_eq!(
        v["result"]["unused_notlinks"],
        json!([{
            "from": "policies-access#scope",
            "to": "def-ledger",
            "text": "Ledger",
            "reason": "the book, not the definition",
            "line": 3
        }])
    );

    // Text: the dismissed mention is one line; the unused record is listed with the prune hint.
    let out = plumb(&["mentions", "--all"], &dir);
    assert!(
        out.stdout.contains(
            "policies/retention.md:11:5  policies-retention#scope names def-glossary (name), dismissed\n"
        ),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("unused not-a-link record plumb.notlinks:3  policies-access#scope names def-ledger (\"Ledger\"); remove with plumb notlink --prune\n"));
    assert!(out.stdout.ends_with("3 unlinked mentions (1 linked, 0 marked, 2 not a link). Mentions are advisory: they never fail validate, check, lock or CI.\n"), "{}", out.stdout);

    // Narrowed to policies-retention: its unused records only (none).
    let v = json_of(&plumb(
        &[
            "--format",
            "json",
            "mentions",
            "--all",
            "policies-retention",
        ],
        &dir,
    ));
    assert_eq!(v["result"]["unused_notlinks"], json!([]));
    assert_eq!(v["result"]["counts"]["dismissed"], 1);
}

/// US3 scenario 1: `plumb notlink` adds one sorted line; the mention is then listed as
/// dismissed only with `--all`.
#[test]
fn notlink_adds_one_sorted_record() {
    let dir = corpus("notlinks-basic");
    let out = plumb(
        &[
            "--format",
            "json",
            "notlink",
            "policies-access#scope",
            "def-glossary",
            "--text",
            "Glossary",
            "--reason",
            "the page, not the document",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "added": [{
                "from": "policies-access#scope",
                "to": "def-glossary",
                "text": "Glossary",
                "reason": "the page, not the document"
            }],
            "pruned": [],
            "normalized": false,
            "refused": null,
            "notlinks_problems": []
        })
    );
    assert_eq!(
        read(dir.path(), "plumb.notlinks"),
        lines(&[
            H,
            ACCESS_GLOSSARY,
            ACCESS_PATH,
            ACCESS_LEDGER,
            RETENTION_GLOSSARY
        ])
    );
    let v = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    assert_eq!(listed(&v), basic_unlinked()[1..].to_vec());
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert!(listed(&v).contains(&row(
        "policies/access.md",
        11,
        "policies-access#scope",
        "def-glossary",
        "name",
        "Glossary",
        "dismissed"
    )));

    // Text output, and a record into a corpus without the file creates it.
    let dir = corpus("notlinks-basic");
    std::fs::remove_file(dir.path().join("plumb.notlinks")).unwrap();
    let out = plumb(
        &[
            "notlink",
            "policies-retention#terms",
            "def-glossary",
            "--text",
            "def-glossary",
            "--reason",
            "the ID as an example",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "not a link: policies-retention#terms names def-glossary (\"def-glossary\") — the ID as an example\nplumb notlink: 1 added, 0 pruned\n"
    );
    assert_eq!(
        read(dir.path(), "plumb.notlinks"),
        lines(&[
            H,
            "{\"from\":\"policies-retention#terms\",\"to\":\"def-glossary\",\"text\":\"def-glossary\",\"reason\":\"the ID as an example\"}"
        ])
    );
}

/// FR-024: refused (exit 1, nothing written) unless a current unlinked mention has the key;
/// wrong argument combinations are usage errors (exit 2).
#[test]
fn notlink_refusals() {
    let dir = corpus("notlinks-basic");
    let before = read(dir.path(), "plumb.notlinks");
    for (args, code) in [
        (
            &[
                "policies-access#scope",
                "def-glossary",
                "--text",
                "glossary",
            ][..],
            "notlink.no-mention",
        ),
        (
            &["policies-backup", "def-glossary", "--text", "Glossary"],
            "notlink.not-unlinked",
        ),
        (
            &[
                "policies-retention#scope",
                "def-glossary",
                "--text",
                "Glossary",
            ],
            "notlink.already-dismissed",
        ),
        (
            &["Policies Access", "def-glossary", "--text", "Glossary"],
            "notlink.address",
        ),
    ] {
        let mut full = vec!["--format", "json", "notlink"];
        full.extend_from_slice(args);
        full.extend_from_slice(&["--reason", "r"]);
        let out = plumb(&full, dir.path());
        assert_eq!(out.code, 1, "{args:?}: {}", out.stdout);
        assert_eq!(json_of(&out)["result"]["refused"]["code"], code, "{args:?}");
        assert_eq!(read(dir.path(), "plumb.notlinks"), before);
    }
    let out = plumb(
        &[
            "--format",
            "json",
            "notlink",
            "policies-access#scope",
            "def-glossary",
            "--text",
            "Glossary",
            "--reason",
            "  ",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1);
    assert_eq!(json_of(&out)["result"]["refused"]["code"], "notlink.reason");
    for args in [
        &["notlink"][..],
        &["notlink", "policies-access#scope", "def-glossary"],
        &["notlink", "--prune", "--normalize"],
        &["notlink", "policies-access#scope", "--prune"],
    ] {
        assert_eq!(plumb(args, dir.path()).code, 2, "{args:?}");
    }
    assert_eq!(read(dir.path(), "plumb.notlinks"), before);
}

/// US3 scenarios 2 and 3 (FR-023): a record survives an unrelated edit of the same section; when
/// its text is removed it is unused, and `--prune` removes exactly the unused records.
#[test]
fn record_lifecycle_and_prune() {
    let dir = corpus("notlinks-basic");
    replace(
        dir.path(),
        "policies/retention.md",
        "Keep the Ledger for ten years.",
        "Keep the Ledger for twelve years.\nReview this list every spring.",
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert!(listed(&v).contains(&row(
        "policies/retention.md",
        11,
        "policies-retention#scope",
        "def-glossary",
        "name",
        "Glossary",
        "dismissed"
    )));
    assert_eq!(v["result"]["counts"]["dismissed"], 2);

    // The text is gone: the record is unused (with the old unused one), and prune removes both.
    replace(
        dir.path(),
        "policies/retention.md",
        "The Glossary of this policy is the list of words below.",
        "This policy lists the words below.",
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    let unused: Vec<(&str, &str)> = v["result"]["unused_notlinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| (u["from"].as_str().unwrap(), u["text"].as_str().unwrap()))
        .collect();
    assert_eq!(
        unused,
        [
            ("policies-access#scope", "Ledger"),
            ("policies-retention#scope", "Glossary")
        ]
    );
    let out = plumb(&["--format", "json", "notlink", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let pruned: Vec<&str> = v["result"]["pruned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["text"].as_str().unwrap())
        .collect();
    assert_eq!(pruned, ["Ledger", "Glossary"]);
    assert_eq!(read(dir.path(), "plumb.notlinks"), lines(&[H, ACCESS_PATH]));
    // Nothing more to prune: nothing written.
    let out = plumb(&["notlink", "--prune"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, "plumb notlink: 0 added, 0 pruned\n");

    // A reference now covers the path mention: its record is unused too.
    replace(
        dir.path(),
        "policies/access.md",
        "title: Access\n",
        "title: Access\nrefs:\n  see-also:\n    - def-ledger\n",
    );
    let v = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert_eq!(
        v["result"]["unused_notlinks"][0]["text"],
        "../definitions/ledger.md"
    );
}

/// US3 scenario 4: a union-merged file (repeated header, unsorted, duplicate) is reported as
/// `notlinks.not-canonical` by the readers, its records still apply, validate is unaffected,
/// and `--normalize` repairs it; a conflict is reported and refuses writes.
#[test]
fn union_merge_and_conflict() {
    let dir = corpus("notlinks-union-merge");
    let out = plumb(&["--format", "json", "mentions"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["result"]["counts"]["dismissed"], 2);
    let problems = &v["result"]["notlinks_problems"];
    assert_eq!(problems.as_array().unwrap().len(), 1, "{problems}");
    assert_eq!(problems[0]["code"], "notlinks.not-canonical");
    assert_eq!(problems[0]["line"], 2);
    // Status lists it too (exit unchanged).
    let out = plumb(&["--format", "json", "status"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(
        json_of(&out)["result"]["notlinks_problems"][0]["code"],
        "notlinks.not-canonical"
    );
    // validate is unaffected: the same output as without the file.
    let validate = plumb(&["--format", "json", "validate"], dir.path());
    let normalize = plumb(&["--format", "json", "notlink", "--normalize"], dir.path());
    assert_eq!(normalize.code, 0, "{}", normalize.stdout);
    assert_eq!(json_of(&normalize)["result"]["normalized"], true);
    assert_eq!(
        json_of(&normalize)["result"]["notlinks_problems"],
        json!([])
    );
    assert_eq!(
        read(dir.path(), "plumb.notlinks"),
        lines(&[H, ACCESS_GLOSSARY, RETENTION_GLOSSARY])
    );
    let again = plumb(&["--format", "json", "notlink", "--normalize"], dir.path());
    assert_eq!(json_of(&again)["result"]["normalized"], false);
    std::fs::remove_file(dir.path().join("plumb.notlinks")).unwrap();
    assert_eq!(
        plumb(&["--format", "json", "validate"], dir.path()).stdout,
        validate.stdout
    );

    // A conflict: one key, two reasons. Both lines dismiss; writes are refused (exit 1).
    let dir = corpus("notlinks-union-merge");
    let other = RETENTION_GLOSSARY.replace("the word", "a word");
    std::fs::write(
        dir.path().join("plumb.notlinks"),
        lines(&[H, ACCESS_GLOSSARY, &other, RETENTION_GLOSSARY]),
    )
    .unwrap();
    let v = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    assert_eq!(v["result"]["counts"]["dismissed"], 2);
    assert_eq!(
        v["result"]["notlinks_problems"],
        json!([{
            "code": "notlinks.conflict",
            "line": 3,
            "lines": [3, 4],
            "message": "plumb.notlinks lines 3, 4 record the same mention with different reasons; delete one of them by hand, then run plumb notlink --normalize"
        }])
    );
    let conflicted = read(dir.path(), "plumb.notlinks");
    for args in [
        &["--format", "json", "notlink", "--normalize"][..],
        // As `ack --prune`: a conflict is refused, nothing written.
        &["--format", "json", "notlink", "--prune"],
    ] {
        let out = plumb(args, dir.path());
        assert_eq!(out.code, 1, "{args:?}: {}", out.stdout);
        assert_eq!(
            json_of(&out)["result"]["refused"]["code"],
            "notlink.conflict",
            "{args:?}"
        );
        assert_eq!(read(dir.path(), "plumb.notlinks"), conflicted, "{args:?}");
    }
    let out = plumb(
        &[
            "--format",
            "json",
            "notlink",
            "policies-retention#scope",
            "def-ledger",
            "--text",
            "Ledger",
            "--reason",
            "r",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        json_of(&out)["result"]["refused"]["code"],
        "notlink.conflict"
    );

    // Windows line endings are read as the same records, with no problem.
    let dir = corpus("notlinks-basic");
    let crlf = read(dir.path(), "plumb.notlinks").replace('\n', "\r\n");
    std::fs::write(dir.path().join("plumb.notlinks"), crlf).unwrap();
    let v = json_of(&plumb(&["--format", "json", "mentions"], dir.path()));
    assert_eq!(v["result"]["notlinks_problems"], json!([]));
    assert_eq!(v["result"]["counts"]["dismissed"], 2);
}

fn run_stdin(args: &[&str], cwd: &Path, stdin: &str) -> common::Output {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    common::Output {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

fn post_edit_stdin(dir: &Path, rel: &str) -> String {
    json!({
        "session_id": "00000000-0000-0000-0000-000000000000",
        "transcript_path": "transcript.jsonl",
        "cwd": dir.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {"file_path": dir.join(rel).to_string_lossy(), "old_string": "a", "new_string": "b", "replace_all": false},
        "tool_response": {"filePath": dir.join(rel).to_string_lossy(), "success": true}
    })
    .to_string()
}

fn stop_stdin(dir: &Path) -> String {
    json!({
        "session_id": "00000000-0000-0000-0000-000000000000",
        "transcript_path": "transcript.jsonl",
        "cwd": dir.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "Stop",
        "stop_hook_active": false
    })
    .to_string()
}

/// FR-025 and the contracts/files.md table for a malformed line (`notlinks-malformed`, line 3).
#[test]
fn malformed_line_per_reader() {
    let dir = corpus("notlinks-malformed");
    let d = dir.path();
    let before = read(d, "plumb.notlinks");
    let malformed = json!({
        "code": "notlinks.malformed",
        "line": 3,
        "message": "plumb.notlinks line 3 is malformed (`reason` must be non-empty text); fix it by hand"
    });

    // (a) mention-state readers: input error `notlinks`, exit 5, complete false, result printed.
    for args in [
        &["--format", "json", "mentions"][..],
        &["--format", "json", "mentions", "--all"],
        &["--format", "json", "mentions", "--touched"],
        &["--format", "json", "mentions", "policies-retention"],
    ] {
        let out = plumb(args, d);
        assert_eq!(out.code, 5, "{args:?}: {}", out.stdout);
        let v = json_of(&out);
        assert_eq!(v["complete"], false, "{args:?}");
        assert_eq!(v["errors"][0]["kind"], "notlinks", "{args:?}");
        assert_eq!(v["errors"][0]["path"], "plumb.notlinks");
        assert_eq!(v["errors"][0]["line"], 3);
        assert_eq!(v["result"]["notlinks_problems"], json!([malformed]));
        // The well-formed line still dismisses.
        assert_eq!(v["result"]["counts"]["dismissed"], 1, "{args:?}");
    }
    let out = plumb(&["--format", "json", "status"], d);
    assert_eq!(out.code, 5);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "notlinks");
    assert_eq!(v["result"]["next_step"]["kind"], "fix-error");
    assert_eq!(v["result"]["notlinks_problems"], json!([malformed]));
    for args in [
        &[
            "--format",
            "json",
            "notlink",
            "policies-access#scope",
            "def-glossary",
            "--text",
            "Glossary",
            "--reason",
            "r",
        ][..],
        &["--format", "json", "notlink", "--prune"],
        &["--format", "json", "notlink", "--normalize"],
    ] {
        let out = plumb(args, d);
        assert_eq!(out.code, 5, "{args:?}: {}", out.stdout);
        assert_eq!(
            json_of(&out)["result"]["refused"]["code"],
            "notlink.malformed"
        );
        assert_eq!(read(d, "plumb.notlinks"), before);
    }

    // (b) advisory lists: complete false, the problem listed, exit unchanged.
    for args in [
        &["--format", "json", "impact", "def-glossary"][..],
        &["--format", "json", "requirements", "policies-retention"],
    ] {
        let out = plumb(args, d);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stdout);
        let v = json_of(&out);
        assert_eq!(v["complete"], false, "{args:?}");
        assert_eq!(v["errors"], json!([]));
        assert_eq!(v["result"]["notlinks_problems"], json!([malformed]));
    }
    // The dismissed `Glossary` of policies-retention#scope is not in impact's list.
    let v = json_of(&plumb(&["--format", "json", "impact", "def-glossary"], d));
    let sources: Vec<&str> = v["result"]["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["source"].as_str().unwrap())
        .collect();
    assert_eq!(
        sources,
        ["policies-access#scope", "policies-retention#terms"]
    );
    let out = run_stdin(
        &["hook", "claude", "post-edit"],
        d,
        &post_edit_stdin(d, "policies/retention.md"),
    );
    assert_eq!(out.code, 0);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    let ctx = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    let notices: Vec<&str> = ctx
        .lines()
        .filter(|l| l.contains("plumb.notlinks is malformed"))
        .collect();
    assert_eq!(
        notices,
        [
            "plumb: plumb.notlinks is malformed (line 3), so mentions recorded as not a link may be listed below; fix it by hand (plumb mentions shows the problems)."
        ]
    );
    // The dismissed `Glossary` (line 11) is not listed; the other mentions are.
    assert!(!ctx.contains("retention.md:11 "), "{ctx}");
    assert!(
        ctx.contains("- policies/retention.md:12 policies-retention#scope names def-ledger\n"),
        "{ctx}"
    );

    // Commands that never read the file: identical to the corpus without it.
    let without = corpus("notlinks-malformed");
    std::fs::remove_file(without.path().join("plumb.notlinks")).unwrap();
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "stale"],
        &["--format", "json", "check"],
        &["--format", "json", "graph"],
        &["--format", "json", "lock", "--check"],
    ] {
        let (a, b) = (plumb(args, d), plumb(args, without.path()));
        assert_eq!((a.code, &a.stdout), (b.code, &b.stdout), "{args:?}");
    }
    let (a, b) = (
        run_stdin(&["hook", "claude", "stop"], d, &stop_stdin(d)),
        run_stdin(
            &["hook", "claude", "stop"],
            without.path(),
            &stop_stdin(without.path()),
        ),
    );
    assert_eq!(a.code, b.code);
    assert_eq!(
        a.stdout.replace(&d.to_string_lossy().into_owned(), "<D>"),
        b.stdout
            .replace(&without.path().to_string_lossy().into_owned(), "<D>")
    );
    let (a, b) = (
        plumb(&["--format", "json", "lock"], d),
        plumb(&["--format", "json", "lock"], without.path()),
    );
    assert_eq!((a.code, &a.stdout), (b.code, &b.stdout));
    assert_eq!(read(d, "plumb.lock"), read(without.path(), "plumb.lock"));

    // (c) rename-id: rewrites the good line, keeps the malformed one byte for byte, lists it.
    let out = plumb(
        &["--format", "json", "rename-id", "def-glossary", "def-words"],
        d,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["result"]["notlinks_problems"], json!([malformed]));
    assert_eq!(
        read(d, "plumb.notlinks"),
        lines(&[
            H,
            "{\"from\":\"policies-retention#scope\",\"to\":\"def-words\",\"text\":\"Glossary\",\"reason\":\"the word, not the document\"}",
            "{\"from\":\"policies-retention#scope\",\"to\":\"def-ledger\",\"text\":\"Ledger\",\"reason\":\"\"}",
        ])
    );
}

/// A file that cannot be read: an input error for the mention-state readers, a problem for the
/// advisory ones.
#[test]
fn unreadable_file() {
    let dir = corpus("notlinks-basic");
    let d = dir.path();
    std::fs::remove_file(d.join("plumb.notlinks")).unwrap();
    std::fs::create_dir(d.join("plumb.notlinks")).unwrap();
    let out = plumb(&["--format", "json", "mentions"], d);
    assert_eq!(out.code, 5);
    assert_eq!(json_of(&out)["errors"][0]["kind"], "notlinks");
    let out = plumb(&["--format", "json", "impact", "def-glossary"], d);
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(
        v["result"]["notlinks_problems"][0]["code"],
        "notlinks.malformed"
    );
    // rename-id (FR-025 (c)): never refuses because of the file, lists it (no line) and is
    // incomplete, since its records could not be rewritten.
    let out = plumb(
        &[
            "--format",
            "json",
            "rename-id",
            "policies-backup",
            "policies-copy",
        ],
        d,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    let p = &v["result"]["notlinks_problems"];
    assert_eq!(p.as_array().unwrap().len(), 1, "{p}");
    assert_eq!(p[0]["code"], "notlinks.malformed");
    assert!(p[0].get("line").is_none(), "{p}");
    assert!(d.join("policies/backup.md").is_file());
    assert!(
        std::fs::read_to_string(d.join("policies/backup.md"))
            .unwrap()
            .contains("id: policies-copy")
    );
}

/// US3 scenario 5 (FR-025 (c)): `rename-id` rewrites `from` and `to` of the records in the same
/// single step as references and the lock.
#[test]
fn rename_id_rewrites_records() {
    let dir = corpus("notlinks-basic");
    let d = dir.path();
    assert_eq!(plumb(&["lock"], d).code, 0);
    let out = plumb(
        &[
            "--format",
            "json",
            "rename-id",
            "policies-access",
            "policies-entry",
        ],
        d,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let v = json_of(&out);
    let edits: Vec<&str> = v["result"]["edits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        edits,
        ["plumb.lock", "plumb.notlinks", "policies/access.md"]
    );
    assert!(v["result"].get("notlinks_problems").is_none());
    assert_eq!(
        read(d, "plumb.notlinks"),
        lines(&[
            H,
            &ACCESS_PATH.replace("policies-access", "policies-entry"),
            &ACCESS_LEDGER.replace("policies-access", "policies-entry"),
            RETENTION_GLOSSARY,
        ])
    );
    // The renamed records still apply.
    let v = json_of(&plumb(&["--format", "json", "mentions"], d));
    assert_eq!(v["result"]["counts"]["dismissed"], 2);
    // A rename that touches no record leaves the file alone.
    let out = plumb(
        &[
            "--format",
            "json",
            "rename-id",
            "policies-backup",
            "policies-copy",
        ],
        d,
    );
    assert_eq!(out.code, 0);
    assert!(!out.stdout.contains("plumb.notlinks"));
}

/// 010 T018 (spec FR-024, FR-060, D2; research R9): `notlink <a> <b> --related --reason <why>`
/// writes a `related` record (`kind`, no `text`), sorted with the others; both addresses must
/// resolve (`notlink.unknown`, exit 1); `--text` with `--related` is a usage error (exit 2).
#[test]
fn related_record_is_added_sorted_and_refused_when_unknown() {
    const RELATED: &str = "{\"from\":\"policies-access\",\"to\":\"def-glossary\",\"kind\":\"related\",\"reason\":\"same topic, no dependency\"}";
    let dir = corpus("notlinks-basic");
    let out = plumb(
        &[
            "--format",
            "json",
            "notlink",
            "policies-access",
            "def-glossary",
            "--related",
            "--reason",
            "same topic, no dependency",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "added": [{
                "from": "policies-access",
                "to": "def-glossary",
                "kind": "related",
                "reason": "same topic, no dependency"
            }],
            "pruned": [],
            "normalized": false,
            "refused": null,
            "notlinks_problems": []
        })
    );
    // `policies-access` sorts before `policies-access#scope`: the record comes first.
    assert_eq!(
        read(dir.path(), "plumb.notlinks"),
        lines(&[H, RELATED, ACCESS_PATH, ACCESS_LEDGER, RETENTION_GLOSSARY])
    );

    // Text output; a section address on one side is accepted.
    let dir = corpus("notlinks-basic");
    let out = plumb(
        &[
            "notlink",
            "policies-access#scope",
            "def-ledger",
            "--related",
            "--reason",
            "both about books",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "not related: policies-access#scope and def-ledger — both about books\nplumb notlink: 1 added, 0 pruned\n"
    );

    // An address that does not resolve: notlink.unknown, exit 1, nothing written.
    let dir = corpus("notlinks-basic");
    let before = read(dir.path(), "plumb.notlinks");
    for (a, b) in [
        ("policies-access", "def-nothing"),
        ("policies-access#nowhere", "def-ledger"),
    ] {
        let out = plumb(
            &[
                "--format",
                "json",
                "notlink",
                a,
                b,
                "--related",
                "--reason",
                "x",
            ],
            dir.path(),
        );
        assert_eq!(out.code, 1, "{a} {b}: {}", out.stdout);
        assert_eq!(
            json_of(&out)["result"]["refused"]["code"],
            "notlink.unknown",
            "{a} {b}"
        );
        assert_eq!(read(dir.path(), "plumb.notlinks"), before);
    }
    // `--text` with `--related`, or `--related` without both addresses: usage, exit 2.
    for args in [
        &[
            "notlink",
            "policies-access",
            "def-ledger",
            "--related",
            "--text",
            "Ledger",
            "--reason",
            "x",
        ][..],
        &["notlink", "policies-access", "--related", "--reason", "x"][..],
        &["notlink", "--prune", "--related"][..],
    ] {
        let out = plumb(args, dir.path());
        assert_eq!(out.code, 2, "{args:?}: {}{}", out.stdout, out.stderr);
        assert_eq!(read(dir.path(), "plumb.notlinks"), before);
    }
}

/// 010 T018 (FR-060, research R9): mention readers ignore a `related` record (never an unused
/// mention record; `mentions` counts unchanged), `--prune` keeps it while both addresses
/// resolve and removes it once one does not.
#[test]
fn related_record_is_ignored_by_mention_readers_and_pruned_only_when_unresolved() {
    const RELATED: &str = "{\"from\":\"policies-retention#terms\",\"to\":\"policies-backup\",\"kind\":\"related\",\"reason\":\"same topic\"}";
    let dir = corpus("notlinks-basic");
    let before = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    // `policies-retention#terms` sorts last: the canonical place is the end (no other record
    // moves, so the unused records keep their lines).
    let mut text = read(dir.path(), "plumb.notlinks");
    text.push_str(RELATED);
    text.push('\n');
    std::fs::write(dir.path().join("plumb.notlinks"), &text).unwrap();
    let after = json_of(&plumb(
        &["--format", "json", "mentions", "--all"],
        dir.path(),
    ));
    assert_eq!(after, before, "a related record changes no mention output");
    let out = plumb(&["notlink", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(read(dir.path(), "plumb.notlinks").contains(RELATED));

    // The backup policy loses its ID: the record names nothing and is pruned.
    replace(
        dir.path(),
        "policies/backup.md",
        "id: policies-backup",
        "id: policies-backup-old",
    );
    let out = plumb(&["--format", "json", "notlink", "--prune"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["pruned"],
        json!([{"from": "policies-retention#terms", "to": "policies-backup", "kind": "related", "reason": "same topic"}])
    );
    assert!(!read(dir.path(), "plumb.notlinks").contains("\"related\""));
}

/// 010 review 1 (FR-024): `notlink --related` refuses a pair already recorded, in either order
/// and whatever the reason (`notlink.already-dismissed`, as the mention form), and a pair
/// `plumb related` can never list: an item with itself, or a document or section with a section
/// inside it (`notlink.never-listed`). Nothing is written. Two sections of one document are a
/// pair (a section subject lists its document's other sections).
#[test]
fn related_record_refuses_recorded_self_and_contained_pairs() {
    let dir = corpus("notlinks-basic");
    let add = |a: &str, b: &str, reason: &str| {
        plumb(
            &[
                "--format",
                "json",
                "notlink",
                a,
                b,
                "--related",
                "--reason",
                reason,
            ],
            dir.path(),
        )
    };
    let out = add("policies-access", "def-glossary", "same topic");
    assert_eq!(out.code, 0, "{}", out.stdout);
    let after_first = read(dir.path(), "plumb.notlinks");
    for (a, b, reason) in [
        ("policies-access", "def-glossary", "same topic"),
        ("policies-access", "def-glossary", "another reason"),
        ("def-glossary", "policies-access", "same topic"),
        ("def-glossary", "policies-access", "another reason"),
    ] {
        let out = add(a, b, reason);
        assert_eq!(out.code, 1, "{a} {b}: {}", out.stdout);
        let v = json_of(&out);
        assert_eq!(
            v["result"]["refused"]["code"], "notlink.already-dismissed",
            "{a} {b}"
        );
        let msg = v["result"]["refused"]["message"].as_str().unwrap();
        assert!(msg.contains("already recorded as not related"), "{msg}");
        assert_eq!(read(dir.path(), "plumb.notlinks"), after_first);
    }
    for (a, b) in [
        ("policies-access", "policies-access"),
        ("policies-access#scope", "policies-access#scope"),
        ("policies-access", "policies-access#scope"),
        ("policies-access#scope", "policies-access"),
    ] {
        let out = add(a, b, "x");
        assert_eq!(out.code, 1, "{a} {b}: {}", out.stdout);
        assert_eq!(
            json_of(&out)["result"]["refused"]["code"],
            "notlink.never-listed",
            "{a} {b}"
        );
        assert_eq!(read(dir.path(), "plumb.notlinks"), after_first);
    }
    let out = add("policies-retention#scope", "policies-retention#terms", "x");
    assert_eq!(out.code, 0, "{}", out.stdout);
}
