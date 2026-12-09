//! 012 T025 (US3; spec FR-020–FR-025, rows K1, K12, K13, K21, K22; contracts/cli.md
//! "`plumb mentions`", contracts/json.md): local key labels through the CLI, the MCP tool, the
//! post-edit hook, `status`, `validate` and `guide` on temporary copies of
//! `tests/fixtures/ab012-keys` (the variants written as its README lists them). The text lines
//! are written by hand from contracts/cli.md and the fixture's counts; the JSON oracle is the
//! hand-written `expected/mentions.json` (the insta goldens pin the whole outputs).

mod common;
mod mcp_session;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use mcp_session::{Step, serve};
use plumb::Env;
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

const BIND: &str =
    "To cite a register's key in such a document, bind the document in the numbering's `binds`.";
/// The `registers` line of numbering `dec`.
const DEC: &str = "registers = [\"reg-dec\"]\n";

/// The `Local key` lines of the base, in `local_keys` order (path, line, key).
const BASE_LINES: [&str; 6] = [
    "Local key `B2` in notes/log.md:8 (note-log's own label): 2 occurrences not read as citations of dec.",
    "Local key `B3` in notes/options.md:10 (note-options's own label): 1 occurrence not read as a citation of dec.",
    "Local key `B1` in notes/options.md:12 (note-options's own label): 1 occurrence not read as a citation of dec.",
    "Local key `B1` in notes/plan.md:8 (note-plan's own label): 2 occurrences not read as citations of dec.",
    "Local key `B1` in notes/trace.md:10 (note-trace's own label): 1 occurrence not read as a citation of dec.",
    "Local key `B2` in notes/trace.md:11 (note-trace's own label): 1 occurrence not read as a citation of dec.",
];

/// A temporary directory with the fixture at `kb/`, `edits` applied as (path, from, to), each
/// `from` occurring exactly once (a path that does not exist is created with `to`).
fn project(edits: &[(&str, &str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let kb = tmp.path().join("kb");
    mcp_session::copy_dir(&fixture_dir("ab012-keys"), &kb);
    for (path, from, to) in edits {
        let p = kb.join(path);
        if !p.exists() {
            std::fs::write(&p, to).unwrap();
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{path}: {from:?}");
        std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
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

/// The local-key lines and the bind line of a text output (contracts/cli.md).
fn local_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| l.starts_with("Local key ") || *l == BIND)
        .collect()
}

fn with_bind(lines: &[&'static str]) -> Vec<&'static str> {
    let mut v = lines.to_vec();
    v.push(BIND);
    v
}

/// K1, K22: `result` equals the hand-written `expected/mentions.json`; the text has one line per
/// `local_keys` element, then the bind line (also with `--all`), after the counts line.
#[test]
fn k01_k22_mentions_text_and_json() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, true, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let want: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir("ab012-keys").join("expected/mentions.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(json_of(&o)["result"], want);
    insta::assert_snapshot!("ab012_keys_mentions_json", o.stdout);
    for args in [&["mentions"][..], &["mentions", "--all"]] {
        let o = plumb(&kb, false, args);
        assert_eq!(o.code, 0, "{}", o.stderr);
        assert_eq!(
            local_lines(&o.stdout),
            with_bind(&BASE_LINES),
            "{}",
            o.stdout
        );
        let lines: Vec<&str> = o.stdout.lines().collect();
        assert_eq!(lines[lines.len() - 7..], with_bind(&BASE_LINES)[..]);
        assert!(
            lines[lines.len() - 8].starts_with("3 unlinked mentions (0 linked, 0 marked)."),
            "{}",
            o.stdout
        );
        if args.len() == 1 {
            insta::assert_snapshot!("ab012_keys_mentions_text", o.stdout);
        }
    }
    // Narrowed to a document without labels: no line; to `notes/plan.md`: its line.
    let o = plumb(&kb, false, &["mentions", "notes/other.md"]);
    assert_eq!(local_lines(&o.stdout), Vec::<&str>::new(), "{}", o.stdout);
    let o = plumb(&kb, false, &["mentions", "notes/plan.md"]);
    assert_eq!(
        local_lines(&o.stdout),
        with_bind(&[BASE_LINES[3]]),
        "{}",
        o.stdout
    );
}

/// K22 with `binds = ["doc:note-trace"]`: the trace matrix's keys are key mentions and its lines
/// are gone.
#[test]
fn k22_binds_removes_the_trace_lines() {
    let bind = format!("{DEC}binds = [\"doc:note-trace\"]\n");
    let (_t, kb) = project(&[("plumb.toml", DEC, &bind)]);
    let o = plumb(&kb, false, &["mentions"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(
        local_lines(&o.stdout),
        with_bind(&BASE_LINES[..4]),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout
            .contains("notes/trace.md:10:3  note-trace names reg-dec (key)"),
        "{}",
        o.stdout
    );
}

/// The MCP `mentions` tool gives the CLI's result, `local_keys` included, and its text the same
/// local-key lines.
#[test]
fn mcp_mentions_equals_the_cli() {
    let (_t, kb) = project(&[]);
    let cli = json_of(&plumb(&kb, true, &["mentions"]));
    let r = mcp_call(&kb, "mentions", json!({}));
    assert_eq!(r["structuredContent"]["result"], cli["result"]);
    assert!(r["structuredContent"]["result"].get("local_keys").is_some());
    let text = r["content"][0]["text"].as_str().unwrap();
    assert_eq!(local_lines(text), with_bind(&BASE_LINES));
}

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

/// The post-edit hook's context after editing `rel` in `dir`.
fn post_edit(dir: &Path, rel: &str) -> String {
    let stdin = json!({
        "session_id": "00000000-0000-0000-0000-000000000000",
        "transcript_path": "transcript.jsonl",
        "cwd": dir.to_string_lossy(),
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "tool_input": {"file_path": dir.join(rel).to_string_lossy(), "old_string": "a", "new_string": "b", "replace_all": false},
        "tool_response": {"filePath": dir.join(rel).to_string_lossy(), "success": true}
    })
    .to_string();
    let out = run_stdin(&["hook", "claude", "post-edit"], dir, &stdin);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let v: Value = serde_json::from_str(&out.stdout).unwrap();
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// K21: `status` counts no local-label occurrence (3 unlinked: `note-opts`'s and `note-other`'s
/// `B1`, `note-plan`'s `B2`); the post-edit hook for `notes/plan.md` lists only the `B2`
/// mention; `matched_ranges` holds no range for `note-plan`'s `B1` (and one for its `B2`).
#[test]
fn k21_status_hook_and_matched_ranges() {
    let (_t, kb) = project(&[]);
    let o = plumb(&kb, true, &["status"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = json_of(&o);
    assert_eq!(v["result"]["mentions"]["touched"], 3, "{}", v["result"]);
    assert_eq!(v["result"]["mentions"]["corpus"], 3, "{}", v["result"]);
    let ctx = post_edit(&kb, "notes/plan.md");
    let listed: Vec<&str> = ctx
        .lines()
        .filter(|l| l.starts_with("- notes/plan.md:"))
        .collect();
    assert_eq!(
        listed,
        ["- notes/plan.md:13 note-plan names reg-dec"],
        "{ctx}"
    );
    assert!(!ctx.contains("--text B1"), "{ctx}");

    // `mentions::matched_ranges` on the same corpus, loaded by plumb-core.
    let schema =
        plumb_core::schema::parse_schema(&std::fs::read_to_string(kb.join("plumb.toml")).unwrap())
            .unwrap();
    let mut c = plumb_core::Corpus::new(schema);
    for p in [
        "notes/plan.md",
        "notes/log.md",
        "notes/options.md",
        "notes/other.md",
        "notes/trace.md",
        "notes/opts.md",
        "regs/decisions.md",
    ] {
        let text = std::fs::read_to_string(kb.join(p)).unwrap();
        c.insert_file(plumb_core::model::RelPath::new(p).unwrap(), &text);
    }
    let parsed = c.parse();
    let plan = parsed
        .documents
        .iter()
        .find(|d| d.path.as_str() == "notes/plan.md")
        .unwrap();
    let covered: Vec<&str> = plumb_core::mentions::matched_ranges(&c, &parsed)
        .into_iter()
        .filter(|r| r.path.as_str() == "notes/plan.md")
        .map(|r| &plan.text_blocks[r.block].text[r.range.start as usize..r.range.end as usize])
        .collect();
    assert_eq!(covered, ["B2"]);
}

/// K12, K13: `validate` exit codes. K12: "- B9. Extra" with `undefined = "finding"`: exit 0.
/// K13 (without the other documents' `B1` citations): `B1` defined by two registers,
/// `ambiguous = "finding"`, only `note-plan`'s local label left: exit 0; with `note-other`'s
/// citation back: exit 1 (`citation.ambiguous` at notes/other.md only).
#[test]
fn k12_k13_validate_exit_codes() {
    let undefined = format!("{DEC}undefined = \"finding\"\n");
    let (_t, kb) = project(&[
        (
            "notes/plan.md",
            "- Write the import script\n",
            "- Write the import script\n- B9. Extra\n",
        ),
        ("plumb.toml", DEC, &undefined),
    ]);
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);

    const MORE: &str = "---\nid: reg-more\ntype: regulation\ntitle: More decisions\n---\n# More decisions\n\n| Key | Decision |\n|-----|----------|\n| B1 | Use two databases. |\n";
    let registers = "registers = [\"reg-dec\", \"reg-more\"]\nambiguous = \"finding\"\n";
    let (_t, kb) = project(&[
        ("regs/more.md", "", MORE),
        ("plumb.toml", DEC, registers),
        (
            "notes/other.md",
            "Decision B1 applies",
            "Decision text applies",
        ),
        ("notes/opts.md", "- B1. Gather", "- Gather"),
    ]);
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let (_t, kb) = project(&[
        ("regs/more.md", "", MORE),
        ("plumb.toml", DEC, registers),
        ("notes/opts.md", "- B1. Gather", "- Gather"),
    ]);
    let o = plumb(&kb, true, &["validate"]);
    assert_eq!(o.code, 1, "{}{}", o.stdout, o.stderr);
    let v = json_of(&o);
    let at: Vec<&str> = v["result"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(at, ["notes/other.md"], "{}", v["result"]);
}

/// FR-025: the guide states the local-label rule in each numbering's section.
#[test]
fn guide_states_the_local_label_rule_per_numbering() {
    const RULE: &str = "- Own labels: in a document that is a register of no numbering and in this numbering's scope, a key that starts a top-level table row (not a header row), a top-level list item or a heading of level 2 to 6 is that document's own label, and no occurrence of it in that document is a citation (`plumb mentions` lists it in `local_keys`); to cite this numbering's keys there, bind the document in `binds`.";
    let (_t, kb) = project(&[]);
    let out = kb.join("guide.md");
    let o = plumb(&kb, false, &["guide", "--out", out.to_str().unwrap()]);
    assert_eq!(o.code, 0, "{}{}", o.stdout, o.stderr);
    let text = std::fs::read_to_string(&out).unwrap();
    for n in ["dec", "opt"] {
        let section: Vec<&str> = text
            .lines()
            .skip_while(|l| *l != format!("### `{n}`"))
            .skip(1)
            .take_while(|l| !l.starts_with('#'))
            .collect();
        assert!(section.contains(&RULE), "{n}: {section:?}");
    }
}
