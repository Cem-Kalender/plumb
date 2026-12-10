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

/// 008 FR-046 (tasks.md T036): the shipped skills state what 008 adds to `plumb mentions`. The
/// `relate` skill names every new key and how to resolve ambiguous and unresolved paths; `relate`
/// and `onboard` say a review line of kind `unresolved` or `undefined` can only be rejected,
/// right after the shared review steps (which stay unchanged, FR-042: checked above); `edit`
/// names those paths in its `mentions --touched` and moving-file bullets.
#[test]
fn skills_state_the_008_mention_rules() {
    let (edit, relate, onboard) = (skill("edit"), skill("relate"), skill("onboard"));
    let reject_only = "A line of kind `unresolved` or `undefined` can only be rejected";
    for (name, body) in [("relate", &relate), ("onboard", &onboard)] {
        let at = body.find(reject_only).unwrap_or_else(|| panic!("{name}"));
        let review = body
            .find("- Run `plumb mentions --apply review.jsonl`")
            .unwrap();
        assert!(
            review < at,
            "{name}: the reject-only line must follow the review steps"
        );
    }
    let more = section(&relate, "Make plumb find more relations");
    for key in [
        "`binds` in `[numberings.<name>]`",
        "`ambiguous = \"finding\"` makes",
        "`{ headings = true }` as an entry of `names`",
        "`code_spans = true`",
        "`unresolved_paths = \"finding\"`",
    ] {
        assert!(more.contains(key), "relate lacks {key}");
    }
    let unlinked = section(&relate, "Unlinked mentions");
    // 012 FR-034 (research R14): relate's paths paragraph, tightened, also names
    // `other_candidates` and a marker naming the meant file.
    assert!(unlinked.contains(
        "write the path from the root (`/`) or the file (`./`), or mark it in the same block"
    ));
    assert!(unlinked.contains("`other_candidates`"));
    assert!(onboard.contains(
        "Resolve an ambiguous path with\n`/`, `./` or a mention marker in the same block."
    ));
    assert!(unlinked.contains("`plumb notlink <from> path: --text <text> --reason <why>`"));
    assert!(unlinked.contains("unless `unresolved_paths = \"finding\"` (below)"));
    for key in [
        "{ headings = true }",
        "code_spans",
        "binds",
        "ambiguous",
        "unresolved_paths",
    ] {
        assert!(onboard.contains(key), "onboard lacks {key}");
    }
    assert!(edit.contains("and paths that name no file or several"));
    assert!(edit.contains("`plumb mentions` lists the old path as unresolved"));
    assert!(edit.contains("unless `plumb.toml` sets `unresolved_paths = \"finding\"`"));
}

/// 008 FR-046: the inline TOML of the 008 bullets in `relate` parses with the real schema
/// parser, US4's `names = [{ headings = true }]` and `code_spans = true` included.
#[test]
fn relate_inline_008_keys_parse() {
    let relate = skill("relate");
    let binds = "binds = [\"doc:procedure-intake\"]";
    assert!(relate.contains(&format!("`{binds}`")));
    let headings = "{ headings = true }";
    let code_spans = "code_spans = true";
    assert!(relate.contains(&format!("`{headings}`")));
    assert!(relate.contains(&format!("`{code_spans}`")));
    let schema = format!(
        "{MINIMAL_SCHEMA}\n[mentions]\nunresolved_paths = \"finding\"\nnames = [{headings}]\n{code_spans}\n\n[numberings.step]\ndescription = \"Steps.\"\npattern = \"E[1-9][0-9]*\"\nregisters = [\"procedure-intake\"]\n{binds}\nambiguous = \"finding\"\n"
    );
    let parsed = plumb_core::schema::parse_schema(&schema).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(parsed.numberings.len(), 1);
    assert!(parsed.mentions.headings.is_some());
    assert!(parsed.mentions.code_spans);
}

// --- 010 US2: the `discover` skill (spec FR-020–FR-026, SC-002) --------------------------------

/// The one sentence `relate` and `onboard` point to `discover` with (FR-026).
const DISCOVER_POINTER: &str =
    "For relations the text does not state, follow `plumb skill discover`.";

/// `text` with every run of whitespace (line breaks and list indentation) as one space.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `needles` occur in `body` in this order (whitespace runs read as one space).
fn in_order(name: &str, body: &str, needles: &[&str]) {
    let body = &flat(body);
    let mut at = 0;
    for needle in needles {
        match body[at..].find(needle) {
            Some(i) => at += i + needle.len(),
            None => panic!("{name}: {needle:?} missing or out of order after byte {at}:\n{body}"),
        }
    }
}

/// FR-020: the loop for a subject: stated connections first (`relate`), then the ranked
/// candidates and the retriever recipe, then reading both ends.
#[test]
fn discover_states_the_loop() {
    in_order(
        "discover",
        &skill("discover"),
        &[
            "a new or changed document",
            "`plumb mentions <file or id>`",
            "the `relate` skill",
            "`plumb related <subject>`",
            "retriever",
            "`plumb sections`",
            "Read both ends of each candidate",
            "never decide from the score or the reasons alone",
        ],
    );
}

/// FR-021: the rubric's three classes; a link goes from the dependent side (source) to the side
/// it depends on (target), whichever of the two is the subject; the reference type comes from
/// the repository skill's descriptions, hard when a change in the target could make the source
/// wrong.
#[test]
fn discover_states_the_rubric_and_the_direction() {
    in_order(
        "discover",
        &skill("discover"),
        &[
            "**Reference**: one side's correctness depends on, implements, constrains or derives from the other",
            "`plumb link <source> <reference type> <target>`",
            "from the dependent side (source) to the side it depends on (target), whichever of the two is the subject",
            "from the descriptions in the repository's own skill",
            "a hard type when a change in the target could make the source wrong",
            "**Plain mention**: the text names the other without depending on it",
            "mention marker",
            "**Topic only**: a similar subject without a dependency",
            "reject",
        ],
    );
}

/// FR-022: the independent check: a verifier without the proposer's reasoning where the host
/// supports subagents, else a separate self-check; a disagreement is never a link.
#[test]
fn discover_states_the_independent_check() {
    in_order(
        "discover",
        &skill("discover"),
        &[
            "Where the host supports subagents",
            "only the two addresses, both texts, the proposed reference type and the rubric",
            "not your reasoning",
            "confirms or rejects",
            "Otherwise, re-read both ends against the rubric as a separate step",
            "A disagreement is a rejection or a question for the user, never a link.",
        ],
    );
}

/// FR-023, FR-024: a section without an address is anchored with the printed command first; a
/// rejection is recorded as a `related` not-a-link record.
#[test]
fn discover_states_anchor_and_rejection() {
    in_order(
        "discover",
        &skill("discover"),
        &[
            "an `anchor:` line",
            "`address: null`",
            "`anchor_command`",
            "Run that command first",
            "section addresses",
            "in the target document",
            "so no agent proposes it again",
            "`plumb notlink <subject> <candidate> --related --reason <why>`",
            "`notlink.unknown`",
            "need not be listed",
        ],
    );
}

/// FR-025: the reading budget, in priority order, and when to stop.
#[test]
fn discover_states_the_priority_order() {
    in_order(
        "discover",
        &skill("discover"),
        &[
            "1. the subject's own candidates",
            "2. documents `plumb coverage` reports as gaps",
            "3. hubs: the documents with the most incoming references in `plumb graph`",
            "Stop when the user's budget or the candidate list is exhausted, and report what you did not read.",
        ],
    );
}

/// FR-026: `relate` and `onboard` point to `discover` in one sentence, once; `discover` points
/// back to `relate` for stated connections.
#[test]
fn relate_and_onboard_point_to_discover() {
    for name in ["relate", "onboard"] {
        let body = flat(&skill(name));
        assert_eq!(body.matches(DISCOVER_POINTER).count(), 1, "{name}");
        assert_eq!(body.matches("`plumb skill discover`").count(), 1, "{name}");
    }
    assert!(skill("discover").contains("the `relate` skill"));
}

/// 011 FR-004: `discover` decides `plumb mentions` first; `related` lists only pairs without a
/// textual trace, and `excluded.mentioned` counts the candidates left to `mentions`. The body
/// stays under the 9,000-character cap.
#[test]
fn discover_leaves_textual_traces_to_mentions() {
    let body = skill("discover");
    in_order(
        "discover",
        &body,
        &[
            "`plumb mentions <file or id>`",
            "decide its mentions first",
            "never in `plumb related`",
            "`plumb related <subject>`",
            "with no textual trace of the subject",
            "joined by a mention still open or marked are left out",
            "`excluded.mentioned`",
            "`plumb mentions`' to decide",
        ],
    );
    assert!(!flat(&body).contains("(shared rare words, mentions,"));
    let n = body.chars().count();
    assert!(n < 9_000, "discover is {n} characters");
}

/// 012 T015 (spec FR-008; research R14): `discover` says that anchoring keeps every decision,
/// to read `mention_changes` or run `--dry-run` first, and that a whole-document rejection is
/// recorded with document addresses; its expanded body grows by at most 700 characters in 012
/// (4,454 at 0.1.9, so at most 5,154).
#[test]
fn discover_states_anchoring_keeps_decisions() {
    let body = skill("discover");
    in_order(
        "discover",
        &body,
        &[
            "Anchoring keeps every decision",
            "`mention_changes`",
            "`--dry-run`",
            "with the two document addresses",
        ],
    );
    let n = plumb_core::skills::body("discover")
        .unwrap()
        .chars()
        .count();
    assert!(n <= 5_154, "discover is {n} characters");
}

/// 012 research R14: `relate` and `onboard` do not grow in 012 (their expanded bodies at most
/// 8,995 and 8,999 characters, under the 9,000-character cap).
#[test]
fn relate_and_onboard_do_not_grow_in_012() {
    let relate = plumb_core::skills::body("relate").unwrap().chars().count();
    assert!(relate <= 8_995, "relate is {relate} characters");
    let onboard = plumb_core::skills::body("onboard").unwrap().chars().count();
    assert!(onboard <= 8_999, "onboard is {onboard} characters");
}
