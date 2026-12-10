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
        home: None,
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
            // `/` as the separator on every platform.
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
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

/// Every registered host's `--host` name, in HostId order.
fn every_host() -> String {
    let ids: Vec<&str> = plumb::hook::hosts::HOSTS.iter().map(|h| h.id).collect();
    ids.join(",")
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
                "error: invalid value '{bad}' for '--host <HOST>': unknown host `{bad}`; valid hosts: {}, all\n",
                every_host().replace(',', ", ")
            )),
            "{value:?}: {stderr}"
        );
    }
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

// ---- Codex CLI (spec 005 US2, T030; contracts/hosts/codex.md "Generated files") ----

/// The codex files with existing content `files` (path → text) on the invoicing project:
/// exit code, stdout and every file afterwards.
fn codex_with(files: &[(&str, &str)], extra: &[&str]) -> (i32, String, BTreeMap<String, Vec<u8>>) {
    let (_d, p) = project();
    for (path, text) in files {
        let f = p.join(path);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    let mut args = vec!["--root", "kb", "plugin", "--host", "codex"];
    args.extend_from_slice(extra);
    let out = run(&p, &args);
    assert_eq!(out.stderr, "");
    (out.code, out.stdout, tree(&p))
}

fn text(files: &BTreeMap<String, Vec<u8>>, path: &str) -> String {
    String::from_utf8(files[path].clone()).unwrap()
}

const HASH_BEGIN: &str =
    "# >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>>";
const HASH_END: &str = "# <<< plumb <<<";
/// The `.codex/config.toml` block of the invoicing project (`--root kb`, version 0.1.10).
const CODEX_BLOCK: &str = "# >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>>\n[mcp_servers.plumb]\ncommand = \"plumb\"\nargs = [\"--expect-version\", \"0.1.10\", \"--root\", \"kb\", \"mcp\"]\n# <<< plumb <<<\n";

/// `plumb plugin --host codex` on the example project writes exactly `examples/hosts/codex/`
/// (hand-checked against the contract); `--check` then matches; a second run changes nothing.
#[test]
fn codex_golden() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "codex"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(
        out.stdout,
        "written .agents/skills/plumb/SKILL.md\nwritten .codex/hooks.json (plumb's keys)\nwritten .codex/config.toml (plumb's block)\nwritten AGENTS.md (plumb's block)\nplumb plugin: 4 paths written, 0 unchanged (layout plugin)\n"
    );
    let want = tree(&examples("codex"));
    let have = tree(&p);
    assert_eq!(
        want.keys().collect::<Vec<_>>(),
        [
            ".agents/skills/plumb/SKILL.md",
            ".codex/config.toml",
            ".codex/hooks.json",
            "AGENTS.md"
        ]
    );
    assert_eq!(
        have.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in &want {
        assert!(have[path] == *bytes, "examples/hosts/codex/{path} differs");
    }
    // The skill is the shared host-neutral guide.
    assert_eq!(
        have[".agents/skills/plumb/SKILL.md"],
        plumb_core::plugin::agents_skill(
            &plumb_core::schema::parse_schema(plumb_fixtures::EXAMPLE_SCHEMA).unwrap(),
            "kb"
        )
        .content
        .into_bytes()
    );
    let out = run(
        &p,
        &["--root", "kb", "plugin", "--host", "codex", "--check"],
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let out = run(&p, &["--root", "kb", "plugin", "--host", "codex"]);
    assert_eq!(
        out.stdout.lines().last(),
        Some("plumb plugin: 0 paths written, 4 unchanged (layout plugin)")
    );
    assert_eq!(tree(&p), have);
}

/// The Claude Code options without claude-code selected: usage error, nothing written.
#[test]
fn codex_rejects_claude_code_options() {
    for extra in [
        &["--layout", "project"][..],
        &["--project"],
        &["--out", "x"],
    ] {
        let (_d, p) = project();
        let mut args = vec!["--root", "kb", "plugin", "--host", "codex"];
        args.extend_from_slice(extra);
        let out = run(&p, &args);
        assert_eq!(out.code, 2, "{extra:?}");
        assert!(tree(&p).is_empty());
    }
}

/// `.codex/hooks.json`: the user's groups are kept, plumb's replaced.
#[test]
fn codex_hooks_keep_user_entries() {
    let user = "{\n  \"hooks\": {\n    \"PostToolUse\": [\n      {\"matcher\": \"Bash\", \"hooks\": [{\"type\": \"command\", \"command\": \"./lint.sh\"}]},\n      {\"matcher\": \"apply_patch\", \"hooks\": [{\"type\": \"command\", \"command\": \"plumb --root old hook codex post-edit\"}]}\n    ],\n    \"SessionStart\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo hi\"}]}]\n  }\n}\n";
    let (code, _, files) = codex_with(&[(".codex/hooks.json", user)], &[]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&text(&files, ".codex/hooks.json")).unwrap();
    let post = v["hooks"]["PostToolUse"].as_array().unwrap();
    assert_eq!(post.len(), 2, "{v}");
    assert_eq!(post[0]["hooks"][0]["command"], "./lint.sh");
    assert_eq!(
        post[1]["hooks"][0]["command"],
        "plumb --expect-version 0.1.10 --project-dir \"$(git rev-parse --show-toplevel)\" --root \"kb\" hook codex post-edit"
    );
    assert_eq!(post[1]["hooks"][0]["additionalContextLimit"], 9000);
    assert_eq!(
        v["hooks"]["SessionStart"][0]["hooks"][0]["command"],
        "echo hi"
    );
    assert_eq!(v["hooks"]["Stop"].as_array().unwrap().len(), 1);
}

/// No `.codex/config.toml`: created with the block alone.
#[test]
fn codex_toml_block_new() {
    let (code, _, files) = codex_with(&[], &[]);
    assert_eq!(code, 0);
    assert_eq!(text(&files, ".codex/config.toml"), CODEX_BLOCK);
    // A file without a block: appended after one blank line, every other byte kept.
    let user = "# My Codex settings\nmodel = \"gpt-5\"\n\n[mcp_servers.docs]\ncommand = \"docs-mcp\" # the docs server\n";
    let (code, _, files) = codex_with(&[(".codex/config.toml", user)], &[]);
    assert_eq!(code, 0);
    assert_eq!(
        text(&files, ".codex/config.toml"),
        format!("{user}\n{CODEX_BLOCK}")
    );
}

/// An existing block (an older version, other tables and comments around it): only the block
/// is replaced; `--check` compares the block only.
#[test]
fn codex_toml_block_replace() {
    let before = "# Team settings\nmodel = \"gpt-5\"\n\n";
    let after = "\n[mcp_servers.docs] # kept\ncommand = \"docs-mcp\"\n\n[features]\nhooks = true\n";
    let old = format!(
        "{before}{HASH_BEGIN}\n[mcp_servers.plumb]\ncommand = \"plumb\"\nargs = [\"--expect-version\", \"0.0.9\", \"--root\", \"old\", \"mcp\"]\n{HASH_END}\n{after}"
    );
    let (code, out, files) = codex_with(&[(".codex/config.toml", &old)], &["--check"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("differs .codex/config.toml (plumb's block)\n"),
        "{out}"
    );
    let (code, _, files2) = codex_with(&[(".codex/config.toml", &old)], &[]);
    assert_eq!(code, 0);
    assert_eq!(
        text(&files, ".codex/config.toml"),
        old,
        "--check writes nothing"
    );
    assert_eq!(
        text(&files2, ".codex/config.toml"),
        format!("{before}{CODEX_BLOCK}{after}")
    );
}

/// Exit 5, nothing written, the message names the file.
fn refused(config: &str, message: &str) {
    for extra in [&[][..], &["--check"]] {
        let (code, out, files) = codex_with(&[(".codex/config.toml", config)], extra);
        assert_eq!(code, 5, "{extra:?}: {out}");
        assert!(out.contains(message), "{out}");
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            [".codex/config.toml"],
            "nothing written"
        );
        assert_eq!(text(&files, ".codex/config.toml"), config);
    }
}

/// `mcp_servers.plumb` defined by the user outside plumb's block: refused, in any TOML form.
#[test]
fn codex_toml_plumb_outside_block_refused() {
    let msg = "`.codex/config.toml` defines `mcp_servers.plumb` outside plumb's block; remove that definition (plumb plugin writes it inside its block), then run plumb plugin again";
    refused("[mcp_servers.plumb]\ncommand = \"plumb\"\n", msg);
    refused("mcp_servers = { plumb = { command = \"x\" } }\n", msg);
    refused(
        &format!("[mcp_servers.plumb.env]\nA = \"1\"\n\n{CODEX_BLOCK}"),
        msg,
    );
    // Keys after the block without their own table header would join plumb's table.
    refused(
        &format!("{CODEX_BLOCK}model = \"gpt-5\"\n"),
        "`.codex/config.toml` with plumb's block would give `mcp_servers.plumb` other keys than the block's; start the lines after plumb's block with their own table header, then run plumb plugin again",
    );
}

#[test]
fn codex_toml_unparseable_refused() {
    refused(
        "model = \"gpt-5\nthis is not toml\n",
        "`.codex/config.toml` is not valid TOML (",
    );
}

/// Damaged markers in the TOML block: the input error `managed-block` (exit 5).
#[test]
fn codex_toml_damaged_markers_refused() {
    refused(
        &format!("model = \"gpt-5\"\n{HASH_BEGIN}\n[mcp_servers.plumb]\n"),
        "`.codex/config.toml` has a plumb begin marker without an end marker; fix or remove plumb's markers, then run plumb plugin again",
    );
    let (_d, p) = project();
    std::fs::create_dir_all(p.join(".codex")).unwrap();
    std::fs::write(p.join(".codex/config.toml"), format!("{HASH_END}\n")).unwrap();
    let out = run(
        &p,
        &[
            "--root", "kb", "--format", "json", "plugin", "--host", "codex",
        ],
    );
    assert_eq!(out.code, 5);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["errors"][0]["code"], "managed-block", "{v}");
    assert_eq!(v["errors"][0]["path"], ".codex/config.toml");
}

// ---- Gemini CLI (spec 005 US1, T022; contracts/hosts/gemini.md "Generated files") ----

fn example_files(host: &str) -> BTreeMap<String, Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/hosts")
        .join(host);
    let t = tree(&dir);
    assert!(!t.is_empty(), "examples/hosts/{host} is empty");
    t
}

fn assert_tree(have: &BTreeMap<String, Vec<u8>>, want: &BTreeMap<String, Vec<u8>>) {
    assert_eq!(
        have.keys().collect::<Vec<_>>(),
        want.keys().collect::<Vec<_>>(),
        "paths"
    );
    for (path, bytes) in want {
        assert!(
            have[path] == *bytes,
            "{path} differs:\n{}",
            String::from_utf8_lossy(&have[path])
        );
    }
}

/// The three files of `--host gemini` equal the hand-written `examples/hosts/gemini/`; a second
/// run changes nothing; `--check` matches.
#[test]
fn gemini_generates_the_hand_written_files() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "gemini"]);
    assert_eq!((out.code, out.stderr.as_str()), (0, ""), "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "written .agents/skills/plumb/SKILL.md\nwritten .gemini/settings.json (plumb's keys)\nwritten GEMINI.md (plumb's block)\nplumb plugin: 3 paths written, 0 unchanged (layout plugin)\n"
    );
    assert_tree(&tree(&p), &example_files("gemini"));
    let out = run(&p, &["--root", "kb", "plugin", "--host", "gemini"]);
    assert_eq!(
        out.stdout,
        "unchanged .agents/skills/plumb/SKILL.md\nunchanged .gemini/settings.json (plumb's keys)\nunchanged GEMINI.md (plumb's block)\nplumb plugin: 0 paths written, 3 unchanged (layout plugin)\n"
    );
    let out = run(
        &p,
        &["--root", "kb", "plugin", "--host", "gemini", "--check"],
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .ends_with("plumb plugin --check: match (layout plugin)\n")
    );
    // `--format json`: 002's result, the block's kind `block`.
    let out = run(
        &p,
        &[
            "--root", "kb", "--format", "json", "plugin", "--host", "gemini", "--check",
        ],
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["result"]["paths"],
        serde_json::json!([
            {"path": ".agents/skills/plumb/SKILL.md", "kind": "file", "state": "match"},
            {"path": ".gemini/settings.json", "kind": "keys", "state": "match"},
            {"path": "GEMINI.md", "kind": "block", "state": "match"}
        ])
    );
}

const USER_SETTINGS: &str = r#"{
  "theme": "GitHub",
  "hooks": {
    "BeforeTool": [
      {
        "matcher": "run_shell_command",
        "hooks": [{"name": "guard", "type": "command", "command": "./guard.sh"}]
      }
    ],
    "AfterTool": [
      {
        "matcher": "write_file",
        "hooks": [{"name": "fmt", "type": "command", "command": "prettier --write"}]
      },
      {
        "matcher": "write_file|replace",
        "hooks": [{"name": "plumb-post-edit", "type": "command", "command": "plumb --expect-version 0.0.9 --root \"kb\" hook gemini post-edit", "timeout": 30000}]
      }
    ]
  },
  "mcpServers": {
    "github": {"command": "gh-mcp", "args": ["--read-only"]}
  },
  "context": {"fileName": ["GEMINI.md", "AGENTS.md"]}
}
"#;

/// Hand-written: the old plumb group is replaced (dropped and appended), `AfterAgent` and
/// `mcpServers.plumb` are added; every other byte is the user's.
const USER_SETTINGS_AFTER: &str = r#"{
  "theme": "GitHub",
  "hooks": {
    "BeforeTool": [
      {
        "matcher": "run_shell_command",
        "hooks": [{"name": "guard", "type": "command", "command": "./guard.sh"}]
      }
    ],
    "AfterTool": [
      {
        "matcher": "write_file",
        "hooks": [{"name": "fmt", "type": "command", "command": "prettier --write"}]
      },
      {
        "matcher": "write_file|replace",
        "hooks": [
          {
            "name": "plumb-post-edit",
            "type": "command",
            "command": "plumb --expect-version 0.1.10 --root \"kb\" hook gemini post-edit",
            "timeout": 30000
          }
        ]
      }
    ],
    "AfterAgent": [
      {
        "hooks": [
          {
            "name": "plumb-stop",
            "type": "command",
            "command": "plumb --expect-version 0.1.10 --root \"kb\" hook gemini stop",
            "timeout": 60000
          }
        ]
      }
    ]
  },
  "mcpServers": {
    "github": {"command": "gh-mcp", "args": ["--read-only"]},
    "plumb": {
      "command": "plumb",
      "args": [
        "--expect-version",
        "0.1.10",
        "--root",
        "kb",
        "mcp"
      ]
    }
  },
  "context": {"fileName": ["GEMINI.md", "AGENTS.md"]}
}
"#;

const BEGIN: &str =
    "<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>> -->";
const END: &str = "<!-- <<< plumb <<< -->";

/// Existing content: the user's hooks, MCP servers and other keys in `.gemini/settings.json`
/// and the user's text in `GEMINI.md` (CRLF, non-ASCII, an outdated plumb block between user
/// text) keep every byte outside plumb's keys and block.
#[test]
fn gemini_keeps_existing_content() {
    let (_d, p) = example_project();
    std::fs::create_dir_all(p.join(".gemini")).unwrap();
    std::fs::write(p.join(".gemini/settings.json"), USER_SETTINGS).unwrap();
    let before = format!(
        "# Projekt — Notizen\r\n\r\nBritish spelling, café.\r\n\r\n{BEGIN}\r\nan old line\r\n{END}\r\n\r\nMore user text.\r\n"
    );
    std::fs::write(p.join("GEMINI.md"), &before).unwrap();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "gemini"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let have = tree(&p);
    assert_eq!(
        String::from_utf8_lossy(&have[".gemini/settings.json"]),
        USER_SETTINGS_AFTER
    );
    let block = example_files("gemini")["GEMINI.md"].clone();
    let block = String::from_utf8(block).unwrap().replace('\n', "\r\n");
    assert_eq!(
        String::from_utf8_lossy(&have["GEMINI.md"]),
        format!(
            "# Projekt — Notizen\r\n\r\nBritish spelling, café.\r\n\r\n{block}\r\nMore user text.\r\n"
        )
    );
    // A `GEMINI.md` without a block: appended after one blank line.
    let (_d, p) = example_project();
    std::fs::write(p.join("GEMINI.md"), "# Notes\n").unwrap();
    assert_eq!(
        run(&p, &["--root", "kb", "plugin", "--host", "gemini"]).code,
        0
    );
    let block = String::from_utf8(example_files("gemini")["GEMINI.md"].clone()).unwrap();
    assert_eq!(
        std::fs::read_to_string(p.join("GEMINI.md")).unwrap(),
        format!("# Notes\n\n{block}")
    );
}

/// Damaged markers in `GEMINI.md` (deferred from T015 to the CLI): exit 5 with the code
/// `managed-block`, nothing written; an unparseable `.gemini/settings.json` (comments) is
/// refused the same way, as 002.
#[test]
fn gemini_damaged_markers_exit_5() {
    for (text, damage) in [
        (
            format!("x\n{BEGIN}\n"),
            "a plumb begin marker without an end marker",
        ),
        (
            format!("x\n{END}\n"),
            "a plumb end marker without a begin marker",
        ),
        (
            format!("{BEGIN}\n{BEGIN}\n{END}\n"),
            "two plumb begin markers",
        ),
        (
            format!("{END}\n{BEGIN}\n"),
            "the plumb end marker before the begin marker",
        ),
    ] {
        let (_d, p) = example_project();
        std::fs::write(p.join("GEMINI.md"), &text).unwrap();
        let before = tree(&p);
        let out = run(&p, &["--root", "kb", "plugin", "--host", "gemini"]);
        assert_eq!(out.code, 5, "{damage}: {}", out.stdout);
        assert_eq!(
            out.stdout,
            format!(
                "error (input): GEMINI.md: `GEMINI.md` has {damage}; fix or remove plumb's markers, then run plumb plugin again\nplumb plugin: nothing written (errors above; layout plugin)\n"
            )
        );
        assert_eq!(tree(&p), before, "{damage}: nothing written");
        let out = run(
            &p,
            &[
                "--root", "kb", "--format", "json", "plugin", "--host", "gemini",
            ],
        );
        assert_eq!(out.code, 5);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["errors"][0]["code"], "managed-block");
        assert_eq!(v["errors"][0]["path"], "GEMINI.md");
        assert_eq!(v["result"]["paths"], serde_json::json!([]));
        let out = run(
            &p,
            &["--root", "kb", "plugin", "--host", "gemini", "--check"],
        );
        assert_eq!(out.code, 5, "{damage}: --check");
    }
    let (_d, p) = example_project();
    std::fs::create_dir_all(p.join(".gemini")).unwrap();
    std::fs::write(p.join(".gemini/settings.json"), "{\n  // comment\n}\n").unwrap();
    let before = tree(&p);
    let out = run(&p, &["--root", "kb", "plugin", "--host", "gemini"]);
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(
        out.stdout.starts_with(
            "error (input): .gemini/settings.json: `.gemini/settings.json` is not valid JSON ("
        ),
        "{}",
        out.stdout
    );
    assert_eq!(tree(&p), before);
}

/// `--layout`, `--project`, `--out` without claude-code: exit 2, nothing written; with it they
/// apply to Claude Code only, and the Gemini files are those of `--host gemini`.
#[test]
fn gemini_claude_options() {
    for extra in [
        &["--layout", "project"][..],
        &["--project"],
        &["--out", "x"],
    ] {
        let mut args = vec!["--root", "kb", "plugin", "--host", "gemini"];
        args.extend_from_slice(extra);
        let (code, stdout, stderr, files) = outcome(&args);
        assert_eq!(code, 2, "{extra:?}: {stdout}{stderr}");
        assert_eq!(
            stderr,
            "plumb plugin: --layout, --project and --out apply to --host claude-code only\n"
        );
        assert!(files.is_empty());
    }
    let (_d, p) = example_project();
    let out = run(
        &p,
        &[
            "--root",
            "kb",
            "plugin",
            "--host",
            "gemini,claude-code",
            "--layout",
            "project",
        ],
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let have = tree(&p);
    for (path, bytes) in example_files("gemini") {
        assert!(have[&path] == bytes, "{path}");
    }
    assert!(have.contains_key(".claude/settings.json") && have.contains_key(".mcp.json"));
}

/// The invoicing schema, which follows the 006 example schema: the agent instruction files are
/// not excluded, so `AGENTS.md` and `GEMINI.md` at the corpus root are corpus files.
fn schema_including_instruction_files() -> String {
    let toml = std::fs::read_to_string(fixture_dir("invoicing").join("plumb.toml")).unwrap();
    assert!(toml.contains("exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]"));
    toml
}

/// 006 FR-007, FR-007a (was 005's refusal): a corpus root at the project directory that
/// includes `*.md`: `GEMINI.md` is a corpus file, plumb plugin is not refused, writes its block
/// and keeps the frontmatter byte for byte.
#[test]
fn gemini_pointer_in_corpus_is_written() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    std::fs::write(p.join("plumb.toml"), schema_including_instruction_files()).unwrap();
    let gemini = "---\nid: agent-gemini\ntype: instructions\ntitle: Gemini instructions\n---\n# Gemini instructions\n\nKeep it short.\n";
    std::fs::write(p.join("GEMINI.md"), gemini).unwrap();
    let out = run(&p, &["plugin", "--host", "gemini"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("written GEMINI.md (plumb's block)"),
        "{}",
        out.stdout
    );
    let after = std::fs::read_to_string(p.join("GEMINI.md")).unwrap();
    assert!(
        after.starts_with(&format!("{gemini}\n<!-- >>> plumb ")),
        "{after}"
    );
}

/// 006 FR-007: a generated skill inside the corpus is still refused with `plugin-in-corpus`
/// (dot directories included by the schema), nothing written.
#[test]
fn skill_in_corpus_is_still_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    let toml = schema_including_instruction_files().replace(
        "exclude = [\"README.md\", \"drafts/**\", \"**/.*/**\"]",
        "exclude = [\"README.md\", \"drafts/**\"]",
    );
    std::fs::write(p.join("plumb.toml"), toml).unwrap();
    let out = run(&p, &["plugin", "--host", "gemini"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.starts_with(
            "plumb plugin: refused (plugin-in-corpus): `.agents/skills/plumb/SKILL.md` would be a corpus file"
        ),
        "{}",
        out.stdout
    );
    assert_eq!(tree(&p).keys().collect::<Vec<_>>(), ["plumb.toml"]);
}

/// FR-021, FR-025 (lead ruling): every gap or caveat of Gemini's parity entries is stated in the
/// generated `GEMINI.md` block, with its capability and CI stand-in (or that there is none), plus the
/// minimum versions.
#[test]
fn gemini_pointer_block_states_every_parity_caveat() {
    let (_d, p) = example_project();
    assert_eq!(
        run(&p, &["--root", "kb", "plugin", "--host", "gemini"]).code,
        0
    );
    let block = std::fs::read_to_string(p.join("GEMINI.md")).unwrap();
    let host = plumb::hook::hosts::HOSTS
        .iter()
        .find(|h| h.id == "gemini")
        .unwrap();
    let caveats: Vec<_> = host
        .parity
        .iter()
        .filter_map(|e| e.gap.map(|g| (e.capability, g, e.fallback)))
        .collect();
    assert_eq!(caveats.len(), 3, "{caveats:?}");
    for (c, gap, fallback) in caveats {
        let stand_in = match fallback {
            Some(f) => format!("CI stand-in: {f}"),
            None => "no CI stand-in".to_string(),
        };
        assert!(
            block
                .lines()
                .any(|l| *l == format!("Gemini CLI ({c}): {gap}; {stand_in}.")),
            "{c}: {gap}\n{block}"
        );
    }
    assert!(block.contains("the folder must be trusted (project hooks, MCP servers and skills"));
    assert!(block.contains("\nGemini CLI: minimum version: Gemini CLI hooks (`AfterTool` `additionalContext`, `AfterAgent` retry) not stated by the sources; Gemini CLI skills (on by default) 0.26.0.\n"));
}

// ---- GitHub Copilot (T038, contracts/hosts/copilot.md "Generated files") ----

fn copilot_example() -> BTreeMap<String, Vec<u8>> {
    tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hosts/copilot"))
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
                    "args": ["--expect-version", "0.1.10", "--root", "kb", "mcp"],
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
        "the MCP server's working directory is not documented (the relative `--root` is unverified)",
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
            // FR-025: the gap and the CI check that stands in for it (or that there is none).
            let stand_in = match e.fallback {
                Some(f) => format!("CI stand-in: {f}"),
                None => "no CI stand-in".to_string(),
            };
            let line = format!("GitHub Copilot ({}): {gap}; {stand_in}.\n", e.capability);
            assert!(block.contains(&line), "{line}");
        }
    }
    assert!(block.contains("\nGitHub Copilot: minimum version: Copilot CLI 1.0.72; VS Code (Copilot harness) 1.143 (unverified for hooks).\n"));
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
        "{\"version\": 1, \"hooks\": {\"afterFileEdit\": [{\"command\": \"./fmt.sh\"}], \"stop\": [{\"command\": \"./audit.sh\", \"loop_limit\": null}, {\"command\": \"plumb --expect-version 0.1.10 --root \\\"kb\\\" hook cursor stop\", \"timeout\": 60, \"loop_limit\": 5}]}}\n"
    );
    assert_eq!(
        std::fs::read_to_string(p.join(".cursor/mcp.json")).unwrap(),
        "{\"mcpServers\": {\"other\": {\"command\": \"x\"}, \"plumb\": {\"type\": \"stdio\", \"command\": \"plumb\", \"args\": [\"--expect-version\", \"0.1.10\", \"--project-dir\", \"${workspaceFolder}\", \"--root\", \"kb\", \"mcp\"]}}}\n"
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
        "{\"hooks\": {\"stop\": [{\"command\": \"./audit.sh\"}, {\"command\": \"plumb --expect-version 0.1.10 --root \\\"kb\\\" hook cursor stop\", \"timeout\": 60, \"loop_limit\": 5}]}, \"version\": 1}\n"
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

// ---- Several hosts at once (spec 005 US5, T050; contracts/cli.md "`plumb plugin` (changed)") ----

/// T049, FR-029: `--host all` on a fresh project writes exactly the hand-written
/// `examples/hosts/all/` (Claude Code's default plugin layout plus the four hosts; the skill once;
/// one `AGENTS.md` block with the Codex, Copilot and Cursor lines in host order; the `GEMINI.md`
/// block), with 002's result format; a second run changes nothing; `--check` matches.
#[test]
fn all_generates_the_hand_written_files() {
    const WRITTEN: &str = "written .claude/plumb/.claude-plugin/plugin.json
written .claude/plumb/.mcp.json
written .claude/plumb/hooks/hooks.json
written .claude/plumb/skills/plumb/SKILL.md
written .agents/skills/plumb/SKILL.md
written .github/hooks/plumb.json
written .codex/hooks.json (plumb's keys)
written .gemini/settings.json (plumb's keys)
written .github/mcp.json (plumb's keys)
written .cursor/hooks.json (plumb's keys)
written .cursor/mcp.json (plumb's keys)
written .codex/config.toml (plumb's block)
written AGENTS.md (plumb's block)
written GEMINI.md (plumb's block)
plumb plugin: 14 paths written, 0 unchanged (layout plugin)
";
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all"]);
    assert_eq!((out.code, out.stderr.as_str()), (0, ""), "{}", out.stdout);
    assert_eq!(out.stdout, WRITTEN);
    let mut have = tree(&p);
    have.retain(|k, _| !k.starts_with("kb/"));
    assert_tree(&have, &example_files("all"));
    // The block lines of each host, in host order, under one head.
    let agents = String::from_utf8(have["AGENTS.md"].clone()).unwrap();
    let pos = |s: &str| agents.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(
        pos("\nCodex CLI: ") < pos("\nGitHub Copilot: ")
            && pos("\nGitHub Copilot: ") < pos("\nCursor: ")
    );
    assert_eq!(agents.matches("<!-- >>> plumb").count(), 1);
    assert!(
        !have.contains_key(".mcp.json"),
        "root .mcp.json is Claude Code's project layout only"
    );
    let again = run(&p, &["--root", "kb", "plugin", "--host", "all"]);
    assert_eq!(again.code, 0);
    assert_eq!(
        again.stdout,
        WRITTEN.replace("written ", "unchanged ").replace(
            "14 paths written, 0 unchanged",
            "0 paths written, 14 unchanged"
        )
    );
    let check = run(&p, &["--root", "kb", "plugin", "--host", "all", "--check"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
    assert_eq!(
        check.stdout,
        WRITTEN.replace("written ", "match ").replace(
            "plumb plugin: 14 paths written, 0 unchanged (layout plugin)",
            "plumb plugin --check: match (layout plugin)"
        )
    );
    // JSON: 002's result format, one entry per path in the same order.
    let json = run(
        &p,
        &[
            "--root", "kb", "--format", "json", "plugin", "--host", "all", "--check",
        ],
    );
    let v: serde_json::Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(v["command"], "plugin");
    assert_eq!(v["result"]["layout"], "plugin");
    assert_eq!(v["result"]["check"], "match");
    assert_eq!(v["result"]["refused"], serde_json::Value::Null);
    let paths = v["result"]["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 14);
    assert_eq!(
        paths[12],
        serde_json::json!({"path": "AGENTS.md", "kind": "block", "state": "match"})
    );
    assert_eq!(
        paths[6],
        serde_json::json!({"path": ".codex/hooks.json", "kind": "keys", "state": "match"})
    );
    assert_eq!(paths[0]["kind"], "file");
}

/// The `<state> <path>…` lines of a `plumb plugin` run (the summary line dropped).
fn path_lines(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|l| !l.starts_with("plumb plugin"))
        .map(str::to_string)
        .collect()
}

/// `--check` after a schema change: exit 1 naming every out-of-date path (the two guide copies,
/// the only files generated from the schema's descriptions), every other path `match`; exit 0
/// after regeneration.
#[test]
fn all_check_after_a_schema_change() {
    let (_d, p) = example_project();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let written = path_lines(&out.stdout);
    assert!(
        written.iter().all(|l| l.starts_with("written ")),
        "{written:?}"
    );
    let schema = std::fs::read_to_string(p.join("kb/plumb.toml")).unwrap();
    let changed = schema.replacen("description = \"", "description = \"Changed. ", 1);
    assert_ne!(changed, schema);
    std::fs::write(p.join("kb/plumb.toml"), changed).unwrap();
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all", "--check"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    let skills = [
        ".claude/plumb/skills/plumb/SKILL.md",
        plumb_core::plugin::AGENTS_SKILL_FILE,
    ];
    let want: Vec<String> = written
        .iter()
        .map(|l| {
            let rest = l.strip_prefix("written ").unwrap();
            let state = if skills.contains(&rest) {
                "differs"
            } else {
                "match"
            };
            format!("{state} {rest}")
        })
        .collect();
    assert_eq!(path_lines(&out.stdout), want);
    assert_eq!(want.iter().filter(|l| l.starts_with("differs ")).count(), 2);
    assert!(
        out.stdout.ends_with(
            "plumb plugin --check: mismatch — 2 paths out of date (layout plugin); run plumb plugin to regenerate\n"
        ),
        "{}",
        out.stdout
    );
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all", "--check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// The user's text outside plumb's blocks in `AGENTS.md` and `GEMINI.md` (before and after the
/// block) does not make `--check` fail.
#[test]
fn all_user_text_outside_blocks_still_matches() {
    let (_d, p) = example_project();
    assert_eq!(
        run(&p, &["--root", "kb", "plugin", "--host", "all"]).code,
        0
    );
    for f in ["AGENTS.md", "GEMINI.md"] {
        let t = std::fs::read_to_string(p.join(f)).unwrap();
        std::fs::write(p.join(f), format!("# Our rules\n\n{t}\n# my notes\n")).unwrap();
    }
    let out = run(&p, &["--root", "kb", "plugin", "--host", "all", "--check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("match AGENTS.md (plumb's block)\n"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("match GEMINI.md (plumb's block)\n"),
        "{}",
        out.stdout
    );
}

/// A symbolic link on any planned path of `--host all`: exit 5, nothing written anywhere.
#[cfg(unix)]
#[test]
fn all_symlink_on_a_planned_path_writes_nothing() {
    for link in [
        "AGENTS.md",
        "GEMINI.md",
        plumb_core::plugin::AGENTS_SKILL_FILE,
        ".cursor/mcp.json",
        ".github/hooks/plumb.json",
    ] {
        let (_d, p) = example_project();
        let target = p.join("elsewhere.txt");
        std::fs::write(&target, "outside\n").unwrap();
        if let Some(parent) = std::path::Path::new(link).parent() {
            std::fs::create_dir_all(p.join(parent)).unwrap();
        }
        std::os::unix::fs::symlink(&target, p.join(link)).unwrap();
        let before = tree(&p);
        let out = run(&p, &["--root", "kb", "plugin", "--host", "all"]);
        assert_eq!(out.code, 5, "{link}: {}", out.stdout);
        assert!(
            out.stdout.contains(&format!(
                "`{link}` is a symbolic link; plumb does not write through links"
            )),
            "{link}: {}",
            out.stdout
        );
        assert_eq!(tree(&p), before, "{link}: nothing written");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "outside\n");
    }
}

/// 006 FR-007, FR-007a (was 005's refusal): a corpus root at the project directory whose
/// schema includes `**/*.md`: `--host all` writes the blocks into `AGENTS.md` and `GEMINI.md`
/// (dot directories are excluded), not refused, frontmatter kept; both files hold only the
/// block, so they are plumb-owned and validation stays clean.
#[test]
fn all_pointer_in_corpus_writes_the_blocks() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().canonicalize().unwrap();
    std::fs::write(p.join("plumb.toml"), schema_including_instruction_files()).unwrap();
    let agents = "---\nid: agent-agents\ntype: instructions\ntitle: Agent instructions\n---\n# Agent instructions\n";
    std::fs::write(p.join("AGENTS.md"), agents).unwrap();
    let out = run(&p, &["plugin", "--host", "all"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.contains("written AGENTS.md (plumb's block)"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("written GEMINI.md (plumb's block)"),
        "{}",
        out.stdout
    );
    let after = std::fs::read_to_string(p.join("AGENTS.md")).unwrap();
    assert!(
        after.starts_with(&format!("{agents}\n<!-- >>> plumb ")),
        "{after}"
    );
    let v = run(&p, &["validate"]);
    assert_eq!(v.code, 0, "{}", v.stdout);
}

/// `--host all` is byte-identical across runs on fresh projects (files, stdout, exit code), in
/// both formats, writing and checking.
#[test]
fn all_is_byte_identical_across_runs() {
    for args in [
        &["--root", "kb", "plugin", "--host", "all"][..],
        &[
            "--root", "kb", "--format", "json", "plugin", "--host", "all",
        ],
        &["--root", "kb", "plugin", "--host", "all", "--check"],
    ] {
        let once = || {
            let (_d, p) = example_project();
            let out = run(&p, args);
            (out.code, out.stdout, out.stderr, tree(&p))
        };
        let first = once();
        assert!(!first.1.is_empty());
        assert_eq!(once(), first, "{args:?}");
        assert_eq!(once(), first, "{args:?}");
    }
}
