//! The contract-test harness for agent hosts (spec 005 T004, T005, research R14): a temporary
//! repository with the invoicing corpus at `kb/`, its lock written, a named edit applied; a
//! payload file fed to `plumb hook <host> <event>`; stdout, exit code and the files the run
//! wrote. `host_text` reads the agent and user texts out of each host's documented output.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use plumb::Env;
use plumb::fs::WalkdirLister;

use super::fixture_dir;

/// A temporary repository: `root` (canonical, a `git init` directory) with the invoicing corpus
/// in `root/kb`.
pub struct HostProject {
    pub tmp: tempfile::TempDir,
    pub root: PathBuf,
    pub kb: PathBuf,
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

fn replace_in(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{}: {from:?}", path.display());
    std::fs::write(path, text.replace(from, to)).unwrap();
}

/// The named edits of the contract tests (applied after the lock is written):
/// - `payment-terms-limits`: `rules/payment-terms.md`, the standard term 30 → 14 days (the
///   contracts' example edit);
/// - `two-files`: that edit and `rules/retention.md` 7 → 5 years;
/// - `new-file`: a new rule `rules/new-rule.md`;
/// - `delete-file`: `rules/credit-notes.md` removed;
/// - `outside-corpus`: `src/main.rs` written in the repository, outside `kb/`.
pub fn apply_edit(p: &HostProject, edit: &str) {
    match edit {
        "payment-terms-limits" => replace_in(
            &p.kb.join("rules/payment-terms.md"),
            "within 30 days",
            "within 14 days",
        ),
        "two-files" => {
            apply_edit(p, "payment-terms-limits");
            replace_in(
                &p.kb.join("rules/retention.md"),
                "for 7 years",
                "for 5 years",
            );
        }
        "new-file" => std::fs::write(
            p.kb.join("rules/new-rule.md"),
            "---\nid: rule-new\ntype: rule\ntitle: A new rule\n---\n\n# A new rule\n\nNew text.\n",
        )
        .unwrap(),
        "delete-file" => std::fs::remove_file(p.kb.join("rules/credit-notes.md")).unwrap(),
        "outside-corpus" => {
            std::fs::create_dir_all(p.root.join("src")).unwrap();
            std::fs::write(p.root.join("src/main.rs"), "fn main() {}\n").unwrap();
        }
        other => panic!("unknown edit {other:?}"),
    }
}

/// `plumb` in `cwd` with `stdin`, `CLAUDE_PROJECT_DIR` = `cpd`.
pub fn plumb(args: &[&str], cwd: &Path, cpd: Option<&Path>, stdin: &str) -> HookRun {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: cpd.map(Path::to_path_buf),
        home: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    HookRun {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
        written: BTreeMap::new(),
    }
}

/// A fresh repository: invoicing at `kb/`, `git init` (an empty `.git` directory when git is
/// not available), the lock written with `plumb lock`, then `edit` applied.
pub fn project(edit: Option<&str>) -> HostProject {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let kb = root.join("kb");
    copy_dir(&fixture_dir("invoicing"), &kb);
    let git = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status();
    if !git.is_ok_and(|s| s.success()) {
        std::fs::create_dir_all(root.join(".git")).unwrap();
    }
    let lock = plumb(&["lock"], &kb, None, "");
    assert_eq!(lock.code, 0, "plumb lock: {}{}", lock.stdout, lock.stderr);
    let p = HostProject { tmp, root, kb };
    if let Some(e) = edit {
        apply_edit(&p, e);
    }
    p
}

/// What a hook run printed and wrote.
#[derive(Debug)]
pub struct HookRun {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
    /// The files the run created, changed or removed (`None`), relative to the repository root,
    /// `.git/` left out.
    pub written: BTreeMap<String, Option<Vec<u8>>>,
}

/// Every file below `root` outside `.git/` (path → bytes).
fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel == ".git" {
                continue;
            }
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

/// A payload fixture with `{ROOT}` (the repository) and `{CWD}` filled in, JSON-escaped.
pub fn payload(path: &Path, p: &HostProject, cwd: &Path) -> String {
    let js = |s: &Path| {
        let q = serde_json::to_string(&s.to_string_lossy()).unwrap();
        q[1..q.len() - 1].to_string()
    };
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("{ROOT}", &js(&p.root))
        .replace("{CWD}", &js(cwd))
}

/// How a hook is run.
pub struct Hook<'a> {
    /// Global options before `hook`, such as `--root kb`.
    pub global: &'a [&'a str],
    /// The `plumb hook` subcommand name (`claude`, `gemini`, …) and the event.
    pub host: &'a str,
    pub event: &'a str,
    /// The working directory (default: the repository root).
    pub cwd: Option<&'a Path>,
    /// `CLAUDE_PROJECT_DIR` (the existing environment input).
    pub claude_project_dir: Option<&'a Path>,
}

/// Feed the payload file `payload_file` (placeholders filled in) to `plumb <global> hook <host>
/// <event>`; returns stdout, exit code and the files written.
pub fn run_hook(p: &HostProject, h: &Hook<'_>, payload_file: &Path) -> HookRun {
    let cwd = h.cwd.unwrap_or(&p.root);
    let stdin = payload(payload_file, p, cwd);
    run_hook_stdin(p, h, &stdin)
}

/// As [`run_hook`] with the stdin text given directly.
pub fn run_hook_stdin(p: &HostProject, h: &Hook<'_>, stdin: &str) -> HookRun {
    let cwd = h.cwd.unwrap_or(&p.root);
    let before = files(&p.root);
    let mut args: Vec<&str> = h.global.to_vec();
    args.extend(["hook", h.host, h.event]);
    let mut run = plumb(&args, cwd, h.claude_project_dir, stdin);
    let after = files(&p.root);
    for (k, v) in &after {
        if before.get(k) != Some(v) {
            run.written.insert(k.clone(), Some(v.clone()));
        }
    }
    for k in before.keys() {
        if !after.contains_key(k) {
            run.written.insert(k.clone(), None);
        }
    }
    run
}

/// The texts a host's documented output carries (FR-005: compared with Claude Code's).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HostText {
    /// What reaches the agent: post-edit context, a block reason or follow-up message.
    pub agent: Option<String>,
    /// What reaches the user.
    pub user: Option<String>,
}

/// The agent and user texts of `stdout`, read from the output shape the host documents
/// (contracts/hosts/<host>.md); `host` is the `plumb hook` subcommand name. Panics on a shape
/// the host does not document. Empty stdout and `{}` carry no text.
pub fn host_text(host: &str, stdout: &str) -> HostText {
    if stdout.is_empty() {
        return HostText::default();
    }
    assert!(
        stdout.ends_with('\n') && stdout.matches('\n').count() == 1,
        "{stdout:?}"
    );
    let v: serde_json::Value =
        serde_json::from_str(stdout).unwrap_or_else(|e| panic!("{host}: {e}: {stdout}"));
    let o = v
        .as_object()
        .unwrap_or_else(|| panic!("{host}: not an object: {stdout}"));
    let text = |k: &str| o.get(k).map(|t| t.as_str().expect("a string").to_string());
    let context = |event_name: &str| {
        o.get("hookSpecificOutput").map(|h| {
            assert_eq!(h["hookEventName"], event_name, "{host}: {stdout}");
            h["additionalContext"]
                .as_str()
                .expect("a string")
                .to_string()
        })
    };
    let reason = |decision: &str| {
        o.get("decision").map(|d| {
            assert_eq!(d, decision, "{host}: {stdout}");
            text("reason").expect("a reason")
        })
    };
    let allowed: &[&str] = match host {
        "claude" | "codex" => &["hookSpecificOutput", "decision", "reason", "systemMessage"],
        "gemini" => &["hookSpecificOutput", "decision", "reason", "systemMessage"],
        "copilot" => &["decision", "reason"],
        "cursor" => &["followup_message"],
        other => panic!("unknown host {other:?}"),
    };
    for k in o.keys() {
        assert!(
            allowed.contains(&k.as_str()),
            "{host}: undocumented field {k}: {stdout}"
        );
    }
    match host {
        "claude" | "codex" => HostText {
            agent: context("PostToolUse").or_else(|| reason("block")),
            user: text("systemMessage"),
        },
        "gemini" => HostText {
            agent: context("AfterTool").or_else(|| reason("deny")),
            user: text("systemMessage"),
        },
        "copilot" => HostText {
            agent: reason("block"),
            user: None,
        },
        "cursor" => HostText {
            agent: text("followup_message"),
            user: None,
        },
        _ => unreachable!(),
    }
}
