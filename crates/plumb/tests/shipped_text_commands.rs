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

/// The MCP instructions and every tool description (with and without a schema).
#[test]
fn mcp_texts() {
    let mut failures = shipped_text::check_text("INSTRUCTIONS", plumb::mcp::server::INSTRUCTIONS);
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
    for s in plumb_core::skills::list() {
        let body = plumb_core::skills::body(s.name).unwrap();
        failures.extend(shipped_text::check_text(
            &format!("skill {}", s.name),
            &body,
        ));
        failures.extend(shipped_text::check_text(
            &format!("skill {} description", s.name),
            s.description,
        ));
    }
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
