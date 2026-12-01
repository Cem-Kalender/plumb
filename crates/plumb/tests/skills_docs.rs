//! 009 spec FR-026 (contracts/skills.md "Sources and fragments", "docs/onboarding.md"): one
//! source per passage. `docs/onboarding.md` is `plumb skill onboard`; the shipped skills carry
//! the repository skill's workflow, decision rules and mention-review steps byte for byte; and
//! the repository skill changed by exactly one sentence.

mod common;

use std::path::{Path, PathBuf};

use common::run_cli;
use plumb::fs::WalkdirLister;
use plumb_core::guide::{Access, CorpusRoot, generate_for};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn skill(name: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let out = run_cli(&["skill", name], dir.path(), &WalkdirLister, None);
    assert_eq!(out.code, 0, "{}", out.stderr);
    out.stdout
}

/// The text between a `## <heading>` line and the next `## ` heading (or the end).
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let start = text
        .find(&format!("\n## {heading}\n"))
        .unwrap_or_else(|| panic!("no section {heading}"))
        + 1;
    let rest = &text[start..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 4);
    &rest[..end]
}

/// US3-5: `docs/onboarding.md` equals `plumb skill onboard`.
#[test]
fn onboarding_doc_is_the_onboard_skill() {
    let doc = std::fs::read_to_string(repo_root().join("docs/onboarding.md"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        doc == skill("onboard"),
        "docs/onboarding.md differs from the onboard skill; regenerate it with \
         `plumb skill onboard > docs/onboarding.md`"
    );
}

/// The example schema's repository skill, for both access variants.
fn repository_skills() -> Vec<(Access, String)> {
    let text = std::fs::read_to_string(repo_root().join("tests/fixtures/guide/example/plumb.toml"))
        .unwrap();
    let schema = plumb_core::schema::parse_schema(&plumb_core::normalize(&text)).unwrap();
    [Access::Cli, Access::Mcp]
        .into_iter()
        .map(|a| (a, generate_for(&schema, &CorpusRoot::default_location(), a)))
        .collect()
}

/// FR-026: the workflow and decision rules sections of the repository skill are, byte for byte,
/// in `edit` (both) and `relate` (the rules); its mention-review steps, in the MCP wording, are
/// in `relate` and `onboard`.
#[test]
fn shipped_skills_carry_the_repository_skill_passages() {
    let (edit, relate, onboard) = (skill("edit"), skill("relate"), skill("onboard"));
    for (access, repo) in repository_skills() {
        let workflow = section(&repo, "Workflow");
        assert!(workflow.len() > 1000, "{access:?}");
        assert!(
            edit.contains(workflow),
            "edit lacks the workflow ({access:?})"
        );
        // The repository skill's rules section is the fixed rules plus what the schema adds to
        // rule 5; the shipped skills end with the fixed rules.
        let rules = section(&repo, "Decision rules");
        for (name, body) in [("edit", &edit), ("relate", &relate)] {
            let shipped = section(body, "Decision rules");
            assert!(shipped.len() > 500, "{name}");
            assert!(body.ends_with(shipped), "{name}: the rules are not last");
            assert!(
                rules.starts_with(shipped),
                "{name} rules differ from the repository skill ({access:?})"
            );
        }
        if access == Access::Mcp {
            // The repository skill numbers the steps 2-4; the shipped skills list them.
            let onboarding = section(&repo, "Onboarding an existing knowledge base");
            for n in ["2", "3", "4"] {
                let step = onboarding
                    .lines()
                    .find_map(|l| l.strip_prefix(&format!("{n}. ")))
                    .unwrap();
                let item = format!("\n- {step}\n");
                assert!(relate.contains(&item), "relate lacks review step {n}");
                assert!(onboard.contains(&item), "onboard lacks review step {n}");
            }
        }
    }
}

/// FR-026: with its pointer sentence removed, the repository skill is the pre-009 text.
#[test]
fn repository_skill_gained_only_the_pointer() {
    let pre = std::fs::read_to_string(repo_root().join("tests/fixtures/guide/pre-009-SKILL.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let (_, now) = repository_skills().remove(0);
    let pointer = "For setting plumb up from a repository without `plumb.toml`, run `plumb skill onboard` (MCP: the `skill` tool) for the steps.\n\n";
    assert_eq!(now.matches(pointer).count(), 1);
    assert!(now.contains(&format!(
        "## Onboarding an existing knowledge base\n\n{pointer}1. "
    )));
    assert_eq!(now.replacen(pointer, "", 1), pre);
}

/// The ```toml blocks of a markdown text.
fn toml_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        match &mut cur {
            None if line.trim_start() == "```toml" => cur = Some(String::new()),
            None => {}
            Some(_) if line.trim_start() == "```" => out.push(cur.take().unwrap()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    assert!(cur.is_none(), "unclosed ```toml block");
    out
}

/// A minimal valid schema the snippets are added to: a document type that declares the `code`
/// field the `names` example lists, and the reference types the examples suggest.
const MINIMAL_SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[doc_types.note]
description = "Notes."
id_prefix = "note"
dir = "notes"
[doc_types.note.fields.title]
description = "Title."
required = true
kind = "string"
[doc_types.note.fields.code]
description = "The code the note is cited by."
required = false
kind = "string"

[ref_types.requires]
description = "Depends on."
class = "hard"

[ref_types.see-also]
description = "Related reading."
class = "soft"
"#;

/// Every TOML snippet of every shipped skill body parses with the real schema parser, added
/// to a minimal valid schema (all of a body's snippets together, as an agent would combine
/// them), so the examples cannot drift from the parser.
#[test]
fn toml_snippets_parse_as_schema() {
    let mut total = 0;
    for s in plumb_core::skills::list() {
        let blocks = toml_blocks(&skill(s.name));
        if blocks.is_empty() {
            continue;
        }
        total += blocks.len();
        let schema = format!("{MINIMAL_SCHEMA}\n{}", blocks.join("\n"));
        let parsed = plumb_core::schema::parse_schema(&schema)
            .unwrap_or_else(|e| panic!("skill {}: {e:?}\n{schema}", s.name));
        if s.name == "relate" {
            assert_eq!(parsed.mentions.names.len(), 1);
            assert!(parsed.mentions.terms.is_some() && parsed.mentions.addresses.is_some());
            assert_eq!(parsed.mentions.path_roots.len(), 1);
            assert_eq!(parsed.numberings.len(), 1);
        }
    }
    assert!(total >= 1, "no TOML snippet in the shipped skills");
    // The parser does reject what the snippets must not do.
    let bad = format!("{MINIMAL_SCHEMA}\n[mentions]\nnames = [\"nothing\"]\n");
    assert!(plumb_core::schema::parse_schema(&bad).is_err());
}
