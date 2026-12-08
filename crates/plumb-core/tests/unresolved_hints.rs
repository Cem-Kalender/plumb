//! 011 T010 (US2; spec FR-010–FR-013, rows P1–P17 with P3b and P3c; data-model.md
//! `UnresolvedPath.hint`, `UnresolvedPath.matches`; research R2): one test per row of the spec's
//! US2 table, on small in-memory corpora, named after the row. Every expectation is written by
//! hand from the spec table: each test first asserts that the written path is unresolved (no
//! reading names a corpus file), then its `hint` and `matches`, and that its status and the
//! counts are the hand-written ones (the hints change neither).
//!
//! Every file gets a frontmatter block (`id: doc-<slug of its path>`, `type: doc`); the written
//! path is on line 7 of the mentioning file, `notes/index.md` unless the row names another.

use plumb_core::Corpus;
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[doc_types.doc]
description = "A document."
id_prefix = "doc"
dir = "docs"
[doc_types.doc.fields.title]
description = "Short title."
required = true
kind = "string"

[ref_types.see-also]
description = "Related reading."
class = "soft"

[mentions]
addresses = "see-also"
"#;

/// The default mentioning file.
const INDEX: &str = "notes/index.md";

/// `doc-` and the path without `.md`, lowercased, every other run of characters one hyphen.
fn id_of(path: &str) -> String {
    let stem = path.strip_suffix(".md").unwrap_or(path);
    let mut slug = String::new();
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    format!("doc-{}", slug.trim_matches('-'))
}

/// A document at `path` whose line 7 is `line`.
fn doc(path: &str, line: &str) -> String {
    format!(
        "---\nid: {}\ntype: doc\ntitle: T\n---\n\n{line}\n",
        id_of(path)
    )
}

/// A corpus of `files` (each a document with an empty line 7) and the mentioning file `from`,
/// whose line 7 is `line`; `schema_tail` is appended to the schema.
fn corpus_with(schema_tail: &str, files: &[&str], from: &str, line: &str) -> Corpus {
    let schema = parse_schema(&format!("{SCHEMA}{schema_tail}")).unwrap();
    let mut c = Corpus::new(schema);
    for f in files {
        if *f != from {
            c.insert_file(RelPath::new(f).unwrap(), &doc(f, "Text."));
        }
    }
    c.insert_file(RelPath::new(from).unwrap(), &doc(from, line));
    c
}

fn corpus(files: &[&str], from: &str, line: &str) -> Corpus {
    corpus_with("", files, from, line)
}

/// `plumb mentions` (with `all`: `--all`) as JSON.
fn run(c: &Corpus, all: bool) -> Value {
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    serde_json::to_value(&r.result).unwrap()
}

/// The one unresolved path with text `text` (asserting that it is unresolved, once).
fn unresolved<'r>(r: &'r Value, text: &str) -> &'r Value {
    let found: Vec<&Value> = r["unresolved_paths"]
        .as_array()
        .map(|a| a.iter().filter(|u| u["text"] == text).collect())
        .unwrap_or_default();
    assert_eq!(found.len(), 1, "{text}: {}", r["unresolved_paths"]);
    found[0]
}

/// The counts of a run with one open unresolved path and nothing else.
fn one_open() -> Value {
    json!({"unlinked": 0, "linked": 0, "marked": 0, "dismissed": 0, "undefined": 0,
        "undefined_dismissed": 0, "unresolved_paths": 1})
}

/// Assert the unresolved path `text` written in `from` (line 7, column `column`): open, with
/// `hint` and `matches` (`None`: the member is omitted), and the counts of one open path.
fn assert_hint(
    r: &Value,
    from: &str,
    text: &str,
    column: u64,
    hint: Option<&str>,
    matches: Option<&[&str]>,
) {
    let u = unresolved(r, text);
    assert_eq!(u["path"], from);
    assert_eq!(u["line"], 7);
    assert_eq!(u["column"], column);
    assert_eq!(u["source"], id_of(from));
    assert_eq!(u["status"], "open");
    assert_eq!(u["hint"], json!(hint), "hint of {text}");
    match matches {
        Some(m) => assert_eq!(u["matches"], json!(m), "matches of {text}"),
        None => assert!(
            u.get("matches").is_none(),
            "matches of {text}: {}",
            u["matches"]
        ),
    }
    assert_eq!(r["counts"], one_open());
}

#[test]
fn p01_bare_file_name_names_one_file() {
    let c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "Eis.md",
        6,
        Some("docs/concepts/Eis.md"),
        None,
    );
}

#[test]
fn p02_partial_path() {
    let c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `concepts/Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "concepts/Eis.md",
        6,
        Some("docs/concepts/Eis.md"),
        None,
    );
}

#[test]
fn p03_two_matches_listed_beside_the_0_1_8_hint() {
    let c = corpus(&["a/Eis.md", "b/Eis.md"], INDEX, "See `Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "Eis.md",
        6,
        Some("a/Eis.md"),
        Some(&["a/Eis.md", "b/Eis.md"]),
    );
}

#[test]
fn p03b_more_than_three_matches_no_list() {
    let c = corpus(
        &["a/Eis.md", "b/Eis.md", "c/Eis.md", "d/Eis.md"],
        INDEX,
        "See `Eis.md`.",
    );
    assert_hint(&run(&c, false), INDEX, "Eis.md", 6, Some("a/Eis.md"), None);
}

#[test]
fn p03c_partial_path_matches_exclude_the_mentioning_file() {
    let from = "docs/c/x/Eis.md";
    let c = corpus(
        &["docs/a/x/Eis.md", "docs/b/x/Eis.md"],
        from,
        "See `x/Eis.md`.",
    );
    assert_hint(
        &run(&c, false),
        from,
        "x/Eis.md",
        6,
        None,
        Some(&["docs/a/x/Eis.md", "docs/b/x/Eis.md"]),
    );
}

#[test]
fn p04_components_not_characters() {
    let c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `cepts/Eis.md`.");
    assert_hint(&run(&c, false), INDEX, "cepts/Eis.md", 6, None, None);
}

#[test]
fn p05_leading_dotdot_dropped() {
    let c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `../Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "../Eis.md",
        6,
        Some("docs/concepts/Eis.md"),
        None,
    );
}

#[test]
fn p06_leading_dot_dropped() {
    let c = corpus(&["docs/x/Eis.md"], INDEX, "See `./x/Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "./x/Eis.md",
        6,
        Some("docs/x/Eis.md"),
        None,
    );
}

#[test]
fn p07_case_sensitive() {
    let c = corpus(&["docs/Eis.md"], INDEX, "See `eis.md`.");
    assert_hint(&run(&c, false), INDEX, "eis.md", 6, None, None);
}

#[test]
fn p08_partial_path_only_the_mentioning_file_ends_with_it() {
    let from = "docs/x/Eis.md";
    let c = corpus(&[], from, "See `x/Eis.md`.");
    assert_hint(&run(&c, false), from, "x/Eis.md", 6, None, None);
}

#[test]
fn p09_edit_distance_unchanged() {
    let c = corpus(&["Eis.md"], INDEX, "See `Eiss.md`.");
    assert_hint(&run(&c, false), INDEX, "Eiss.md", 6, Some("Eis.md"), None);
    // `docs/Eis.md` instead: no suffix match, 6 edits away, no hint.
    let c = corpus(&["docs/Eis.md"], INDEX, "See `Eiss.md`.");
    assert_hint(&run(&c, false), INDEX, "Eiss.md", 6, None, None);
}

#[test]
fn p10_fragment_dropped() {
    let c = corpus(&["docs/Eis.md"], INDEX, "See [ice](Eis.md#sec).");
    assert_hint(
        &run(&c, false),
        INDEX,
        "Eis.md",
        11,
        Some("docs/Eis.md"),
        None,
    );
}

#[test]
fn p11_dismissed_keeps_its_hint() {
    let mut c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `Eis.md`.");
    c.set_notlinks(
        "{\"plumb_notlinks\":1}\n{\"from\":\"doc-notes-index\",\"to\":\"path:\",\"text\":\"Eis.md\",\"reason\":\"an example name\"}\n",
        true,
    );
    // Not listed by default; with `--all` listed as dismissed, the hint kept.
    let r = run(&c, false);
    assert!(r.get("unresolved_paths").is_none(), "{r}");
    let r = run(&c, true);
    let u = unresolved(&r, "Eis.md");
    assert_eq!(u["status"], "dismissed");
    assert_eq!(u["hint"], "docs/concepts/Eis.md");
    assert!(u.get("matches").is_none());
    assert_eq!(
        r["counts"],
        json!({"unlinked": 0, "linked": 0, "marked": 0, "dismissed": 0, "undefined": 0,
            "undefined_dismissed": 0, "unresolved_dismissed": 1})
    );
}

#[test]
fn p12_written_from_the_root() {
    let c = corpus(&["docs/concepts/Eis.md"], INDEX, "See `/concepts/Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "/concepts/Eis.md",
        6,
        Some("docs/concepts/Eis.md"),
        None,
    );
}

#[test]
fn p13_dot_component_dropped() {
    let c = corpus(&["docs/x/Eis.md"], INDEX, "See `x/./Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "x/./Eis.md",
        6,
        Some("docs/x/Eis.md"),
        None,
    );
}

/// `unresolved_paths = "finding"` appended to the schema's `[mentions]` table.
const STRICT: &str = "unresolved_paths = \"finding\"\n";

/// The `path.unresolved` findings of `c`: (path, line, value, suggestion).
fn strict_findings(c: &Corpus) -> Vec<(String, u32, String, Option<String>)> {
    validate(c)
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "path.unresolved")
        .map(|f| {
            (
                f.path.as_str().to_string(),
                f.line,
                f.value.clone(),
                f.suggestion.clone(),
            )
        })
        .collect()
}

#[test]
fn p14_strict_two_matches_suggests_the_0_1_8_hint() {
    let c = corpus_with(STRICT, &["a/Eis.md", "b/Eis.md"], INDEX, "See `Eis.md`.");
    let r = run(&c, false);
    let u = unresolved(&r, "Eis.md");
    assert_eq!(u["hint"], "a/Eis.md");
    assert_eq!(u["matches"], json!(["a/Eis.md", "b/Eis.md"]));
    assert!(u["notlink_command"].is_null());
    assert_eq!(
        strict_findings(&c),
        [(
            INDEX.to_string(),
            7,
            "Eis.md".to_string(),
            Some("a/Eis.md".to_string())
        )]
    );
    // Finding and status unchanged: the one finding, no input error (its exit code 1 is
    // asserted on the CLI, crates/plumb/tests/cli_path_hints.rs).
    let v = validate(&c);
    assert_eq!(v.result.findings.len(), 1, "{:?}", v.result.findings);
    assert!(v.errors.is_empty());
    assert_eq!(u["status"], "open");
}

#[test]
fn p15_percent_decoded() {
    let c = corpus(&["docs/Eis x.md"], INDEX, "See `Eis%20x.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "Eis%20x.md",
        6,
        Some("docs/Eis x.md"),
        None,
    );
}

#[test]
fn p16_inner_dotdot_resolved_as_a_reading() {
    let c = corpus(&["docs/Eis.md"], INDEX, "See `x/../Eis.md`.");
    assert_hint(
        &run(&c, false),
        INDEX,
        "x/../Eis.md",
        6,
        Some("docs/Eis.md"),
        None,
    );
}

#[test]
fn p17_edit_distance_hint_may_name_the_mentioning_file() {
    let from = "docs/Eis.md";
    let c = corpus(&[], from, "See `doc/Eis.md`.");
    assert_hint(
        &run(&c, false),
        from,
        "doc/Eis.md",
        6,
        Some("docs/Eis.md"),
        None,
    );
}

/// Spec FR-011, research R2: under `unresolved_paths = "finding"` the finding's `suggestion` is
/// the path's default-mode `hint` for one suffix match, 2–3 matches, none and more than 3 (with
/// 2–3 or none it is 0.1.8's edit-distance hint); `matches` never enter the finding; which
/// findings exist, their rule, value and the exit code are unchanged.
#[test]
fn strict_suggestion_is_the_hint() {
    // (files, written path, the default-mode hint, which is also 0.1.8's suggestion unless
    // exactly one file matches).
    let cases: [(&[&str], &str, Option<&str>); 5] = [
        // One suffix match: the match (0.1.8: none, `docs/concepts/Eis.md` is far).
        (
            &["docs/concepts/Eis.md"],
            "Eis.md",
            Some("docs/concepts/Eis.md"),
        ),
        // 2 matches: 0.1.8's edit-distance hint.
        (&["a/Eis.md", "b/Eis.md"], "Eis.md", Some("a/Eis.md")),
        // 3 matches.
        (
            &["a/Eis.md", "b/Eis.md", "c/Eis.md"],
            "Eis.md",
            Some("a/Eis.md"),
        ),
        // More than 3.
        (
            &["a/Eis.md", "b/Eis.md", "c/Eis.md", "d/Eis.md"],
            "Eis.md",
            Some("a/Eis.md"),
        ),
        // None: 0.1.8's hint (`Eis.md` at the root, 1 edit away), or none.
        (&["Eis.md"], "Eiss.md", Some("Eis.md")),
    ];
    for (files, text, hint) in cases {
        let line = format!("See `{text}`.");
        let advisory = corpus(files, INDEX, &line);
        let r = run(&advisory, false);
        assert_eq!(unresolved(&r, text)["hint"], json!(hint), "{files:?}");
        let strict = corpus_with(STRICT, files, INDEX, &line);
        assert_eq!(
            strict_findings(&strict),
            [(
                INDEX.to_string(),
                7,
                text.to_string(),
                hint.map(str::to_string)
            )],
            "{files:?}"
        );
        let v = validate(&strict);
        let f = v
            .result
            .findings
            .iter()
            .find(|f| f.rule.as_str() == "path.unresolved")
            .unwrap();
        let fv = serde_json::to_value(f).unwrap();
        assert!(fv.get("matches").is_none(), "{fv}");
        assert_eq!(
            fv["message"],
            format!("`{text}` names no file of the corpus")
        );
        assert_eq!(fv["fix"], "correct the path, or create the file");
        assert_eq!(v.result.findings.len(), 1, "{:?}", v.result.findings);
        assert!(v.errors.is_empty());
        // The advisory corpus has no finding: the hint is advisory only.
        assert!(validate(&advisory).result.findings.is_empty());
    }
    // No hint at all: `cepts/Eis.md` (no suffix match, 8 edits away).
    let strict = corpus_with(
        STRICT,
        &["docs/concepts/Eis.md"],
        INDEX,
        "See `cepts/Eis.md`.",
    );
    assert_eq!(
        strict_findings(&strict),
        [(INDEX.to_string(), 7, "cepts/Eis.md".to_string(), None)]
    );
}
