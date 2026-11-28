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

/// `all` selects every registered host in HostId order. With Claude Code the only host so far,
/// that is exactly the Claude Code output (the five-host golden is US5's `examples/hosts/all/`).
#[test]
fn all_selects_every_registered_host() {
    same_as_no_host(&["--host", "all"]);
    same_as_no_host(&["--host", "claude-code,all"]);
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
                "error: invalid value '{bad}' for '--host <HOST>': unknown host `{bad}`; valid hosts: claude-code, all\n"
            )),
            "{value:?}: {stderr}"
        );
    }
}
