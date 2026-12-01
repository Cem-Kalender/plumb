//! `plumb skill`: list and print (009 US1; spec FR-020, FR-021, FR-023, FR-027;
//! contracts/skills.md, contracts/cli.md). The install part comes with US3.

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

const PREAMBLE: &str = "This skill covers plumb's workflow. If the repository has plumb's own skill (a skill named `plumb`, written by `plumb guide` or `plumb plugin`), it is the authority on document types, fields, reference types and syntax; if not, `plumb guide --out <file outside the repository>` writes it once `plumb.toml` exists.";

/// FR-023: without a name, the skills with their descriptions, in registry order; works without
/// a corpus.
#[test]
fn lists_the_skills() {
    let out = plumb(&["skill"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout, format!("onboard  {ONBOARD_DESCRIPTION}\n"));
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
                "skills": [{"name": "onboard", "description": ONBOARD_DESCRIPTION}],
                "name": null,
                "body": null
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
            "result": {"skills": null, "name": "onboard", "body": body},
            "errors": []
        })
    );
}

/// FR-020 (US1 part): the onboard body covers every step of US1, in order, and the review step
/// is the shared fragment.
#[test]
fn onboard_covers_the_us1_steps() {
    let body = plumb(&["skill", "onboard"]).stdout;
    let mut at = 0;
    for needle in [
        "`plumb init`",
        "exit 1",
        "exit 5",
        "`plumb status`",
        "`plumb validate`",
        "`id_prefix`",
        "`[numberings]`",
        "`[mentions] path_roots`",
        "`[terms]`",
        "`.claude/**`",
        "`.agents/**`",
        "`plugin-in-corpus`",
        "`plumb mentions --review > review.jsonl` (MCP: `mentions` with `review: true`)",
        "`plumb mentions --apply review.jsonl` (MCP: `mentions_apply` with the decisions)",
        "`plumb lock`",
        "Restart",
        "`plumb plugin`",
        "`plumb lock --check`",
    ] {
        match body[at..].find(needle) {
            Some(i) => at += i + needle.len(),
            None => panic!("{needle} missing or out of order after byte {at}:\n{body}"),
        }
    }
    assert!(!body.contains("plumb adopt"), "adopt arrives with US2");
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
