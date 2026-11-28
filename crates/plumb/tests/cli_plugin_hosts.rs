//! `plumb plugin --host <list>` (spec 005 T007, contracts/cli.md "`plumb plugin` (changed)"):
//! the value parsing and the Claude Code identity. The per-host goldens follow in each host's
//! story. The rule "`--layout`, `--project`, `--out` without claude-code → exit 2" needs a
//! second host; until one is registered it is tested with the registry's test host
//! (`crates/plumb/src/hook/hosts/mod.rs`, `planning_generates_the_file_of_a_host_listed_only_in_the_registry`).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use common::fixture_dir;
use plumb::Env;
use plumb::fs::WalkdirLister;

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let env = Env {
        cwd: dir.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
    };
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let code = plumb::run(full, &env, &mut o, &mut e);
    Out {
        code,
        stdout: String::from_utf8(o).unwrap(),
        stderr: String::from_utf8(e).unwrap(),
    }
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

/// A project with the invoicing corpus at `kb/`.
fn project() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    copy_dir(&fixture_dir("invoicing"), &p.join("kb"));
    (d, p)
}

/// Every file below `dir` outside `kb/` (path → bytes).
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let rel = p.strip_prefix(root).unwrap().to_str().unwrap().to_string();
            if rel == "kb" {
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
    walk(dir, dir, &mut out);
    out
}

/// The result of `args` on a fresh project: exit code, stdout, stderr and the files written.
fn outcome(args: &[&str]) -> (i32, String, String, BTreeMap<String, Vec<u8>>) {
    let (_d, p) = project();
    let out = run(&p, args);
    (out.code, out.stdout, out.stderr, tree(&p))
}

/// The Claude Code option sets of 002 (each with and without `--check` and JSON output).
const CLAUDE_RUNS: [&[&str]; 6] = [
    &[],
    &["--project"],
    &["--layout", "plugin"],
    &["--layout", "project"],
    &["--out", ".claude/other"],
    &["--check"],
];

fn with(prefix: &[&str], host: &[&str], rest: &[&str]) -> Vec<String> {
    prefix
        .iter()
        .chain(["plugin"].iter())
        .chain(host)
        .chain(rest)
        .map(|s| s.to_string())
        .collect()
}

fn same_as_no_host(host: &[&str]) {
    for prefix in [&["--root", "kb"][..], &["--root", "kb", "--format", "json"]] {
        for rest in CLAUDE_RUNS {
            let a = with(prefix, &[], rest);
            let b = with(prefix, host, rest);
            let a: Vec<&str> = a.iter().map(String::as_str).collect();
            let b: Vec<&str> = b.iter().map(String::as_str).collect();
            let (want, have) = (outcome(&a), outcome(&b));
            assert_eq!(have, want, "{b:?} differs from {a:?}");
        }
    }
}

/// `--host claude-code` is byte-identical to no `--host` (files, stdout, exit code).
#[test]
fn claude_code_equals_no_host() {
    same_as_no_host(&["--host", "claude-code"]);
}

/// Duplicates are merged: the same output as naming the host once.
#[test]
fn duplicates_are_merged() {
    same_as_no_host(&["--host", "claude-code,claude-code"]);
    same_as_no_host(&["--host", "claude-code", "--host", "claude-code"]);
}

/// `all` selects every registered host in HostId order: the same as naming each of them (the
/// five-host golden is US5's `examples/hosts/all/`).
#[test]
fn all_selects_every_registered_host() {
    let every: Vec<&str> = plumb::hook::hosts::HOSTS.iter().map(|h| h.id).collect();
    let every = every.join(",");
    for all in ["all", "claude-code,all"] {
        for rest in [&[][..], &["--check"], &["--layout", "project"]] {
            let a = with(&["--root", "kb"], &["--host", &every], rest);
            let b = with(&["--root", "kb"], &["--host", all], rest);
            let a: Vec<&str> = a.iter().map(String::as_str).collect();
            let b: Vec<&str> = b.iter().map(String::as_str).collect();
            assert_eq!(outcome(&b), outcome(&a), "{b:?} differs from {a:?}");
        }
    }
}

/// An unknown name: exit 2, nothing written, the valid names listed.
#[test]
fn unknown_host_is_a_usage_error_naming_the_valid_ones() {
    for value in ["vim", "claude-code,vim", "Claude-Code", ""] {
        let (code, stdout, stderr, files) = outcome(&["--root", "kb", "plugin", "--host", value]);
        assert_eq!(code, 2, "{value:?}: {stdout}{stderr}");
        assert_eq!(stdout, "");
        assert!(files.is_empty(), "{value:?}: {files:?}");
        let bad = value.rsplit(',').next().unwrap();
        assert!(
            stderr.starts_with(&format!(
                "error: invalid value '{bad}' for '--host <HOST>': unknown host `{bad}`; valid hosts: claude-code, copilot, cursor, all\n"
            )),
            "{value:?}: {stderr}"
        );
    }
}

// ---- GitHub Copilot (T038, contracts/hosts/copilot.md "Generated files") ----

fn copilot_example() -> BTreeMap<String, Vec<u8>> {
    tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hosts/copilot"))
}

// ---- Cursor (spec 005 T046, contracts/hosts/cursor.md "Generated files") ----

fn examples(host: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/hosts")
        .join(host)
}

/// A project with the example schema at `kb/plumb.toml` only (as `examples/claude-code/`).
fn example_project() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    std::fs::create_dir_all(p.join("kb")).unwrap();
    std::fs::write(p.join("kb/plumb.toml"), plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    (d, p)
}

/// `--host copilot` writes exactly `examples/hosts/copilot/` (hook file, `.github/mcp.json`,
/// skill, `AGENTS.md` block); `--check` then matches; a second run changes nothing.
#[test]
fn copilot_files() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "copilot"]);
    assert_eq!(
        (out.code, out.stdout.as_str(), out.stderr.as_str()),
        (
            0,
            "written .github/hooks/plumb.json\nwritten .agents/skills/plumb/SKILL.md\nwritten .github/mcp.json (plumb's keys)\nwritten AGENTS.md (plumb's block)\nplumb plugin: 4 paths written, 0 unchanged (layout plugin)\n",
            ""
        )
    );
    assert_eq!(tree(&p), copilot_example());
    let out = run(
        &p,
        &["--root", "kb", "plugin", "--host", "copilot", "--check"],
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "match .github/hooks/plumb.json\nmatch .agents/skills/plumb/SKILL.md\nmatch .github/mcp.json (plumb's keys)\nmatch AGENTS.md (plumb's block)\nplumb plugin --check: match (layout plugin)\n"
    );
    let out = run(&p, &["--root", "kb", "plugin", "--host", "copilot"]);
    assert_eq!(out.code, 0);
    assert!(
        out.stdout
            .ends_with("0 paths written, 4 unchanged (layout plugin)\n"),
        "{}",
        out.stdout
    );
    assert_eq!(tree(&p), copilot_example());
}

/// Existing content is kept: other MCP servers and keys in `.github/mcp.json`, the user's text in
/// `AGENTS.md`; only plumb's key and block change.
#[test]
fn copilot_existing_content_kept() {
    let (_d, p) = example_project();
    std::fs::create_dir_all(p.join(".github")).unwrap();
    std::fs::write(
        p.join(".github/mcp.json"),
        "{\"mcpServers\": {\"other\": {\"type\": \"local\", \"command\": \"x\"}}, \"note\": 1}\n",
    )
    .unwrap();
    std::fs::write(p.join("AGENTS.md"), "# Team rules\n\nBe kind.\n").unwrap();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "copilot"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let mcp = std::fs::read_to_string(p.join(".github/mcp.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&mcp).unwrap();
    assert_eq!(
        v,
        serde_json::json!({
            "mcpServers": {
                "other": {"type": "local", "command": "x"},
                "plumb": {
                    "type": "local",
                    "command": "plumb",
                    "args": ["--expect-version", "0.1.0", "--root", "kb", "mcp"],
                    "tools": ["*"]
                }
            },
            "note": 1
        })
    );
    let example = copilot_example();
    let block = String::from_utf8(example["AGENTS.md"].clone()).unwrap();
    assert_eq!(
        std::fs::read_to_string(p.join("AGENTS.md")).unwrap(),
        format!("# Team rules\n\nBe kind.\n\n{block}")
    );
}

/// Root `.mcp.json` is Claude Code's: never written for Copilot, and with both hosts exactly
/// Claude Code's.
#[test]
fn copilot_root_mcp_untouched() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "copilot"]);
    assert_eq!(out.code, 0);
    assert!(!p.join(".mcp.json").exists());
    let (_d2, claude_only) = example_project();
    let args = ["--root", "kb", "plugin", "--layout", "project"];
    assert_eq!(run(&claude_only, &args).code, 0);
    let (_d3, both) = example_project();
    let out = run(
        &both,
        &[
            "--root",
            "kb",
            "plugin",
            "--host",
            "claude-code,copilot",
            "--layout",
            "project",
        ],
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let (claude, both) = (tree(&claude_only), tree(&both));
    assert_eq!(both[".mcp.json"], claude[".mcp.json"]);
    // Every Claude Code file unchanged, every Copilot file as its example.
    for (path, bytes) in &claude {
        assert_eq!(&both[path], bytes, "{path}");
    }
    for (path, bytes) in copilot_example() {
        assert_eq!(both[&path], bytes, "{path}");
    }
    assert_eq!(both.len(), claude.len() + 4);
}

/// FR-021, FR-025: the `AGENTS.md` block states every Copilot gap and caveat, one line each —
/// no post-edit feedback, no message for the user, VS Code unverified, the cap of 8 blocks,
/// Windows, the server's working directory, the notice on a silent stop.
#[test]
fn copilot_pointer_states_every_gap() {
    let example = copilot_example();
    let block = String::from_utf8(example["AGENTS.md"].clone()).unwrap();
    for caveat in [
        "GitHub Copilot: no plumb feedback after edits",
        "GitHub Copilot: plumb's message for the user when you finish is not shown",
        "GitHub Copilot in VS Code: the MCP server in .github/mcp.json and the skill in .agents/skills are unverified there; the folder must be trusted.",
        "after 8 consecutive blocks",
        "no `powershell`: Windows not covered",
        "hooks are in preview in VS Code and the block semantics there are unverified",
        "the server's working directory (relative `--root`) unverified",
        "`.agents/skills` in VS Code unverified",
        "the version notice on a silent stop is not shown",
    ] {
        assert_eq!(block.matches(caveat).count(), 1, "{caveat}");
    }
    let copilot = plumb::hook::hosts::HOSTS
        .iter()
        .find(|h| h.id == "copilot")
        .unwrap();
    for e in copilot.parity {
        if let Some(gap) = e.gap {
            let line = format!("GitHub Copilot ({}): {gap}.\n", e.capability);
            assert!(block.contains(&line), "{line}");
        }
    }
}

const CURSOR_WRITTEN: &str = "written .agents/skills/plumb/SKILL.md\nwritten .cursor/hooks.json (plumb's keys)\nwritten .cursor/mcp.json (plumb's keys)\nwritten AGENTS.md (plumb's block)\nplumb plugin: 4 paths written, 0 unchanged (layout plugin)\n";

/// `--host cursor` on a fresh project writes exactly `examples/hosts/cursor/` (hand-written):
/// `.cursor/hooks.json` with `version` 1 and plumb's stop entry (`loop_limit` 5),
/// `.cursor/mcp.json` with `${workspaceFolder}`, the host-neutral skill and the `AGENTS.md`
/// block; a second run changes nothing; `--check` matches.
#[test]
fn cursor_files() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "cursor"]);
    assert_eq!(
        (out.code, out.stdout.as_str(), out.stderr.as_str()),
        (0, CURSOR_WRITTEN, "")
    );
    assert_eq!(tree(&p), tree(&examples("cursor")));
    let out = run(&p, &["--root", "kb", "plugin", "--host", "cursor"]);
    assert_eq!(
        out.stdout,
        "unchanged .agents/skills/plumb/SKILL.md\nunchanged .cursor/hooks.json (plumb's keys)\nunchanged .cursor/mcp.json (plumb's keys)\nunchanged AGENTS.md (plumb's block)\nplumb plugin: 0 paths written, 4 unchanged (layout plugin)\n"
    );
    let out = run(
        &p,
        &["--root", "kb", "plugin", "--host", "cursor", "--check"],
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(out.stdout.starts_with("match .agents/skills/plumb/SKILL.md\nmatch .cursor/hooks.json (plumb's keys)\nmatch .cursor/mcp.json (plumb's keys)\nmatch AGENTS.md (plumb's block)\n"), "{}", out.stdout);
    // The Claude Code options do not apply.
    let out = run(
        &p,
        &["--root", "kb", "plugin", "--host", "cursor", "--project"],
    );
    assert_eq!(out.code, 2);
}

/// The user's entries and bytes in `.cursor/hooks.json`, `.cursor/mcp.json` and `AGENTS.md` are
/// kept; plumb's old stop entry is replaced where it stands; `version` 1 is kept as written.
#[test]
fn cursor_hooks_user_entries_kept() {
    let (_d, p) = example_project();
    std::fs::create_dir_all(p.join(".cursor")).unwrap();
    std::fs::write(
        p.join(".cursor/hooks.json"),
        "{\"version\": 1, \"hooks\": {\"afterFileEdit\": [{\"command\": \"./fmt.sh\"}], \"stop\": [{\"command\": \"./audit.sh\", \"loop_limit\": null}, {\"command\": \"plumb --expect-version 0.0.9 --root \\\"old\\\" hook cursor stop\"}]}}\n",
    )
    .unwrap();
    std::fs::write(
        p.join(".cursor/mcp.json"),
        "{\"mcpServers\": {\"other\": {\"command\": \"x\"}}}\n",
    )
    .unwrap();
    std::fs::write(p.join("AGENTS.md"), "# Team rules\n\nBe kind.\n").unwrap();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "cursor"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(
        std::fs::read_to_string(p.join(".cursor/hooks.json")).unwrap(),
        "{\"version\": 1, \"hooks\": {\"afterFileEdit\": [{\"command\": \"./fmt.sh\"}], \"stop\": [{\"command\": \"./audit.sh\", \"loop_limit\": null}, {\"command\": \"plumb --expect-version 0.1.0 --root \\\"kb\\\" hook cursor stop\", \"timeout\": 60, \"loop_limit\": 5}]}}\n"
    );
    assert_eq!(
        std::fs::read_to_string(p.join(".cursor/mcp.json")).unwrap(),
        "{\"mcpServers\": {\"other\": {\"command\": \"x\"}, \"plumb\": {\"type\": \"stdio\", \"command\": \"plumb\", \"args\": [\"--expect-version\", \"0.1.0\", \"--project-dir\", \"${workspaceFolder}\", \"--root\", \"kb\", \"mcp\"]}}}\n"
    );
    let agents = std::fs::read_to_string(p.join("AGENTS.md")).unwrap();
    let block = std::fs::read_to_string(examples("cursor").join("AGENTS.md")).unwrap();
    assert_eq!(agents, format!("# Team rules\n\nBe kind.\n\n{block}"));
    // Without `version`: set to 1, the user's hooks kept.
    std::fs::write(
        p.join(".cursor/hooks.json"),
        "{\"hooks\": {\"stop\": [{\"command\": \"./audit.sh\"}]}}\n",
    )
    .unwrap();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "cursor"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(
        std::fs::read_to_string(p.join(".cursor/hooks.json")).unwrap(),
        "{\"hooks\": {\"stop\": [{\"command\": \"./audit.sh\"}, {\"command\": \"plumb --expect-version 0.1.0 --root \\\"kb\\\" hook cursor stop\", \"timeout\": 60, \"loop_limit\": 5}]}, \"version\": 1}\n"
    );
}

/// A `.cursor/hooks.json` whose `version` is not 1: exit 5, nothing written (no other path
/// either), the file named.
#[test]
fn cursor_hooks_version_conflict_refused() {
    for version in ["2", "\"1\""] {
        let (_d, p) = example_project();
        std::fs::create_dir_all(p.join(".cursor")).unwrap();
        let user = format!("{{\"version\": {version}, \"hooks\": {{}}}}\n");
        std::fs::write(p.join(".cursor/hooks.json"), &user).unwrap();
        let before = tree(&p);
        let out = run(&p, &["--root", "kb", "plugin", "--host", "cursor"]);
        assert_eq!(out.code, 5, "{}{}", out.stdout, out.stderr);
        assert_eq!(
            out.stdout,
            format!(
                "error (input): .cursor/hooks.json: `.cursor/hooks.json` is at `version` {version}, but plumb's entries are written for 1; fix or remove it, then run plumb plugin again\nplumb plugin: nothing written (errors above; layout plugin)\n"
            )
        );
        assert_eq!(tree(&p), before, "nothing written");
        let out = run(
            &p,
            &["--root", "kb", "plugin", "--host", "cursor", "--check"],
        );
        assert_eq!(out.code, 5, "{}", out.stdout);
    }
}
