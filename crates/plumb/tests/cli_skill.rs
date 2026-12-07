//! `plumb skill`: list and print (009 US1; spec FR-020, FR-021, FR-023, FR-027), install and
//! `--check` (US3; FR-024, FR-025, SC-006); contracts/skills.md, contracts/cli.md. Every install
//! runs below a temporary home.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::{fixture_dir, run_cli};
use plumb::fs::WalkdirLister;
use serde_json::json;

fn plumb(args: &[&str]) -> common::Output {
    let dir = tempfile::tempdir().unwrap();
    run_cli(args, dir.path(), &WalkdirLister, None)
}

const ONBOARD_DESCRIPTION: &str = "Set up plumb in a repository: draft plumb.toml, decide the draft, give files IDs, link the documents, lock, and connect the agent. Use when a repository has markdown documentation and no plumb.toml, when plumb reports no-corpus, or when asked to set up plumb.";

const RELATE_DESCRIPTION: &str = "Connect the documents of a plumb knowledge base: declare hard or soft references, decide unlinked mentions, record what is not a link, and find gaps with coverage and the reference profile. Use when a document is new, when text names another document without a reference, after importing material, or when asked how documents relate.";

/// 010 FR-020 (contracts/cli.md "Shipped skill"): the fifth skill, after `relate`.
const DISCOVER_DESCRIPTION: &str = "Find the references the text does not state: rank candidate sections with plumb related, read both ends, judge each pair with a rubric, have an independent check confirm it, then anchor and link it or record that it is not related. Use after a document is new or changed, when asked which documents should be linked, or to find missing references across a knowledge base.";

const EDIT_DESCRIPTION: &str = "Edit the documents of a plumb knowledge base consistently: requirements before an edit, impact after it, every stale dependent updated, acknowledged or escalated, and the completion check before finishing. Use whenever you create, change, move or delete a document in a repository with plumb.toml.";

const MAINTAIN_DESCRIPTION: &str = "Maintain a plumb knowledge base: catch staleness from changes made elsewhere, change plumb.toml, rename IDs, keep the lock and record files in order, upgrade plumb, run it in CI, and show the knowledge base to people. Use for work on the knowledge base as a whole rather than on one document.";

/// FR-021, both rules (US3 adds the install check).
const PREAMBLE: &str = "This skill covers plumb's workflow. If the repository has plumb's own skill (a skill named `plumb`, written by `plumb guide` or `plumb plugin`), it is the authority on document types, fields, reference types and syntax; if not, `plumb guide --out <file outside the repository>` writes it once `plumb.toml` exists. If you read this from an installed skill file, run `plumb skill --install --check` once per session; on exit 1 run `plumb skill --install` (on exit 5, tell the user the file it names) and read the skill again.";

/// FR-023: without a name, the skills with their descriptions, in registry order; works without
/// a corpus.
#[test]
fn lists_the_skills() {
    let out = plumb(&["skill"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout,
        format!(
            "onboard  {ONBOARD_DESCRIPTION}\nrelate  {RELATE_DESCRIPTION}\ndiscover  {DISCOVER_DESCRIPTION}\nedit  {EDIT_DESCRIPTION}\nmaintain  {MAINTAIN_DESCRIPTION}\n"
        )
    );
    let out = plumb(&["skill", "--format", "json"]);
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "skill",
            "complete": true,
            "result": {
                "skills": [
                    {"name": "onboard", "description": ONBOARD_DESCRIPTION},
                    {"name": "relate", "description": RELATE_DESCRIPTION},
                    {"name": "discover", "description": DISCOVER_DESCRIPTION},
                    {"name": "edit", "description": EDIT_DESCRIPTION},
                    {"name": "maintain", "description": MAINTAIN_DESCRIPTION}
                ],
                "name": null,
                "body": null,
                "files": null,
                "check": null
            },
            "errors": []
        })
    );
}

/// FR-023: with a name, the body on stdout (text) or in `result.body` (JSON).
#[test]
fn prints_a_skill() {
    let out = plumb(&["skill", "onboard"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stderr, "");
    let body = out.stdout.clone();
    assert!(
        body.starts_with(&format!("# plumb: onboarding\n\n{PREAMBLE}\n")),
        "{body}"
    );
    let out = plumb(&["skill", "onboard", "--format", "json"]);
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "skill",
            "complete": true,
            "result": {
                "skills": null,
                "name": "onboard",
                "body": body,
                "files": null,
                "check": null
            },
            "errors": []
        })
    );
}

/// FR-020, FR-022: the onboard body covers every step, in order, and the review step is the
/// shared fragment.
#[test]
fn onboard_covers_every_step() {
    let body = plumb(&["skill", "onboard"]).stdout;
    let mut at = 0;
    for needle in [
        "`plumb init`",
        "exit 1",
        "exit 5",
        "`plumb status`",
        "`plumb validate`",
        "`id_prefix`",
        "`plumb skill relate`",
        "`[mentions] names`",
        "`[numberings]`",
        "`[mentions] path_roots`",
        "`[terms]`",
        "`.claude/**`",
        "`.agents/**`",
        "`plugin-in-corpus`",
        "`plumb adopt <type> <pattern>`",
        "instruction files first",
        "`'**/<name>'`",
        "`adopt.slug-empty`",
        "`plumb rename-id <old> <new>`",
        "`plumb mentions --review > review.jsonl` (MCP: `mentions` with `review: true`)",
        "`plumb mentions --apply review.jsonl` (MCP: `mentions_apply` with the decisions)",
        "`plumb lock`",
        "Restart",
        "`plumb plugin --project`",
        "`plumb plugin`",
        "`plumb plugin --project --host all`",
        "`plumb plugin --host`",
        "`plumb skill edit`",
        "`plumb skill maintain`",
        "`plumb skill --install`",
    ] {
        match body[at..].find(needle) {
            Some(i) => at += i + needle.len(),
            None => panic!("{needle} missing or out of order after byte {at}:\n{body}"),
        }
    }
    assert!(body.contains(ADOPT_STEP), "{body}");
}

/// The adopt step of `onboard` (US2; FR-009's pattern rule, FR-011, FR-012), as printed.
const ADOPT_STEP: &str = r#"## 4. IDs for every file

`plumb adopt <type> <pattern>` gives the files of one document type their frontmatter: `id` (the
type's `id_prefix`, a hyphen and a slug of the file name), `type` and `title` (from the first
heading). It skips files that already have an `id`, and writes nothing when it refuses a file.
Run the commands `plumb init` listed, once the draft is decided, the instruction files first:

- Use the decided type names: skip the groups whose folder you excluded, and run the command of
  a merged group with the type it was merged into.
- When unsure of a command, rebuild its patterns, relative to the repository root and in single
  quotes: `'*.md'` for the root, `'<dir>/**/*.md'` for a folder that `plumb init` cut at
  `--depth`, `'<dir>/*.md'` for any other folder, and `'**/<name>'` for each instruction file
  name. In a folder name, write each of `*?[]{}\` as a one-character class (`[*]`), and a `'`
  as `'\''`.
- An instruction file (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) is adopted only by a pattern that
  ends with its name; `'*.md'` skips it.
- On `adopt.slug-empty` or `adopt.collision`: rename the file, or write its `id` by hand, then
  run the command again (it skips files that have an `id`).
- On `adopt.type-conflict`: the file has a `type` key from another tool (the `[corpus]` draft
  entry lists these files). Rename or remove that key, then run the command again.
- Files that already have an `id` from another tool are listed in the `[corpus]` draft entry.
  Adopt skips them, so write their `type` (and `title`) by hand. An `id` without the type's
  prefix is then an `id.format` finding: give it a new ID with `plumb rename-id <old> <new>`,
  which also updates the references to it.

`plumb status` names `adopt` as the next step, with the folders that still have files without an
ID, until every file has one.

"#;

/// The JSON print carries the same body, adopt step included.
#[test]
fn json_print_has_the_adopt_step() {
    let out = plumb(&["skill", "onboard", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert!(
        v["result"]["body"].as_str().unwrap().contains(ADOPT_STEP),
        "{v}"
    );
}

/// FR-023: an unknown name is a clap usage error (stderr, exit 2, no JSON envelope).
#[test]
fn unknown_name_is_a_usage_error() {
    for args in [
        &["skill", "nothing"][..],
        &["skill", "nothing", "--format", "json"],
    ] {
        let out = plumb(args);
        assert_eq!(out.code, 2, "{args:?}");
        assert_eq!(out.stdout, "");
        assert!(out.stderr.contains("nothing"), "{}", out.stderr);
    }
}

/// FR-027: `plumb --help` names `plumb skill` as the starting point for agents.
#[test]
fn help_names_the_skill_command() {
    let out = plumb(&["--help"]);
    assert_eq!(out.code, 0);
    assert!(
        out.stdout.contains(
            "Agents: start with `plumb skill` (workflow skills; `plumb skill onboard` when the repository has no plumb.toml)."
        ),
        "{}",
        out.stdout
    );
}

/// FR-021: every body starts with its title, then the preamble, and holds no version number.
#[test]
fn bodies_start_with_title_and_preamble() {
    for s in plumb_core::skills::list() {
        let body = plumb(&["skill", s.name]).stdout;
        let mut lines = body.lines();
        assert!(lines.next().unwrap().starts_with("# plumb: "), "{}", s.name);
        assert_eq!(lines.next(), Some(""));
        assert!(body.contains(&format!("\n\n{PREAMBLE}\n")), "{}", s.name);
        assert!(!body.contains(env!("CARGO_PKG_VERSION")), "{}", s.name);
        let versionish = body
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .any(|w| w.split('.').filter(|p| !p.is_empty()).count() >= 3);
        assert!(!versionish, "{} holds a version number", s.name);
    }
}

/// Every whole code span of a body.
fn code_spans(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('`').collect();
        for (i, p) in parts.iter().enumerate() {
            if i % 2 == 1 && i + 1 < parts.len() {
                out.push(p.to_string());
            }
        }
    }
    out
}

/// FR-021: no repository-specific name. No whole code span equals a type or field name of the
/// fixture's draft, except plumb's own vocabulary (command and MCP tool names, the kinds) and
/// the draft's fixed names.
#[test]
fn bodies_name_no_repository_specific_names() {
    let draft = std::fs::read_to_string(fixture_dir("agent-ready/expected/draft.toml")).unwrap();
    let schema = plumb_core::schema::parse_schema(&draft).unwrap();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for t in schema.doc_types.values() {
        names.insert(t.name.clone());
        names.extend(t.fields.keys().cloned());
    }
    names.extend(schema.ref_types.keys().cloned());
    let mut exempt: BTreeSet<String> = ["string", "string-list", "date", "enum"]
        .into_iter()
        .chain(["instructions", "doc", "title", "requires", "see-also"])
        .map(str::to_string)
        .collect();
    use clap::CommandFactory;
    exempt.extend(
        plumb::cli::Cli::command()
            .get_subcommands()
            .map(|c| c.get_name().to_string()),
    );
    exempt.extend(
        plumb_core::mcp_tools::TOOL_NAMES
            .iter()
            .map(|s| s.to_string()),
    );
    exempt.insert("skill".into());
    let forbidden: BTreeSet<&String> = names.difference(&exempt).collect();
    for must in ["decisions", "billing"] {
        assert!(forbidden.iter().any(|n| *n == must), "{must}");
    }
    for s in plumb_core::skills::list() {
        let body = plumb(&["skill", s.name]).stdout;
        for span in code_spans(&body) {
            assert!(
                !forbidden.iter().any(|n| **n == span),
                "skill {} names `{span}`",
                s.name
            );
        }
    }
    assert!(Path::new(&fixture_dir("agent-ready/expected/draft.toml")).is_file());
}

/// Steps 8 to 10 of `onboard` (US3: `--project`, FR-022, CI, the install), as printed.
const CONNECT_STEPS: &str = r#"## 8. Connect the agent

Restart a plumb MCP server started before `plumb init`: its instructions are fixed at startup.
Then run `plumb plugin --project`. For Claude Code it writes a plugin (hooks after each edit and
at the end of a turn, the MCP server, and the repository's own skill, generated from
`plumb.toml`) and the repository settings that enable it for everyone; plain `plumb plugin`
writes only the plugin folder, which Claude Code does not load by itself. Run
`plumb plugin --project --host all` instead to connect every host plumb knows.

For an agent host that `plumb plugin --host` does not know (an unknown value lists the known
ones), copy the output of `plumb skill edit` into the instruction file that host reads at every
session start. Without hooks nothing stops that agent from finishing with open items, so CI
(step 9) is the backstop.

## 9. CI

Commit `plumb.toml`, `plumb.lock`, `plumb.snapshot`, the `plumb.acks`, `plumb.escalations` and
`plumb.notlinks` files that exist, and what `plumb plugin` wrote. Then add the CI checks the
`plumb-maintain` skill lists (`plumb skill maintain`, section "CI"), so a change that leaves the
knowledge base inconsistent or the lock out of date fails the build.

## 10. Skills for every session

Run `plumb skill --install`. It writes plumb's skills (`plumb-onboard`, `plumb-relate`,
`plumb-discover`, `plumb-edit`, `plumb-maintain`) into the user-level skill folders of the agent
hosts plumb knows, so every session in every repository has them. From now on, follow
`plumb-edit` for every change to a document and `plumb-maintain` for schema changes, upgrades
and CI (without the installed skills: `plumb skill edit`, `plumb skill maintain`).
"#;

/// The print ends with steps 8 to 10, in text and JSON.
#[test]
fn print_ends_with_the_connect_steps() {
    let text = plumb(&["skill", "onboard"]).stdout;
    assert!(text.ends_with(CONNECT_STEPS), "{text}");
    let out = plumb(&["skill", "onboard", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["result"]["body"], text);
}

// ---- Install (US3; FR-024, FR-025) ------------------------------------------------------------

/// Run `plumb <args>` in `cwd` with `home` as the process's home directory.
fn plumb_with_home(args: &[&str], cwd: &Path, home: Option<&Path>) -> common::Output {
    let env = plumb::Env {
        cwd: cwd.to_path_buf(),
        lister: &WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: home.map(Path::to_path_buf),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut full = vec!["plumb"];
    full.extend_from_slice(args);
    let code = plumb::run(full, &env, &mut out, &mut err);
    common::Output {
        code,
        stdout: String::from_utf8(out).unwrap(),
        stderr: String::from_utf8(err).unwrap(),
    }
}

/// `plumb skill --install --home <home> [extra…]`, run from a directory outside the home.
fn install(home: &Path, extra: &[&str]) -> common::Output {
    let cwd = tempfile::tempdir().unwrap();
    let h = home.to_str().unwrap();
    let mut args = vec!["skill", "--install", "--home", h];
    args.extend_from_slice(extra);
    plumb_with_home(&args, cwd.path(), None)
}

/// Every file below `dir`, relative with `/`, sorted.
fn files_below(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}

/// The installed paths, in output order (folders in byte order, then paths).
const INSTALLED: [&str; 10] = [
    ".agents/skills/plumb-discover/SKILL.md",
    ".agents/skills/plumb-edit/SKILL.md",
    ".agents/skills/plumb-maintain/SKILL.md",
    ".agents/skills/plumb-onboard/SKILL.md",
    ".agents/skills/plumb-relate/SKILL.md",
    ".claude/skills/plumb-discover/SKILL.md",
    ".claude/skills/plumb-edit/SKILL.md",
    ".claude/skills/plumb-maintain/SKILL.md",
    ".claude/skills/plumb-onboard/SKILL.md",
    ".claude/skills/plumb-relate/SKILL.md",
];

fn lines(action: &str) -> String {
    INSTALLED
        .iter()
        .map(|p| format!("{action} {p}\n"))
        .collect()
}

/// US3-1, FR-024: an empty home gets every skill in both folders, and nothing else.
#[test]
fn install_writes_both_folders_and_nothing_else() {
    let home = tempfile::tempdir().unwrap();
    let out = install(home.path(), &[]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!("{}installed 5 skills in 2 folders\n", lines("written"))
    );
    assert_eq!(files_below(home.path()), INSTALLED);
    // Again: every file unchanged.
    let out = install(home.path(), &[]);
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        format!("{}installed 5 skills in 2 folders\n", lines("unchanged"))
    );
}

/// The installed file: plumb's frontmatter, then exactly `plumb skill <name>` (US3-1, US3-4).
#[test]
fn installed_body_equals_the_print() {
    let home = tempfile::tempdir().unwrap();
    assert_eq!(install(home.path(), &[]).code, 0);
    let version = env!("CARGO_PKG_VERSION");
    for (name, description) in [
        ("onboard", ONBOARD_DESCRIPTION),
        ("relate", RELATE_DESCRIPTION),
        ("discover", DISCOVER_DESCRIPTION),
        ("edit", EDIT_DESCRIPTION),
        ("maintain", MAINTAIN_DESCRIPTION),
    ] {
        let body = plumb(&["skill", name]).stdout;
        let want = format!(
            "---\nname: plumb-{name}\ndescription: \"{description}\"\nmetadata:\n  generator: plumb\n  plumb-version: \"{version}\"\n---\n{body}"
        );
        for dir in [".agents/skills", ".claude/skills"] {
            let got = std::fs::read_to_string(
                home.path().join(dir).join(format!("plumb-{name}/SKILL.md")),
            )
            .unwrap();
            assert_eq!(got, want, "{dir} {name}");
        }
    }
}

/// The JSON of install and of `--check`.
#[test]
fn install_and_check_json() {
    let home = tempfile::tempdir().unwrap();
    let out = install(home.path(), &["--format", "json"]);
    assert_eq!(out.code, 0);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let files: Vec<serde_json::Value> = INSTALLED
        .iter()
        .map(|p| json!({"path": p, "action": "written"}))
        .collect();
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "skill",
            "complete": true,
            "result": {
                "skills": null,
                "name": null,
                "body": null,
                "files": files,
                "check": null
            },
            "errors": []
        })
    );
    std::fs::remove_file(home.path().join(INSTALLED[2])).unwrap();
    let out = install(home.path(), &["--check", "--format", "json"]);
    assert_eq!(out.code, 1);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let files: Vec<serde_json::Value> = INSTALLED
        .iter()
        .enumerate()
        .map(|(i, p)| json!({"path": p, "action": if i == 2 { "missing" } else { "unchanged" }}))
        .collect();
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "skill",
            "complete": true,
            "result": {
                "skills": null,
                "name": null,
                "body": null,
                "files": files,
                "check": "mismatch"
            },
            "errors": []
        })
    );
}

/// FR-025, SC-006: `--check` writes nothing; exit 0 on a match, 1 on a changed file, a missing
/// file or another version in `metadata`.
#[test]
fn check_finds_changed_missing_and_other_versions() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let out = install(h, &["--check"]);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        format!(
            "{}the installed skills differ from this plumb: run `plumb skill --install`\n",
            lines("missing")
        )
    );
    assert!(files_below(h).is_empty(), "--check wrote");
    assert_eq!(install(h, &[]).code, 0);
    let out = install(h, &["--check"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(
        out.stdout,
        format!(
            "{}the installed skills match this plumb\n",
            lines("unchanged")
        )
    );

    // A changed body, a missing file, another plumb version.
    let edit = h.join(".claude/skills/plumb-edit/SKILL.md");
    let text = std::fs::read_to_string(&edit).unwrap();
    std::fs::write(&edit, format!("{text}\nA line of my own.\n")).unwrap();
    std::fs::remove_file(h.join(".agents/skills/plumb-relate/SKILL.md")).unwrap();
    let onboard = h.join(".agents/skills/plumb-onboard/SKILL.md");
    let text = std::fs::read_to_string(&onboard).unwrap();
    let version = format!("plumb-version: \"{}\"", env!("CARGO_PKG_VERSION"));
    assert!(text.contains(&version));
    std::fs::write(&onboard, text.replace(&version, "plumb-version: \"0.0.1\"")).unwrap();
    let before = files_below(h);
    let out = install(h, &["--check"]);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "unchanged .agents/skills/plumb-discover/SKILL.md
unchanged .agents/skills/plumb-edit/SKILL.md
unchanged .agents/skills/plumb-maintain/SKILL.md
differs .agents/skills/plumb-onboard/SKILL.md
missing .agents/skills/plumb-relate/SKILL.md
unchanged .claude/skills/plumb-discover/SKILL.md
differs .claude/skills/plumb-edit/SKILL.md
unchanged .claude/skills/plumb-maintain/SKILL.md
unchanged .claude/skills/plumb-onboard/SKILL.md
unchanged .claude/skills/plumb-relate/SKILL.md
the installed skills differ from this plumb: run `plumb skill --install`
"
    );
    assert_eq!(files_below(h), before);
    // Install repairs it.
    let out = install(h, &[]);
    assert_eq!(
        out.stdout,
        "unchanged .agents/skills/plumb-discover/SKILL.md
unchanged .agents/skills/plumb-edit/SKILL.md
unchanged .agents/skills/plumb-maintain/SKILL.md
written .agents/skills/plumb-onboard/SKILL.md
written .agents/skills/plumb-relate/SKILL.md
unchanged .claude/skills/plumb-discover/SKILL.md
written .claude/skills/plumb-edit/SKILL.md
unchanged .claude/skills/plumb-maintain/SKILL.md
unchanged .claude/skills/plumb-onboard/SKILL.md
unchanged .claude/skills/plumb-relate/SKILL.md
installed 5 skills in 2 folders
"
    );
    assert_eq!(install(h, &["--check"]).code, 0);
}

/// FR-025: plumb's skills that are no longer shipped are removed, listed in byte order whatever
/// the order they were created in; their folder goes only when empty. Other skills stay.
#[test]
fn removes_skills_no_longer_shipped() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let write = |rel: &str, text: &str| {
        let p = h.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    let old = |name: &str| {
        format!(
            "---\nname: plumb-{name}\ndescription: \"Old.\"\nmetadata:\n  generator: plumb\n  plumb-version: \"0.0.1\"\n---\n# old\n"
        )
    };
    // Created in reverse byte order.
    write(".agents/skills/plumb-zeta/SKILL.md", &old("zeta"));
    write(".agents/skills/plumb-alpha/SKILL.md", &old("alpha"));
    write(".agents/skills/plumb-alpha/notes.txt", "mine\n");
    write(
        ".agents/skills/plumb-mine/SKILL.md",
        "---\nname: plumb-mine\n---\n# mine\n",
    );
    write(".agents/skills/other/SKILL.md", &old("other"));
    let out = install(h, &["--check"]);
    assert_eq!(out.code, 1);
    assert_eq!(
        out.stdout,
        "remove .agents/skills/plumb-alpha/SKILL.md
missing .agents/skills/plumb-discover/SKILL.md
missing .agents/skills/plumb-edit/SKILL.md
missing .agents/skills/plumb-maintain/SKILL.md
missing .agents/skills/plumb-onboard/SKILL.md
missing .agents/skills/plumb-relate/SKILL.md
remove .agents/skills/plumb-zeta/SKILL.md
missing .claude/skills/plumb-discover/SKILL.md
missing .claude/skills/plumb-edit/SKILL.md
missing .claude/skills/plumb-maintain/SKILL.md
missing .claude/skills/plumb-onboard/SKILL.md
missing .claude/skills/plumb-relate/SKILL.md
the installed skills differ from this plumb: run `plumb skill --install`
"
    );
    let out = install(h, &[]);
    assert_eq!(out.code, 0);
    assert_eq!(
        out.stdout,
        "removed .agents/skills/plumb-alpha/SKILL.md
written .agents/skills/plumb-discover/SKILL.md
written .agents/skills/plumb-edit/SKILL.md
written .agents/skills/plumb-maintain/SKILL.md
written .agents/skills/plumb-onboard/SKILL.md
written .agents/skills/plumb-relate/SKILL.md
removed .agents/skills/plumb-zeta/SKILL.md
written .claude/skills/plumb-discover/SKILL.md
written .claude/skills/plumb-edit/SKILL.md
written .claude/skills/plumb-maintain/SKILL.md
written .claude/skills/plumb-onboard/SKILL.md
written .claude/skills/plumb-relate/SKILL.md
installed 5 skills in 2 folders
"
    );
    let mut want: Vec<String> = INSTALLED.iter().map(|s| s.to_string()).collect();
    want.extend([
        ".agents/skills/other/SKILL.md".to_string(),
        ".agents/skills/plumb-alpha/notes.txt".to_string(),
        ".agents/skills/plumb-mine/SKILL.md".to_string(),
    ]);
    want.sort();
    assert_eq!(files_below(h), want);
    assert!(!h.join(".agents/skills/plumb-zeta").exists());
    assert_eq!(install(h, &["--check"]).code, 0);
}

const FOREIGN: &str = "this SKILL.md was not written by plumb (its frontmatter has no `metadata.generator: plumb`), so plumb does not overwrite it; move its folder elsewhere, then run `plumb skill --install` again";

/// US3-3, FR-025: a target SKILL.md that plumb did not write: exit 5, nothing written, for
/// install and for `--check`; every foreign file is named, in byte order.
#[test]
fn foreign_skill_refuses_everything() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    for rel in [
        ".claude/skills/plumb-edit/SKILL.md",
        ".agents/skills/plumb-relate/SKILL.md",
    ] {
        let p = h.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            p,
            "---\nname: plumb-edit\ndescription: Mine.\n---\n# My own skill\n",
        )
        .unwrap();
    }
    let before = files_below(h);
    for extra in [&[][..], &["--check"]] {
        let out = install(h, extra);
        assert_eq!(out.code, 5, "{extra:?}");
        assert_eq!(
            out.stdout,
            format!(
                "error (input): .agents/skills/plumb-relate/SKILL.md: {FOREIGN}\nerror (input): .claude/skills/plumb-edit/SKILL.md: {FOREIGN}\n"
            )
        );
        assert_eq!(files_below(h), before, "{extra:?} wrote");
        let mut json_args = extra.to_vec();
        json_args.extend(["--format", "json"]);
        let out = install(h, &json_args);
        assert_eq!(out.code, 5);
        let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
        let error = |path: &str| {
            json!({
                "kind": "input",
                "path": path,
                "line": null,
                "key": null,
                "code": "skill-foreign",
                "message": FOREIGN,
                "cwd": null,
                "resolved": null
            })
        };
        assert_eq!(
            v,
            json!({
                "plumb_format": 1,
                "command": "skill",
                "complete": false,
                "result": null,
                "errors": [
                    error(".agents/skills/plumb-relate/SKILL.md"),
                    error(".claude/skills/plumb-edit/SKILL.md")
                ]
            })
        );
    }
    // A symbolic link at a target is not plumb's either.
    #[cfg(unix)]
    {
        let home = tempfile::tempdir().unwrap();
        let h = home.path();
        assert_eq!(install(h, &[]).code, 0);
        let target = h.join(".claude/skills/plumb-onboard/SKILL.md");
        let elsewhere = h.join("elsewhere.md");
        std::fs::rename(&target, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &target).unwrap();
        let out = install(h, &[]);
        assert_eq!(out.code, 5);
        assert_eq!(
            out.stdout,
            format!("error (input): .claude/skills/plumb-onboard/SKILL.md: {NOT_REGULAR}\n")
        );
    }
}

#[cfg(unix)]
const NOT_REGULAR: &str = "this SKILL.md is not a regular UTF-8 file (a symbolic link, a folder, or not UTF-8), so plumb does not write it; move its folder elsewhere, then run `plumb skill --install` again";

const NOT_FOLDER: &str = "this is not a folder (a file or a symbolic link), so plumb does not write below it; move it elsewhere, then run `plumb skill --install` again";

/// FR-025: a `plumb-<name>` entry that is a file is not plumb's: exit 5, named by its own path,
/// nothing written, for install and `--check`.
#[test]
fn a_file_named_like_a_skill_folder_refuses() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    std::fs::create_dir_all(h.join(".claude/skills")).unwrap();
    std::fs::write(h.join(".claude/skills/plumb-onboard"), "not a folder\n").unwrap();
    let before = files_below(h);
    for extra in [&[][..], &["--check"]] {
        let out = install(h, extra);
        assert_eq!(out.code, 5, "{extra:?}");
        assert_eq!(
            out.stdout,
            format!("error (input): .claude/skills/plumb-onboard: {NOT_FOLDER}\n")
        );
        assert_eq!(files_below(h), before, "{extra:?} wrote");
    }
    let out = install(h, &["--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(v["errors"][0]["code"], "skill-foreign");
    assert_eq!(v["errors"][0]["path"], ".claude/skills/plumb-onboard");
    assert_eq!(v["result"], serde_json::Value::Null);
}

/// FR-025: a `plumb-<name>` entry that is a symbolic link to a folder outside the home is not
/// plumb's: exit 5, and nothing is written anywhere, inside the link's target included.
#[test]
fn a_linked_skill_folder_refuses() {
    #[cfg(unix)]
    {
        let home = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let h = home.path();
        std::fs::create_dir_all(h.join(".agents/skills")).unwrap();
        std::os::unix::fs::symlink(outside.path(), h.join(".agents/skills/plumb-edit")).unwrap();
        let before = files_below(h);
        for extra in [&[][..], &["--check"]] {
            let out = install(h, extra);
            assert_eq!(out.code, 5, "{extra:?}");
            assert_eq!(
                out.stdout,
                format!("error (input): .agents/skills/plumb-edit: {NOT_FOLDER}\n")
            );
            assert_eq!(files_below(h), before, "{extra:?} wrote in the home");
            assert!(
                files_below(outside.path()).is_empty(),
                "{extra:?} wrote through the link"
            );
        }
    }
}

const NO_HOME: &str = "no home directory: neither --home nor HOME (USERPROFILE on Windows) is set; run `plumb skill --install --home <dir>`";

/// FR-024, FR-051: the home is `--home` (relative to the working directory), else `Env.home`;
/// without either, `no-home` (exit 5).
#[test]
fn home_resolution_and_no_home() {
    let cwd = tempfile::tempdir().unwrap();
    let out = plumb_with_home(&["skill", "--install"], cwd.path(), None);
    assert_eq!(out.code, 5);
    assert_eq!(out.stdout, format!("error (input): {NO_HOME}\n"));
    let out = plumb_with_home(
        &["skill", "--install", "--format", "json"],
        cwd.path(),
        None,
    );
    assert_eq!(out.code, 5);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(
        v,
        json!({
            "plumb_format": 1,
            "command": "skill",
            "complete": false,
            "result": null,
            "errors": [{
                "kind": "input",
                "path": null,
                "line": null,
                "key": null,
                "code": "no-home",
                "message": NO_HOME,
                "cwd": null,
                "resolved": null
            }]
        })
    );
    assert!(files_below(cwd.path()).is_empty());

    // The environment's home.
    let home = tempfile::tempdir().unwrap();
    let out = plumb_with_home(&["skill", "--install"], cwd.path(), Some(home.path()));
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert_eq!(files_below(home.path()), INSTALLED);
    // --home wins, relative to the working directory.
    std::fs::create_dir(cwd.path().join("h")).unwrap();
    let out = plumb_with_home(
        &["skill", "--install", "--home", "h"],
        cwd.path(),
        Some(home.path()),
    );
    assert_eq!(out.code, 0, "{}", out.stdout);
    let want: Vec<String> = INSTALLED.iter().map(|p| format!("h/{p}")).collect();
    assert_eq!(files_below(cwd.path()), want);
    // A home that is not a directory.
    let out = plumb_with_home(
        &["skill", "--install", "--home", "missing"],
        cwd.path(),
        None,
    );
    assert_eq!(out.code, 5);
    assert!(
        out.stdout.starts_with("error (input): no home directory: ")
            && out.stdout.ends_with("/missing is not a directory; run `plumb skill --install --home <dir>` with an existing directory\n"),
        "{}",
        out.stdout
    );
}

/// FR-023: `<name>` conflicts with `--install`; `--check` and `--home` need `--install`.
#[test]
fn install_usage_errors() {
    for args in [
        &["skill", "onboard", "--install"][..],
        &["skill", "--install", "edit"],
        &["skill", "--check"],
        &["skill", "--home", "h"],
        &["skill", "onboard", "--check"],
    ] {
        let out = plumb(args);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stdout);
        assert_eq!(out.stdout, "", "{args:?}");
        assert!(
            out.stderr.starts_with("error: "),
            "{args:?}: {}",
            out.stderr
        );
    }
}
