//! `plumb adopt` (009 US2; spec FR-011–FR-014, US2-1 to US2-5; contracts/cli.md
//! "Text output", data-model.md `AdoptResult`). Every expected file and output is written by hand
//! from the spec; the small corpora are written here, the chain runs on the synthetic
//! `tests/fixtures/agent-ready/repo/` with `judgments/` applied.

mod common;

use std::path::Path;

use common::{apply_patch, fixture_dir, run_cli, shell_words};
use plumb::fs::WalkdirLister;
use serde_json::{Value, json};

fn plumb(args: &[&str], cwd: &Path) -> common::Output {
    run_cli(args, cwd, &WalkdirLister, None)
}

fn json_of(out: &common::Output) -> Value {
    serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
}

fn write(dir: &Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, text).unwrap();
}

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap()
}

/// A decided schema: `note` declares `title`, `page` does not; `slug_max_len` is 20.
const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]
exclude = ["**/.*/**", "**/.*"]

[id]
slug_max_len = 20

[doc_types.instructions]
description = "Agent instruction files."
id_prefix = "instructions"
dir = "."
[doc_types.instructions.fields.title]
description = "Title."
required = true
kind = "string"

[doc_types.note]
description = "Notes."
id_prefix = "note"
dir = "notes"
[doc_types.note.fields.owner]
description = "Owner."
required = false
kind = "string"
[doc_types.note.fields.title]
description = "Title."
required = true
kind = "string"

[doc_types.page]
description = "Pages without a title field."
id_prefix = "page"
dir = "pages"

[ref_types.requires]
description = "The source depends on the target."
class = "hard"
"#;

fn corpus(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "plumb.toml", SCHEMA);
    for (p, t) in files {
        write(dir.path(), p, t);
    }
    dir
}

// ---- Writing (FR-013, US2-1) ------------------------------------------------------------------

/// A new block, a merge into existing frontmatter, a matching `type` kept in place, titles from
/// an ATX heading (inline markup removed), a setext heading and the stem; `title` only when the
/// type declares it; every other byte unchanged.
#[test]
fn writes_ids_types_and_titles() {
    let dir = corpus(&[
        (
            "notes/new-block.md",
            "# The *first* `note` [here](x)\n\nBody.\n",
        ),
        (
            "notes/merge.md",
            "---\nowner: ops\n---\nSetext title\n============\n\nBody.\n",
        ),
        (
            "notes/kept-type.md",
            "---\nowner: ops\ntype: note\n---\n## Second level\n",
        ),
        ("notes/plain-notes.md", "Only text, no heading.\n"),
        ("pages/home.md", "# Home\n"),
    ]);
    let out = plumb(&["adopt", "note", "notes/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "notes/kept-type.md: note-kept-type
notes/merge.md: note-merge
notes/new-block.md: note-new-block
notes/plain-notes.md: note-plain-notes
adopted 4 files
"
    );
    let d = dir.path();
    assert_eq!(
        read(d, "notes/new-block.md"),
        "---\nid: note-new-block\ntype: note\ntitle: \"The first note here\"\n---\n# The *first* `note` [here](x)\n\nBody.\n"
    );
    assert_eq!(
        read(d, "notes/merge.md"),
        "---\nid: note-merge\ntype: note\ntitle: \"Setext title\"\nowner: ops\n---\nSetext title\n============\n\nBody.\n"
    );
    assert_eq!(
        read(d, "notes/kept-type.md"),
        "---\nid: note-kept-type\ntitle: \"Second level\"\nowner: ops\ntype: note\n---\n## Second level\n"
    );
    assert_eq!(
        read(d, "notes/plain-notes.md"),
        "---\nid: note-plain-notes\ntype: note\ntitle: \"plain-notes\"\n---\nOnly text, no heading.\n"
    );
    // `page` declares no `title`: only `id` and `type`.
    let out = plumb(&["adopt", "page", "pages/*.md"], d);
    assert_eq!(out.stdout, "pages/home.md: page-home\nadopted 1 file\n");
    assert_eq!(
        read(d, "pages/home.md"),
        "---\nid: page-home\ntype: page\n---\n# Home\n"
    );
}

/// FR-013: the file's line endings and byte-order mark stay as they are.
#[test]
fn crlf_and_bom_are_kept() {
    let dir = corpus(&[
        ("notes/crlf.md", "# Line endings\r\n\r\nBody.\r\n"),
        (
            "notes/bom.md",
            "\u{feff}---\r\nowner: ops\r\n---\r\n# Marked\r\n",
        ),
    ]);
    let out = plumb(&["adopt", "note", "notes/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "notes/crlf.md"),
        "---\r\nid: note-crlf\r\ntype: note\r\ntitle: \"Line endings\"\r\n---\r\n# Line endings\r\n\r\nBody.\r\n"
    );
    assert_eq!(
        read(dir.path(), "notes/bom.md"),
        "\u{feff}---\r\nid: note-bom\r\ntype: note\r\ntitle: \"Marked\"\r\nowner: ops\r\n---\r\n# Marked\r\n"
    );
}

/// FR-013 (clarifications): `\`, `"` and control characters are escaped in the title, the rest
/// is written as it is.
#[test]
fn title_escaping() {
    let dir = corpus(&[("notes/esc.md", "# Say \"hi\" \\ to Zoë\u{7}now\n")]);
    let out = plumb(&["adopt", "note", "notes/esc.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "notes/esc.md"),
        "---\nid: note-esc\ntype: note\ntitle: \"Say \\\"hi\\\" \\\\ to Zoë\\u0007now\"\n---\n# Say \"hi\" \\ to Zoë\u{7}now\n"
    );
}

// ---- Skipping and filling in (FR-011) --------------------------------------------------------

/// Files with an ID (valid or not) are skipped and listed; a null or empty `id`, `type` or
/// `title` is filled in on its existing line; an instruction file matched by `'*.md'` is
/// skipped, and adopted by a pattern naming it.
#[test]
fn skips_and_fills_in() {
    let dir = corpus(&[
        (
            "notes/valid.md",
            "---\nid: note-valid\ntype: note\n---\n# V\n",
        ),
        ("notes/invalid.md", "---\nid: Not An Id\n---\n# I\n"),
        (
            "notes/empty.md",
            "---\nid:\ntype: \"\"\ntitle: ~\nowner: ops\n---\n# Empty values\n",
        ),
        ("notes/CLAUDE.md", "# Notes for agents\n"),
    ]);
    let out = plumb(&["adopt", "note", "notes/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "notes/CLAUDE.md: skipped (instruction file; adopt it with a pattern naming it)
notes/empty.md: note-empty
notes/invalid.md: skipped (has id Not An Id)
notes/valid.md: skipped (has id note-valid)
adopted 1 file
"
    );
    assert_eq!(
        read(dir.path(), "notes/empty.md"),
        "---\nid: note-empty\ntype: note\ntitle: \"Empty values\"\nowner: ops\n---\n# Empty values\n"
    );
    assert_eq!(read(dir.path(), "notes/CLAUDE.md"), "# Notes for agents\n");
    let out = plumb(
        &[
            "adopt",
            "instructions",
            "notes/CLAUDE.md",
            "--format",
            "json",
        ],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["adopted"],
        json!([{"path": "notes/CLAUDE.md", "id": "instructions-claude", "wrote": ["id", "type", "title"], "title": "Notes for agents"}])
    );
}

/// US2-5: a second run changes nothing; the JSON lists every file as skipped with its ID.
#[test]
fn second_run_changes_nothing() {
    let dir = corpus(&[("notes/a.md", "# A\n"), ("notes/b.md", "# B\n")]);
    assert_eq!(plumb(&["adopt", "note", "notes/*.md"], dir.path()).code, 0);
    let before = (
        read(dir.path(), "notes/a.md"),
        read(dir.path(), "notes/b.md"),
    );
    let out = plumb(
        &["adopt", "note", "notes/*.md", "--format", "json"],
        dir.path(),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out),
        json!({
            "plumb_format": 1,
            "command": "adopt",
            "complete": true,
            "result": {
                "doc_type": "note",
                "adopted": [],
                "skipped": [
                    {"path": "notes/a.md", "reason": "has-id", "id": "note-a"},
                    {"path": "notes/b.md", "reason": "has-id", "id": "note-b"}
                ],
                "refused": []
            },
            "errors": []
        })
    );
    assert_eq!(
        (
            read(dir.path(), "notes/a.md"),
            read(dir.path(), "notes/b.md")
        ),
        before
    );
    let out = plumb(&["adopt", "note", "notes/*.md"], dir.path());
    assert_eq!(
        out.stdout,
        "notes/a.md: skipped (has id note-a)\nnotes/b.md: skipped (has id note-b)\nadopted 0 files\n"
    );
}

// ---- IDs (FR-012, US2-2) ---------------------------------------------------------------------

/// Colliding stems (with each other, or with an existing ID) and a stem without an ASCII letter
/// or digit use the path slug; slugs are cut to `slug_max_len` before the collision check.
#[test]
fn path_slugs_and_cuts() {
    let dir = corpus(&[
        ("notes/setup/intro.md", "# Setup\n"),
        ("notes/deploy/intro.md", "# Deploy\n"),
        ("notes/c.md", "# C\n"),
        (
            "notes/old/c-note.md",
            "---\nid: note-c\ntype: note\ntitle: Old C\n---\n# Old C\n",
        ),
        ("notes/日本.md", "# Japan\n"),
        ("notes/a/release-notes-for-alpha.md", "# Alpha\n"),
        ("notes/b/release-notes-for-beta.md", "# Beta\n"),
    ]);
    let out = plumb(&["adopt", "note", "notes/**/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "notes/a/release-notes-for-alpha.md: note-notes-a-release
notes/b/release-notes-for-beta.md: note-notes-b-release
notes/c.md: note-notes-c
notes/deploy/intro.md: note-notes-deploy-intro
notes/old/c-note.md: skipped (has id note-c)
notes/setup/intro.md: note-notes-setup-intro
notes/日本.md: note-notes
adopted 6 files
"
    );
    // The adopted IDs are valid: validate reports no `id.*` finding.
    let out = plumb(&["validate"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// FR-012: a path slug that still collides is `adopt.collision`; an empty path slug is
/// `adopt.slug-empty`; nothing is written.
#[test]
fn collision_and_slug_empty_refuse() {
    let dir = corpus(&[
        ("notes/a_b/c.md", "# One\n"),
        ("notes/a-b/c.md", "# Two\n"),
        ("notes/fine.md", "# Fine\n"),
    ]);
    let out = plumb(&["adopt", "note", "notes/**/*.md"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "notes/a-b/c.md: adopt.collision the ID `note-notes-a-b-c` collides with `notes/a_b/c.md`; rename the file, or write its `id` by hand and run `plumb adopt` again (it skips files that have an id)
notes/a_b/c.md: adopt.collision the ID `note-notes-a-b-c` collides with `notes/a-b/c.md`; rename the file, or write its `id` by hand and run `plumb adopt` again (it skips files that have an id)
refused; nothing written
"
    );
    assert_eq!(read(dir.path(), "notes/fine.md"), "# Fine\n");

    let dir = corpus(&[("日本.md", "# Japan\n"), ("CLAUDE.md", "# C\n")]);
    let out = plumb(
        &["adopt", "instructions", "*.md", "--format", "json"],
        dir.path(),
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "doc_type": "instructions",
            "adopted": [],
            "skipped": [{"path": "CLAUDE.md", "reason": "instruction-file", "id": null}],
            "refused": [{
                "path": "日本.md",
                "kind": "adopt.slug-empty",
                "message": "neither the file name nor its path has an ASCII letter or digit to build an ID from; rename the file, or write its `id` by hand and run `plumb adopt` again (it skips files that have an id)",
                "suggestion": null
            }]
        })
    );
    assert_eq!(read(dir.path(), "日本.md"), "# Japan\n");
}

// ---- Refusals (FR-011, FR-014, US2-3) --------------------------------------------------------

/// `adopt.type-conflict`, `adopt.frontmatter` and `adopt.no-match` (with the pattern as path),
/// all listed in one run; nothing is written.
#[test]
fn refusals_write_nothing() {
    let dir = corpus(&[
        ("notes/adr.md", "---\ntype: adr\n---\n# Record\n"),
        ("notes/broken.md", "---\nowner: [unclosed\n---\n# Broken\n"),
        ("notes/fine.md", "# Fine\n"),
    ]);
    let out = plumb(&["adopt", "note", "notes/*.md", "drafts/*.md"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "drafts/*.md: adopt.no-match the pattern matches no file of the corpus (patterns are relative to the corpus root and use the `[corpus]` glob syntax: `*` does not cross `/`)
notes/adr.md: adopt.type-conflict its frontmatter has `type: adr`, not `note`; change or remove that key (another tool may have written it), or adopt the file with its own type
notes/broken.md: adopt.frontmatter the frontmatter cannot be parsed; fix it as `plumb validate` says, then run `plumb adopt` again
refused; nothing written
"
    );
    assert_eq!(read(dir.path(), "notes/fine.md"), "# Fine\n");
    let out = plumb(
        &["adopt", "note", "drafts/*.md", "--format", "json"],
        dir.path(),
    );
    assert_eq!(out.code, 1);
    assert_eq!(
        json_of(&out)["result"]["refused"],
        json!([{"path": "drafts/*.md", "kind": "adopt.no-match", "message": "the pattern matches no file of the corpus (patterns are relative to the corpus root and use the `[corpus]` glob syntax: `*` does not cross `/`)", "suggestion": null}])
    );
}

/// FR-014: an unknown type is refused like `plumb new` refuses it (`type.unknown`, the closest
/// declared type as suggestion, exit 1); a missing pattern is a usage error (exit 2).
#[test]
fn unknown_type_and_missing_pattern() {
    let dir = corpus(&[("notes/a.md", "# A\n")]);
    let out = plumb(&["adopt", "notte", "notes/*.md"], dir.path());
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "notte: type.unknown unknown document type `notte`; did you mean note?\nrefused; nothing written\n"
    );
    let out = plumb(
        &["adopt", "notte", "notes/*.md", "--format", "json"],
        dir.path(),
    );
    assert_eq!(
        json_of(&out)["result"],
        json!({
            "doc_type": "notte",
            "adopted": [],
            "skipped": [],
            "refused": [{"path": "notte", "kind": "type.unknown", "message": "unknown document type `notte`", "suggestion": "note"}]
        })
    );
    let out = plumb(&["adopt", "note"], dir.path());
    assert_eq!(out.code, 2, "{}", out.stderr);
    assert_eq!(read(dir.path(), "notes/a.md"), "# A\n");
}

/// FR-051: adopt reads the corpus below its root only: a `.gitignore` and a markdown file in a
/// parent of the root are never read or written.
#[test]
fn parent_files_are_never_read() {
    let parent = tempfile::tempdir().unwrap();
    write(parent.path(), ".gitignore", "*.md\n");
    write(parent.path(), "stray.md", "# Stray\n");
    let root = parent.path().join("kb");
    write(&root, "plumb.toml", SCHEMA);
    write(&root, "notes/a.md", "# A\n");
    let out = plumb(&["adopt", "note", "**/*.md"], &root);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stdout, "notes/a.md: note-a\nadopted 1 file\n");
    assert_eq!(read(parent.path(), "stray.md"), "# Stray\n");
}

/// Nothing below a skipped directory symlink is selected: `init` excludes it, and adopt works on
/// the corpus.
#[cfg(unix)]
#[test]
fn nothing_below_a_skipped_directory_link() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "notes/a.md", "# A\n");
    write(dir.path(), "shared/b.md", "# B\n");
    std::os::unix::fs::symlink("../shared", dir.path().join("notes/linked")).unwrap();
    assert_eq!(plumb(&["init"], dir.path()).code, 0);
    let out = plumb(&["adopt", "notes", "notes/**/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(out.stdout, "notes/a.md: notes-a\nadopted 1 file\n");
    assert_eq!(read(dir.path(), "shared/b.md"), "# B\n");
}

/// 006 FR-006: files that hold only plumb's managed block (`plumb plugin --host all` wrote them
/// before the draft) are not documents: adopt never selects them and lists them as skipped.
#[test]
fn plugin_owned_files_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/variants/claude-only"), dir.path());
    let d = dir.path();
    assert_eq!(plumb(&["init"], d).code, 0);
    assert_eq!(plumb(&["plugin", "--host", "all"], d).code, 0);
    std::fs::remove_file(d.join("plumb.toml")).unwrap();
    assert_eq!(plumb(&["init"], d).code, 0);
    let agents = read(d, "AGENTS.md");
    let out = plumb(
        &[
            "adopt",
            "instructions",
            "**/CLAUDE.md",
            "**/AGENTS.md",
            "**/GEMINI.md",
        ],
        d,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "AGENTS.md: skipped (only plumb's managed block, not a document)
CLAUDE.md: instructions-claude
GEMINI.md: skipped (only plumb's managed block, not a document)
adopted 1 file
"
    );
    assert_eq!(read(d, "AGENTS.md"), agents);
    let out = plumb(
        &["adopt", "instructions", "AGENTS.md", "--format", "json"],
        d,
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        json_of(&out)["result"]["skipped"],
        json!([{"path": "AGENTS.md", "reason": "plumb-owned", "id": null}])
    );
}

/// FR-013: a comment on a null or empty key line stays; the value goes before it.
#[test]
fn comments_on_filled_lines_are_kept() {
    let dir = corpus(&[(
        "notes/c.md",
        "---\nid:  # fill me\ntype: \"\" # the type\ntitle: ~\t# later\n---\n# Commented\n",
    )]);
    let out = plumb(&["adopt", "note", "notes/c.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "notes/c.md"),
        "---\nid: note-c  # fill me\ntype: note # the type\ntitle: \"Commented\"\t# later\n---\n# Commented\n"
    );
}

/// FR-013: a file without a trailing line break keeps every byte (no line break is added at
/// its end).
#[test]
fn no_trailing_newline() {
    let dir = corpus(&[
        ("notes/bare.md", "# Bare"),
        ("notes/fm.md", "---\nowner: ops\n---\nText only"),
    ]);
    let out = plumb(&["adopt", "note", "notes/*.md"], dir.path());
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(dir.path(), "notes/bare.md"),
        "---\nid: note-bare\ntype: note\ntitle: \"Bare\"\n---\n# Bare"
    );
    assert_eq!(
        read(dir.path(), "notes/fm.md"),
        "---\nid: note-fm\ntype: note\ntitle: \"fm\"\nowner: ops\n---\nText only"
    );
}

// ---- The US2 chain (Independent Test) --------------------------------------------------------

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

/// A copy of `repo/` with the files git cannot hold (as in `cli_init.rs`).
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
    }
    dir
}

fn judgment(name: &str) -> String {
    std::fs::read_to_string(fixture_dir("agent-ready/judgments").join(name)).unwrap()
}

const ADOPT_STEP: &str = "Next step: Give the 15 files without an ID their frontmatter: run one `plumb adopt <type> <pattern>` per document type, instruction files first. A pattern is relative to the corpus root and selects files of that type only, for example `plumb adopt <type> 'docs/new.md'` for one file or `plumb adopt <type> 'docs/*.md'` for a folder. Folders: . (3), docs (1), docs/decisions (4), docs/guides (1), docs/guides/deploy (1), docs/guides/setup (1), services/billing (1), services/billing/docs (2), services/billing/docs/internal (1).\nRun: plumb validate\n";

/// US2 Independent Test: on `repo/` with the judgments applied, every adopt command `init`
/// listed runs in its order until `status` no longer says `adopt`; then `validate` is clean.
#[test]
fn us2_chain() {
    let dir = repo();
    let d = dir.path();
    let init = plumb(&["init", "--format", "json"], d);
    assert_eq!(init.code, 0, "{}", init.stdout);
    apply_patch(d, &judgment("plumb.toml.patch"));
    apply_patch(d, &judgment("frontmatter.patch"));
    let status = plumb(&["status"], d);
    assert!(status.stdout.ends_with(ADOPT_STEP), "{}", status.stdout);

    let commands: Vec<String> = json_of(&init)["result"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|g| g["adopt"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        commands,
        [
            "plumb adopt instructions '**/CLAUDE.md' '**/AGENTS.md'",
            "plumb adopt billing 'services/billing/**/*.md'",
            "plumb adopt decisions 'docs/decisions/**/*.md'",
            "plumb adopt doc '*.md'",
            "plumb adopt docs 'docs/*.md'",
            "plumb adopt guides 'docs/guides/**/*.md'",
        ]
    );
    let mut outputs = String::new();
    for c in &commands {
        let step =
            json_of(&plumb(&["status", "--format", "json"], d))["result"]["next_step"]["kind"]
                .clone();
        assert_eq!(step, "adopt", "before `{c}`");
        let words = shell_words(c);
        let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
        let out = plumb(&args, d);
        assert_eq!(out.code, 0, "{c}: {}", out.stdout);
        outputs.push_str(&out.stdout);
    }
    assert_eq!(
        outputs,
        "AGENTS.md: instructions-agents
CLAUDE.md: instructions-claude
services/billing/AGENTS.md: instructions-services-billing-agents
adopted 3 files
services/billing/AGENTS.md: skipped (has id instructions-services-billing-agents)
services/billing/docs/api.md: billing-api
services/billing/docs/internal/limits.md: billing-limits
services/billing/docs/runbook.md: billing-runbook
adopted 3 files
docs/decisions/0001-use-markdown.md: decisions-0001-use-markdown
docs/decisions/0002-one-config-file.md: decisions-0002-one-config-file
docs/decisions/0003-report-cache.md: decisions-0003-report-cache
docs/decisions/0004-drop-xml-export.md: decisions-0004-drop-xml-export
adopted 4 files
AGENTS.md: skipped (has id instructions-agents)
CLAUDE.md: skipped (has id instructions-claude)
README.md: doc-readme
adopted 1 file
docs/overview.md: docs-overview
adopted 1 file
docs/guides/deploy/intro.md: guides-docs-guides-deploy-intro
docs/guides/published.draft.md: guides-published-draft
docs/guides/setup/intro.md: guides-docs-guides-setup-intro
adopted 3 files
"
    );
    let step =
        json_of(&plumb(&["status", "--format", "json"], d))["result"]["next_step"]["kind"].clone();
    assert_ne!(step, "adopt");
    let out = plumb(&["validate"], d);
    assert_eq!(
        out.stdout,
        std::fs::read_to_string(fixture_dir("agent-ready/expected/validate-after-adopt.txt"))
            .unwrap()
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        read(d, "docs/decisions/0003-report-cache.md"),
        "---\nid: decisions-0003-report-cache\ntype: decisions\ntitle: \"Cache rendered reports\"\nkind: adr\nstatus: proposed\ndate: 2026-03-15\n---\n# Cache rendered reports\n\nRendered reports are cached for one hour. The cache settings follow\n`docs/decisions/0002-one-config-file.md`.\n"
    );
    assert_eq!(
        read(d, "README.md"),
        "---\nid: doc-readme\ntype: doc\ntitle: \"Lantern Tools\"\n---\n# Lantern Tools\n\nLantern Tools is an invented example project. The documentation lives in `docs/`; start with\n`docs/overview.md`. Service notes are under `services/billing/docs/`.\n"
    );
}

/// US2-3 on the fixture: without `frontmatter.patch`, the foreign `type: adr` refuses the
/// decisions command and nothing is written.
#[test]
fn unpatched_foreign_type_refuses() {
    let dir = repo();
    let d = dir.path();
    assert_eq!(plumb(&["init"], d).code, 0);
    let before = read(d, "docs/decisions/0001-use-markdown.md");
    let out = plumb(&["adopt", "decisions", "docs/decisions/**/*.md"], d);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        "docs/decisions/0003-report-cache.md: adopt.type-conflict its frontmatter has `type: adr`, not `decisions`; change or remove that key (another tool may have written it), or adopt the file with its own type\nrefused; nothing written\n"
    );
    assert_eq!(read(d, "docs/decisions/0001-use-markdown.md"), before);
}

/// T026: each adopt command `init` lists selects exactly its group (run on a fresh draft each
/// time; adopt runs whether or not draft entries are open).
#[test]
fn each_listed_command_selects_its_group() {
    let groups: [(&str, &[&str]); 6] = [
        (
            "plumb adopt instructions '**/CLAUDE.md' '**/AGENTS.md'",
            &["AGENTS.md", "CLAUDE.md", "services/billing/AGENTS.md"],
        ),
        (
            "plumb adopt billing 'services/billing/**/*.md'",
            &[
                "services/billing/docs/api.md",
                "services/billing/docs/internal/limits.md",
                "services/billing/docs/runbook.md",
            ],
        ),
        (
            "plumb adopt decisions 'docs/decisions/**/*.md'",
            &[
                "docs/decisions/0001-use-markdown.md",
                "docs/decisions/0002-one-config-file.md",
                "docs/decisions/0003-report-cache.md",
                "docs/decisions/0004-drop-xml-export.md",
            ],
        ),
        ("plumb adopt doc '*.md'", &["README.md"]),
        ("plumb adopt docs 'docs/*.md'", &["docs/overview.md"]),
        (
            "plumb adopt guides 'docs/guides/**/*.md'",
            &[
                "docs/guides/deploy/intro.md",
                "docs/guides/published.draft.md",
                "docs/guides/setup/intro.md",
            ],
        ),
    ];
    for (command, files) in groups {
        let dir = repo();
        assert_eq!(plumb(&["init"], dir.path()).code, 0);
        apply_patch(dir.path(), &judgment("frontmatter.patch"));
        let words = shell_words(command);
        let mut args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
        args.extend(["--format", "json"]);
        let out = plumb(&args, dir.path());
        assert_eq!(out.code, 0, "{command}: {}", out.stdout);
        let adopted: Vec<String> = json_of(&out)["result"]["adopted"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["path"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(adopted, files, "{command}");
    }
}

/// T026: the commands for folder names with `'`, `[a]` and `{b}` run and select exactly their
/// group.
#[test]
fn odd_folder_commands_select_their_group() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/variants/odd-folders"), dir.path());
    let init = plumb(&["init", "--format", "json"], dir.path());
    assert_eq!(init.code, 0, "{}", init.stdout);
    let groups = json_of(&init)["result"]["groups"].clone();
    let listed: Vec<(String, Value)> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["type_name"].as_str().unwrap().to_string(),
                g["adopt"].clone(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("instructions".to_string(), Value::Null),
            ("a".to_string(), json!("plumb adopt a '[[]a[]]/*.md'")),
            ("b".to_string(), json!("plumb adopt b '[{]b[}]/*.md'")),
            (
                "it-s".to_string(),
                json!("plumb adopt it-s 'it'\\''s/*.md'")
            ),
        ]
    );
    for (command, file) in [
        ("plumb adopt a '[[]a[]]/*.md'", "[a]/b.md"),
        ("plumb adopt b '[{]b[}]/*.md'", "{b}/c.md"),
        ("plumb adopt it-s 'it'\\''s/*.md'", "it's/a.md"),
    ] {
        let words = shell_words(command);
        let mut args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
        args.extend(["--format", "json"]);
        let out = plumb(&args, dir.path());
        assert_eq!(out.code, 0, "{command}: {}", out.stdout);
        let v = json_of(&out);
        assert_eq!(v["result"]["adopted"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(v["result"]["adopted"][0]["path"], file, "{command}");
    }
}
