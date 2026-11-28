//! `plumb guide [--out <path>] [--check]` through the CLI layer (T108, US8): the default and
//! explicit output paths, `--check` (exit 0 match, 1 mismatch, nothing written), schema errors
//! (exit 3), write failures (exit 5), and writes that never leave what the user named.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;

const DEFAULT: &str = ".claude/skills/plumb/SKILL.md";

/// A temporary corpus root holding the `guide/<fixture>` schema (and nothing else).
fn corpus(fixture: &str) -> (tempfile::TempDir, PathBuf) {
    let top = tempfile::tempdir().unwrap();
    let root = top.path().join("kb");
    fs::create_dir_all(&root).unwrap();
    fs::copy(
        fixture_dir(&format!("guide/{fixture}")).join("plumb.toml"),
        root.join("plumb.toml"),
    )
    .unwrap();
    (top, root)
}

fn expected(fixture: &str) -> String {
    fs::read_to_string(fixture_dir(&format!("guide/{fixture}")).join("expected-SKILL.md")).unwrap()
}

/// The root paragraph of the expected guides (default location), written by hand.
const DEFAULT_ROOT: &str = "The corpus root is `.`, relative to the project directory (the directory that contains `.claude/`). Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute).\n";

/// The expected guide with its root paragraph replaced (002 FR-031).
fn expected_with_root(fixture: &str, root_paragraph: &str) -> String {
    let text = expected(fixture);
    assert!(text.contains(DEFAULT_ROOT));
    text.replace(DEFAULT_ROOT, root_paragraph)
}

fn json(args: &[&str], cwd: &Path) -> (i32, serde_json::Value) {
    let mut full = vec!["--format", "json", "guide"];
    full.extend_from_slice(args);
    let out = run_cli(&full, cwd, &WalkdirLister, None);
    let v = serde_json::from_str(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}{}", out.stdout, out.stderr));
    (out.code, v)
}

#[test]
fn writes_default_skill_at_corpus_root() {
    let (_top, root) = corpus("example");
    fs::create_dir_all(root.join("rules")).unwrap();
    // From a subdirectory: the default path is relative to the corpus root.
    let (code, v) = json(&[], &root.join("rules"));
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["complete"], true);
    assert_eq!(v["result"]["path"], DEFAULT);
    assert_eq!(v["result"]["check"], serde_json::Value::Null);
    assert_eq!(v["errors"], serde_json::json!([]));
    assert_eq!(
        fs::read_to_string(root.join(DEFAULT)).unwrap(),
        expected("example")
    );
    // Running again rewrites the same bytes (scenario 2).
    let (code, _) = json(&[], &root);
    assert_eq!(code, 0);
    assert_eq!(
        fs::read_to_string(root.join(DEFAULT)).unwrap(),
        expected("example")
    );
}

#[test]
fn text_output_names_the_written_file() {
    let (_top, root) = corpus("example");
    let out = run_cli(&["guide"], &root, &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, format!("wrote {DEFAULT}\n"));
}

#[test]
fn check_matches_up_to_date_guidance_without_writing() {
    let (_top, root) = corpus("example");
    fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
    fs::write(root.join(DEFAULT), expected("example")).unwrap();
    let before = fs::metadata(root.join(DEFAULT))
        .unwrap()
        .modified()
        .unwrap();
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["check"], "match");
    assert_eq!(v["result"]["path"], DEFAULT);
    let after = fs::metadata(root.join(DEFAULT))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after);
    let out = run_cli(&["guide", "--check"], &root, &WalkdirLister, None);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, format!("{DEFAULT} is up to date\n"));
}

/// Scenario 3: committed guidance generated from an older schema fails the check (exit 1) and
/// is left as it is.
#[test]
fn check_reports_outdated_guidance() {
    let (_top, root) = corpus("changed");
    let committed = fixture_dir("guide/changed").join(DEFAULT);
    fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
    fs::copy(&committed, root.join(DEFAULT)).unwrap();
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["complete"], true);
    assert_eq!(v["result"]["check"], "mismatch");
    assert_eq!(
        fs::read(root.join(DEFAULT)).unwrap(),
        fs::read(&committed).unwrap()
    );
    let out = run_cli(&["guide", "--check"], &root, &WalkdirLister, None);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        format!("{DEFAULT} is out of date: run `plumb guide` to regenerate it\n")
    );
}

#[test]
fn check_of_missing_guidance_is_a_mismatch_and_creates_nothing() {
    let (_top, root) = corpus("example");
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["check"], "mismatch");
    assert!(!root.join(".claude").exists());
}

/// `--out` is relative to the working directory; the result path is corpus-relative.
#[test]
fn explicit_out_inside_the_corpus() {
    let (_top, root) = corpus("example");
    fs::create_dir_all(root.join("rules")).unwrap();
    let (code, v) = json(&["--out", "agents/plumb.md"], &root.join("rules"));
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["path"], "rules/agents/plumb.md");
    // Outside any `.claude` directory: the root relative to the guide file's directory.
    assert_eq!(
        fs::read_to_string(root.join("rules/agents/plumb.md")).unwrap(),
        expected_with_root(
            "example",
            "The corpus root is `../..`, relative to the directory that contains this file. Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute); from this file's directory, that is `plumb --root ../.. <command>`.\n"
        )
    );
    assert!(!root.join(".claude").exists());
    let out = run_cli(
        &["guide", "--check", "--out", "agents/plumb.md"],
        &root.join("rules"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    fs::write(root.join("rules/agents/plumb.md"), "old\n").unwrap();
    let out = run_cli(
        &["guide", "--check", "--out", "agents/plumb.md"],
        &root.join("rules"),
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "rules/agents/plumb.md is out of date: run `plumb guide --out agents/plumb.md` to regenerate it\n"
    );
}

/// An explicit `--out` may leave the corpus root (e.g. the repository's `.claude/` when the
/// corpus is a subdirectory); the result path is then relative to the root, with `..`.
#[test]
fn explicit_out_outside_the_corpus() {
    let (top, root) = corpus("example");
    let (code, v) = json(&["--out", "../.claude/skills/plumb/SKILL.md"], &root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["path"], "../.claude/skills/plumb/SKILL.md");
    assert_eq!(
        fs::read_to_string(top.path().join(DEFAULT)).unwrap(),
        expected_with_root("example", KB_ROOT)
    );
    assert!(!root.join(".claude").exists());
}

/// The guide names the corpus root `kb` relative to the project directory (FR-031).
const KB_ROOT: &str = "The corpus root is `kb`, relative to the project directory (the directory that contains `.claude/`). Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute); from the project directory, that is `plumb --root kb <command>`.\n";

/// 002 US5 scenario 4 (T059): from a project directory above `kb/`,
/// `plumb --root kb guide --out .claude/skills/plumb/SKILL.md` writes the project's skill and
/// names `kb` as the corpus root; `--check` from there matches it, and from the corpus root the
/// default guide (root `.`) is a different file.
#[test]
fn guide_for_the_project_directory_names_the_corpus_root() {
    let (top, _root) = corpus("example");
    let project = top.path();
    let out = run_cli(
        &["--root", "kb", "guide", "--out", DEFAULT],
        project,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, format!("wrote ../{DEFAULT}\n"));
    assert_eq!(
        fs::read_to_string(project.join(DEFAULT)).unwrap(),
        expected_with_root("example", KB_ROOT)
    );
    let out = run_cli(
        &["--root", "kb", "guide", "--check", "--out", DEFAULT],
        project,
        &WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, format!("../{DEFAULT} is up to date\n"));
}

/// The default path is not named by the user: if it leads out of the corpus root through a
/// symbolic link, nothing is written (exit 5).
#[cfg(unix)]
#[test]
fn default_path_through_a_link_out_of_the_corpus_is_refused() {
    let (top, root) = corpus("example");
    let outside = top.path().join("elsewhere");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(".claude")).unwrap();
    let (code, v) = json(&[], &root);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["kind"], "input");
    assert_eq!(v["errors"][0]["path"], DEFAULT);
    assert_eq!(
        v["errors"][0]["message"],
        "the default guide path is not written: `.claude` is a symbolic link; plumb does not write through links; pass --out to choose the file"
    );
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    let text = v.to_string();
    assert!(!text.contains(top.path().to_str().unwrap()), "{text}");
}

#[test]
fn write_failure_is_an_input_error() {
    let (_top, root) = corpus("example");
    fs::write(root.join(".claude"), "a file, not a directory").unwrap();
    let (code, v) = json(&[], &root);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["path"], DEFAULT);
    assert_eq!(v["errors"][0]["kind"], "input");
    assert_eq!(v["errors"][0]["path"], DEFAULT);
    assert!(
        v["errors"][0]["message"]
            .as_str()
            .unwrap()
            .starts_with("cannot write: "),
        "{v}"
    );
}

#[test]
fn schema_error_exits_3_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("plumb.toml"), "schema_version = 1\n").unwrap();
    let (code, v) = json(&[], dir.path());
    assert_eq!(code, 3, "{v}");
    assert!(!dir.path().join(".claude").exists());
}

/// Guidance comes from the schema only: unreadable corpus content does not affect it.
#[test]
fn corpus_content_is_not_read() {
    let (_top, root) = corpus("example");
    fs::create_dir_all(root.join("rules")).unwrap();
    fs::write(root.join("rules/bad.md"), b"\xff\xfe not utf-8").unwrap();
    let (code, v) = json(&[], &root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        fs::read_to_string(root.join(DEFAULT)).unwrap(),
        expected("example")
    );
}

/// A FIFO at the guide path is never opened, for writing or for `--check` (it would block).
#[cfg(unix)]
#[test]
fn fifo_at_the_guide_path_is_an_input_error() {
    for check in [false, true] {
        let (_top, root) = corpus("example");
        fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
        let fifo = root.join(DEFAULT);
        let ok = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success();
        assert!(ok, "mkfifo");
        let (tx, rx) = std::sync::mpsc::channel();
        let cwd = root.clone();
        std::thread::spawn(move || {
            let args: &[&str] = if check {
                &["--format", "json", "guide", "--check"]
            } else {
                &["--format", "json", "guide"]
            };
            let _ = tx.send(run_cli(args, &cwd, &WalkdirLister, None));
        });
        let Ok(out) = rx.recv_timeout(std::time::Duration::from_secs(10)) else {
            // Release the blocked run (open the other end), then fail.
            let _ = fs::OpenOptions::new().read(true).write(true).open(&fifo);
            panic!("guide (check {check}) blocked on a FIFO");
        };
        assert_eq!(out.code, 5, "{}", out.stdout);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        assert_eq!(v["errors"][0]["path"], DEFAULT);
        assert_eq!(v["errors"][0]["message"], "not a regular file");
    }
}

/// An in-root link at the default path must not redirect the write (here onto plumb.toml).
#[cfg(unix)]
#[test]
fn link_at_the_default_path_inside_the_root_is_refused() {
    let (_top, root) = corpus("example");
    fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
    let schema = fs::read_to_string(root.join("plumb.toml")).unwrap();
    std::os::unix::fs::symlink(root.join("plumb.toml"), root.join(DEFAULT)).unwrap();
    let (code, v) = json(&[], &root);
    assert_eq!(code, 5, "{v}");
    assert_eq!(
        v["errors"][0]["message"],
        "the default guide path is not written: `.claude/skills/plumb/SKILL.md` is a symbolic link; plumb does not write through links; pass --out to choose the file"
    );
    assert_eq!(fs::read_to_string(root.join("plumb.toml")).unwrap(), schema);
}

/// A dangling link at the default path could point anywhere: refused like a link out.
#[cfg(unix)]
#[test]
fn dangling_link_at_the_default_path_is_refused() {
    let (top, root) = corpus("example");
    fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
    let target = top.path().join("outside.md");
    std::os::unix::fs::symlink(&target, root.join(DEFAULT)).unwrap();
    let (code, v) = json(&[], &root);
    assert_eq!(code, 5, "{v}");
    assert!(!target.exists());
}

/// 002 US7 (T080, FR-051): the committed guide with the decision rules passes `guide --check`;
/// an edited rule fails it (exit 1) and is left as it is.
#[test]
fn check_covers_the_decision_rules() {
    let (_top, root) = corpus("decision-rules");
    let committed = fs::read_to_string(fixture_dir("guide/decision-rules").join(DEFAULT)).unwrap();
    fs::create_dir_all(root.join(".claude/skills/plumb")).unwrap();
    fs::write(root.join(DEFAULT), &committed).unwrap();
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["result"]["check"], "match");
    let edited = committed.replace(
        "3. Do not revert someone else's change without the user's decision, even if it looks wrong: escalate the affected pairs instead.\n",
        "",
    );
    assert_ne!(edited, committed);
    fs::write(root.join(DEFAULT), &edited).unwrap();
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["check"], "mismatch");
    assert_eq!(fs::read_to_string(root.join(DEFAULT)).unwrap(), edited);
}

/// 003 US5 (T062): a guide written before the 003 sections is out of date: `guide --check`
/// exits 1 with `mismatch`.
#[test]
fn check_fails_on_a_guide_without_the_003_sections() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        common::fixture_dir("guide/example/plumb.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    let guide =
        std::fs::read_to_string(common::fixture_dir("guide/example/expected-SKILL.md")).unwrap();
    let (start, end) = (
        guide.find("## What plumb's results cover").unwrap(),
        guide.find("## Frontmatter").unwrap(),
    );
    let old = format!("{}{}", &guide[..start], &guide[end..]);
    let skill = dir.path().join(".claude/skills/plumb");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), &guide).unwrap();
    let out = common::run_cli(
        &["guide", "--check"],
        dir.path(),
        &plumb::fs::WalkdirLister,
        None,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    std::fs::write(skill.join("SKILL.md"), old).unwrap();
    let out = common::run_cli(
        &["--format", "json", "guide", "--check"],
        dir.path(),
        &plumb::fs::WalkdirLister,
        None,
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["check"], "mismatch");
}

/// 004 US5 (T052, FR-038): the written guide holds the fixed `plumb view` paragraph right after
/// the scripting section's field list; a guide written before it is out of date (`--check`
/// exits 1 with `mismatch`).
#[test]
fn guide_has_the_view_paragraph_and_check_covers_it() {
    const PARAGRAPH: &str = "\n\n**Seeing the whole knowledge base.** `plumb view` writes one self-contained HTML file (`plumb-view.html`, or `--out <path>`) that shows the knowledge base as a graph for the human owner: groups (folders by default) zoomed out, documents and their declared references zoomed in. It is for people, not for you: use `plumb graph --format json`, `requirements`, `impact` and `coverage` for questions. Grouping, hidden documents and hidden reference types are set in the optional `[view]` table of `plumb.toml` (`title`, `group_by`, `exclude`, `hide_ref_types`); never infer categories yourself — if the owner wants a grouping the schema does not have, propose a field.\n\n## Frontmatter\n";
    let (_top, root) = corpus("example");
    let (code, v) = json(&[], &root);
    assert_eq!(code, 0, "{v}");
    let written = fs::read_to_string(root.join(DEFAULT)).unwrap();
    assert!(
        written.contains(&format!("fix findings first.{PARAGRAPH}")),
        "{written}"
    );
    let old = written.replace(PARAGRAPH, "\n\n## Frontmatter\n");
    assert_ne!(old, written);
    fs::write(root.join(DEFAULT), &old).unwrap();
    let (code, v) = json(&["--check"], &root);
    assert_eq!(code, 1, "{v}");
    assert_eq!(v["result"]["check"], "mismatch");
    assert_eq!(fs::read_to_string(root.join(DEFAULT)).unwrap(), old);
}

/// Spec 005 research R12 (T008): the host-neutral wording of the project directory, written by
/// hand, and the Claude Code wording it replaces.
const NEUTRAL_BASE: &str = "relative to the project directory (the repository root, the directory that contains `.agents/`).";
const CLAUDE_BASE: &str =
    "relative to the project directory (the directory that contains `.claude/`).";

/// The host-neutral guide (`.agents/skills/plumb/SKILL.md`) is the Claude Code guide with only
/// the R12 wording changed; the Claude Code guide is byte-identical to today's committed one.
#[test]
fn host_neutral_guide_differs_only_in_the_r12_wording() {
    use plumb_core::guide::{Access, CorpusRoot, RootBase, generate_for};
    let schema = plumb_core::schema::parse_schema(plumb_fixtures::EXAMPLE_SCHEMA).unwrap();
    let at = |path: &str, base| CorpusRoot {
        path: path.into(),
        base,
    };
    for (root, access) in [("kb", Access::Mcp), (".", Access::Mcp), ("kb", Access::Cli)] {
        let claude = generate_for(&schema, &at(root, RootBase::ProjectDir), access);
        let neutral = generate_for(&schema, &at(root, RootBase::AgentsProjectDir), access);
        assert_eq!(claude.matches(CLAUDE_BASE).count(), 1, "{root} {access:?}");
        assert_eq!(
            neutral.matches(NEUTRAL_BASE).count(),
            1,
            "{root} {access:?}"
        );
        assert!(!neutral.contains(".claude/"), "{root} {access:?}");
        assert_eq!(
            neutral.replace(NEUTRAL_BASE, CLAUDE_BASE),
            claude,
            "{root} {access:?}"
        );
    }
    // Today's Claude Code guide: the committed project-layout example (root `kb`, MCP access)
    // and the hand-written CLI golden.
    let committed = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/claude-code/project/.claude/skills/plumb/SKILL.md"),
    )
    .unwrap();
    assert_eq!(
        generate_for(&schema, &at("kb", RootBase::ProjectDir), Access::Mcp),
        committed
    );
    let example = plumb_core::schema::parse_schema(
        &fs::read_to_string(fixture_dir("guide/example").join("plumb.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        generate_for(&example, &at(".", RootBase::ProjectDir), Access::Cli),
        expected("example")
    );
}
