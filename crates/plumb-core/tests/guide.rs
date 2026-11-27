//! Golden tests of `plumb guide` (T106, US8, FR-037/FR-038): the generated skill against
//! hand-written expectations, the JSON result, the `--check` comparison and determinism.

mod common;

use std::fs;

use common::fixture_dir;
use std::path::Path;

use plumb_core::guide::{
    CheckStatus, CorpusRoot, DEFAULT_PATH, GuideResult, RootBase, generate as generate_at,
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

/// Scenario 1 / Principle II: changing one description changes exactly that line.
#[test]
fn changed_description_changes_only_its_line() {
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
        [(
            "Related reading. Informational.",
            "Background reading on a related topic. Informational."
        )]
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
    // Right after the include and exclude patterns, before the commands.
    assert!(
        lines[at - 2].starts_with("- Exclude: "),
        "{}",
        lines[at - 2]
    );
    assert_eq!(lines[at + 2], "## After editing");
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
