//! 010 T002 (spec FR-060, SC-007): every pre-010 output stays 0.1.7's, except the FR-060 list.
//!
//! For every fixture corpus (each `tests/fixtures/**` directory with a `plumb.toml`, `semantic-*`
//! excluded, listed in `guard_010.golden`), the JSON output and exit code of `validate`,
//! `check`, `graph`, `lock` (in a temporary copy, with the written `plumb.lock` and
//! `plumb.snapshot`), `stale`, `status`, `coverage` (every type to every type), `mentions --all`
//! and `guide` (in a temporary copy, with the written skill file) are recorded as FNV-1a hashes,
//! the release version replaced by `<version>` and the copy's directory by `<root>`.
//!
//! The hooks are recorded the same way, for one edited document per fixture (the first file node
//! of `graph`, else the first markdown file; a line appended in a temporary copy): the post-edit
//! output of every host (Claude Code, Codex and Gemini CLI by their own post-edit hooks; GitHub
//! Copilot and Cursor run the Claude Code post-edit hook with their own payload forms, as
//! docs/hosts.md says) and the stop output of every host (each in a fresh edited copy, with the
//! lock the stop hook writes). The inputs are the recorded payloads of `tests/fixtures/hooks/
//! stdin/` and `tests/hosts/*/payloads/` with the edited file filled in. Before hashing, every
//! line starting with ``Semantic candidates: `plumb related `` is removed from the output (inside
//! each JSON string when the output is JSON): the FR-027 pointer line is the only allowed change
//! (research R11). Before US2 there is no such line and the removal changes nothing.
//!
//! The golden is written from 0.1.7 code at the start of 010 (Phase 1) with
//! `PLUMB_GUARD_010_BLESS=1` and must stay green through every later phase without re-blessing.

mod common;

use std::path::{Path, PathBuf};

use common::hosts::{HookRun, HostProject, run_hook_stdin};
use common::{fixture_dir, redact_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// The skill file `plumb guide` writes by default (relative to the corpus root).
const GUIDE_FILE: &str = ".claude/skills/plumb/SKILL.md";

/// The FR-027 pointer line (spec 010, research R11): the only allowed difference.
const POINTER: &str = "Semantic candidates: `plumb related ";

/// The line appended to the edited document.
const EDIT: &str = "\nA sentence added by guard_010.\n";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_010.golden")
}

fn hosts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hosts")
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// `text` with the release version replaced by `<version>`.
fn unversioned(text: &str) -> String {
    text.replace(env!("CARGO_PKG_VERSION"), "<version>")
}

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

/// Every fixture corpus below `dir` (`semantic-*` excluded), relative to the fixtures directory.
fn corpora(dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for p in entries {
        let rel = p
            .strip_prefix(fixtures())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if rel.starts_with("semantic-") {
            continue;
        }
        // 011: `followups-*` fixtures are pinned by their own tests (and guard_011), 012: `ab012-*`
        // by theirs (and guard_012); never in
        // this golden, also on a re-bless.
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        if p.join("plumb.toml").is_file() {
            out.push(rel);
        }
        corpora(&p, out);
    }
}

/// Remove every FR-027 pointer line from `s`.
fn strip_lines(s: &str) -> String {
    if !s.contains(POINTER) {
        return s.to_string();
    }
    s.split('\n')
        .filter(|l| !l.starts_with(POINTER))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Remove every FR-027 pointer line from every string of `v`.
fn strip_value(v: &mut Value) {
    match v {
        Value::String(s) => *s = strip_lines(s),
        Value::Array(a) => a.iter_mut().for_each(strip_value),
        Value::Object(m) => m.values_mut().for_each(strip_value),
        _ => {}
    }
}

/// A hook's stdout without the FR-027 pointer lines: inside every JSON string when the output
/// is JSON (re-serialized compactly, member order kept), else line by line.
fn without_pointer(stdout: &str) -> String {
    match serde_json::from_str::<Value>(stdout) {
        Ok(mut v) => {
            strip_value(&mut v);
            serde_json::to_string(&v).unwrap()
        }
        Err(_) => strip_lines(stdout),
    }
}

/// One recorded output: command, exit code, hash.
struct Run {
    cmd: String,
    code: i32,
    hash: u64,
}

/// Run `args` in a fresh copy of `root`; hash stdout, stderr (the copy's path replaced) and
/// the files `written` (absent: empty) that the command leaves in the copy.
fn in_copy(root: &Path, cmd: &str, args: &[&str], written: &[&str]) -> Run {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(root, &copy);
    let o = run_cli(args, &copy, &WalkdirLister, Some(1));
    let mut bytes = unversioned(&redact_dir(
        &format!("{}\u{0}{}\u{0}", o.stdout, o.stderr),
        &[&copy],
        "<root>",
    ))
    .into_bytes();
    for (i, name) in written.iter().enumerate() {
        if i > 0 {
            bytes.push(0);
        }
        let file = std::fs::read(copy.join(name)).unwrap_or_default();
        bytes.extend(unversioned(&String::from_utf8_lossy(&file)).into_bytes());
    }
    Run {
        cmd: cmd.to_string(),
        code: o.code,
        hash: fnv(&bytes),
    }
}

/// The edited document of the corpus `root`: the path of the first file node of `graph`, else
/// the first markdown file (sorted), else `README.md`.
fn edited_document(root: &Path) -> String {
    let o = run_cli(
        &["--format", "json", "graph"],
        root,
        &WalkdirLister,
        Some(1),
    );
    if let Ok(v) = serde_json::from_str::<Value>(&o.stdout)
        && let Some(p) = v["result"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|n| n["kind"] == "file")
            .and_then(|n| n["path"].as_str())
    {
        return p.to_string();
    }
    let mut files = Vec::new();
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, root, out);
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    walk(root, root, &mut files);
    files.sort();
    files
        .into_iter()
        .next()
        .unwrap_or_else(|| "README.md".to_string())
}

/// A fresh copy of `root` (canonical directory, the corpus at its top) with `rel` edited.
fn edited_copy(root: &Path, rel: &str) -> HostProject {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let kb = base.join("kb");
    copy_dir(root, &kb);
    let file = kb.join(rel);
    let mut text = std::fs::read(&file).unwrap_or_default();
    text.extend_from_slice(EDIT.as_bytes());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, text).unwrap();
    HostProject {
        tmp,
        root: kb.clone(),
        kb,
    }
}

/// A recorded payload with the edited file `rel` of `p` filled in (JSON-escaped).
fn payload(file: &Path, p: &HostProject, rel: &str) -> String {
    let js = |s: &str| {
        let q = serde_json::to_string(s).unwrap();
        q[1..q.len() - 1].to_string()
    };
    let abs = js(&p.kb.join(rel).to_string_lossy());
    let root = js(&p.root.to_string_lossy());
    std::fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .replace("{ROOT}/kb/rules/payment-terms.md", &abs)
        .replace("kb/rules/payment-terms.md", &js(rel))
        .replace("{FILE_PATH}", &abs)
        .replace("{ROOT}", &root)
        .replace("{CWD}", &root)
        .replace("{TRANSCRIPT}", "transcript.jsonl")
        .trim_end()
        .to_string()
}

/// (name, `plumb hook` subcommand, event, payload file) of every recorded hook run.
fn hook_runs() -> Vec<(&'static str, &'static str, &'static str, PathBuf)> {
    let claude = fixture_dir("hooks/stdin");
    let h = hosts_dir();
    vec![
        (
            "hook claude post-edit",
            "claude",
            "post-edit",
            claude.join("post-edit.json"),
        ),
        (
            "hook codex post-edit",
            "codex",
            "post-edit",
            h.join("codex/payloads/post_tool_apply_patch_update.json"),
        ),
        (
            "hook gemini post-edit",
            "gemini",
            "post-edit",
            h.join("gemini/payloads/after_tool_replace.json"),
        ),
        (
            "hook copilot post-edit (claude)",
            "claude",
            "post-edit",
            h.join("copilot/payloads/claude_post_tool_use_with_timestamp.json"),
        ),
        (
            "hook cursor post-edit (claude)",
            "claude",
            "post-edit",
            h.join("cursor/payloads/claude_post_edit_from_cursor.json"),
        ),
        (
            "hook claude stop",
            "claude",
            "stop",
            claude.join("stop.json"),
        ),
        (
            "hook codex stop",
            "codex",
            "stop",
            h.join("codex/payloads/stop.json"),
        ),
        (
            "hook gemini stop",
            "gemini",
            "stop",
            h.join("gemini/payloads/after_agent.json"),
        ),
        (
            "hook copilot stop",
            "copilot",
            "stop",
            h.join("copilot/payloads/agent_stop.json"),
        ),
        (
            "hook cursor stop",
            "cursor",
            "stop",
            h.join("cursor/payloads/stop_completed.json"),
        ),
    ]
}

/// The hash of a hook run: stdout without the pointer lines, stderr, and the files the run
/// wrote, the copy's directory and the version replaced.
fn hook_hash(run: &HookRun, p: &HostProject) -> u64 {
    let mut text = format!("{}\u{0}{}", without_pointer(&run.stdout), run.stderr);
    for (path, bytes) in &run.written {
        text.push('\u{0}');
        text.push_str(path);
        text.push('\u{0}');
        match bytes {
            Some(b) => text.push_str(&String::from_utf8_lossy(b)),
            None => text.push_str("<removed>"),
        }
    }
    fnv(unversioned(&redact_dir(&text, &[&p.root], "<root>")).as_bytes())
}

/// The hook outputs for the corpus `root`.
fn hook_outputs(root: &Path) -> Vec<Run> {
    let rel = edited_document(root);
    let mut out = Vec::new();
    // Post-edit hooks are read-only: one edited copy for all of them.
    let shared = edited_copy(root, &rel);
    for (name, host, event, file) in hook_runs() {
        let fresh;
        let p = if event == "stop" {
            fresh = edited_copy(root, &rel);
            &fresh
        } else {
            &shared
        };
        let hook = common::hosts::Hook {
            global: &[],
            host,
            event,
            cwd: None,
            claude_project_dir: None,
        };
        let run = run_hook_stdin(p, &hook, &payload(&file, p, &rel));
        out.push(Run {
            cmd: name.to_string(),
            code: run.code,
            hash: hook_hash(&run, p),
        });
    }
    out
}

/// Every recorded output for the corpus `rel`.
fn outputs(rel: &str) -> Vec<Run> {
    let root = fixtures().join(rel);
    let mut out = Vec::new();
    for args in [
        &["--format", "json", "validate"][..],
        &["--format", "json", "check"],
        &["--format", "json", "graph"],
        &["--format", "json", "stale"],
        &["--format", "json", "status"],
        &["--format", "json", "coverage", "--from", "", "--to", ""],
        &["--format", "json", "mentions", "--all"],
    ] {
        let o = run_cli(args, &root, &WalkdirLister, Some(1));
        let text = unversioned(&format!("{}\u{0}{}", o.stdout, o.stderr));
        out.push(Run {
            cmd: args[2..]
                .iter()
                .map(|a| if a.is_empty() { "''" } else { a })
                .collect::<Vec<_>>()
                .join(" "),
            code: o.code,
            hash: fnv(text.as_bytes()),
        });
    }
    out.push(in_copy(
        &root,
        "lock",
        &["--format", "json", "lock"],
        &["plumb.lock", "plumb.snapshot"],
    ));
    out.push(in_copy(
        &root,
        "guide",
        &["--format", "json", "guide"],
        &[GUIDE_FILE],
    ));
    out.extend(hook_outputs(&root));
    out
}

/// One golden output of a corpus: (command, exit code, hash).
type Golden = (String, i32, u64);

/// The golden: (corpus, command, exit code, hash), in file order.
fn read_golden() -> Vec<(String, String, i32, u64)> {
    let text = std::fs::read_to_string(golden_path()).expect("guard_010.golden is committed");
    text.lines()
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            assert_eq!(f.len(), 4, "guard_010.golden: {line}");
            (
                f[0].to_string(),
                f[1].to_string(),
                f[2].parse().unwrap(),
                u64::from_str_radix(f[3], 16).unwrap(),
            )
        })
        .collect()
}

#[test]
fn pre_010_outputs_are_unchanged() {
    if std::env::var_os("PLUMB_GUARD_010_BLESS").is_some() {
        let mut all = Vec::new();
        corpora(&fixtures(), &mut all);
        let mut text = String::new();
        for rel in &all {
            for r in outputs(rel) {
                text.push_str(&format!("{rel}\t{}\t{}\t{:016x}\n", r.cmd, r.code, r.hash));
            }
        }
        std::fs::write(golden_path(), text).unwrap();
        return;
    }
    let golden = read_golden();
    let mut by_corpus: Vec<(String, Vec<Golden>)> = Vec::new();
    for (rel, cmd, code, hash) in golden {
        match by_corpus.last_mut() {
            Some((r, runs)) if *r == rel => runs.push((cmd, code, hash)),
            _ => by_corpus.push((rel, vec![(cmd, code, hash)])),
        }
    }
    // The golden lists the corpora as they were at the start of 010; a fixture added later is
    // pinned by its own tests.
    assert!(by_corpus.len() >= 100, "{} corpora", by_corpus.len());
    let mut changed = Vec::new();
    for (rel, want) in &by_corpus {
        // 011: `followups-*` and 012: `ab012-*` are never compared here (see `corpora`).
        if rel.starts_with("followups-") || rel.starts_with("ab012-") {
            continue;
        }
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let got = outputs(rel);
        assert_eq!(got.len(), want.len(), "{rel}");
        for ((cmd, code, hash), g) in want.iter().zip(&got) {
            assert_eq!(cmd, &g.cmd, "{rel}");
            if *code != g.code {
                changed.push(format!("{rel}: {cmd} (exit {code} → {})", g.code));
            } else if *hash != g.hash {
                changed.push(format!("{rel}: {cmd} (output changed)"));
            }
        }
    }
    assert!(
        changed.is_empty(),
        "outputs changed:\n{}",
        changed.join("\n")
    );
}

/// The pointer removal itself: the FR-027 line goes, inside JSON strings and in plain text,
/// and nothing else does.
#[test]
fn only_the_pointer_line_is_removed() {
    let line = "Semantic candidates: `plumb related policy-retention` (skill `discover`).";
    let with = serde_json::json!({"hookSpecificOutput": {"additionalContext":
        format!("plumb: impact\nentry\n{line}")}})
    .to_string();
    let without =
        serde_json::json!({"hookSpecificOutput": {"additionalContext": "plumb: impact\nentry"}})
            .to_string();
    assert_eq!(without_pointer(&with), without_pointer(&without));
    assert_eq!(strip_lines(&format!("a\nb\n{line}\n")), "a\nb\n");
    // Another line naming the command is kept.
    let other = "Run `plumb related policy-retention` next.";
    assert_eq!(strip_lines(other), other);
    assert_ne!(
        without_pointer(&with),
        without_pointer(&serde_json::json!({"x": "plumb: impact"}).to_string())
    );
}
