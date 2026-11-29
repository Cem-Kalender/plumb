//! 006 US5 numberings in the core (T051, T052, T054, T055): `[numberings.<name>]` schema errors
//! (contracts/schema-toml.md), the definitions of the numbering fixture against its hand-written
//! `expected/definitions.tsv`, and the `numbering.*` validation findings.

mod common;

use std::fs;

use common::{fixture_dir, load_fixture};
use plumb_core::numbering::{self, KeyIndex};
use plumb_core::schema::{CaseRule, Scope, UndefinedRule, parse_schema};
use plumb_core::validate::validate;
use serde_json::Value;

/// Every schema-error case of `tests/fixtures/numbering-schema-errors/` produces exactly its
/// hand-written errors (key, code, message), sorted.
#[test]
fn numbering_schema_error_fixtures() {
    let root = fixture_dir("numbering-schema-errors");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir() && !p.ends_with("unknown-register"))
        .collect();
    dirs.sort();
    let names: Vec<&str> = dirs
        .iter()
        .map(|d| d.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "empty-scope",
            "entries-key-alphabet",
            "invalid-name",
            "invalid-pattern",
            "invalid-value",
            "missing-description",
            "missing-key",
            "pattern-matches-empty",
            "unknown-doc-type",
            "unknown-key",
        ]
    );
    for dir in dirs {
        let text = fs::read_to_string(dir.join("plumb.toml")).unwrap();
        let expected: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("expected.json")).unwrap()).unwrap();
        let expected: Vec<(String, String, String)> = expected
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["key"].as_str().unwrap().to_string(),
                    e["code"].as_str().unwrap().to_string(),
                    e["message"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        let errors = parse_schema(&text).expect_err(&format!("{} must fail", dir.display()));
        let got: Vec<(String, String, String)> = errors
            .iter()
            .map(|e| (e.key.clone(), e.code.to_string(), e.message.clone()))
            .collect();
        assert_eq!(got, expected, "{}", dir.display());
    }
}

/// The numbering fixture's schema parses into the numberings its README states.
#[test]
fn numbering_fixture_schema_parses() {
    let text = fs::read_to_string(fixture_dir("numbering").join("plumb.toml")).unwrap();
    let s = parse_schema(&text).unwrap();
    let names: Vec<&str> = s.numberings.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        ["adr", "b-policies", "b-procedures", "ctl", "kpi", "std"]
    );
    let adr = &s.numberings["adr"];
    assert_eq!(adr.pattern, "ADR-[0-9]+");
    assert_eq!(adr.case, CaseRule::Ignore);
    assert_eq!(adr.undefined, UndefinedRule::Advisory);
    assert_eq!(adr.scope, Scope::All);
    assert!(!adr.entries);
    assert_eq!(
        adr.registers.iter().collect::<Vec<_>>(),
        ["register-decisions"]
    );
    let bp = &s.numberings["b-procedures"];
    assert_eq!(
        bp.scope,
        Scope::Listed {
            globs: vec!["procedures/**".to_string()],
            doc_types: ["procedure".to_string()].into(),
        }
    );
    assert_eq!(bp.case, CaseRule::Exact);
    assert_eq!(s.numberings["ctl"].undefined, UndefinedRule::Finding);
    let std = &s.numberings["std"];
    assert!(std.registers.is_empty());
    assert_eq!(std.register_types.iter().collect::<Vec<_>>(), ["standard"]);
    let variant =
        fs::read_to_string(fixture_dir("numbering").join("variants/adr-finding.toml")).unwrap();
    let v = parse_schema(&variant).unwrap();
    assert_eq!(v.numberings["adr"].undefined, UndefinedRule::Finding);
}

/// Every definition of the numbering fixture (FR-031): table rows (not header rows, emphasis
/// and code spans around the key), top-level list items (not nested ones, not paragraphs),
/// headings of levels 2–6 (not the level-1 title), registers by ID and by document type.
#[test]
fn numbering_fixture_definitions() {
    let corpus = load_fixture("numbering");
    let parsed = corpus.parse();
    let compiled = numbering::compile(&corpus.schema);
    let docs = &parsed.documents;
    let index = KeyIndex::build(&compiled, docs, |di| {
        corpus.files().get(&docs[di].path).map(String::as_str)
    });
    let mut got: Vec<String> = Vec::new();
    for defs in index.defs.values() {
        for d in defs {
            let doc = &docs[d.doc];
            let id = doc.id.as_ref().unwrap().as_str();
            let owner = match d.owner {
                None => id.to_string(),
                Some(s) => format!("{id}#{}", doc.sections[s].anchor.as_str()),
            };
            got.push(format!(
                "{}\t{}\t{}:{}\t{owner}",
                d.numbering,
                d.key,
                doc.path.as_str(),
                d.line
            ));
        }
    }
    got.sort();
    let text =
        fs::read_to_string(fixture_dir("numbering").join("expected/definitions.tsv")).unwrap();
    let mut want: Vec<String> = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    want.sort();
    assert_eq!(got, want);
}

/// The `numbering.duplicate` findings of the numbering fixture, as `expected/findings.json`
/// states them (the `citation.undefined` findings there are checked with the CLI in
/// `crates/plumb/tests/onboarding_numbering.rs`, `numbering_fixture_findings`).
#[test]
fn numbering_fixture_duplicate_findings() {
    let corpus = load_fixture("numbering");
    let v = validate(&corpus);
    let got: Vec<Value> = v
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str().starts_with("numbering."))
        .map(|f| {
            serde_json::json!({
                "rule": f.rule.as_str(),
                "path": f.path.as_str(),
                "line": f.line,
                "value": f.value,
                "related": f.related.iter().map(|l| format!("{}:{}", l.path.as_str(), l.line)).collect::<Vec<_>>(),
            })
        })
        .collect();
    let want: Vec<Value> = serde_json::from_str::<Vec<Value>>(
        &fs::read_to_string(fixture_dir("numbering").join("expected/findings.json")).unwrap(),
    )
    .unwrap()
    .into_iter()
    .filter(|f| f["rule"].as_str().unwrap().starts_with("numbering."))
    .collect();
    assert_eq!(got, want);
    let dup = v
        .result
        .findings
        .iter()
        .find(|f| f.rule.as_str() == "numbering.duplicate")
        .unwrap();
    assert_eq!(
        dup.message,
        "key `ADR-25` of numbering `adr` is defined 2 times in this register"
    );
}

/// `numbering.unknown-register` (FR-030): a register ID that names no document is a finding at
/// `plumb.toml`, with the closest document ID as suggestion.
#[test]
fn unknown_register_is_a_finding() {
    let corpus = load_fixture("numbering-schema-errors/unknown-register");
    let v = validate(&corpus);
    let got: Vec<Value> = v
        .result
        .findings
        .iter()
        .map(|f| {
            serde_json::json!({
                "rule": f.rule.as_str(),
                "path": f.path.as_str(),
                "line": f.line,
                "value": f.value,
                "suggestion": f.suggestion,
            })
        })
        .collect();
    let want: Vec<Value> = serde_json::from_str(
        &fs::read_to_string(
            fixture_dir("numbering-schema-errors/unknown-register").join("expected-findings.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(got, want);
    let f = &v.result.findings[1];
    assert_eq!(
        f.message,
        "register `register-decisons` of numbering `adr` names no document"
    );
    assert_eq!(
        f.fix,
        "set `registers` of [numberings.adr] in plumb.toml to the ID of the document that defines the keys, or create that document"
    );
}

/// Schemas without numberings keep every finding (no `numbering.*` rule fires).
#[test]
fn no_numberings_no_numbering_findings() {
    let corpus = load_fixture("validate-clean");
    assert!(corpus.schema.numberings.is_empty());
    let v = validate(&corpus);
    assert!(
        v.result
            .findings
            .iter()
            .all(|f| !f.rule.as_str().starts_with("numbering."))
    );
}

/// Code spans render as their content (contracts/schema-toml.md "Definitions"), also when the
/// code span is the item's only content; a key after another excluded element defines nothing;
/// definitions inside a blockquote's list are not top-level.
#[test]
fn code_span_definitions() {
    let example = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap();
    let schema = parse_schema(&format!(
        "{example}\n[numberings.c]\ndescription = \"Checks.\"\npattern = \"C[0-9]+\"\nregisters = [\"rule-checks\"]\n"
    ))
    .unwrap();
    let mut corpus = plumb_core::Corpus::new(schema);
    let text = "---\nid: rule-checks\ntype: rule\ntitle: Checks\n---\n# Checks\n\n- `C1`\n- `C2` second\n- <span>x</span> `C3`\n- C4 then `C9`\n\n> - C5 quoted\n";
    corpus.insert_file(
        plumb_core::model::RelPath::new("rules/checks.md").unwrap(),
        text,
    );
    let parsed = corpus.parse();
    let compiled = numbering::compile(&corpus.schema);
    let docs = &parsed.documents;
    let index = KeyIndex::build(&compiled, docs, |_| Some(text));
    let got: Vec<(String, u32)> = index
        .defs
        .values()
        .flatten()
        .map(|d| (d.key.clone(), d.line))
        .collect();
    assert_eq!(
        got,
        [
            ("C1".to_string(), 8),
            ("C2".to_string(), 9),
            ("C4".to_string(), 11)
        ]
    );
}

/// FR-031 (contracts/schema-toml.md "Definitions"): only top-level table rows, list items and
/// headings define keys. The same forms inside a blockquote, a list item or a footnote define
/// nothing; their keys stay citations (here: of the register's own numbering, undefined).
#[test]
fn definitions_are_top_level_only() {
    let example = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap();
    let schema = parse_schema(&format!(
        "{example}\n[numberings.c]\ndescription = \"Checks.\"\npattern = \"C[0-9]+\"\nregisters = [\"rule-checks\"]\n"
    ))
    .unwrap();
    let mut corpus = plumb_core::Corpus::new(schema);
    let text = "---\nid: rule-checks\ntype: rule\ntitle: Checks\n---\n# Checks\n\n\
| Key | Text |\n|-----|------|\n| C1 | top row |\n\n## C2 top heading\n\n- C3 top item\n\n\
> | Key | Text |\n> |-----|------|\n> | C10 | quoted row |\n\n\
> ### C11 quoted heading\n\n\
- item\n\n  | Key | Text |\n  |-----|------|\n  | C12 | row in an item |\n\n\
- item\n\n  ### C13 heading in an item\n\n\
> - C16 item in a blockquote\n\n\
- item\n  - C17 nested item\n\n\
Note.[^n]\n\n[^n]: Footnote.\n\n    | Key | Text |\n    |-----|------|\n    | C14 | row in a footnote |\n\n\
[^m]: Footnote.\n\n    ### C15 heading in a footnote\n";
    corpus.insert_file(
        plumb_core::model::RelPath::new("rules/checks.md").unwrap(),
        text,
    );
    let parsed = corpus.parse();
    let compiled = numbering::compile(&corpus.schema);
    let index = KeyIndex::build(&compiled, &parsed.documents, |_| Some(text));
    let got: Vec<&str> = index
        .defs
        .values()
        .flatten()
        .map(|d| d.key.as_str())
        .collect();
    assert_eq!(got, ["C1", "C2", "C3"]);
    // The nested forms parse as the forms they are (the container rule, not the form, excludes
    // them). Footnotes are not enabled in plumb's Markdown options, so text indented under a
    // footnote label is an indented code block: no text block at all (and so no definition).
    let blocks = &parsed.documents[0].text_blocks;
    for key in ["C14", "C15"] {
        assert!(!blocks.iter().any(|b| b.text.contains(key)), "{key}");
    }
    for key in ["C10", "C11", "C12", "C13"] {
        let b = blocks
            .iter()
            .find(|b| b.text.contains(key))
            .unwrap_or_else(|| panic!("{key}"));
        assert!(!b.top_level, "{key}: {:?}", b.form);
        assert!(
            matches!(
                b.form,
                plumb_core::parse::markdown::BlockForm::TableRow { .. }
                    | plumb_core::parse::markdown::BlockForm::Heading { .. }
            ),
            "{key}: {:?}",
            b.form
        );
    }
    // Regression cases: a list inside a blockquote and a nested list item.
    for key in ["C16", "C17"] {
        let b = blocks
            .iter()
            .find(|b| b.text.contains(key))
            .unwrap_or_else(|| panic!("{key}"));
        assert!(!b.top_level, "{key}: {:?}", b.form);
        assert_eq!(
            b.form,
            plumb_core::parse::markdown::BlockForm::ListItem { top_level: false },
            "{key}"
        );
    }
}
