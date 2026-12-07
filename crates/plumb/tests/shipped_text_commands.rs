//! 009 spec FR-030 (research R8 "Texts scanned"): every command mention in every text plumb
//! ships to tell an agent what to run exists in the CLI: the subcommand, each flag, and the
//! required positionals. Each story adds its new texts here (tasks.md).

mod common;

use std::path::{Path, PathBuf};

use common::shipped_text::{self, check, command, mentions};
use plumb_core::guide::{Access, CorpusRoot, generate_for};
use plumb_core::schema::parse_schema;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `plumb.toml` under `tests/fixtures` that parses, sorted.
fn fixture_schemas() -> Vec<(PathBuf, plumb_core::schema::Schema)> {
    let mut dirs = vec![repo_root().join("tests/fixtures")];
    let mut out = Vec::new();
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.file_name().is_some_and(|n| n == "plumb.toml")
                && let Ok(text) = std::fs::read_to_string(&p)
                && let Ok(s) = parse_schema(&plumb_core::normalize(&text))
            {
                out.push((p, s));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn assert_clean(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "command mentions that do not match the CLI:\n{}",
        failures.join("\n")
    );
}

#[test]
fn extractor_finds_spans_and_code_lines() {
    let text = "Run `plumb requirements <id or address>` first.\n\n```sh\n$ plumb check && plumb lock --check # comment\nplumb mentions --review > review.jsonl\n```\n";
    let m = mentions(text);
    let texts: Vec<&str> = m.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "plumb requirements <id or address>",
            "plumb check",
            "plumb lock --check",
            "plumb mentions --review"
        ]
    );
    assert_eq!(m[0].positionals, ["<id or address>"]);
    assert!(m[1].bare);
    assert_eq!(m[2].flags, ["check"]);
    for x in &m {
        check(x).unwrap();
    }
}

#[test]
fn checker_rejects_unknown_flags_and_missing_positionals() {
    assert!(check(&command("plumb lock --bogus").unwrap()).is_err());
    assert!(check(&command("plumb nothing").unwrap()).is_err());
    assert!(check(&command("plumb link a requires").unwrap()).is_err());
    assert!(check(&command("plumb new --title x").unwrap()).is_err());
    check(&command("plumb link <source> <type> <target>").unwrap()).unwrap();
    check(&command("plumb --version").unwrap()).unwrap();
    check(&command("plumb validate --format json").unwrap()).unwrap();
    check(&command("plumb ack <dependent> --on <dependency> --reason \"<why>\"").unwrap()).unwrap();
    // A bare reference is checked for existence only.
    check(&command("plumb new").unwrap()).unwrap();
    check(&command("plumb hook claude stop").unwrap()).unwrap();
    assert!(check(&command("plumb hook nobody stop").unwrap()).is_err());
}

#[test]
fn recorder_covers_runs_with_at_least_the_flags() {
    let r = shipped_text::Recorder::default();
    r.record(&["lock", "--check"]);
    assert!(r.covers(&command("plumb lock --check").unwrap()));
    assert!(r.covers(&command("plumb lock").unwrap()));
    assert!(!r.covers(&command("plumb check").unwrap()));
}

/// The repository skill of every fixture schema that parses, in both access variants.
#[test]
fn repository_skills() {
    let schemas = fixture_schemas();
    assert!(schemas.len() > 20, "{}", schemas.len());
    let mut failures = Vec::new();
    for (path, s) in &schemas {
        for access in [Access::Cli, Access::Mcp] {
            let text = generate_for(s, &CorpusRoot::default_location(), access);
            failures.extend(shipped_text::check_text(
                &format!("{} ({access:?})", path.display()),
                &text,
            ));
        }
    }
    assert_clean(failures);
}

/// Both MCP instruction texts and every tool description (with and without a schema).
#[test]
fn mcp_texts() {
    let mut failures = shipped_text::check_text("INSTRUCTIONS", plumb::mcp::server::INSTRUCTIONS);
    failures.extend(shipped_text::check_text(
        "NO_CORPUS_INSTRUCTIONS",
        plumb::mcp::server::NO_CORPUS_INSTRUCTIONS,
    ));
    let example = parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap();
    for schema in [None, Some(&example)] {
        for t in plumb_core::mcp_tools::tools(schema) {
            failures.extend(shipped_text::check_text(
                &format!("tool {}", t.name),
                t.description,
            ));
        }
    }
    assert_clean(failures);
}

/// Every `NextStep.command` of `plumb status`.
#[test]
fn next_step_commands() {
    let mut failures = Vec::new();
    for c in plumb_core::status::NEXT_STEP_COMMANDS {
        match command(c) {
            Some(m) => failures.extend(check(&m).err()),
            None => failures.push(format!("`{c}` is not one command")),
        }
    }
    assert_clean(failures);
}

/// `docs/onboarding.md` and `README.md`.
#[test]
fn repository_docs() {
    let mut failures = Vec::new();
    for rel in ["docs/onboarding.md", "README.md"] {
        let text = std::fs::read_to_string(repo_root().join(rel)).unwrap();
        assert!(!mentions(&text).is_empty(), "{rel} mentions no command");
        failures.extend(shipped_text::check_text(rel, &text));
    }
    assert_clean(failures);
}

/// Every shipped skill body (009 FR-020).
#[test]
fn shipped_skills() {
    let mut failures = Vec::new();
    let mut pending = 0;
    for s in plumb_core::skills::list() {
        let body = plumb_core::skills::body(s.name).unwrap();
        // 010: the US3/US4 commands `discover` names are checked from T013 on.
        for m in mentions(&body) {
            if shipped_text::pending_010(s.name, &m) {
                pending += 1;
            } else if let Err(e) = check(&m) {
                failures.push(format!("skill {}: {e}", s.name));
            }
        }
        failures.extend(shipped_text::check_text(
            &format!("skill {} description", s.name),
            s.description,
        ));
    }
    assert_eq!(pending, 6, "the pending 010 commands of `discover`");
    assert_clean(failures);
}

/// 009 US1 texts: the no-corpus sentence, `init`'s next steps, its `init-exists` messages and
/// the draft's header comment, the `--help` line for agents, and the `skill` tool description
/// (the `onboard` body is checked by `shipped_skills`).
#[test]
fn us1_texts() {
    let mut failures = Vec::new();
    failures.extend(shipped_text::check_text(
        "no-corpus sentence",
        plumb::context::NO_CORPUS_SETUP,
    ));
    for c in plumb_core::draft::NEXT_STEPS {
        match command(c) {
            Some(m) => failures.extend(check(&m).err()),
            None => failures.push(format!("init next step `{c}` is not one command")),
        }
    }
    failures.extend(shipped_text::check_text(
        "draft header",
        plumb_core::draft::HEADER,
    ));
    failures.extend(shipped_text::check_text(
        "after_help",
        plumb::cli::AFTER_HELP,
    ));
    failures.extend(shipped_text::check_text(
        "skill tool",
        plumb_core::mcp_tools::SKILL_DESCRIPTION,
    ));
    // The init-exists messages, as `plumb init` prints them.
    let parent = tempfile::tempdir().unwrap();
    std::fs::write(parent.path().join("plumb.toml"), "").unwrap();
    let sub = parent.path().join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let env = plumb::Env {
        cwd: sub.clone(),
        lister: &plumb::fs::WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let mut messages = Vec::new();
    for args in [
        &["plumb", "init", "--format", "json"][..],
        &["plumb", "init", "--root", "..", "--format", "json"],
    ] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(plumb::run(args, &env, &mut out, &mut err), 1);
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        messages.push(
            v["result"]["refused"]["message"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    for m in &messages {
        assert!(!mentions(m).is_empty(), "{m}");
        failures.extend(shipped_text::check_text("init-exists", m));
    }
    assert!(!mentions(plumb::context::NO_CORPUS_SETUP).is_empty());
    assert!(!mentions(plumb::cli::AFTER_HELP).is_empty());
    assert_clean(failures);
}

fn run_json(args: &[&str], cwd: &Path) -> (i32, serde_json::Value) {
    let env = plumb::Env {
        cwd: cwd.to_path_buf(),
        lister: &plumb::fs::WalkdirLister,
        threads: None,
        claude_project_dir: None,
        home: None,
    };
    let mut full = vec!["plumb", "--format", "json"];
    full.extend_from_slice(args);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = plumb::run(full, &env, &mut out, &mut err);
    (code, serde_json::from_slice(&out).unwrap())
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let p = e.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

/// 009 US2 texts: the adopt commands `init` lists for every group, the draft descriptions, the
/// adopt refusal messages and the `adopt` next-step message.
#[test]
fn us2_texts() {
    let mut failures = Vec::new();
    let fixtures = repo_root().join("tests/fixtures/agent-ready");
    let mut commands = Vec::new();
    for src in [
        fixtures.join("repo"),
        fixtures.join("variants/odd-folders"),
        fixtures.join("variants/foreign-keys"),
        fixtures.join("variants/reserved"),
        fixtures.join("variants/collisions"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(&src, dir.path());
        let (code, v) = run_json(&["init"], dir.path());
        assert_eq!(code, 0, "{v}");
        for g in v["result"]["groups"].as_array().unwrap() {
            if let Some(c) = g["adopt"].as_str() {
                commands.push(c.to_string());
            }
        }
        let draft = std::fs::read_to_string(dir.path().join("plumb.toml")).unwrap();
        failures.extend(shipped_text::check_text("draft", &draft));
    }
    assert!(commands.len() >= 12, "{commands:?}");
    for c in &commands {
        match command(c) {
            Some(m) => failures.extend(check(&m).err()),
            None => failures.push(format!("adopt command `{c}` is not one command")),
        }
    }
    failures.extend(shipped_text::check_text(
        "title description",
        plumb_core::draft::TITLE_DESCRIPTION,
    ));
    assert!(!mentions(plumb_core::draft::TITLE_DESCRIPTION).is_empty());

    // Every adopt refusal kind, and the `adopt` next step, as plumb prints them.
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let write = |rel: &str, text: &str| {
        let p = d.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write(
        "plumb.toml",
        "schema_version = 1\n\n[corpus]\ninclude = [\"**/*.md\"]\n\n[doc_types.note]\ndescription = \"Notes.\"\nid_prefix = \"note\"\ndir = \"notes\"\n\n[ref_types.requires]\ndescription = \"Depends on.\"\nclass = \"hard\"\n",
    );
    write("notes/a_b/c.md", "# One\n");
    write("notes/a-b/c.md", "# Two\n");
    write("notes/日本/日本.md", "# Three\n");
    write("notes/adr.md", "---\ntype: adr\n---\n# Record\n");
    write("notes/broken.md", "---\nk: [unclosed\n---\n# Broken\n");
    write("日本.md", "# Four\n");
    let mut kinds = std::collections::BTreeSet::new();
    let mut messages = Vec::new();
    for args in [
        &["adopt", "note", "notes/**/*.md", "missing/*.md"][..],
        &["adopt", "note", "*.md"],
        &["adopt", "notte", "*.md"],
    ] {
        let (code, v) = run_json(args, d);
        assert_eq!(code, 1, "{v}");
        for r in v["result"]["refused"].as_array().unwrap() {
            kinds.insert(r["kind"].as_str().unwrap().to_string());
            messages.push(r["message"].as_str().unwrap().to_string());
        }
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            "adopt.collision",
            "adopt.frontmatter",
            "adopt.no-match",
            "adopt.slug-empty",
            "adopt.type-conflict",
            "type.unknown"
        ]
    );
    for m in &messages {
        failures.extend(shipped_text::check_text("adopt refusal", m));
    }
    let (_, v) = run_json(&["status"], d);
    assert_eq!(v["result"]["next_step"]["kind"], "adopt", "{v}");
    let step = v["result"]["next_step"]["message"].as_str().unwrap();
    assert!(!mentions(step).is_empty(), "{step}");
    failures.extend(shipped_text::check_text("adopt next step", step));
    assert_clean(failures);
}

/// 009 US3 texts: the `skill-foreign` and `no-home` messages, the `--check` summaries and the
/// repository skill's pointer sentence (the `relate`, `edit` and `maintain` bodies are checked
/// by `shipped_skills`).
#[test]
fn us3_texts() {
    use plumb::commands::skill;
    let mut failures = Vec::new();
    for (name, text) in [
        ("skill-foreign", skill::SKILL_FOREIGN),
        ("skill-foreign, not regular", skill::SKILL_NOT_REGULAR),
        ("skill-foreign, not a folder", skill::SKILL_NOT_FOLDER),
        ("no-home", skill::NO_HOME),
        ("check mismatch", skill::CHECK_MISMATCH),
        ("onboard pointer", plumb_core::guide::ONBOARD_POINTER),
    ] {
        assert!(!mentions(text).is_empty(), "{name}");
        failures.extend(shipped_text::check_text(name, text));
    }
    failures.extend(shipped_text::check_text("check match", skill::CHECK_MATCH));
    assert_eq!(plumb_core::skills::list().len(), 5);
    assert_clean(failures);
}

/// The `link_command` of every candidate in `ambiguous_paths` and the `notlink_command` of every
/// entry in `unresolved_paths` that `plumb mentions --all` prints for a corpus.
fn path_commands(dir: &Path) -> Vec<String> {
    let (code, v) = run_json(&["mentions", "--all"], dir);
    assert_eq!(code, 0, "{v}");
    let r = &v["result"];
    let mut out = Vec::new();
    for a in r["ambiguous_paths"].as_array().unwrap() {
        for c in a["candidates"].as_array().unwrap() {
            out.extend(c["link_command"].as_str().map(str::to_string));
        }
    }
    if let Some(us) = r["unresolved_paths"].as_array() {
        for u in us {
            out.extend(u["notlink_command"].as_str().map(str::to_string));
        }
    }
    out
}

/// 008 FR-046 (tasks.md T037): every `link_command` in `ambiguous_paths` and every
/// `notlink_command` in `unresolved_paths` of the resolution-paths fixture (advisory and the
/// strict variant) matches the CLI, and the commands the 008 skill text adds are found and
/// checked (all skill bodies are checked by `shipped_skills`).
#[test]
fn resolution_paths_texts() {
    let mut failures = Vec::new();
    let fixture = repo_root().join("tests/fixtures/resolution-paths");
    let advisory = path_commands(&fixture);
    assert_eq!(
        advisory
            .iter()
            .filter(|c| c.starts_with("plumb link "))
            .count(),
        3,
        "{advisory:?}"
    );
    assert_eq!(
        advisory
            .iter()
            .filter(|c| c.starts_with("plumb notlink "))
            .count(),
        7,
        "{advisory:?}"
    );
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture, dir.path());
    std::fs::copy(
        fixture.join("variants/strict.toml"),
        dir.path().join("plumb.toml"),
    )
    .unwrap();
    // Under "finding" a path cannot be recorded as not a link: no notlink command.
    let strict = path_commands(dir.path());
    assert!(strict.len() == 3 && strict.iter().all(|c| c.starts_with("plumb link ")));
    for c in advisory.iter().chain(&strict) {
        match command(c) {
            Some(m) => failures.extend(check(&m).err()),
            None => failures.push(format!("`{c}` is not one command")),
        }
    }
    let relate = plumb_core::skills::body("relate").unwrap();
    let added = "plumb notlink <from> path: --text <text> --reason <why>";
    let m = mentions(&relate);
    let found = m.iter().find(|m| m.text == added).expect(added);
    failures.extend(check(found).err());
    assert_clean(failures);
}
