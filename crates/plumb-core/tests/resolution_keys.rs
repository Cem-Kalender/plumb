//! 008 US3 (T019; spec FR-020–FR-027, rows K1–K15; contracts/schema-toml.md "US3"): key
//! bindings in the core. One test per row of the spec's US3 table, named after the row, on the
//! synthetic `resolution-keys` fixture (truth set `expected/outcomes.json`, hand-written from
//! the fixture text; see its README), its broken twin `resolution-keys-errors` and inline
//! corpora; plus the schema errors of `binds` and `ambiguous` and the `rename-id` guard.

mod common;

use std::fs;

use common::{fixture_dir, walk};
use plumb_core::Corpus;
use plumb_core::edit::rename_id;
use plumb_core::mentions::{MentionKind, MentionsRequest, MentionsResult, mentions};
use plumb_core::model::{Address, RelPath};
use plumb_core::schema::{AmbiguousRule, BindEntry, parse_schema};
use plumb_core::validate::validate;
use serde_json::{Value, json};

/// The corpus of `tests/fixtures/<fixture>` (Markdown files except `README.md`) under the
/// schema text `schema`.
fn corpus_with(fixture: &str, schema: &str) -> Corpus {
    let root = fixture_dir(fixture);
    let mut c = Corpus::new(parse_schema(schema).unwrap());
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    for rel in files {
        if rel.ends_with(".md") && rel != "README.md" {
            let text = fs::read_to_string(root.join(&rel)).unwrap();
            c.insert_file(RelPath::new(&rel).unwrap(), &text);
        }
    }
    c
}

/// The schema text of `resolution-keys` variant `v` (`plumb` is `plumb.toml`).
fn schema_text(v: &str) -> String {
    let rel = if v == "plumb" {
        "plumb.toml".to_string()
    } else {
        format!("variants/{v}.toml")
    };
    fs::read_to_string(fixture_dir("resolution-keys").join(rel)).unwrap()
}

fn keys(v: &str) -> Corpus {
    corpus_with("resolution-keys", &schema_text(v))
}

fn all(c: &Corpus) -> MentionsResult {
    let run = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    );
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    run.result
}

/// The outcome at (path, line, column) of key text `text`, in the truth set's form.
fn outcome(r: &MentionsResult, path: &str, line: u32, column: u32, text: &str) -> Value {
    let at = |p: &RelPath, l: u32, c: u32| p.as_str() == path && l == line && c == column;
    let hits: Vec<Value> = r
        .entries
        .iter()
        .filter(|m| at(&m.path, m.line, m.column))
        .map(|m| {
            assert_eq!(m.kind, MentionKind::Key, "{path}:{line}:{column}");
            assert_eq!(m.text, text);
            json!({ "outcome": "mention", "source": m.source.as_str(), "target": m.target.as_str() })
        })
        .collect();
    let undefined: Vec<Value> = r
        .undefined
        .iter()
        .filter(|u| at(&u.path, u.line, u.column))
        .map(|u| {
            assert_eq!(u.text, text);
            json!({ "outcome": "undefined", "source": u.source.as_str(), "numbering": u.numbering, "hint": u.hint })
        })
        .collect();
    let mut found: Vec<Value> = hits.into_iter().chain(undefined).collect();
    assert!(found.len() <= 1, "{path}:{line}:{column}: {found:?}");
    if let Some(v) = found.pop() {
        return v;
    }
    match r.ambiguous_keys.iter().find(|a| a.key == text) {
        Some(a) => json!({
            "outcome": "ambiguous",
            "numbering": a.numbering,
            "definitions": a.definitions.iter().map(Address::as_str).collect::<Vec<_>>(),
        }),
        None => json!({ "outcome": "nothing" }),
    }
}

fn truth() -> Vec<Value> {
    serde_json::from_str(
        &fs::read_to_string(fixture_dir("resolution-keys").join("expected/outcomes.json")).unwrap(),
    )
    .unwrap()
}

/// Row `row` of the truth set holds for variants `plumb`, `none` and `strict` (whose mention
/// outcomes are `plumb.toml`'s).
fn check_row(row: &str) {
    let t = truth();
    let e = t
        .iter()
        .find(|e| e["row"] == row)
        .unwrap_or_else(|| panic!("row {row} in outcomes.json"));
    let (path, line, column, text) = (
        e["path"].as_str().unwrap(),
        e["line"].as_u64().unwrap() as u32,
        e["column"].as_u64().unwrap() as u32,
        e["text"].as_str().unwrap(),
    );
    for (v, want) in [("plumb", "plumb"), ("strict", "plumb"), ("none", "none")] {
        let got = outcome(&all(&keys(v)), path, line, column, text);
        assert_eq!(got, e[want], "{row} with {v}");
    }
}

#[test]
fn k01_key_in_a_policy_reads_the_scoped_numbering() {
    check_row("K1");
}

#[test]
fn k02_own_step_outside_the_bound_section_is_the_own_definition() {
    check_row("K2");
}

#[test]
fn k03_key_not_in_the_bound_list_is_undefined_in_the_binding_numbering() {
    check_row("K3");
}

#[test]
fn k04_inner_section_binding_reads_the_outer_register() {
    check_row("K4");
}

#[test]
fn k05_definition_token_in_an_inner_region_is_a_definition() {
    check_row("K5");
}

#[test]
fn k06_two_numberings_defining_a_key_are_ambiguous() {
    check_row("K6");
}

/// K7: with `ambiguous = "finding"` on `ops-b` the K6 occurrence is `citation.ambiguous`, and
/// nothing else is a finding; without it (or with only `undefined = "finding"`) there is none.
#[test]
fn k07_strict_ambiguity_is_a_finding() {
    let want: Value = serde_json::from_str(
        &fs::read_to_string(fixture_dir("resolution-keys").join("expected/findings-strict.json"))
            .unwrap(),
    )
    .unwrap();
    let got: Vec<Value> = validate(&keys("strict"))
        .result
        .findings
        .iter()
        .map(|f| {
            json!({
                "rule": f.rule.as_str(),
                "path": f.path.as_str(),
                "line": f.line,
                "value": f.value,
                "message": f.message,
                "fix": f.fix,
                "suggestion": f.suggestion,
            })
        })
        .collect();
    assert_eq!(Value::Array(got), want);
    assert!(validate(&keys("plumb")).result.findings.is_empty());
    // `undefined = "finding"` does not imply `ambiguous = "finding"` (FR-025).
    let undefined_only = schema_text("plumb").replace(
        "registers = [\"ops-b-log\"]\n",
        "registers = [\"ops-b-log\"]\nundefined = \"finding\"\n",
    );
    let c = corpus_with("resolution-keys", &undefined_only);
    assert!(
        validate(&c)
            .result
            .findings
            .iter()
            .all(|f| f.rule.as_str() != "citation.ambiguous"),
    );
    // The advisory listing is unchanged by the strict key.
    assert_eq!(
        all(&keys("strict")).ambiguous_keys,
        all(&keys("plumb")).ambiguous_keys
    );
}

#[test]
fn k08_key_defined_by_one_of_two_numberings_is_a_mention() {
    check_row("K8");
}

// ---- K9–K11: inline corpora ----

const INLINE: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[doc_types.note]
description = "A note."
id_prefix = "note"
dir = "."

[doc_types.reg]
description = "A register."
id_prefix = "reg"
dir = "registers"

[ref_types.see-also]
description = "Soft."
class = "soft"

[mentions]
addresses = "see-also"
"#;

fn note(id: &str, body: &str) -> String {
    format!("---\nid: {id}\ntype: note\n---\n# N\n\n{body}\n")
}

fn reg(id: &str, keys: &[&str]) -> String {
    let rows: String = keys.iter().map(|k| format!("| {k} | x |\n")).collect();
    format!("---\nid: {id}\ntype: reg\n---\n# R\n\n| Key | What |\n|-----|------|\n{rows}")
}

fn inline(numberings: &str, files: &[(&str, String)]) -> Corpus {
    let mut c = Corpus::new(parse_schema(&format!("{INLINE}\n{numberings}")).unwrap());
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

/// (path, line, text, target) of every key mention; (path, line, text, numbering) of every
/// undefined citation; the ambiguous keys as (key, definitions).
type Keys = (
    Vec<(String, u32, String, String)>,
    Vec<(String, u32, String, String)>,
    Vec<(String, Vec<String>)>,
);

fn key_outcomes(c: &Corpus) -> Keys {
    let r = all(c);
    (
        r.entries
            .iter()
            .filter(|m| m.kind == MentionKind::Key)
            .map(|m| {
                (
                    m.path.as_str().to_string(),
                    m.line,
                    m.text.clone(),
                    m.target.as_str().to_string(),
                )
            })
            .collect(),
        r.undefined
            .iter()
            .map(|u| {
                (
                    u.path.as_str().to_string(),
                    u.line,
                    u.text.clone(),
                    u.numbering.clone(),
                )
            })
            .collect(),
        r.ambiguous_keys
            .iter()
            .map(|a| {
                (
                    a.key.clone(),
                    a.definitions
                        .iter()
                        .map(|d| d.as_str().to_string())
                        .collect(),
                )
            })
            .collect(),
    )
}

fn s(v: &str) -> String {
    v.to_string()
}

/// Two `X` numberings: `xa` (register `reg-a`, defines X1, X2) and `xb` (register `reg-b`,
/// defines X1, X3), both scoped to nothing but `scoped/**`, with the given `binds`.
fn two_numberings(binds_a: &str, binds_b: &str) -> String {
    format!(
        r#"[numberings.xa]
description = "A."
pattern = "X[0-9]+"
registers = ["reg-a"]
scope = ["scoped/**"]
binds = {binds_a}

[numberings.xb]
description = "B."
pattern = "X[0-9]+"
registers = ["reg-b"]
scope = ["scoped/**"]
binds = {binds_b}
"#
    )
}

fn two_files() -> Vec<(&'static str, String)> {
    vec![
        ("registers/a.md", reg("reg-a", &["X1", "X2"])),
        ("registers/b.md", reg("reg-b", &["X1", "X3"])),
        ("docs/one.md", note("note-one", "Cites X1, X2 and X3.")),
        ("docs/two.md", note("note-two", "Cites X1, X2 and X3.")),
        ("other/three.md", note("note-three", "Cites X1, X2 and X3.")),
    ]
}

/// K9: overlapping regions (`docs/**` and `{docs/one.md,other/**}`), neither inner to the
/// other: at `docs/one.md` both numberings are read (X1 ambiguous, X2 and X3 each one
/// definition); where only one binds, only it is read.
#[test]
fn k09_overlapping_regions_neither_inner_tie() {
    let c = inline(
        &two_numberings(r#"["docs/**"]"#, r#"["{docs/one.md,other/**}"]"#),
        &two_files(),
    );
    let (ms, undefined, ambiguous) = key_outcomes(&c);
    assert_eq!(
        ms,
        [
            (s("docs/one.md"), 7, s("X2"), s("reg-a")),
            (s("docs/one.md"), 7, s("X3"), s("reg-b")),
            (s("docs/two.md"), 7, s("X1"), s("reg-a")),
            (s("docs/two.md"), 7, s("X2"), s("reg-a")),
            (s("other/three.md"), 7, s("X1"), s("reg-b")),
            (s("other/three.md"), 7, s("X3"), s("reg-b")),
        ]
    );
    assert_eq!(
        undefined,
        [
            (s("docs/two.md"), 7, s("X3"), s("xa")),
            (s("other/three.md"), 7, s("X2"), s("xb")),
        ]
    );
    assert_eq!(ambiguous, [(s("X1"), vec![s("reg-a"), s("reg-b")])]);
}

/// K10: both numberings bind the same region (the document by its ID and by its path): a tie,
/// both read.
#[test]
fn k10_same_region_is_a_tie() {
    let c = inline(
        &two_numberings(r#"["doc:note-one"]"#, r#"["docs/one.md"]"#),
        &two_files(),
    );
    let (ms, undefined, ambiguous) = key_outcomes(&c);
    assert_eq!(
        ms,
        [
            (s("docs/one.md"), 7, s("X2"), s("reg-a")),
            (s("docs/one.md"), 7, s("X3"), s("reg-b")),
        ]
    );
    assert!(undefined.is_empty(), "{undefined:?}");
    assert_eq!(ambiguous, [(s("X1"), vec![s("reg-a"), s("reg-b")])]);
}

/// K11: a key of another pattern (`K1`) in a region bound by an `E` numbering is resolved by
/// scope, as without `binds`.
#[test]
fn k11_other_pattern_unaffected_by_bindings() {
    let schema = r#"[numberings.e]
description = "E."
pattern = "E[0-9]+"
registers = ["reg-e"]
binds = ["docs/**"]

[numberings.k]
description = "K."
pattern = "K[0-9]+"
registers = ["reg-k"]
"#;
    let files = vec![
        ("registers/e.md", reg("reg-e", &["E1"])),
        ("registers/k.md", reg("reg-k", &["K1"])),
        ("docs/one.md", note("note-one", "Cites K1, K2 and E1.")),
    ];
    let with = key_outcomes(&inline(schema, &files));
    let without = key_outcomes(&inline(
        &schema.replace("binds = [\"docs/**\"]\n", ""),
        &files,
    ));
    assert_eq!(with, without);
    assert_eq!(
        with.0,
        [
            (s("docs/one.md"), 7, s("K1"), s("reg-k")),
            (s("docs/one.md"), 7, s("E1"), s("reg-e")),
        ]
    );
    assert_eq!(with.1, [(s("docs/one.md"), 7, s("K2"), s("k"))]);
}

#[test]
fn k12_bound_file_outside_scope_reads_the_binding_numbering() {
    check_row("K12");
}

/// K13, K14 (FR-024; contracts/schema-toml.md): the broken fixture's findings are exactly
/// `expected/findings.json` (unknown ID with its hint, unknown anchor with its hint, a glob
/// and a type matching nothing, and `citation.ambiguous` with `ambiguous = "finding"` on
/// `billing-b`).
#[test]
fn k13_k14_unknown_bind_findings() {
    let root = fixture_dir("resolution-keys-errors");
    let c = corpus_with(
        "resolution-keys-errors",
        &fs::read_to_string(root.join("plumb.toml")).unwrap(),
    );
    let want: Value =
        serde_json::from_str(&fs::read_to_string(root.join("expected/findings.json")).unwrap())
            .unwrap();
    let got: Vec<Value> = validate(&c)
        .result
        .findings
        .iter()
        .map(|f| {
            json!({
                "rule": f.rule.as_str(),
                "path": f.path.as_str(),
                "line": f.line,
                "value": f.value,
                "message": f.message,
                "fix": f.fix,
                "related": f.related,
                "suggestion": f.suggestion,
            })
        })
        .collect();
    assert_eq!(Value::Array(got), want);
}

/// K13 alone (the spec's row as written): `binds = ["doc:procedure-intak"]`.
#[test]
fn k13_unknown_doc_entry_hints_the_closest_id() {
    let schema = schema_text("plumb").replace(
        r#"binds = ["doc:procedure-intake#external-references"]"#,
        r#"binds = ["doc:procedure-intak"]"#,
    );
    let f = validate(&corpus_with("resolution-keys", &schema))
        .result
        .findings;
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].rule.as_str(), "numbering.unknown-bind");
    assert_eq!(f[0].path.as_str(), "plumb.toml");
    assert_eq!(f[0].line, 1);
    assert_eq!(f[0].value, "doc:procedure-intak");
    assert_eq!(f[0].suggestion.as_deref(), Some("procedure-intake"));
}

/// K14 alone: `binds = ["archive/**"]` with no such files: the finding, no hint.
#[test]
fn k14_glob_matching_nothing_is_an_unknown_bind() {
    let schema = schema_text("plumb").replace(
        r#"binds = ["doc:procedure-intake#external-references"]"#,
        r#"binds = ["archive/**"]"#,
    );
    let f = validate(&corpus_with("resolution-keys", &schema))
        .result
        .findings;
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].rule.as_str(), "numbering.unknown-bind");
    assert_eq!(f[0].value, "archive/**");
    assert_eq!(f[0].suggestion, None);
}

/// FR-021: an anchor declared twice, or an ID two documents declare, names nothing.
#[test]
fn duplicate_anchor_or_id_names_nothing() {
    let schema = r#"[numberings.e]
description = "E."
pattern = "E[0-9]+"
registers = ["reg-e"]
binds = ["doc:note-one#twice", "doc:note-dup"]
"#;
    let twice = "---\nid: note-one\ntype: note\n---\n# N\n\n## A\n<!-- plumb:anchor twice -->\n\nE1.\n\n## B\n<!-- plumb:anchor twice -->\n\nE1.\n";
    let c = inline(
        schema,
        &[
            ("registers/e.md", reg("reg-e", &["E1"])),
            ("docs/one.md", twice.to_string()),
            ("docs/dup-a.md", note("note-dup", "x")),
            ("docs/dup-b.md", note("note-dup", "y")),
        ],
    );
    let binds: Vec<(String, String)> = validate(&c)
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "numbering.unknown-bind")
        .map(|f| (f.value.clone(), f.message.clone()))
        .collect();
    assert_eq!(
        binds,
        [
            (
                s("doc:note-dup"),
                s(
                    "`binds` entry `doc:note-dup` of numbering `e` names no part of the corpus: `note-dup` is not a unique document ID"
                )
            ),
            (
                s("doc:note-one#twice"),
                s(
                    "`binds` entry `doc:note-one#twice` of numbering `e` names no part of the corpus: `note-one` declares no anchor `twice` (or declares it twice)"
                )
            ),
        ]
    );
}

/// K15: without `binds` (and `ambiguous`) the resolution is 0.1.4's: the `none` variant gives
/// exactly the `none` column of the truth set (no other key outcome), and its schema carries
/// no binding. Byte identity of every pre-008 fixture is `guard_006`/`guard_007`/`guard_008`.
#[test]
fn k15_no_binds_is_0_1_4_resolution() {
    let schema = parse_schema(&schema_text("none")).unwrap();
    assert!(schema.numberings.values().all(|n| n.binds.is_empty()));
    assert!(
        schema
            .numberings
            .values()
            .all(|n| n.ambiguous == AmbiguousRule::Advisory)
    );
    let r = all(&keys("none"));
    for e in truth() {
        let got = outcome(
            &r,
            e["path"].as_str().unwrap(),
            e["line"].as_u64().unwrap() as u32,
            e["column"].as_u64().unwrap() as u32,
            e["text"].as_str().unwrap(),
        );
        assert_eq!(got, e["none"], "{}", e["row"]);
    }
    let mentions: Vec<(String, u32, u32)> = r
        .entries
        .iter()
        .map(|m| (m.path.as_str().to_string(), m.line, m.column))
        .collect();
    assert_eq!(
        mentions,
        [
            (s("policies/access.md"), 7, 52),
            (s("policies/billing.md"), 8, 30),
            (s("policies/escalation.md"), 7, 25),
            (s("procedures/intake.md"), 15, 62),
        ]
    );
    assert!(r.undefined.is_empty());
    assert_eq!(r.ambiguous_keys.len(), 1);
}

// ---- Schema (FR-020, FR-025; contracts/schema-toml.md) ----

/// The fixture schema parses into the declared entries, in the order written; `ambiguous`
/// defaults to advisory.
#[test]
fn binds_and_ambiguous_parse() {
    let s = parse_schema(&schema_text("plumb")).unwrap();
    assert_eq!(
        s.numberings["exc"].binds,
        [BindEntry::Section(
            Address::parse("procedure-intake#external-references").unwrap()
        )]
    );
    assert_eq!(
        s.numberings["intake-steps"].binds,
        [
            BindEntry::Doc("procedure-intake".to_string()),
            BindEntry::Glob("policies/escalation.md".to_string()),
        ]
    );
    assert!(s.numberings["billing-b"].binds.is_empty());
    assert_eq!(s.numberings["ops-b"].ambiguous, AmbiguousRule::Advisory);
    let strict = parse_schema(&schema_text("strict")).unwrap();
    assert_eq!(strict.numberings["ops-b"].ambiguous, AmbiguousRule::Finding);
    let typed = parse_schema(
        &schema_text("plumb").replace(r#""policies/escalation.md"]"#, r#""type:policy"]"#),
    )
    .unwrap();
    assert_eq!(
        typed.numberings["intake-steps"].binds[1],
        BindEntry::Type("policy".to_string())
    );
}

/// Every schema of `resolution-keys/errors/` gives exactly the errors (key, code) of
/// `expected/schema-errors.json`, with the suggestion where one is listed (exit 3 at the CLI).
#[test]
fn binds_and_ambiguous_schema_errors() {
    let root = fixture_dir("resolution-keys");
    let expected: Value = serde_json::from_str(
        &fs::read_to_string(root.join("expected/schema-errors.json")).unwrap(),
    )
    .unwrap();
    let expected = expected.as_object().unwrap();
    let mut files: Vec<String> = fs::read_dir(root.join("errors"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let mut names: Vec<String> = expected.keys().cloned().collect();
    names.sort();
    assert_eq!(files, names, "one expectation per schema file");
    for file in files {
        let text = fs::read_to_string(root.join("errors").join(&file)).unwrap();
        let errors = parse_schema(&text).expect_err(&file);
        let want = expected[&file].as_array().unwrap();
        let got: Vec<(String, String)> = errors
            .iter()
            .map(|e| (e.key.clone(), e.code.to_string()))
            .collect();
        let want_pairs: Vec<(String, String)> = want
            .iter()
            .map(|e| {
                (
                    e["key"].as_str().unwrap().to_string(),
                    e["code"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(got, want_pairs, "{file}: {errors:?}");
        for (e, w) in errors.iter().zip(want) {
            assert!(!e.message.is_empty(), "{file}");
            if let Some(sug) = w.get("suggestion").and_then(Value::as_str) {
                assert!(
                    e.message.contains(&format!("(did you mean `{sug}`?)")),
                    "{file}: {}",
                    e.message
                );
            }
        }
    }
}

// ---- rename-id (FR-026) ----

/// `rename-id` refuses an ID named by a `doc:` entry and a section address named by a
/// `doc:<id>#<anchor>` entry: rule `numbering.unknown-bind`, value the old address, no edit.
#[test]
fn rename_id_refuses_an_address_named_in_binds() {
    let c = keys("plumb");
    for (old, new) in [
        ("procedure-intake", "procedure-intake-steps"),
        (
            "procedure-intake#external-references",
            "procedure-intake#outside-references",
        ),
    ] {
        let e = rename_id(&c, old, new);
        let r = e
            .result
            .refused
            .as_ref()
            .unwrap_or_else(|| panic!("{old} must be refused"));
        assert_eq!(r.rule.as_str(), "numbering.unknown-bind", "{old}");
        assert_eq!(r.value, old);
        assert!(
            r.message.contains("is named in `binds` of [numberings."),
            "{}",
            r.message
        );
        assert!(e.result.edits.is_empty());
    }
    // An address no entry names is renamed as before.
    let e = rename_id(&c, "policy-access", "policy-access-rules");
    assert!(e.result.refused.is_none(), "{:?}", e.result.refused);
}
