//! 012 T001 (research R11): every output stays the c1d5710 (0.1.9) output, apart from the
//! (fixture, command) pairs `guard_012.expected` assigns to a story (T002's survey).
//!
//! For every fixture corpus (each `tests/fixtures/**` directory with a `plumb.toml`; `semantic-*`,
//! `followups-*` and `ab012-*` excluded), the JSON output and exit code of `validate`, `check`,
//! `graph`, `stale`, `status`, `coverage` (every type to every type), `impact` and `requirements`
//! of each document's first ID (the address of each file node of `graph`, in graph order),
//! `mentions --all`, `lock` (in a temporary copy, with the written `plumb.lock` and
//! `plumb.snapshot`) and `guide` (in a temporary copy, with the written skill file), and the
//! post-edit and stop output of every host (harness as `guard_011`); plus `related --all --format
//! json` on the related fixtures [`RELATED`]. Each is recorded as an FNV-1a hash of the output,
//! the release version replaced by `<version>` and a copy's directory by `<root>`.
//!
//! The comparison is strict: every hash and exit code equals the golden. 012 changes existing
//! outputs by design (research R11), so the golden is re-blessed per story:
//! `PLUMB_GUARD_012_BLESS=<story>` (e.g. `US1`), allowed only once `guard_012.expected` holds the
//! line `checked-in <story>`, takes the new hash of exactly the (fixture, command) pairs listed
//! for that story and refuses (writing nothing) when any other pair differs. It prints the listed
//! pairs that did not move, for the reviewer. `PLUMB_GUARD_012_BLESS=1` writes the whole golden
//! and is used once, on the unchanged c1d5710 code (Setup). `PLUMB_GUARD_012_DUMP=<dir>` writes
//! every hashed text to `<dir>/<fixture>/<command>` for review.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::hosts::{HookRun, HostProject, run_hook_stdin};
use common::{fixture_dir, redact_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// The skill file `plumb guide` writes by default (relative to the corpus root).
const GUIDE_FILE: &str = ".claude/skills/plumb/SKILL.md";

/// The line appended to the edited document.
const EDIT: &str = "\nA sentence added by guard_012.\n";

/// The related fixtures (research R11): only `related --all --format json` is recorded for them.
const RELATED: [&str; 5] = [
    "followups-paths",
    "followups-terms",
    "semantic-anchor",
    "semantic-gold",
    "semantic-related",
];

/// The command name of the related run.
const RELATED_CMD: &str = "related --all";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn golden_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_012.golden")
}

fn expected_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/guard_012.expected")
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

/// Every fixture corpus below `dir` (`semantic-*`, `followups-*` and `ab012-*` excluded),
/// relative to the fixtures directory.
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

/// One recorded output: command, exit code, hash, and the hashed text (for a dump).
struct Run {
    cmd: String,
    code: i32,
    hash: u64,
    text: String,
}

impl Run {
    fn new(cmd: &str, code: i32, text: String) -> Self {
        Run {
            cmd: cmd.to_string(),
            code,
            hash: fnv(text.as_bytes()),
            text,
        }
    }
}

/// Run `args` in a fresh copy of `root`; hash stdout, stderr (the copy's path replaced) and
/// the files `written` (absent: empty) that the command leaves in the copy.
fn in_copy(root: &Path, cmd: &str, args: &[&str], written: &[&str]) -> Run {
    let tmp = tempfile::tempdir().unwrap();
    let copy = tmp.path().join("kb");
    copy_dir(root, &copy);
    let o = run_cli(args, &copy, &WalkdirLister, Some(1));
    let mut text = unversioned(&redact_dir(
        &format!("{}\u{0}{}\u{0}", o.stdout, o.stderr),
        &[&copy],
        "<root>",
    ));
    for (i, name) in written.iter().enumerate() {
        if i > 0 {
            text.push('\u{0}');
        }
        let file = std::fs::read(copy.join(name)).unwrap_or_default();
        text.push_str(&unversioned(&String::from_utf8_lossy(&file)));
    }
    Run::new(cmd, o.code, text)
}

/// Run `args` in `root` itself (a read-only command).
fn in_place(root: &Path, cmd: &str, args: &[&str]) -> Run {
    let o = run_cli(args, root, &WalkdirLister, Some(1));
    Run::new(
        cmd,
        o.code,
        unversioned(&format!("{}\u{0}{}", o.stdout, o.stderr)),
    )
}

/// The first ID of each document of `root`: the address of each file node of `graph`, the
/// first per path, in graph order (none when the schema does not load).
fn document_ids(root: &Path) -> Vec<String> {
    let o = run_cli(
        &["--format", "json", "graph"],
        root,
        &WalkdirLister,
        Some(1),
    );
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    if let Ok(v) = serde_json::from_str::<Value>(&o.stdout) {
        for n in v["result"]["nodes"].as_array().into_iter().flatten() {
            if n["kind"] != "file" {
                continue;
            }
            if let (Some(path), Some(addr)) = (n["path"].as_str(), n["address"].as_str())
                && seen.insert(path.to_string())
            {
                ids.push(addr.to_string());
            }
        }
    }
    ids
}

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

/// The hashed text of a hook run: stdout and stderr, and the files the run wrote, the copy's
/// directory and the version replaced.
fn hook_text(run: &HookRun, p: &HostProject) -> String {
    let mut text = format!("{}\u{0}{}", run.stdout, run.stderr);
    for (path, bytes) in &run.written {
        text.push('\u{0}');
        text.push_str(path);
        text.push('\u{0}');
        match bytes {
            Some(b) => text.push_str(&String::from_utf8_lossy(b)),
            None => text.push_str("<removed>"),
        }
    }
    unversioned(&redact_dir(&text, &[&p.root], "<root>"))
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
        out.push(Run::new(name, run.code, hook_text(&run, p)));
    }
    out
}

/// Every recorded output for the corpus `rel`.
fn outputs(rel: &str) -> Vec<Run> {
    let root = fixtures().join(rel);
    if RELATED.contains(&rel) {
        return vec![in_place(
            &root,
            RELATED_CMD,
            &["related", "--all", "--format", "json"],
        )];
    }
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
        let cmd = args[2..]
            .iter()
            .map(|a| if a.is_empty() { "''" } else { a })
            .collect::<Vec<_>>()
            .join(" ");
        out.push(in_place(&root, &cmd, args));
    }
    let pairs: Vec<(String, &str)> = document_ids(&root)
        .into_iter()
        .flat_map(|id| [(id.clone(), "impact"), (id, "requirements")])
        .collect();
    out.extend(par_map(&pairs, |(id, command)| {
        in_place(
            &root,
            &format!("{command} {id}"),
            &["--format", "json", command, id],
        )
    }));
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

/// Every corpus of the guard: the fixture corpora, then the related fixtures.
fn all_corpora() -> Vec<String> {
    let mut all = Vec::new();
    corpora(&fixtures(), &mut all);
    all.extend(RELATED.iter().map(|r| (*r).to_string()));
    all
}

/// `f` of every item of `items`, computed on several threads, in `items`' order.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= items.len() {
                        break;
                    }
                    let r = f(&items[i]);
                    slots.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    slots
        .into_inner()
        .unwrap()
        .into_iter()
        .map(Option::unwrap)
        .collect()
}

/// The outputs of every corpus of `rels`, in `rels`' order.
fn all_outputs(rels: &[String]) -> Vec<Vec<Run>> {
    par_map(rels, |rel| outputs(rel))
}

/// The file name a dumped command is written to.
fn dump_name(cmd: &str) -> String {
    cmd.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// With `PLUMB_GUARD_012_DUMP=<dir>`: every hashed text, for review.
fn dump(rels: &[String], got: &[Vec<Run>]) {
    let Some(dir) = std::env::var_os("PLUMB_GUARD_012_DUMP") else {
        return;
    };
    for (rel, runs) in rels.iter().zip(got) {
        let d = Path::new(&dir).join(rel);
        std::fs::create_dir_all(&d).unwrap();
        for r in runs {
            std::fs::write(
                d.join(dump_name(&r.cmd)),
                format!("exit {}\n{}", r.code, r.text),
            )
            .unwrap();
        }
    }
}

/// The golden: (corpus, command) → (exit code, hash), and the pairs in file order.
type Golden = (
    Vec<(String, String)>,
    BTreeMap<(String, String), (i32, u64)>,
);

fn read_golden() -> Golden {
    let text = std::fs::read_to_string(golden_path()).expect("guard_012.golden is committed");
    let mut order = Vec::new();
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        assert_eq!(f.len(), 4, "guard_012.golden: {line}");
        let key = (f[0].to_string(), f[1].to_string());
        order.push(key.clone());
        let old = map.insert(
            key,
            (
                f[2].parse().unwrap(),
                u64::from_str_radix(f[3], 16).unwrap(),
            ),
        );
        assert!(old.is_none(), "guard_012.golden: {line} twice");
    }
    (order, map)
}

fn write_golden(rels: &[String], got: &[Vec<Run>]) {
    let mut text = String::new();
    for (rel, runs) in rels.iter().zip(got) {
        for r in runs {
            text.push_str(&format!("{rel}\t{}\t{}\t{:016x}\n", r.cmd, r.code, r.hash));
        }
    }
    std::fs::write(golden_path(), text).unwrap();
}

/// `guard_012.expected`: the (fixture, command) pairs per story and the checked-in stories.
struct Expected {
    runs: BTreeMap<(String, String), BTreeSet<String>>,
    checked_in: BTreeSet<String>,
}

const STORIES: [&str; 6] = ["US1", "US2", "US3", "US4", "US5", "US6"];

fn read_expected() -> Expected {
    let text = std::fs::read_to_string(expected_path()).expect("guard_012.expected is committed");
    let mut e = Expected {
        runs: BTreeMap::new(),
        checked_in: BTreeSet::new(),
    };
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "run" => {
                assert_eq!(f.len(), 5, "guard_012.expected: {line}");
                assert!(STORIES.contains(&f[3]), "guard_012.expected: {line}");
                e.runs
                    .entry((f[1].to_string(), f[2].to_string()))
                    .or_default()
                    .insert(f[3].to_string());
            }
            "path" => {
                assert_eq!(f.len(), 7, "guard_012.expected: {line}");
                assert!(STORIES.contains(&f[5]), "guard_012.expected: {line}");
            }
            "checked-in" => {
                assert_eq!(f.len(), 2, "guard_012.expected: {line}");
                assert!(STORIES.contains(&f[1]), "guard_012.expected: {line}");
                e.checked_in.insert(f[1].to_string());
            }
            _ => panic!("guard_012.expected: {line}"),
        }
    }
    e
}

#[test]
fn outputs_change_only_as_guard_012_expected_lists() {
    let bless = std::env::var("PLUMB_GUARD_012_BLESS").ok();
    let expected = read_expected();
    let rels: Vec<String> = if bless.as_deref() == Some("1") {
        all_corpora()
    } else {
        let (order, _) = read_golden();
        let mut rels: Vec<String> = Vec::new();
        for (rel, _) in order {
            if rels.last() != Some(&rel) {
                rels.push(rel);
            }
        }
        rels
    };
    let got = all_outputs(&rels);
    dump(&rels, &got);
    if bless.as_deref() == Some("1") {
        write_golden(&rels, &got);
        return;
    }
    let (_, golden) = read_golden();
    // The golden lists the corpora as they were at the start of 012; a fixture added later is
    // pinned by its own tests.
    assert!(rels.len() >= 100, "{} corpora", rels.len());
    let mut changed = Vec::new();
    let mut moved = BTreeSet::new();
    for (rel, runs) in rels.iter().zip(&got) {
        assert!(fixtures().join(rel).join("plumb.toml").is_file(), "{rel}");
        let want_cmds: Vec<&String> = golden
            .keys()
            .filter(|(r, _)| r == rel)
            .map(|(_, c)| c)
            .collect();
        assert_eq!(runs.len(), want_cmds.len(), "{rel}: commands");
        for r in runs {
            let key = (rel.clone(), r.cmd.clone());
            let Some(&(code, hash)) = golden.get(&key) else {
                panic!("{rel}: {} is not in the golden", r.cmd);
            };
            if code != r.code || hash != r.hash {
                moved.insert(key.clone());
                let what = if code == r.code {
                    "output changed".to_string()
                } else {
                    format!("exit {code} → {}", r.code)
                };
                changed.push((key, what));
            }
        }
    }
    if let Some(story) = bless.as_deref() {
        assert!(
            expected.checked_in.contains(story),
            "re-bless {story} only once guard_012.expected holds `checked-in\t{story}`"
        );
        let unlisted: Vec<String> = changed
            .iter()
            .filter(|(k, _)| !expected.runs.get(k).is_some_and(|s| s.contains(story)))
            .map(|((rel, cmd), what)| format!("{rel}: {cmd} ({what})"))
            .collect();
        assert!(
            unlisted.is_empty(),
            "not listed for {story} in guard_012.expected, nothing written:\n{}",
            unlisted.join("\n")
        );
        for (key, stories) in &expected.runs {
            if stories.contains(story) && !moved.contains(key) {
                eprintln!("listed for {story}, unchanged: {}: {}", key.0, key.1);
            }
        }
        write_golden(&rels, &got);
        return;
    }
    let lines: Vec<String> = changed
        .iter()
        .map(|((rel, cmd), what)| {
            let listed = expected
                .runs
                .get(&(rel.clone(), cmd.clone()))
                .map(|s| s.iter().cloned().collect::<Vec<_>>().join(","))
                .unwrap_or_else(|| "not listed".to_string());
            format!("{rel}: {cmd} ({what}; {listed})")
        })
        .collect();
    assert!(
        lines.is_empty(),
        "outputs changed (re-bless a story's listed pairs with PLUMB_GUARD_012_BLESS=<story>):\n{}",
        lines.join("\n")
    );
}

/// Every listed (fixture, command) pair names a corpus and a command of the golden.
#[test]
fn expected_names_recorded_runs() {
    let expected = read_expected();
    let (_, golden) = read_golden();
    for key in expected.runs.keys() {
        assert!(
            golden.contains_key(key),
            "guard_012.expected lists {}: {}, which the golden does not record",
            key.0,
            key.1
        );
    }
}
