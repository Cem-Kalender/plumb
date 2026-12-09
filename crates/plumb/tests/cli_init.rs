//! `plumb init` (009 US1; spec FR-002–FR-010, the Edge Cases; contracts/cli.md,
//! contracts/draft-toml.md). Fixture: `tests/fixtures/agent-ready/` (synthetic). Every expected
//! draft and output is written by hand from the contracts; the files git cannot hold (ignored
//! files, symbolic links, odd folder names) are created here in a temporary copy.

mod common;

use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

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

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
    assert!(p.is_file(), "{rel} was not created");
}

/// A copy of `repo/` with the files git cannot hold: ignored files, the ignored dot folder and
/// (Unix) the two symbolic links.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/repo"), dir.path());
    let d = dir.path();
    write(d, "build/out.md", "# Generated\n");
    write(d, "docs/scratch.md", "# Scratch\n");
    write(d, "docs/guides/wip.draft.md", "# Work in progress\n");
    write(d, ".venv/lib/readme.md", "# Vendored\n");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("overview.md", d.join("docs/link-to-overview.md")).unwrap();
        std::os::unix::fs::symlink("guides", d.join("docs/linked-guides")).unwrap();
        assert!(d.join("docs/link-to-overview.md").is_symlink());
        assert!(d.join("docs/linked-guides").is_symlink());
    }
    dir
}

fn variant(name: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/variants").join(name), dir.path());
    dir
}

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

fn expected(rel: &str) -> String {
    std::fs::read_to_string(fixture_dir("agent-ready/expected").join(rel)).unwrap()
}

/// The repository fixture's symbolic links exist on Unix only (`repo()`); elsewhere every
/// expectation is the same without their `exclude` and `skipped` entries.
const LINKS: [&str; 2] = ["docs/link-to-overview.md", "docs/linked-guides"];

fn without_links(s: &str) -> String {
    if cfg!(unix) {
        return s.to_string();
    }
    s.replace("\"docs/link-to-overview.md\", ", "")
        .replace("\"docs/linked-guides/**\", ", "")
        .lines()
        .filter(|l| !LINKS.iter().any(|k| l.contains(k)))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

// ---- The fixed texts of contracts/draft-toml.md --------------------------------------------

const HEADER: &str = "# Draft written by `plumb init`. Decide every `draft` entry, edit the table, then delete the\n# `draft` line. `plumb validate` lists the open ones; `plumb skill onboard` has the steps.\nschema_version = 1\n";
const CORPUS_Q: &str = "Confirm the scope: exclude vendored and throw-away files; list files another tool generates in [corpus] generated (read, never written by plumb); keep the knowledge to keep consistent.";
const TYPE_Q: &str = "Say what these documents are and when to use this type; rename, merge with another type, or exclude the folder.";
const FIELD_Q: &str = "Say what this field records.";
const REF_TYPES: &str = "\n[ref_types.requires]\ndescription = \"The source depends on the target.\"\ndraft = \"Keep, rename or replace; hard means a change in the target may require changing the source.\"\nclass = \"hard\"\n\n[ref_types.see-also]\ndescription = \"Related reading.\"\ndraft = \"Keep, rename or replace; soft references never make anything stale.\"\nclass = \"soft\"\n";
const NEXT: &str = "next: plumb validate\nnext: plumb status\nnext: plumb skill onboard\n";

fn corpus(exclude: &[&str], question: &str) -> String {
    let mut ex = vec!["\"**/.*/**\"".to_string(), "\"**/.*\"".to_string()];
    ex.extend(exclude.iter().map(|e| format!("\"{e}\"")));
    format!(
        "\n[corpus]\ninclude = [\"**/*.md\"]\nexclude = [{}]\ndraft = \"{question}\"\n",
        ex.join(", ")
    )
}

fn title(t: &str) -> String {
    format!(
        "[doc_types.{t}.fields.title]\ndescription = \"Title; `plumb adopt` takes it from the first heading.\"\nrequired = true\nkind = \"string\"\n"
    )
}

/// An inferred field table (`key` as written in the table name).
fn field(t: &str, key: &str, found: &str, kind: &str, kinds: Option<&str>) -> String {
    let q = match kinds {
        Some(k) => format!("{FIELD_Q} Kinds found: {k}."),
        None => FIELD_Q.to_string(),
    };
    format!(
        "[doc_types.{t}.fields.{key}]\ndescription = \"Frontmatter key found in {found}.\"\ndraft = \"{q}\"\nrequired = false\nkind = \"{kind}\"\n"
    )
}

/// A folder or root type table with its fields (already rendered, in byte order with `title`).
fn doc_type(t: &str, description: &str, draft: &str, dir: &str, fields: &[String]) -> String {
    format!(
        "\n[doc_types.{t}]\ndescription = \"{description}\"\ndraft = \"{draft}\"\nid_prefix = \"{t}\"\ndir = \"{dir}\"\n{}",
        fields.concat()
    )
}

fn instructions(n: &str) -> String {
    doc_type(
        "instructions",
        &format!("Agent instruction files (CLAUDE.md, AGENTS.md, GEMINI.md) in any folder ({n})."),
        "Confirm: instruction files point agents to the documents they must read.",
        ".",
        &[title("instructions")],
    )
}

fn fallback_doc() -> String {
    doc_type(
        "doc",
        "Documents of this repository; plumb new creates them in `docs`.",
        "No markdown documents yet: say which kinds of documents this repository will hold, and add one type per kind.",
        "docs",
        &[title("doc")],
    )
}

// ---- The repository fixture ---------------------------------------------------------------

const REPO_TEXT: &str = "wrote plumb.toml: 6 document types, 12 draft entries to decide
  instructions  .  3 files  plumb adopt instructions '**/CLAUDE.md' '**/AGENTS.md'
  billing  services/billing  3 files  plumb adopt billing 'services/billing/**/*.md'
  decisions  docs/decisions  4 files  plumb adopt decisions 'docs/decisions/**/*.md'
  doc  .  1 file  plumb adopt doc '*.md'
  docs  docs  1 file  plumb adopt docs 'docs/*.md'
  guides  docs/guides  3 files  plumb adopt guides 'docs/guides/**/*.md'
  exclude **/.*/**
  exclude **/.*
  exclude build/**
  exclude docs/guides/wip.draft.md
  exclude docs/link-to-overview.md
  exclude docs/linked-guides/**
  exclude docs/scratch.md
  skipped docs/link-to-overview.md (symbolic link)
  skipped docs/linked-guides (symbolic link)
next: plumb validate
next: plumb status
next: plumb skill onboard
";

/// US1-2: the draft of the repository fixture, its text summary, and nothing else written.
#[test]
fn init_writes_the_draft_of_the_repository() {
    let dir = repo();
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(out.stdout, without_links(REPO_TEXT));
    assert_eq!(out.stderr, "");
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        without_links(&expected("draft.toml"))
    );
    // The draft parses and is a schema like any other.
    plumb_core::schema::parse_schema(&without_links(&expected("draft.toml"))).unwrap();
}

#[test]
fn init_json_of_the_repository() {
    let dir = repo();
    let out = plumb(&["init", "--format", "json"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let group = |t: &str, d: &str, n: u64, cut: bool, adopt: &str| json!({"type_name": t, "dir": d, "files": n, "cut": cut, "adopt": adopt});
    let unix = cfg!(unix);
    let link_excludes: Vec<&str> = if unix {
        vec!["docs/link-to-overview.md", "docs/linked-guides/**"]
    } else {
        vec![]
    };
    let mut excluded = vec!["**/.*/**", "**/.*", "build/**", "docs/guides/wip.draft.md"];
    excluded.extend(link_excludes);
    excluded.push("docs/scratch.md");
    let skipped: Vec<&str> = if unix { LINKS.to_vec() } else { vec![] };
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "init",
            "complete": true,
            "result": {
                "path": "plumb.toml",
                "groups": [
                    group("instructions", ".", 3, false, "plumb adopt instructions '**/CLAUDE.md' '**/AGENTS.md'"),
                    group("billing", "services/billing", 3, true, "plumb adopt billing 'services/billing/**/*.md'"),
                    group("decisions", "docs/decisions", 4, true, "plumb adopt decisions 'docs/decisions/**/*.md'"),
                    group("doc", ".", 1, false, "plumb adopt doc '*.md'"),
                    group("docs", "docs", 1, false, "plumb adopt docs 'docs/*.md'"),
                    group("guides", "docs/guides", 3, true, "plumb adopt guides 'docs/guides/**/*.md'"),
                ],
                "excluded": excluded,
                "drafts": 12,
                "skipped": skipped,
                "unparsed": [],
                "next": ["plumb validate", "plumb status", "plumb skill onboard"],
                "text": null,
                "refused": null
            },
            "errors": []
        })
    );
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        without_links(&expected("draft.toml"))
    );
}

/// US1-3: `plumb validate` after `init` lists every draft entry (`schema.draft`) and every file
/// without an ID; nothing below the skipped symbolic links or in ignored paths is reported.
#[test]
fn validate_after_init() {
    let dir = repo();
    assert_eq!(plumb(&["init"], dir.path()).code, 0);
    let out = plumb(&["validate"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        without_links(&expected("validate-after-init.txt"))
    );
}

/// FR-002, FR-006, FR-051: gitignore semantics: an ignored directory (`build/**`), an ignored
/// single file, a pattern (`*.draft.md`) and its nested `!` negation; a `.gitignore` in a
/// parent of the root has no effect.
#[test]
fn gitignore_rules_inside_the_root_only() {
    let parent = tempfile::tempdir().unwrap();
    write(parent.path(), ".gitignore", "*.md\nrepo/docs/\n");
    let root = parent.path().join("repo");
    copy_dir(&fixture_dir("agent-ready/repo"), &root);
    write(&root, "build/out.md", "# Generated\n");
    write(&root, "docs/scratch.md", "# Scratch\n");
    write(&root, "docs/guides/wip.draft.md", "# Work in progress\n");
    let out = plumb(&["init", "--format", "json"], &root);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let r = &json_of(&out)["result"];
    assert_eq!(
        r["excluded"],
        json!([
            "**/.*/**",
            "**/.*",
            "build/**",
            "docs/guides/wip.draft.md",
            "docs/scratch.md"
        ])
    );
    // `published.draft.md` is re-included by the nested negation: guides has 3 files.
    assert_eq!(
        r["groups"][5],
        json!({"type_name": "guides", "dir": "docs/guides", "files": 3, "cut": true, "adopt": "plumb adopt guides 'docs/guides/**/*.md'"})
    );
    assert_eq!(r["groups"][4]["files"], 1);
}

/// FR-008, US1-6: the refusals and the cases that are not refused.
#[test]
fn init_exists() {
    // The target file exists.
    let dir = variant("claude-only");
    write(dir.path(), "plumb.toml", "# mine\n");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "plumb init: refused (init-exists): `plumb.toml` already exists; nothing written. Edit it, or delete it and run `plumb init` again.\n"
    );
    assert_eq!(read(dir.path(), "plumb.toml"), "# mine\n");

    // A parent has plumb.toml, neither --root nor --out: refused, naming that file.
    let parent = tempfile::tempdir().unwrap();
    write(parent.path(), "plumb.toml", "# parent\n");
    let sub = parent.path().join("sub");
    copy_dir(&fixture_dir("agent-ready/variants/claude-only"), &sub);
    let out = plumb(&["init"], &sub);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "plumb init: refused (init-exists): `../plumb.toml` already exists in a parent of the working directory, so this directory belongs to that corpus; nothing written. To start a separate corpus here, run `plumb init --root .`.\n"
    );
    assert!(!sub.join("plumb.toml").exists());

    // JSON: the refusal is `result.refused`, with `errors` empty.
    let out = plumb(&["init", "--format", "json"], &sub);
    assert_eq!(out.code, 1);
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "init",
            "complete": true,
            "result": {
                "path": "plumb.toml",
                "groups": [],
                "excluded": [],
                "drafts": 0,
                "skipped": [],
                "unparsed": [],
                "next": [],
                "text": null,
                "refused": {
                    "kind": "init-exists",
                    "path": "../plumb.toml",
                    "message": "`../plumb.toml` already exists in a parent of the working directory, so this directory belongs to that corpus; nothing written. To start a separate corpus here, run `plumb init --root .`."
                }
            },
            "errors": []
        })
    );

    // --root <parent>: the target exists.
    let out = plumb(&["init", "--root", ".."], &sub);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "plumb init: refused (init-exists): `../plumb.toml` already exists; nothing written. Edit it, or delete it and run `plumb init` again.\n"
    );
    assert_eq!(read(parent.path(), "plumb.toml"), "# parent\n");

    // --out <new file> under a parent corpus: written.
    let out = plumb(&["init", "--out", "draft.toml"], &sub);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout
            .starts_with("wrote draft.toml: 2 document types, 5 draft entries to decide\n"),
        "{}",
        out.stdout
    );
    assert!(sub.join("draft.toml").is_file());

    // --root . under a parent corpus: written.
    let out = plumb(&["init", "--root", "."], &sub);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stdout.starts_with("wrote plumb.toml: "),
        "{}",
        out.stdout
    );
    assert_eq!(read(&sub, "plumb.toml"), read(&sub, "draft.toml"));

    // --out - never refuses.
    let out = plumb(&["init", "--out", "-"], &sub);
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, read(&sub, "plumb.toml"));
}

/// FR-008: `--out -` writes the draft to stdout only; in text mode the skipped and unparsed
/// lines go to stderr; with JSON the draft is `result.text`.
#[test]
fn out_dash() {
    let dir = repo();
    let out = plumb(&["init", "--out", "-"], dir.path());
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, without_links(&expected("draft.toml")));
    assert_eq!(
        out.stderr,
        without_links(
            "  skipped docs/link-to-overview.md (symbolic link)\n  skipped docs/linked-guides (symbolic link)\n"
        )
    );
    assert!(!dir.path().join("plumb.toml").exists());

    let out = plumb(&["init", "--out", "-", "--format", "json"], dir.path());
    assert_eq!(out.code, 0);
    let v = json_of(&out);
    assert_eq!(v["result"]["path"], "-");
    assert_eq!(v["result"]["text"], without_links(&expected("draft.toml")));
    assert_eq!(v["result"]["drafts"], 12);
    assert!(!dir.path().join("plumb.toml").exists());
}

/// FR-002: `--depth` below 1 is a usage error; a `--root` that does not exist is exit 5.
#[test]
fn depth_and_root_errors() {
    let dir = variant("claude-only");
    let out = plumb(&["init", "--depth", "0"], dir.path());
    assert_eq!(out.code, 2, "{}", out.stderr);
    let out = plumb(&["init", "--root", "missing"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(
        out.stdout.starts_with(
            "error (input): missing: --root `missing` is not a directory; pass --root an existing directory (relative to the working directory, or absolute)"
        ),
        "{}",
        out.stdout
    );
    assert!(!dir.path().join("missing").exists());
    let out = plumb(
        &["init", "--root", "missing", "--format", "json"],
        dir.path(),
    );
    assert_eq!(out.code, 5);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"], Value::Null);
    assert_eq!(v["errors"][0]["kind"], "input");
}

/// `--depth 1` cuts every group at its first segment.
#[test]
fn depth_one() {
    let dir = variant("collisions");
    let out = plumb(&["init", "--depth", "1"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 4 document types, 7 draft entries to decide
  instructions  .  0 files
  a  a  1 file  plumb adopt a 'a/**/*.md'
  a-notes  a-notes  1 file  plumb adopt a-notes 'a-notes/**/*.md'
  b  b  1 file  plumb adopt b 'b/**/*.md'
  exclude **/.*/**
  exclude **/.*
{NEXT}"
        )
    );
}

/// Edge case: a non-UTF-8 byte in a markdown body is an input error (exit 5); the draft is still
/// written and the run is not complete.
#[test]
fn non_utf8_content_is_exit_5() {
    let dir = variant("claude-only");
    std::fs::create_dir_all(dir.path().join("notes")).unwrap();
    std::fs::write(
        dir.path().join("notes/bad.md"),
        b"# Bad\n\nbyte \xff here\n",
    )
    .unwrap();
    let out = plumb(&["init", "--format", "json"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(
        v["errors"],
        json!([{"kind": "input", "path": "notes/bad.md", "line": null, "key": null, "code": null, "message": "file content is not valid UTF-8", "cwd": null, "resolved": null}])
    );
    assert!(dir.path().join("plumb.toml").is_file());
}

/// Edge case: an unreadable file is exit 5 (draft written, not complete).
#[cfg(unix)]
#[test]
fn unreadable_file_is_exit_5() {
    use std::os::unix::fs::PermissionsExt;
    let dir = variant("claude-only");
    write(dir.path(), "notes/locked.md", "# Locked\n");
    let p = dir.path().join("notes/locked.md");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&p).is_ok() {
        return; // running as root: nothing is unreadable
    }
    let out = plumb(&["init"], dir.path());
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(out.code, 5, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("error (input): notes/locked.md: cannot read file: permission denied"),
        "{}",
        out.stdout
    );
    assert!(dir.path().join("plumb.toml").is_file());
}

/// Edge case (Linux only): a non-UTF-8 path is exit 5.
#[cfg(target_os = "linux")]
#[test]
fn non_utf8_path_is_exit_5() {
    use std::os::unix::ffi::OsStrExt;
    let dir = variant("claude-only");
    let name = std::ffi::OsStr::from_bytes(b"bad\xffname.md");
    std::fs::write(dir.path().join(name), "# Bad name\n").unwrap();
    let out = plumb(&["init", "--format", "json"], dir.path());
    assert_eq!(out.code, 5, "{}", out.stdout);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(v["errors"][0]["message"], "path is not valid UTF-8");
}

// ---- Edge cases from variants/ -------------------------------------------------------------

/// Edge case: no markdown at all: `instructions` (0 files) and the fallback `doc`.
#[test]
fn no_markdown() {
    let dir = variant("no-markdown");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 2 document types, 5 draft entries to decide
  instructions  .  0 files
  doc  docs  0 files
  exclude **/.*/**
  exclude **/.*
{NEXT}"
        )
    );
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&[], CORPUS_Q),
            fallback_doc(),
            instructions("0 files")
        )
    );
    // The draft is valid: validate reports the draft entries only.
    let out = plumb(&["validate"], dir.path());
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .ends_with("plumb validate: 5 findings in 0 files\n"),
        "{}",
        out.stdout
    );
}

/// Edge case: markdown only in a dot folder and an ignored folder: as with no markdown, with the
/// exclusions listed (the dot folder is not listed again).
#[test]
fn markdown_only_in_ignored_or_dot_folders() {
    let dir = variant("ignored-only");
    write(dir.path(), "generated/out.md", "# Generated\n");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&["generated/**"], CORPUS_Q),
            fallback_doc(),
            instructions("0 files")
        )
    );
}

/// Edge case: only `CLAUDE.md`: `instructions` (1 file) and the fallback `doc`.
#[test]
fn only_claude_md() {
    let dir = variant("claude-only");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&[], CORPUS_Q),
            fallback_doc(),
            instructions("1 file")
        )
    );
}

/// Edge case: `CLAUDE.md` is a symbolic link to `AGENTS.md`: skipped, excluded as its path, and
/// not an instruction file found: the adopt command names `AGENTS.md` only.
#[cfg(unix)]
#[test]
fn claude_md_symlinked_to_agents_md() {
    let dir = variant("claude-symlink");
    std::os::unix::fs::symlink("AGENTS.md", dir.path().join("CLAUDE.md")).unwrap();
    let out = plumb(&["init", "--format", "json"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let r = &json_of(&out)["result"];
    assert_eq!(r["skipped"], json!(["CLAUDE.md"]));
    assert_eq!(r["excluded"], json!(["**/.*/**", "**/.*", "CLAUDE.md"]));
    assert_eq!(
        r["groups"][0],
        json!({"type_name": "instructions", "dir": ".", "files": 1, "cut": false, "adopt": "plumb adopt instructions '**/AGENTS.md'"})
    );
    // validate reports nothing for the link.
    let out = plumb(&["validate"], dir.path());
    assert!(!out.stdout.contains("CLAUDE.md:"), "{}", out.stdout);
}

/// Edge case: malformed frontmatter: the draft is written, the file is `unparsed`, its keys are
/// not counted, `complete: false`, exit 1; with `--out -` in text mode the line goes to stderr.
#[test]
fn malformed_frontmatter() {
    let dir = variant("malformed");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 2 document types, 6 draft entries to decide
  instructions  .  0 files
  notes  notes  2 files  plumb adopt notes 'notes/*.md'
  exclude **/.*/**
  exclude **/.*
  unparsed notes/bad.md (frontmatter cannot be parsed)
{NEXT}"
        )
    );
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&[], CORPUS_Q),
            instructions("0 files"),
            doc_type(
                "notes",
                "Markdown files in `notes` (2 files).",
                TYPE_Q,
                "notes",
                &[
                    field("notes", "owner", "1 of 2 files", "string", None),
                    title("notes")
                ]
            ),
        )
    );
    let out = plumb(&["init", "--out", "-", "--format", "json"], dir.path());
    assert_eq!(out.code, 1);
    let v = json_of(&out);
    assert_eq!(v["complete"], false);
    assert_eq!(v["result"]["unparsed"], json!(["notes/bad.md"]));
    assert_eq!(v["errors"], json!([]));
    let out = plumb(&["init", "--out", "-"], dir.path());
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stderr,
        "  unparsed notes/bad.md (frontmatter cannot be parsed)\n"
    );
    assert!(out.stdout.starts_with(HEADER));
}

/// FR-004: mixed kinds name the kinds found; nulls are ignored for the kind but counted; a date
/// key with a `TBD` value is a string (a date plus other scalars is not mixed); an empty list is
/// a list of strings.
#[test]
fn mixed_kinds_and_nulls() {
    let dir = variant("mixed-kinds");
    assert_eq!(plumb(&["init"], dir.path()).code, 0);
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&[], CORPUS_Q),
            instructions("0 files"),
            doc_type(
                "items",
                "Markdown files in `items` (3 files).",
                TYPE_Q,
                "items",
                &[
                    field("items", "due", "2 of 3 files", "string", None),
                    field("items", "note", "2 of 3 files", "string", None),
                    field("items", "released", "3 of 3 files", "date", None),
                    field(
                        "items",
                        "size",
                        "3 of 3 files",
                        "string",
                        Some("string-list, scalar, other")
                    ),
                    field("items", "tags", "3 of 3 files", "string-list", None),
                    title("items")
                ]
            ),
        )
    );
}

/// Edge case: `id` and `refs` from another tool are never fields; the `[corpus]` question names
/// the files.
#[test]
fn foreign_id_and_refs() {
    let dir = variant("foreign-keys");
    assert_eq!(plumb(&["init"], dir.path()).code, 0);
    let q = format!(
        "{CORPUS_Q} Files that use refs, which plumb reads as references: pages/a.md. Files that already have an id from another tool (adopt skips them; an id without the type's prefix is an id.format finding): pages/a.md, pages/b.md."
    );
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{REF_TYPES}",
            corpus(&[], &q),
            instructions("0 files"),
            doc_type(
                "pages",
                "Markdown files in `pages` (2 files).",
                TYPE_Q,
                "pages",
                &[
                    field("pages", "owner", "1 of 2 files", "string", None),
                    title("pages")
                ]
            ),
        )
    );
}

/// FR-003: `doc` and `instructions` are reserved: folders with those names get `-2`.
#[test]
fn reserved_names() {
    let dir = variant("reserved");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 4 document types, 7 draft entries to decide
  instructions  .  0 files
  doc  .  1 file  plumb adopt doc '*.md'
  doc-2  doc  1 file  plumb adopt doc-2 'doc/*.md'
  instructions-2  instructions  1 file  plumb adopt instructions-2 'instructions/*.md'
  exclude **/.*/**
  exclude **/.*
{NEXT}"
        )
    );
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{}{}{REF_TYPES}",
            corpus(&[], CORPUS_Q),
            doc_type(
                "doc",
                "Markdown files in the repository root (1 file).",
                TYPE_Q,
                ".",
                &[title("doc")]
            ),
            doc_type(
                "doc-2",
                "Markdown files in `doc` (1 file).",
                TYPE_Q,
                "doc",
                &[title("doc-2")]
            ),
            instructions("0 files"),
            doc_type(
                "instructions-2",
                "Markdown files in `instructions` (1 file).",
                TYPE_Q,
                "instructions",
                &[title("instructions-2")]
            ),
        )
    );
}

/// FR-003: colliding names use the whole-path slug; a name that still collides with any final
/// name gets `-2` in path order (`a-notes` sorts before `a/notes`).
#[test]
fn colliding_names() {
    let dir = variant("collisions");
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 4 document types, 7 draft entries to decide
  instructions  .  0 files
  a-notes  a-notes  1 file  plumb adopt a-notes 'a-notes/*.md'
  a-notes-2  a/notes  1 file  plumb adopt a-notes-2 'a/notes/**/*.md'
  b-notes  b/notes  1 file  plumb adopt b-notes 'b/notes/**/*.md'
  exclude **/.*/**
  exclude **/.*
{NEXT}"
        )
    );
    let draft = read(dir.path(), "plumb.toml");
    assert!(draft.contains(&doc_type(
        "a-notes-2",
        "Markdown files in `a/notes` and below (1 file).",
        TYPE_Q,
        "a/notes",
        &[title("a-notes-2")]
    )));
}

/// FR-003, FR-006, FR-009: folder names with `'`, `[a]`, `{b}`; a key that is not a bare TOML
/// key; an ignored folder with glob metacharacters; (Unix) folders with `:` and `\`, which are
/// excluded and named in the `[corpus]` question.
#[test]
fn odd_folder_names() {
    let dir = variant("odd-folders");
    write(dir.path(), "[gen]/x.md", "# Generated\n");
    #[cfg(unix)]
    {
        write(dir.path(), "x:y/d.md", "# Colon\n");
        write(dir.path(), "back\\slash/e.md", "# Backslash\n");
    }
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    let (exclude, question): (Vec<&str>, String) = if cfg!(unix) {
        (
            vec!["[[]gen[]]/**", "back[\\\\\\\\]slash/**", "x:y/**"],
            format!(
                "{CORPUS_Q} Folders that cannot be a type directory (they contain : or \\\\) and are excluded: back\\\\slash, x:y."
            ),
        )
    } else {
        (vec!["[[]gen[]]/**"], CORPUS_Q.to_string())
    };
    assert_eq!(
        read(dir.path(), "plumb.toml"),
        format!(
            "{HEADER}{}{}{}{}{}{REF_TYPES}",
            corpus(&exclude, &question),
            doc_type(
                "a",
                "Markdown files in `[a]` (1 file).",
                TYPE_Q,
                "[a]",
                &[
                    field("a", "\"Last Updated\"", "1 of 1 file", "date", None),
                    title("a")
                ]
            ),
            doc_type(
                "b",
                "Markdown files in `{b}` (1 file).",
                TYPE_Q,
                "{b}",
                &[title("b")]
            ),
            instructions("0 files"),
            doc_type(
                "it-s",
                "Markdown files in `it's` (1 file).",
                TYPE_Q,
                "it's",
                &[title("it-s")]
            ),
        )
    );
    // The draft parses; the quoted key is spelled the same in the finding; nothing below the
    // excluded folders is reported.
    let out = plumb(&["validate"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout.contains(
            "schema.draft: Say what this field records. [doc_types.a.fields.\"Last Updated\"]"
        ),
        "{}",
        out.stdout
    );
    for p in ["[gen]/", "x:y/", "back\\slash/"] {
        assert!(!out.stdout.contains(p), "{p}: {}", out.stdout);
    }
}

/// `tests/fixtures/agent-ready/` holds no corpus: the schema scan of plumb-core's tests skips it
/// like `schema-errors` (asserted there), and no `plumb.toml` is committed below it.
#[test]
fn fixture_has_no_plumb_toml() {
    let mut dirs = vec![fixture_dir("agent-ready")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            assert!(!p.ends_with("plumb.toml"), "{}", p.display());
            if p.is_dir() {
                dirs.push(p);
            }
        }
    }
}

/// 006 FR-006: `AGENTS.md` and `GEMINI.md` that hold only plumb's managed block (written by
/// `plumb plugin --host all` in an earlier setup) are not documents: `init` leaves them out of
/// the `instructions` count and its adopt patterns.
#[test]
fn plugin_written_instruction_files_are_not_counted() {
    let dir = variant("claude-only");
    assert_eq!(plumb(&["init"], dir.path()).code, 0);
    let out = plumb(&["plugin", "--host", "all"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(read(dir.path(), "AGENTS.md").starts_with("<!-- >>> plumb"));
    assert!(read(dir.path(), "GEMINI.md").starts_with("<!-- >>> plumb"));
    std::fs::remove_file(dir.path().join("plumb.toml")).unwrap();
    let out = plumb(&["init"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "wrote plumb.toml: 2 document types, 5 draft entries to decide
  instructions  .  1 file  plumb adopt instructions '**/CLAUDE.md'
  doc  docs  0 files
  exclude **/.*/**
  exclude **/.*
{NEXT}"
        )
    );
}
