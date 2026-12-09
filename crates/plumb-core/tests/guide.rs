//! Golden tests of `plumb guide` (T106, US8, FR-037/FR-038): the generated skill against
//! hand-written expectations, the JSON result, the `--check` comparison and determinism.

mod common;

use std::fs;

use common::fixture_dir;
use std::path::Path;

use plumb_core::guide::{
    Access, CheckStatus, CorpusRoot, DEFAULT_PATH, GuideResult, RootBase, generate as generate_at,
    generate_for,
};
use plumb_core::output::Envelope;
use plumb_core::schema::{Schema, parse_schema};

fn schema_text(fixture: &str) -> String {
    fs::read_to_string(fixture_dir(fixture).join("plumb.toml")).unwrap()
}

fn schema(fixture: &str) -> Schema {
    parse_schema(&schema_text(fixture)).unwrap()
}

/// The guide at its default path below the corpus root (the corpus root is the project
/// directory).
fn generate(schema: &Schema) -> String {
    generate_at(schema, &CorpusRoot::default_location())
}

fn check(schema: &Schema, existing: Option<&str>) -> CheckStatus {
    plumb_core::guide::check(schema, &CorpusRoot::default_location(), existing)
}

fn read(fixture: &str, file: &str) -> String {
    fs::read_to_string(fixture_dir(fixture).join(file)).unwrap()
}

/// Line-by-line comparison, so a failure shows the first differing line.
fn assert_text_eq(actual: &str, expected: &str) {
    for (i, (a, e)) in actual.lines().zip(expected.lines()).enumerate() {
        assert_eq!(a, e, "line {}", i + 1);
    }
    assert_eq!(actual, expected);
}

#[test]
fn golden_example_schema() {
    assert_text_eq(
        &generate(&schema("guide/example")),
        &read("guide/example", "expected-SKILL.md"),
    );
}

/// Field kinds, no terms, no excludes, a hard type that allows cycles, a class selector, `max`,
/// a type without fields, a multi-line description and a name that needs quoting.
#[test]
fn golden_all_kinds() {
    assert_text_eq(
        &generate(&schema("guide/kinds")),
        &read("guide/kinds", "expected-SKILL.md"),
    );
}

/// Scenario 1 / Principle II: changing one description changes exactly its lines: the
/// reference type's own section and its entry in decision rule 5 (002 US7).
#[test]
fn changed_description_changes_only_its_lines() {
    let before = generate(&schema("guide/example"));
    let after = generate(&schema("guide/changed"));
    let diff: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(before.lines().count(), after.lines().count());
    assert_eq!(
        diff,
        [
            (
                "   - `see-also` (soft): Related reading. Informational.",
                "   - `see-also` (soft): Background reading on a related topic. Informational."
            ),
            (
                "Related reading. Informational.",
                "Background reading on a related topic. Informational."
            )
        ]
    );
}

/// Scenario 2: byte-identical for the same schema, whatever the order of its tables.
#[test]
fn deterministic_output() {
    let text = schema_text("guide/example");
    let first = generate(&parse_schema(&text).unwrap());
    assert_eq!(first, generate(&parse_schema(&text).unwrap()));
    // Swap table order: `regulation` after the other doc types, `requires` after the other
    // ref types (constraints keep their written order: it is part of the schema).
    let at = |needle: &str| text.find(needle).unwrap();
    let (a, b, c, d, e) = (
        at("[doc_types.regulation]"),
        at("[doc_types.rule]"),
        at("[ref_types.requires]"),
        at("[ref_types.uses-term]"),
        at("[[constraints]]"),
    );
    let moved = [
        &text[..a],
        &text[b..c],
        &text[a..b],
        &text[d..e],
        &text[c..d],
        &text[e..],
    ]
    .concat();
    assert_ne!(moved, text);
    let reordered_schema = parse_schema(&moved).unwrap();
    assert_eq!(reordered_schema, parse_schema(&text).unwrap());
    assert_eq!(first, generate(&reordered_schema));
}

/// Scenario 3 / FR-038: committed guidance generated from an older schema is out of date.
#[test]
fn check_detects_outdated_guidance() {
    let committed = read("guide/changed", ".claude/skills/plumb/SKILL.md");
    assert_eq!(
        check(&schema("guide/changed"), Some(&committed)),
        CheckStatus::Mismatch
    );
    assert_eq!(
        check(&schema("guide/example"), Some(&committed)),
        CheckStatus::Match
    );
    assert_eq!(check(&schema("guide/example"), None), CheckStatus::Mismatch);
    // Line endings and a byte-order mark are not content (a CRLF checkout still matches).
    let crlf = format!("\u{feff}{}", committed.replace('\n', "\r\n"));
    assert_eq!(
        check(&schema("guide/example"), Some(&crlf)),
        CheckStatus::Match
    );
    let edited = committed.replace("Official short title.", "Official title.");
    assert_eq!(
        check(&schema("guide/example"), Some(&edited)),
        CheckStatus::Mismatch
    );
}

/// contracts/output-json.md: `{ "path": RelPath, "check": "match" | "mismatch" | null }`.
#[test]
fn golden_json_result() {
    let json = |check| {
        Envelope::new(
            "guide",
            true,
            GuideResult {
                path: DEFAULT_PATH.to_string(),
                check,
                refused: None,
            },
            vec![],
        )
        .to_json()
    };
    assert_eq!(
        json(Some(CheckStatus::Mismatch)),
        r#"{
  "plumb_format": 1,
  "command": "guide",
  "complete": true,
  "result": {
    "path": ".claude/skills/plumb/SKILL.md",
    "check": "mismatch"
  },
  "errors": []
}
"#
    );
    assert!(json(Some(CheckStatus::Match)).contains(r#""check": "match""#));
    assert!(json(None).contains(r#""check": null"#));
}

// ---- the corpus root (002 US5, T059, FR-031) ----

/// The default guide's root paragraph, written by hand (also in the golden files).
const DEFAULT_ROOT: &str = "The corpus root is `.`, relative to the project directory (the directory that contains `.claude/`). Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute).\n";

#[test]
fn default_guide_names_the_root_as_the_project_directory() {
    let text = generate(&schema("guide/example"));
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("The corpus root is"))
        .expect("root line");
    // First in "How to reach plumb", right after the include and exclude patterns, before how
    // to run the commands (002 US7, FR-048).
    assert_eq!(lines[at - 2], "## How to reach plumb");
    assert!(
        lines[at - 4].starts_with("- Exclude: "),
        "{}",
        lines[at - 4]
    );
    assert!(
        lines[at + 2].starts_with("Run the `plumb` commands below in a shell."),
        "{}",
        lines[at + 2]
    );
    assert_eq!(format!("{}\n", lines[at]), DEFAULT_ROOT);
}

/// `--out .claude/skills/plumb/SKILL.md` from a project directory above `kb/`: the root is
/// `kb`, relative to the project directory, with the command to run from there.
#[test]
fn guide_in_the_project_claude_directory_names_the_root_below_it() {
    let root = CorpusRoot::locate(
        Path::new("/work/project/.claude/skills/plumb/SKILL.md"),
        Path::new("/work/project/kb"),
    );
    assert_eq!(
        root,
        CorpusRoot {
            path: "kb".into(),
            base: RootBase::ProjectDir
        }
    );
    let want = "The corpus root is `kb`, relative to the project directory (the directory that contains `.claude/`). Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute); from the project directory, that is `plumb --root kb <command>`.\n";
    let s = schema("guide/example");
    let text = generate_at(&s, &root);
    // Exactly the root line differs from the default guide.
    assert_eq!(text, generate(&s).replace(DEFAULT_ROOT, want));
    assert!(text.contains(want));
    // The default location below the corpus root is the root itself.
    assert_eq!(
        CorpusRoot::locate(
            Path::new("/work/project/kb/.claude/skills/plumb/SKILL.md"),
            Path::new("/work/project/kb"),
        ),
        CorpusRoot::default_location()
    );
    // `--check` compares against the guide for the same location.
    assert_eq!(
        plumb_core::guide::check(&s, &root, Some(&text)),
        CheckStatus::Match
    );
    assert_eq!(check(&s, Some(&text)), CheckStatus::Mismatch);
}

/// A guide written outside any `.claude` directory: the root relative to the guide file's
/// directory.
#[test]
fn guide_elsewhere_names_the_root_relative_to_its_own_directory() {
    let root = CorpusRoot::locate(
        Path::new("/work/project/docs/agents/plumb.md"),
        Path::new("/work/project/kb"),
    );
    assert_eq!(
        root,
        CorpusRoot {
            path: "../../kb".into(),
            base: RootBase::GuideDir
        }
    );
    let want = "The corpus root is `../../kb`, relative to the directory that contains this file. Run plumb commands from the corpus root or a directory below it: plumb finds the corpus root by searching the working directory and its parents for `plumb.toml`. From any other directory, pass the corpus root with `--root` (relative to the working directory, or absolute); from this file's directory, that is `plumb --root ../../kb <command>`.\n";
    let s = schema("guide/example");
    assert_eq!(
        generate_at(&s, &root),
        generate(&s).replace(DEFAULT_ROOT, want)
    );
    // A guide inside the corpus, outside `.claude`: the root is above it.
    assert_eq!(
        CorpusRoot::locate(
            Path::new("/work/project/kb/rules/agents/plumb.md"),
            Path::new("/work/project/kb"),
        ),
        CorpusRoot {
            path: "../..".into(),
            base: RootBase::GuideDir
        }
    );
    // A root that needs quoting in the command.
    let odd = CorpusRoot {
        path: "my kb".into(),
        base: RootBase::ProjectDir,
    };
    assert!(
        generate_at(&s, &odd)
            .contains("from the project directory, that is `plumb --root 'my kb' <command>`.")
    );
}

// ---- the workflow and decision rules (002 US7, T080, FR-048–FR-051) ----

const RULES: &str = "guide/decision-rules";

/// The hand-written guide for the example schema at its default path (CLI access).
fn rules_guide() -> String {
    read(RULES, ".claude/skills/plumb/SKILL.md")
}

/// Scenario 1: the example schema's guide has the workflow, rules 1–6 and the hard and soft
/// reference types listed from the schema with their descriptions.
#[test]
fn golden_decision_rules() {
    let expected = rules_guide();
    assert_text_eq(&generate(&schema(RULES)), &expected);
    // The decision-rules fixture holds the example schema; every committed copy of its guide
    // is the same file.
    assert_eq!(schema(RULES), schema("guide/example"));
    assert_eq!(read("guide/example", "expected-SKILL.md"), expected);
    assert_eq!(
        read("guide/changed", ".claude/skills/plumb/SKILL.md"),
        expected
    );
    for heading in ["## How to reach plumb", "## Workflow", "## Decision rules"] {
        assert_eq!(
            expected.lines().filter(|l| *l == heading).count(),
            1,
            "{heading}"
        );
    }
}

/// The rules section of a guide: from its heading to the next section.
fn rules_section(text: &str) -> &str {
    let start = text.find("## Decision rules\n").expect("rules section");
    let end = start
        + text[start..]
            .find("\n## Frontmatter\n")
            .expect("next section");
    &text[start..end]
}

/// Scenario 2: without hard reference types the rules about requirements and passed-on review
/// are still there, but they name no type the schema does not define.
#[test]
fn golden_without_hard_types() {
    let dir = format!("{RULES}/no-hard");
    let text = generate(&schema(&dir));
    assert_text_eq(&text, &read(&dir, "expected-SKILL.md"));
    let rules = rules_section(&text);
    for n in 1..=6 {
        assert!(rules.contains(&format!("\n{n}. ")), "rule {n}");
    }
    assert!(text.contains("`plumb requirements <id or address>`"));
    assert!(text.contains("- passed-on: acknowledging a dependent passes the review on"));
    for name in ["requires", "uses-term", "builds-on", "definition"] {
        assert!(!text.contains(&format!("`{name}`")), "{name}");
    }
    assert!(rules.contains("- Hard: none defined in `plumb.toml`"));
    assert!(!rules.contains("<hard reference type>"));
    assert!(rules.contains("This rule applies once `plumb.toml` defines a hard reference type."));
}

/// FR-048: with the MCP server configured the guide names its tools; it differs from the CLI
/// guide only in that paragraph.
#[test]
fn golden_with_mcp() {
    let s = schema(RULES);
    let root = CorpusRoot::default_location();
    let mcp = generate_for(&s, &root, Access::Mcp);
    assert_text_eq(&mcp, &read(RULES, "mcp-SKILL.md"));
    assert_eq!(generate_for(&s, &root, Access::Cli), generate(&s));
    let cli = generate(&s);
    let differing: Vec<(&str, &str)> = cli
        .lines()
        .zip(mcp.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(cli.lines().count(), mcp.lines().count());
    // The access paragraph, and (003) the intro and the three whole-corpus tool lines, which
    // name tools instead of commands, the scope paragraph, which names the `mentions` tool, the
    // link line of "Unlinked mentions", which names the `link` tool, and the scripting
    // paragraph, which says the graph needs a shell; (006) the review, apply and notlink lines
    // of "Onboarding an existing knowledge base" and "Not a link", which name the tools.
    assert_eq!(differing.len(), 11, "{differing:#?}");
    assert!(
        differing[0]
            .0
            .starts_with("Run the `plumb` commands below in a shell.")
    );
    assert!(
        differing[0]
            .1
            .starts_with("The `plumb` MCP server is configured")
    );
    assert_eq!(
        differing[1],
        (
            "Three more commands answer questions about the whole knowledge base in one call:",
            "Three more tools answer questions about the whole knowledge base in one call:"
        )
    );
    for (i, (cli_name, mcp_name)) in [
        ("`plumb coverage`", "`coverage`"),
        ("`plumb mentions`", "`mentions`"),
        ("`plumb ref-profile`", "`ref_profile` (for `ref-profile`)"),
    ]
    .into_iter()
    .enumerate()
    {
        let (c, m) = differing[i + 2];
        assert!(c.starts_with(&format!("- {cli_name}: ")), "{c}");
        assert!(m.starts_with(&format!("- {mcp_name}: ")), "{m}");
    }
    let (c, m) = differing[5];
    assert!(
        c.contains("is listed by `plumb mentions`; never tell"),
        "{c}"
    );
    assert!(
        m.contains("is listed by `plumb mentions` (MCP: `mentions`); never tell"),
        "{m}"
    );
    assert_eq!(
        differing[6],
        (
            "- If the text depends on the named item or refers to it, declare the reference: `plumb link <source> <type> <target>`. Choose hard or soft by decision rule 5.",
            "- If the text depends on the named item or refers to it, declare the reference with the `link` tool (`source`, `ref_type`, `target`). Choose hard or soft by decision rule 5."
        )
    );
    for (i, tool) in [
        "(MCP: `mentions` with `review: true`)",
        "(MCP: `mentions_apply` with the decisions)",
        "(MCP: `notlink`)",
    ]
    .into_iter()
    .enumerate()
    {
        let (c, m) = differing[7 + i];
        assert_eq!(m.replacen(&format!(" {tool}"), "", 1), c);
    }
    assert_eq!(
        differing[10],
        (
            "Use `requirements`, `impact` and `coverage` first; they answer closure and coverage questions in one call. For other questions, script against `plumb graph --format json`:",
            "Use `requirements`, `impact` and `coverage` first; they answer closure and coverage questions in one call. For other questions, script against `plumb graph --format json`; no tool returns the graph, so this needs a shell:"
        )
    );
    // Byte-identical across runs.
    assert_eq!(mcp, generate_for(&s, &root, Access::Mcp));
}

/// Changing a reference type's class moves it in rule 5; rule 6 names the hard type only
/// while there is exactly one.
#[test]
fn changed_class_changes_the_reference_choice_rule() {
    let text = schema_text(RULES);
    let soft =
        "[ref_types.see-also]\ndescription = \"Related reading. Informational.\"\nclass = \"soft\"";
    assert!(text.contains(soft));
    let changed = parse_schema(&text.replace(soft, &soft.replace("\"soft\"", "\"hard\""))).unwrap();
    let before = generate(&schema(RULES));
    let after = generate(&changed);
    let diff: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(
        &diff[..2],
        [
            (
                "   - `see-also` (soft): Related reading. Informational.",
                "   - `see-also` (hard): Related reading. Informational."
            ),
            (
                "6. When a section states a value derived from another section (a number, a date, a condition computed from it), declare a hard reference from that section to the section it derives from (`plumb link <id>#<anchor> requires <id>#<anchor>`), so a change to the source is flagged for review.",
                "6. When a section states a value derived from another section (a number, a date, a condition computed from it), declare a hard reference from that section to the section it derives from (`plumb link <id>#<anchor> <hard reference type> <id>#<anchor>`), so a change to the source is flagged for review."
            )
        ]
    );
    // The rest of the diff is the reference type's own section.
    assert!(
        diff[2..]
            .iter()
            .all(|(a, _)| !rules_section(&before).contains(a))
    );
}

/// Hard types come first in rule 5, each class in byte order of the names.
#[test]
fn rule_five_lists_hard_types_first() {
    let text = schema_text(RULES);
    let soft = "[ref_types.uses-term]\ndescription = \"The source uses a term defined by the target. Informational.\"\nclass = \"soft\"";
    assert!(text.contains(soft));
    let changed = parse_schema(&text.replace(soft, &soft.replace("\"soft\"", "\"hard\""))).unwrap();
    let guide = generate(&changed);
    let entries: Vec<&str> = rules_section(&guide)
        .lines()
        .filter(|l| l.starts_with("   - `"))
        .collect();
    assert_eq!(
        entries,
        [
            "   - `requires` (hard): The source is only correct if the target stays as it is. Use when a change in the target may require changing the source.",
            "   - `uses-term` (hard): The source uses a term defined by the target. Informational.",
            "   - `see-also` (soft): Related reading. Informational.",
        ]
    );
}

/// FR-051: `guide --check` covers the new content: a guide without the rules, or with a rule
/// edited, is out of date; the MCP guide is not the CLI guide.
#[test]
fn check_covers_the_rules() {
    let s = schema(RULES);
    let committed = rules_guide();
    assert_eq!(check(&s, Some(&committed)), CheckStatus::Match);
    let without_rules = committed.replace(rules_section(&committed), "");
    assert_ne!(without_rules, committed);
    assert_eq!(check(&s, Some(&without_rules)), CheckStatus::Mismatch);
    let edited = committed.replace("Never acknowledge to get past `plumb check`. ", "");
    assert_ne!(edited, committed);
    assert_eq!(check(&s, Some(&edited)), CheckStatus::Mismatch);
    assert_eq!(
        check(&s, Some(&read(RULES, "mcp-SKILL.md"))),
        CheckStatus::Mismatch
    );
}

// ---- 003 US5 (T062, FR-030–FR-034): scope, mentions, import and scripting ----

/// With `[mentions]` the guide names the configured mention types and what a mention can name;
/// the four new sections follow the decision rules in contract order.
#[test]
fn golden_with_mentions_config() {
    let text = generate(&schema("guide/mentions"));
    assert_text_eq(&text, &read("guide/mentions", "expected-SKILL.md"));
    let order = [
        "## Decision rules",
        "## What plumb's results cover",
        "## Unlinked mentions",
        "## Importing existing material",
        "## Scripting against the graph",
        "## Frontmatter",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|h| text.find(&format!("\n{h}\n")).expect(h))
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
}

/// Principle II: the new fixed text names no document or reference type; without `[mentions]`
/// no mention type is suggested.
#[test]
fn new_sections_name_no_schema_item() {
    let text = generate(&schema("guide/kinds"));
    let start = text.find("## What plumb's results cover").unwrap();
    let end = text.find("## Frontmatter").unwrap();
    let new = &text[start..end];
    for name in ["note", "odd`name", "builds-on", "`mentions` (soft)"] {
        assert!(!new.contains(&format!("`{name}`")), "{name}");
    }
    assert!(new.contains("Choose hard or soft by decision rule 5.\n"));
    assert!(new.contains("Text that names a document or section without"));
}

/// Amended after the 003 agent eval: when scripts cannot run, the import continues by hand in
/// validated batches; no guide tells the agent to stop an import because scripts cannot run.
#[test]
fn import_never_stops_because_scripts_cannot_run() {
    let mcp = generate_for(&schema(RULES), &CorpusRoot::default_location(), Access::Mcp);
    for text in [
        generate(&schema("guide/example")),
        generate(&schema("guide/kinds")),
        generate(&schema("guide/mentions")),
        mcp,
    ] {
        let start = text.find("## Importing existing material\n").unwrap();
        let end = text.find("## Scripting against the graph\n").unwrap();
        let import = &text[start..end];
        assert!(!import.contains("stop"), "{import}");
        assert!(!import.contains("silently"), "{import}");
        assert!(
            import.contains(
                "If scripts cannot run here, convert by hand in small batches: run \
                 `plumb validate` after each batch, do step 3 by hand against the source, and \
                 say in your report that you converted by hand.\n"
            ),
            "{import}"
        );
    }
}

// ---- 004 US5 (T052, FR-038): the fixed "Seeing the whole knowledge base" paragraph ----

/// contracts/config.md "Guidance (FR-038)", written by hand as one line.
const VIEW_PARAGRAPH: &str = "**Seeing the whole knowledge base.** `plumb view` writes one self-contained HTML file (`plumb-view.html`, or `--out <path>`) that shows the knowledge base as a graph for the human owner: groups (folders by default) zoomed out, documents and their declared references zoomed in. It is for people, not for you: use `plumb graph --format json`, `requirements`, `impact` and `coverage` for questions. Grouping, hidden documents and hidden reference types are set in the optional `[view]` table of `plumb.toml` (`title`, `group_by`, `exclude`, `hide_ref_types`); never infer categories yourself — if the owner wants a grouping the schema does not have, propose a field.\n";

/// The paragraph closes the "Scripting against the graph" section, right after its field
/// list and before "## Frontmatter", in every guide (CLI and MCP access), with the same text
/// whatever the schema (Principle II).
#[test]
fn view_paragraph_closes_the_scripting_section() {
    let mcp = generate_for(&schema(RULES), &CorpusRoot::default_location(), Access::Mcp);
    for text in [
        generate(&schema("guide/example")),
        generate(&schema("guide/kinds")),
        generate(&schema("guide/mentions")),
        generate(&schema("view-nist")),
        mcp,
    ] {
        assert_eq!(text.matches(VIEW_PARAGRAPH).count(), 1, "{text}");
        let expected = format!(
            "- references with findings are missing (`complete` is `false`): fix findings \
             first.\n\n{VIEW_PARAGRAPH}\n## Frontmatter"
        );
        assert!(text.contains(&expected), "{text}");
        let scripting = text.find("## Scripting against the graph\n").unwrap();
        assert!(scripting < text.find(VIEW_PARAGRAPH).unwrap());
    }
}
