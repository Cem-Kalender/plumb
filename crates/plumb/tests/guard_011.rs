//! 011 T001 (research R7): every output stays the US1 head's, apart from the advisory output 011
//! adds.
//!
//! For every fixture corpus (each `tests/fixtures/**` directory with a `plumb.toml`, `semantic-*`
//! and `followups-*` excluded, listed in `guard_011.golden`), the JSON output and exit code of
//! `validate`, `check`, `graph`, `lock` (in a temporary copy, with the written `plumb.lock` and
//! `plumb.snapshot`), `stale`, `status`, `coverage` (every type to every type), `mentions --all`
//! and `guide` (in a temporary copy, with the written skill file), and the post-edit and stop
//! output of every host (harness as `guard_010`), are recorded as FNV-1a hashes, the release
//! version replaced by `<version>` and the copy's directory by `<root>`.
//!
//! Before hashing, the advisory output 011 adds or changes is removed (research R7): in JSON, the
//! members `hint` and `matches` of every unresolved path, the `suggestion` of every
//! `path.unresolved` finding (strict mode takes the path's `hint`, spec FR-011) and the member
//! `common_terms`; in text (and inside every JSON string), the `; closest: …` tail and the
//! `matches:` line of unresolved paths, a `path.unresolved` finding's suggestion, the `Common
//! term …` lines and the two setting lines (`… under [mentions]:` and `quiet_terms = [...]`).
//!
//! The golden is written on the US1 head at the start of 011 (Phase 1) with
//! `PLUMB_GUARD_011_BLESS=1` and must stay green through every later phase without re-blessing.

mod common;

use std::path::{Path, PathBuf};

use common::hosts::{HookRun, HostProject, run_hook_stdin};
use common::{fixture_dir, redact_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// The skill file `plumb guide` writes by default (relative to the corpus root).
const GUIDE_FILE: &str = ".claude/skills/plumb/SKILL.md";

/// The line appended to the edited document.
const EDIT: &str = "\nA sentence added by guard_011.\n";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_011.golden")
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

/// Every fixture corpus below `dir` (`semantic-*` and `followups-*` excluded), relative to the
/// fixtures directory.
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
        // 012: `ab012-*` fixtures are pinned by their own tests (and guard_012); never in this
        // golden, also on a re-bless.
        if rel.starts_with("semantic-")
            || rel.starts_with("followups-")
            || rel.starts_with("ab012-")
        {
            continue;
        }
        if p.join("plumb.toml").is_file() {
            out.push(rel);
        }
        corpora(&p, out);
    }
}

/// The text that introduces a common term (spec FR-021, contracts/cli.md).
const COMMON_TERM: &str = "Common term `";

/// The line naming the `[mentions]` table before the setting line (contracts/cli.md).
const SETTING_HEAD: &str = "To stop reporting their mentions, set in plumb.toml under [mentions]:";

/// The setting line itself.
const SETTING: &str = "quiet_terms = [";

/// The `matches:` line of an unresolved path (contracts/cli.md), in `mentions` and hook output.
const MATCHES: &str = "  matches: ";

/// One text line without the advisory output 011 adds (research R7): the `; closest: …` tail of
/// an unresolved path (`mentions` and the post-edit hook) and the suggestion of a
/// `path.unresolved` finding. `None`: a line 011 adds, removed whole.
fn strip_line(l: &str) -> Option<String> {
    if l.starts_with(COMMON_TERM)
        || l == SETTING_HEAD
        || l.starts_with(SETTING)
        || l.starts_with(MATCHES)
    {
        return None;
    }
    if (l.starts_with("Unresolved path ") || l.contains(" unresolved path "))
        && let Some(i) = l.find("; closest: ")
    {
        // A dismissed path keeps its `, not a link` ending.
        let tail = if l.ends_with(", not a link") {
            ", not a link"
        } else {
            ""
        };
        return Some(format!("{}{tail}", &l[..i]));
    }
    if l.contains(": path.unresolved: ")
        && let Some(i) = l.find(" (did you mean `")
    {
        let rest = &l[i..];
        let end = rest.find("`?)").map_or(rest.len(), |e| e + 3);
        return Some(format!("{}{}", &l[..i], &rest[end..]));
    }
    Some(l.to_string())
}

/// `s` without the advisory text 011 adds, line by line.
fn strip_lines(s: &str) -> String {
    s.split('\n')
        .filter_map(strip_line)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `v` without the advisory output 011 adds: the members `hint` and `matches` of every
/// unresolved path, the `suggestion` of every `path.unresolved` finding, every `common_terms`
/// member, and the advisory text inside every string.
fn strip_value(v: &mut Value) {
    match v {
        Value::String(s) => *s = strip_lines(s),
        Value::Array(a) => a.iter_mut().for_each(strip_value),
        Value::Object(m) => {
            m.remove("common_terms");
            if let Some(Value::Array(paths)) = m.get_mut("unresolved_paths") {
                for p in paths.iter_mut().filter_map(Value::as_object_mut) {
                    p.remove("hint");
                    p.remove("matches");
                }
            }
            if m.get("rule").and_then(Value::as_str) == Some("path.unresolved") {
                m.remove("suggestion");
            }
            m.values_mut().for_each(strip_value);
        }
        _ => {}
    }
}

/// An output without the advisory output 011 adds: as JSON when it parses (re-serialized
/// compactly, member order kept), else line by line.
fn normalized(out: &str) -> String {
    match serde_json::from_str::<Value>(out) {
        Ok(mut v) => {
            strip_value(&mut v);
            serde_json::to_string(&v).unwrap()
        }
        Err(_) => strip_lines(out),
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
        &format!(
            "{}\u{0}{}\u{0}",
            normalized(&o.stdout),
            normalized(&o.stderr)
        ),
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

/// The hash of a hook run: stdout and stderr normalized, and the files the run wrote, the copy's
/// directory and the version replaced.
fn hook_hash(run: &HookRun, p: &HostProject) -> u64 {
    let mut text = format!(
        "{}\u{0}{}",
        normalized(&run.stdout),
        normalized(&run.stderr)
    );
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
        let text = unversioned(&format!(
            "{}\u{0}{}",
            normalized(&o.stdout),
            normalized(&o.stderr)
        ));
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
    let text = std::fs::read_to_string(golden_path()).expect("guard_011.golden is committed");
    text.lines()
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            assert_eq!(f.len(), 4, "guard_011.golden: {line}");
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
fn outputs_change_only_by_011_advisory_output() {
    if std::env::var_os("PLUMB_GUARD_011_BLESS").is_some() {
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
    // The golden lists the corpora as they were at the start of 011; a fixture added later is
    // pinned by its own tests.
    assert!(by_corpus.len() >= 100, "{} corpora", by_corpus.len());
    let mut changed = Vec::new();
    for (rel, want) in &by_corpus {
        // 012: `ab012-*` is never compared here (see `corpora`).
        if rel.starts_with("ab012-") {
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

/// The removal itself: exactly the advisory output 011 adds goes, in JSON and in text, and
/// nothing else does.
#[test]
fn only_011_advisory_output_is_removed() {
    let with = serde_json::json!({"result": {
        "unresolved_paths": [{"text": "Eis.md", "status": "open", "hint": "a/Eis.md",
            "matches": ["a/Eis.md", "b/Eis.md"]}],
        "common_terms": [{"term": "Ledger"}],
        "findings": [{"rule": "path.unresolved", "value": "Eis.md", "suggestion": "a/Eis.md"},
            {"rule": "term.duplicate", "value": "Ledger", "suggestion": "Ledgers"}]}})
    .to_string();
    let without = serde_json::json!({"result": {
        "unresolved_paths": [{"text": "Eis.md", "status": "open"}],
        "findings": [{"rule": "path.unresolved", "value": "Eis.md"},
            {"rule": "term.duplicate", "value": "Ledger", "suggestion": "Ledgers"}]}})
    .to_string();
    assert_eq!(normalized(&with), normalized(&without));
    // A different value elsewhere still differs.
    assert_ne!(
        normalized(&with),
        normalized(&without.replace("Ledgers", "Ledger2"))
    );
    let text = "Unresolved path notes/index.md:7:3 Eis.md (note-index); closest: a/Eis.md\n  matches: a/Eis.md, b/Eis.md\nUnresolved path notes/index.md:8:3 Glas.md (note-index); closest: Glas2.md, not a link\nCommon term `Ledger` (defined in def-ledger): open mentions in 4 of 9 documents (11 mentions); too common to review one by one.\nTo stop reporting their mentions, set in plumb.toml under [mentions]:\nquiet_terms = [\"Ledger\"]\nnotes/index.md:7: path.unresolved: no file [Eis.md] — fix: x (did you mean `a/Eis.md`?); see a.md:1\nnotes/index.md:9: term.duplicate: twice [Ledger] — fix: y (did you mean `Ledgers`?)\n- notes/index.md:7 unresolved path Eis.md (note-index); closest: a/Eis.md\n  or not a link: plumb notlink note-index path: --text Eis.md --reason '<why>'";
    let want = "Unresolved path notes/index.md:7:3 Eis.md (note-index)\nUnresolved path notes/index.md:8:3 Glas.md (note-index), not a link\nnotes/index.md:7: path.unresolved: no file [Eis.md] — fix: x; see a.md:1\nnotes/index.md:9: term.duplicate: twice [Ledger] — fix: y (did you mean `Ledgers`?)\n- notes/index.md:7 unresolved path Eis.md (note-index)\n  or not a link: plumb notlink note-index path: --text Eis.md --reason '<why>'";
    assert_eq!(strip_lines(text), want);
    // Inside a JSON string (a hook's additional context) the same lines go.
    let hook = serde_json::json!({"hookSpecificOutput": {"additionalContext": text}}).to_string();
    let hook_want =
        serde_json::json!({"hookSpecificOutput": {"additionalContext": want}}).to_string();
    assert_eq!(normalized(&hook), hook_want);
}
