//! `--cwd`, `--project-dir` and path errors (002 T009, T014; FR-029, FR-030; research R9;
//! data-model.md `InvocationContext.cwd`, `InvocationContext.project_dir`, `OutputError.cwd`,
//! `OutputError.resolved`; contracts/cli.md "Global options", contracts/output-json.md
//! "Envelope"). Every expected message and JSON document below is written by hand.

mod common;

use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use plumb::Env;
use plumb::fs::WalkdirLister;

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

/// A canonical temporary directory (no symbolic links in its path, e.g. macOS `/var`), so the
/// paths in messages are exactly the ones the test computes.
fn tmp() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap();
    (dir, path)
}

/// A project directory with the invoicing corpus in `kb/` and an empty `elsewhere/`.
fn project() -> (tempfile::TempDir, PathBuf) {
    let (dir, p) = tmp();
    copy_dir(&fixture_dir("invoicing"), &p.join("kb"));
    std::fs::create_dir_all(p.join("elsewhere")).unwrap();
    (dir, p)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

/// JSON string escaping for a path (the expected documents embed it).
fn js(p: &str) -> String {
    serde_json::to_string(p).unwrap()
}

fn top(p: &Path) -> String {
    s(p.ancestors().last().unwrap())
}

#[test]
fn no_plumb_toml_found_names_cwd_searched_dirs_and_fix() {
    let (_d, p) = tmp();
    let cwd = p.join("a/b");
    std::fs::create_dir_all(&cwd).unwrap();
    let message = format!(
        "no plumb.toml in the working directory `{}` or any of its parents (searched every directory up to `{}`); run plumb from the corpus root or a directory below it, or pass --root <dir> (relative to the working directory)",
        s(&cwd),
        top(&cwd)
    );
    // Text: one error line, exit 3.
    let out = run_cli(&["validate"], &cwd, &WalkdirLister, None);
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, format!("error (no-corpus): {message}\n"));
    // JSON: `cwd` set, `resolved` null (no root was given to resolve).
    let out = run_cli(
        &["--format", "json", "validate"],
        &cwd,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3);
    let want = format!(
        r#"{{
  "plumb_format": 1,
  "command": "validate",
  "complete": false,
  "result": null,
  "errors": [
    {{
      "kind": "no-corpus",
      "path": null,
      "line": null,
      "key": null,
      "code": null,
      "message": {},
      "cwd": {},
      "resolved": null
    }}
  ]
}}
"#,
        js(&message),
        js(&s(&cwd))
    );
    assert_eq!(out.stdout, want);
}

#[test]
fn cwd_option_replaces_the_process_working_directory() {
    let (_d, p) = project();
    // The process runs in `elsewhere/`; `--cwd` points at the corpus root.
    let process = p.join("elsewhere");
    let kb = s(&p.join("kb"));
    let out = run_cli(&["--cwd", &kb, "validate"], &process, &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, "plumb validate: no findings in 20 files\n");
    // A relative `--cwd` is relative to the process working directory.
    let out = run_cli(
        &["--cwd", "../kb/rules", "validate"],
        &process,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    // The error shows the `--cwd` directory, not the process one.
    let out = run_cli(&["--cwd", "..", "validate"], &process, &WalkdirLister, None);
    assert_eq!(out.code, 3);
    assert_eq!(
        out.stdout,
        format!(
            "error (no-corpus): no plumb.toml in the working directory `{}` or any of its parents (searched every directory up to `{}`); run plumb from the corpus root or a directory below it, or pass --root <dir> (relative to the working directory)\n",
            s(&p),
            top(&p)
        )
    );
}

#[test]
fn relative_root_resolves_against_cwd() {
    let (_d, p) = project();
    let process = p.join("elsewhere");
    let out = run_cli(
        &["--cwd", &s(&p), "--root", "kb", "validate"],
        &process,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, "plumb validate: no findings in 20 files\n");
    // A root that does not hold plumb.toml: cwd, the root as given, as resolved, and the fix.
    let out = run_cli(
        &[
            "--cwd",
            &s(&p.join("kb/rules")),
            "--root",
            "../nope",
            "--format",
            "json",
            "stale",
        ],
        &process,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3, "{}{}", out.stdout, out.stderr);
    let message = format!(
        "no plumb.toml in --root `../nope`, resolved against the working directory `{}` to `{}`; pass --root the directory that contains plumb.toml (relative to the working directory, or absolute)",
        s(&p.join("kb/rules")),
        s(&p.join("kb/nope"))
    );
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v["errors"],
        serde_json::json!([{
            "kind": "no-corpus",
            "path": null,
            "line": null,
            "key": null,
            "code": null,
            "message": message,
            "cwd": s(&p.join("kb/rules")),
            "resolved": s(&p.join("kb/nope")),
        }])
    );
}

/// Non-path errors keep 001's rule: no absolute paths, `cwd` and `resolved` null.
#[test]
fn non_path_errors_have_no_absolute_paths() {
    let (_d, p) = project();
    // Schema error (exit 3).
    std::fs::write(p.join("kb/plumb.toml"), "schema_version = 1\n").unwrap();
    let out = run_cli(
        &["--cwd", &s(&p.join("kb")), "--format", "json", "validate"],
        &p,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 3, "{}", out.stdout);
    assert!(!out.stdout.contains(&s(&p)), "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    for e in v["errors"].as_array().unwrap() {
        assert_eq!(e["kind"], "schema");
        assert_eq!(e["cwd"], serde_json::Value::Null);
        assert_eq!(e["resolved"], serde_json::Value::Null);
    }
    // Input error (malformed lock, exit 5).
    let (_d, p) = project();
    std::fs::write(p.join("kb/plumb.lock"), "not a lock\n").unwrap();
    let out = run_cli(
        &["--cwd", &s(&p.join("kb")), "--format", "json", "validate"],
        &p,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(!out.stdout.contains(&s(&p)), "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["errors"][0]["kind"], "lock");
    assert_eq!(v["errors"][0]["cwd"], serde_json::Value::Null);
    assert_eq!(v["errors"][0]["resolved"], serde_json::Value::Null);
}

// ---- hooks: --project-dir and CLAUDE_PROJECT_DIR (FR-029) ----

fn hook(args: &[&str], cwd: &Path, claude_project_dir: Option<&Path>, stdin: &str) -> String {
    let env = Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: claude_project_dir.map(Path::to_path_buf),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["hook", "claude", "post-edit"]);
    let code = plumb::run_io(full, &env, &mut stdin.as_bytes(), &mut out, &mut err);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The invoicing project with `rule-retention#period` edited (7 → 5 years) and the matching
/// post-edit input.
fn edited() -> (tempfile::TempDir, PathBuf, String) {
    let (d, p) = project();
    let file = p.join("kb/rules/retention.md");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("for 7 years", "for 5 years")).unwrap();
    let input = serde_json::json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "cwd": s(&p.join("kb/rules")),
        "tool_input": {"file_path": s(&file)},
    })
    .to_string();
    (d, p, input)
}

#[test]
fn hook_root_resolves_against_the_project_directory() {
    let (_d, p, input) = edited();
    // The agent's shell is in kb/rules; the configuration says --root kb.
    let cwd = p.join("kb/rules");
    let pd = s(&p);
    for (args, env_dir) in [
        (vec!["--project-dir", pd.as_str(), "--root", "kb"], None),
        (vec!["--root", "kb"], Some(p.as_path())),
        // --project-dir overrides CLAUDE_PROJECT_DIR.
        (
            vec!["--project-dir", pd.as_str(), "--root", "kb"],
            Some(cwd.as_path()),
        ),
    ] {
        let ctx = hook(&args, &cwd, env_dir, &input);
        assert!(ctx.contains("proc-archiving#step-1"), "{args:?}: {ctx}");
        assert!(!ctx.contains("ERROR"), "{args:?}: {ctx}");
    }
}

#[test]
fn hook_root_errors_say_what_it_was_resolved_against() {
    let (_d, p, input) = edited();
    let cwd = p.join("kb/rules");
    let fix = "pass --root the directory that contains plumb.toml (relative to the project directory, or absolute)";
    // No project directory: the working directory is used, and the error says so.
    let ctx = hook(&["--root", "kb"], &cwd, None, &input);
    assert_eq!(
        ctx,
        format!(
            "plumb: ERROR — impact could not be computed: error (no-corpus): no plumb.toml in --root `kb`, resolved against the working directory `{}` (no project directory: neither --project-dir nor CLAUDE_PROJECT_DIR is set) to `{}`; {fix}",
            s(&cwd),
            s(&cwd.join("kb"))
        )
    );
    // CLAUDE_PROJECT_DIR pointing elsewhere.
    let other = p.join("elsewhere");
    let ctx = hook(&["--root", "kb"], &cwd, Some(&other), &input);
    assert_eq!(
        ctx,
        format!(
            "plumb: ERROR — impact could not be computed: error (no-corpus): no plumb.toml in --root `kb`, resolved against the project directory `{}` (CLAUDE_PROJECT_DIR) to `{}`; {fix}",
            s(&other),
            s(&other.join("kb"))
        )
    );
    // --project-dir pointing elsewhere.
    let ctx = hook(
        &["--project-dir", &s(&other), "--root", "kb"],
        &cwd,
        None,
        &input,
    );
    assert_eq!(
        ctx,
        format!(
            "plumb: ERROR — impact could not be computed: error (no-corpus): no plumb.toml in --root `kb`, resolved against the project directory `{}` (--project-dir) to `{}`; {fix}",
            s(&other),
            s(&other.join("kb"))
        )
    );
}

/// `--project-dir` and `CLAUDE_PROJECT_DIR` do not apply outside `hook` (and `mcp`): a relative
/// root still resolves against the working directory.
#[test]
fn project_dir_is_ignored_by_other_commands() {
    let (_d, p) = project();
    let env = Env {
        cwd: p.clone(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: Some(p.join("elsewhere")),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = plumb::run(
        [
            "plumb",
            "--project-dir",
            &s(&p.join("elsewhere")),
            "--root",
            "kb",
            "validate",
        ],
        &env,
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0, "{}", String::from_utf8_lossy(&out));
}
