//! 008 US4 (spec FR-030–FR-033; contracts/syntax.md "US4: heading titles", "US4: code spans";
//! contracts/schema-toml.md "US4"): section titles, section numbers and code spans. One test per
//! row of the spec's table (H1–H14, S1–S10), named after the row, on the synthetic
//! `tests/fixtures/resolution-titles` fixture (its hand-written truth set in `expected/`) or a
//! minimal inline corpus (the rows the spec marks "core test"); the schema errors of the two
//! keys; the guide text of contracts/cli.md (CLI and MCP).

mod common;

use std::collections::BTreeMap;

use common::{corpus_from_files, fixture_dir, layered_files};
use plumb_core::Corpus;
use plumb_core::guide::{Access, CorpusRoot, generate_for};
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::model::RelPath;
use plumb_core::schema::parse_schema;
use plumb_core::validate::validate;
use serde_json::{Value, json};

const FIXTURE: &str = "resolution-titles";

/// The fixture's files with `plumb.toml` replaced by `variants/<variant>.toml` (`plumb`: the
/// fixture's own schema).
fn files(variant: &str) -> BTreeMap<String, String> {
    let mut f = layered_files(FIXTURE, None);
    if variant != "plumb" {
        let v = f[&format!("variants/{variant}.toml")].clone();
        f.insert("plumb.toml".into(), v);
    }
    f
}

fn corpus(variant: &str) -> Corpus {
    corpus_from_files(&files(variant))
}

/// `plumb mentions --all` over the whole corpus, as JSON.
fn all_mentions(c: &Corpus) -> Value {
    let run = mentions(
        c,
        &MentionsRequest {
            targets: &[],
            touched: false,
            all: true,
        },
    );
    assert!(run.errors.is_empty(), "{:?}", run.errors);
    serde_json::to_value(&run.result).unwrap()
}

fn list<'v>(r: &'v Value, member: &str) -> Vec<&'v Value> {
    r[member]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

fn at<'v>(r: &'v Value, member: &str, file: &str, line: u64, column: u64) -> Vec<&'v Value> {
    list(r, member)
        .into_iter()
        .filter(|e| e["path"] == file && e["line"] == line && e["column"] == column)
        .collect()
}

/// The truth-set items of `row` (`expected/outcomes.json`).
fn rows(row: &str) -> Vec<Value> {
    let all: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/outcomes.json")).unwrap(),
    )
    .unwrap();
    let out: Vec<Value> = all.into_iter().filter(|r| r["row"] == row).collect();
    assert!(!out.is_empty(), "no planted occurrence for {row}");
    out
}

fn expected_ambiguous_names(variant: &str) -> Value {
    let v: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/ambiguous-names.json"))
            .unwrap(),
    )
    .unwrap();
    match variant {
        "none" => v["none"].clone(),
        _ => v["plumb"].clone(),
    }
}

/// Assert the outcome of every planted occurrence of `row` under each of `variants`.
fn check(row: &str, variants: &[&str]) {
    for variant in variants {
        let r = all_mentions(&corpus(variant));
        for item in rows(row) {
            let file = item["file"].as_str().unwrap();
            let (line, column) = (
                item["line"].as_u64().unwrap(),
                item["column"].as_u64().unwrap(),
            );
            let text = item["text"].as_str().unwrap();
            let want = &item[*variant];
            let here = at(&r, "entries", file, line, column);
            let undefined = at(&r, "undefined", file, line, column);
            let ctx = format!("{row} {variant} {file}:{line}:{column} `{text}`");
            match want {
                Value::Object(o) => {
                    assert_eq!(here.len(), 1, "{ctx}: {here:?}");
                    assert_eq!(here[0]["kind"], o["kind"], "{ctx}");
                    assert_eq!(here[0]["target"], o["target"], "{ctx}");
                    assert_eq!(here[0]["text"], text, "{ctx}");
                    assert!(undefined.is_empty(), "{ctx}: {undefined:?}");
                }
                Value::String(s) => {
                    assert!(here.is_empty(), "{ctx}: {here:?}");
                    assert!(undefined.is_empty(), "{ctx}: {undefined:?}");
                    match s.as_str() {
                        "nothing" | "self" => {}
                        "ambiguous-name" => {
                            let fold = text.to_lowercase();
                            assert!(
                                list(&r, "ambiguous_names").iter().any(|a| a["name"]
                                    .as_str()
                                    .unwrap()
                                    .to_lowercase()
                                    == fold),
                                "{ctx}: {}",
                                r["ambiguous_names"]
                            );
                        }
                        "ambiguous-key" => assert!(
                            list(&r, "ambiguous_keys").iter().any(|a| a["key"] == text),
                            "{ctx}: {}",
                            r["ambiguous_keys"]
                        ),
                        other => panic!("{ctx}: unknown outcome {other}"),
                    }
                }
                other => panic!("{ctx}: unknown outcome {other}"),
            }
        }
    }
}

const VARIANTS: [&str; 3] = ["plumb", "no-spans", "none"];

/// The `ambiguous_names` entries named `name`.
fn ambiguous_named(variant: &str, name: &str) -> Vec<Value> {
    let r = all_mentions(&corpus(variant));
    list(&r, "ambiguous_names")
        .into_iter()
        .filter(|a| a["name"] == name)
        .cloned()
        .collect()
}

// --- H: heading titles and section numbers -------------------------------------------------

#[test]
fn h01_title_in_another_document_is_a_name_mention_of_the_section() {
    check("H1", &VARIANTS);
}

#[test]
fn h02_title_in_its_own_document_is_a_self_mention() {
    check("H2", &VARIANTS);
}

#[test]
fn h03_the_heading_itself_is_not_a_mention() {
    check("H3", &VARIANTS);
    // Nothing in the heading's document is reported at all.
    let r = all_mentions(&corpus("plumb"));
    assert!(
        list(&r, "entries")
            .iter()
            .all(|e| e["path"] != "policies/retention.md"),
        "{}",
        r["entries"]
    );
}

/// 012 FR-010 replaces this row: the title of sections in two other documents is no name (was
/// ambiguous), so `Archive rules` leaves `ambiguous_names` and the occurrence is nothing.
#[test]
fn h04_title_of_sections_in_two_other_documents_is_no_name() {
    check("H4", &VARIANTS);
    assert!(ambiguous_named("plumb", "Archive rules").is_empty());
    assert!(ambiguous_named("none", "Archive rules").is_empty());
}

/// 012 FR-010 replaces this row: the title of two sections of the mentioning document is no name
/// (was ambiguous), so `Exceptions` leaves `ambiguous_names` and the occurrence is nothing.
#[test]
fn h05_title_of_two_sections_of_the_mentioning_document_is_no_name() {
    check("H5", &VARIANTS);
    assert!(ambiguous_named("plumb", "Exceptions").is_empty());
}

#[test]
fn h06_unanchored_heading_has_no_name() {
    check("H6", &VARIANTS);
    assert!(ambiguous_named("plumb", "Background notes").is_empty());
}

#[test]
fn h07_section_number_heading_title_is_the_text_after_the_key() {
    check("H7", &VARIANTS);
}

#[test]
fn h08_key_and_colon_are_not_part_of_the_title() {
    check("H8", &VARIANTS);
}

#[test]
fn h09_heading_holding_only_its_key_has_no_name() {
    check("H9", &VARIANTS);
}

#[test]
fn h10_section_number_in_its_defining_document_cites_its_own_definition() {
    check("H10", &VARIANTS);
}

#[test]
fn h11_section_number_defined_by_three_specs_is_an_ambiguous_key() {
    check("H11", &VARIANTS);
    let r = all_mentions(&corpus("plumb"));
    assert_eq!(
        r["ambiguous_keys"],
        json!([{ "numbering": "section", "key": "8.2",
                 "definitions": ["spec-backup#schedule", "spec-network#caps", "spec-storage#limits"] }])
    );
}

#[test]
fn h12_title_equal_to_another_documents_name_value_is_ambiguous() {
    check("H12", &VARIANTS);
    assert_eq!(
        ambiguous_named("plumb", "Month-end close"),
        [
            json!({ "name": "Month-end close", "field": "#heading", "documents": [],
                    "sections": ["policy-ledger#close"] }),
            json!({ "name": "Month-end close", "field": "code", "documents": ["rule-close"] }),
        ]
    );
}

#[test]
fn h13_title_equal_to_a_document_id_is_an_address_mention() {
    check("H13", &VARIANTS);
}

#[test]
fn h14_enclosing_document_with_the_same_name_value_drops() {
    check("H14", &VARIANTS);
    assert!(ambiguous_named("plumb", "Retention periods").is_empty());
}

// --- S: code spans ---------------------------------------------------------------------------

#[test]
fn s01_code_span_holding_an_id_is_an_address_mention() {
    check("S1", &VARIANTS);
}

#[test]
fn s02_code_span_not_covered_whole_is_nothing() {
    check("S2", &VARIANTS);
}

#[test]
fn s03_code_span_with_surrounding_spaces_is_a_key_citation() {
    check("S3", &VARIANTS);
}

#[test]
fn s04_code_span_holding_a_name_is_a_name_mention() {
    check("S4", &VARIANTS);
}

#[test]
fn s05_code_span_holding_a_path_is_a_path_mention_only() {
    check("S5", &VARIANTS);
}

/// A corpus of `files` under a small schema: specs define section numbers by headings, `adr`
/// keys are defined in `registers/decisions.md`; `extra` is appended to the schema.
fn inline(mentions: &str, adr: &str, files: &[(&str, &str)]) -> Corpus {
    let schema = format!(
        r#"schema_version = 1

[corpus]
include = ["**"]

[doc_types.spec]
description = "A specification with numbered sections."
id_prefix = "spec"
dir = "specs"
[doc_types.spec.fields.title]
description = "Short title."
required = true
kind = "string"

[doc_types.note]
description = "Notes."
id_prefix = "note"
dir = "notes"
[doc_types.note.fields.title]
description = "Short title."
required = true
kind = "string"

[doc_types.register]
description = "A register."
id_prefix = "register"
dir = "registers"
[doc_types.register.fields.title]
description = "Short title."
required = true
kind = "string"

[ref_types.see-also]
description = "Related reading."
class = "soft"

[mentions]
addresses = "see-also"
{mentions}

[numberings.section]
description = "Section numbers, for example section 8.2."
pattern = "[1-9][0-9]*\\.[1-9][0-9]*"
register_types = ["spec"]
forms = ["heading"]

[numberings.adr]
description = "Decisions, for example ADR-12."
pattern = "ADR-[1-9][0-9]*"
registers = ["register-decisions"]
forms = ["heading"]
{adr}
"#
    );
    let mut c = Corpus::new(parse_schema(&schema).unwrap());
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    c
}

const SPEC: &str = "---\nid: spec-storage\ntype: spec\ntitle: Storage\n---\n# Storage\n\n\
## 8.2 Storage limits\n<!-- plumb:anchor limits -->\n\nA quota.\n";

const REGISTER: &str = "---\nid: register-decisions\ntype: register\ntitle: Decisions\n---\n\
# Decisions\n\n## ADR-12: Use one database\n<!-- plumb:anchor adr-12 -->\n\nOne database.\n";

#[test]
fn s06_code_span_holding_a_key_that_names_no_file_is_a_key_citation() {
    // `8.2` is a candidate path (its last segment contains a dot) that names no file.
    let c = inline(
        "code_spans = true",
        "",
        &[
            ("specs/storage.md", SPEC),
            (
                "notes/n.md",
                "---\nid: note-n\ntype: note\ntitle: N\n---\n# N\n\nSee `8.2` for the quota.\n",
            ),
        ],
    );
    let r = all_mentions(&c);
    let here = at(&r, "entries", "notes/n.md", 8, 6);
    assert_eq!(here.len(), 1, "{}", r["entries"]);
    assert_eq!(here[0]["kind"], "key");
    assert_eq!(here[0]["target"], "spec-storage#limits");
    assert_eq!(here[0]["text"], "8.2");
    assert!(list(&r, "undefined").is_empty(), "{}", r["undefined"]);
    // Never an unresolved path (US2's list, when present, does not hold it).
    assert!(
        list(&r, "unresolved_paths").is_empty(),
        "{}",
        r["unresolved_paths"]
    );
}

#[test]
fn s07_marker_inside_a_code_span_is_content() {
    check("S7", &VARIANTS);
    for variant in VARIANTS {
        let r = all_mentions(&corpus(variant));
        assert!(
            list(&r, "unused_markers")
                .iter()
                .all(|m| m["path"] != "notes/spans.md"),
            "{variant}: {}",
            r["unused_markers"]
        );
    }
}

#[test]
fn s08_without_code_spans_spans_are_not_mentions() {
    for row in ["S1", "S2", "S3", "S4"] {
        check(row, &["no-spans", "none"]);
    }
    // SC-004: the `none` variant has no title or code-span mention at all.
    for variant in ["no-spans", "none"] {
        let r = all_mentions(&corpus(variant));
        assert!(
            list(&r, "entries")
                .iter()
                .all(|e| e["path"] != "notes/spans.md" || e["kind"] == "path"),
            "{variant}: {}",
            r["entries"]
        );
    }
    let r = all_mentions(&corpus("none"));
    assert!(
        list(&r, "entries")
            .iter()
            .all(|e| !e["target"].as_str().unwrap().contains('#') || e["kind"] == "key"),
        "{}",
        r["entries"]
    );
    assert_eq!(r["ambiguous_names"], json!([]));
}

const MUST_FAIL_NOTE: &str = "---\nid: note-n\ntype: note\ntitle: N\n---\n# N\n\n\
We cite `ADR-404` here.\nDo not write `see ADR-12`.\n";

#[test]
fn s09_undefined_key_in_a_code_span_is_a_citation_undefined_finding() {
    let c = inline(
        "code_spans = true",
        "undefined = \"finding\"",
        &[
            ("registers/decisions.md", REGISTER),
            ("notes/n.md", MUST_FAIL_NOTE),
        ],
    );
    let v = validate(&c);
    let found: Vec<(String, String, u32, String)> = v
        .result
        .findings
        .iter()
        .map(|f| {
            (
                f.rule.as_str().to_string(),
                f.path.as_str().to_string(),
                f.line,
                f.value.clone(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [(
            "citation.undefined".to_string(),
            "notes/n.md".to_string(),
            8,
            "ADR-404".to_string()
        )]
    );
    let r = all_mentions(&c);
    let u = at(&r, "undefined", "notes/n.md", 8, 10);
    assert_eq!(u.len(), 1, "{}", r["undefined"]);
    assert_eq!(u[0]["key"], "ADR-404");
    assert_eq!(u[0]["numbering"], "adr");
    // `see ADR-12` is no mention: nothing is reported in the note.
    assert!(
        list(&r, "entries")
            .iter()
            .all(|e| e["path"] != "notes/n.md"),
        "{}",
        r["entries"]
    );
    // Without `code_spans` neither span is read (0.1.4).
    let c = inline(
        "",
        "undefined = \"finding\"",
        &[
            ("registers/decisions.md", REGISTER),
            ("notes/n.md", MUST_FAIL_NOTE),
        ],
    );
    assert!(validate(&c).result.findings.is_empty());
}

#[test]
fn s10_undefined_section_number_in_a_code_span_is_only_an_undefined_citation() {
    let c = inline(
        "code_spans = true",
        "",
        &[
            ("specs/storage.md", SPEC),
            (
                "notes/n.md",
                "---\nid: note-n\ntype: note\ntitle: N\n---\n# N\n\nSee `9.9` for the quota.\n",
            ),
        ],
    );
    let r = all_mentions(&c);
    let u = at(&r, "undefined", "notes/n.md", 8, 6);
    assert_eq!(u.len(), 1, "{}", r["undefined"]);
    assert_eq!(u[0]["numbering"], "section");
    assert_eq!(u[0]["key"], "9.9");
    assert!(
        list(&r, "entries")
            .iter()
            .all(|e| e["path"] != "notes/n.md"),
        "{}",
        r["entries"]
    );
    assert!(
        list(&r, "unresolved_paths").is_empty(),
        "{}",
        r["unresolved_paths"]
    );
}

// --- Truth set -------------------------------------------------------------------------------

/// SC-004: every mention of each variant is a planted row's mention, and every planted mention
/// is there; `ambiguous_names` equals the hand-written list.
#[test]
fn truth_set_is_complete() {
    let all: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(fixture_dir(FIXTURE).join("expected/outcomes.json")).unwrap(),
    )
    .unwrap();
    for variant in VARIANTS {
        let r = all_mentions(&corpus(variant));
        let mut want: Vec<(String, u64, u64, String, String)> = all
            .iter()
            .filter_map(|i| {
                let o = i[variant].as_object()?;
                Some((
                    i["file"].as_str()?.to_string(),
                    i["line"].as_u64()?,
                    i["column"].as_u64()?,
                    o["kind"].as_str()?.to_string(),
                    o["target"].as_str()?.to_string(),
                ))
            })
            .collect();
        want.sort();
        let got: Vec<(String, u64, u64, String, String)> = list(&r, "entries")
            .iter()
            .map(|e| {
                (
                    e["path"].as_str().unwrap().to_string(),
                    e["line"].as_u64().unwrap(),
                    e["column"].as_u64().unwrap(),
                    e["kind"].as_str().unwrap().to_string(),
                    e["target"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(got, want, "{variant}");
        assert_eq!(
            r["ambiguous_names"],
            expected_ambiguous_names(variant),
            "{variant}"
        );
        assert!(
            list(&r, "undefined").is_empty(),
            "{variant}: {}",
            r["undefined"]
        );
    }
}

// --- Schema errors (contracts/schema-toml.md "US4") ------------------------------------------

#[test]
fn schema_errors_of_headings_and_code_spans() {
    let cases = [
        ("headings-false", "mentions.names", "invalid-value"),
        ("headings-with-field", "mentions.names", "invalid-value"),
        ("headings-twice", "mentions.names", "invalid-value"),
        (
            "headings-unknown-key",
            "mentions.names.cases",
            "unknown-key",
        ),
        ("headings-bad-case", "mentions.names.case", "invalid-value"),
        ("code-spans-string", "mentions.code_spans", "invalid-value"),
    ];
    for (file, key, code) in cases {
        let text =
            std::fs::read_to_string(fixture_dir(FIXTURE).join(format!("errors/{file}.toml")))
                .unwrap();
        let errs = parse_schema(&text)
            .err()
            .unwrap_or_else(|| panic!("{file} parses"));
        let got: Vec<(&str, &str)> = errs.iter().map(|e| (e.key.as_str(), e.code)).collect();
        assert_eq!(got, [(key, code)], "{file}: {errs:?}");
    }
    // Every schema of the fixture parses.
    for variant in VARIANTS {
        parse_schema(&files(variant)["plumb.toml"]).unwrap();
    }
}

// --- Guide (contracts/cli.md "Guide text") ---------------------------------------------------

const KINDS_TITLES: &str = "a document, section, configured name, section title or numbered key";
const KINDS_NONE: &str = "a document, section, configured name or numbered key";
const SPAN_SENTENCE: &str =
    "A code span that holds exactly an ID, a key, a name or a term counts as text naming it.";
/// 012 FR-014: the guide's sentence for FR-010 (with `{ headings = true }`).
const TITLE_RULE: &str = "A section title names its section only when no other heading of the corpus (anchored or not) has the same title; a title that several headings share names nothing.";

fn guide(schema_text: &str, access: Access) -> String {
    generate_for(
        &parse_schema(schema_text).unwrap(),
        &CorpusRoot::default_location(),
        access,
    )
}

/// The "What plumb's results cover" section.
fn covers(text: &str) -> &str {
    let start = text.find("## What plumb's results cover").unwrap();
    let end = start + text[start..].find("\n## Unlinked mentions").unwrap();
    &text[start..end]
}

#[test]
fn guide_names_section_titles_and_code_spans() {
    for access in [Access::Cli, Access::Mcp] {
        let plumb = guide(&files("plumb")["plumb.toml"], access);
        assert!(plumb.contains(KINDS_TITLES), "{access:?}");
        assert!(!plumb.contains(KINDS_NONE), "{access:?}");
        assert!(covers(&plumb).contains(SPAN_SENTENCE), "{access:?}");
        assert!(plumb.contains("usually `see-also` for IDs and names"));
        // Without `code_spans`: titles, no sentence.
        let no_spans = guide(&files("no-spans")["plumb.toml"], access);
        assert!(no_spans.contains(KINDS_TITLES));
        assert!(!no_spans.contains(SPAN_SENTENCE));
        // Without either key: the 0.1.6 text.
        let none = guide(&files("none")["plumb.toml"], access);
        assert!(none.contains(KINDS_NONE));
        assert!(!none.contains("section title"));
        assert!(!none.contains(SPAN_SENTENCE));
        // The only difference between `none` and `plumb` is the two additions, and (012 FR-014)
        // the title rule of FR-010.
        assert_eq!(covers(&plumb).matches(TITLE_RULE).count(), 1, "{access:?}");
        assert!(!none.contains(TITLE_RULE));
        assert_eq!(
            plumb
                .replace(KINDS_TITLES, KINDS_NONE)
                .replace(&format!(" {SPAN_SENTENCE}"), "")
                .replace(&format!(" {TITLE_RULE}"), ""),
            none,
            "{access:?}"
        );
        // A headings entry without a field source: no `configured name`, no " and names".
        let only = files("no-spans")["plumb.toml"].replace(
            "names = [\"code\", { headings = true, case = \"ignore\" }]",
            "names = [{ headings = true }]",
        );
        let only = guide(&only, access);
        assert!(
            only.contains("a document, section, section title or numbered key"),
            "{access:?}"
        );
        assert!(only.contains("usually `see-also` for IDs."), "{access:?}");
        assert!(!only.contains("for IDs and names"), "{access:?}");
    }
}

// --- Review follow-ups -----------------------------------------------------------------------

/// FR-033 with US3: inside code spans, key citations follow the bindings and the strict rule
/// like any citation (the `resolution-keys` fixture, `variants/strict.toml` plus `code_spans =
/// true`, its citations of rows K2, K4, K6 and K12 written as code spans).
#[test]
fn us3_bindings_and_strict_ambiguity_apply_inside_code_spans() {
    let mut f = layered_files("resolution-keys", None);
    let strict = f["variants/strict.toml"].replace(
        "[mentions]\naddresses = \"see-also\"\n",
        "[mentions]\naddresses = \"see-also\"\ncode_spans = true\n",
    );
    assert!(strict.contains("code_spans = true"));
    f.insert("plumb.toml".into(), strict);
    let mut edit = |path: &str, from: &str, to: &str| {
        let t = f[path].clone();
        assert!(t.contains(from), "{path}: {from}");
        f.insert(path.into(), t.replacen(from, to, 1));
    };
    edit(
        "procedures/intake.md",
        "After E4 the owner",
        "After `E4` the owner",
    );
    edit("procedures/intake.md", "follows E4 of", "follows `E4` of");
    edit(
        "policies/escalation.md",
        "starts at E2 of",
        "starts at `E2` of",
    );
    edit(
        "policies/billing.md",
        "satisfies B7 before",
        "satisfies `B7` before",
    );
    let c = corpus_from_files(&f);
    let r = all_mentions(&c);
    let one = |file: &str, line: u64, column: u64| {
        let here = at(&r, "entries", file, line, column);
        assert_eq!(here.len(), 1, "{file}:{line}:{column}: {}", r["entries"]);
        (
            here[0]["kind"].as_str().unwrap().to_string(),
            here[0]["source"].as_str().unwrap().to_string(),
            here[0]["target"].as_str().unwrap().to_string(),
        )
    };
    // K4: `exc` binds the section, so `E4` there is the exceptions register's.
    assert_eq!(
        one("procedures/intake.md", 20, 55),
        (
            "key".into(),
            "procedure-intake#external-references".into(),
            "exceptions-register".into()
        )
    );
    // K12: `intake-steps` binds `policies/escalation.md`.
    assert_eq!(
        one("policies/escalation.md", 7, 26),
        (
            "key".into(),
            "policy-escalation".into(),
            "procedure-intake".into()
        )
    );
    // K2: the procedure's own step, not reported.
    assert!(at(&r, "entries", "procedures/intake.md", 15, 8).is_empty());
    assert!(at(&r, "undefined", "procedures/intake.md", 15, 8).is_empty());
    // K6/K7: `B7` is ambiguous and, with `ambiguous = "finding"` on `ops-b`, a finding.
    assert!(at(&r, "entries", "policies/billing.md", 7, 26).is_empty());
    let found: Vec<(String, String, u32)> = validate(&c)
        .result
        .findings
        .iter()
        .map(|f| {
            (
                f.rule.as_str().to_string(),
                f.path.as_str().to_string(),
                f.line,
            )
        })
        .collect();
    assert!(
        found.contains(&(
            "citation.ambiguous".to_string(),
            "policies/billing.md".to_string(),
            7
        )),
        "{found:?}"
    );
}

/// Lead decision on FR-033 and U11: a code span naming an existing corpus file is a path, also
/// when the file has no usable ID; it is never matched as a name.
#[test]
fn code_span_naming_a_file_without_id_is_no_name_mention() {
    let mut f = files("plumb");
    f.insert("CHANGES.md".into(), "# Changes\n\nNothing yet.\n".into());
    let api = f["docs/billing-api.md"].replace("code: Billing API", "code: CHANGES.md");
    f.insert("docs/billing-api.md".into(), api);
    let spans = f["notes/spans.md"].clone() + "The log is `CHANGES.md`.\n";
    f.insert("notes/spans.md".into(), spans);
    let r = all_mentions(&corpus_from_files(&f));
    assert!(
        at(&r, "entries", "notes/spans.md", 14, 13).is_empty(),
        "{}",
        r["entries"]
    );
    // The same name in plain text is a name mention (the span rule only).
    let mut g = f.clone();
    let spans = g["notes/spans.md"].replace("The log is `CHANGES.md`.", "The log is CHANGES.md.");
    g.insert("notes/spans.md".into(), spans);
    let r = all_mentions(&corpus_from_files(&g));
    let here = at(&r, "entries", "notes/spans.md", 14, 12);
    assert_eq!(here.len(), 1, "{}", r["entries"]);
    assert_eq!(here[0]["kind"], "name");
    assert_eq!(here[0]["target"], "doc-billing-api");
}

// --- FR-033 with US1/US2 (integration) -------------------------------------------------------

/// The `resolution-paths` fixture with `extra` added to `[mentions]` and the `title` field as a
/// name, plus `docs/archive.md` titled `docs/retired.md` and `docs/agents.md` titled
/// `CLAUDE.md`: two documents whose name is written like a path.
fn paths_with_names(extra: &str) -> Corpus {
    let mut f = layered_files("resolution-paths", None);
    let mut schema = f["plumb.toml"].clone();
    schema.push_str("names = [\"title\"]\n");
    schema.push_str(extra);
    f.insert("plumb.toml".into(), schema);
    f.insert(
        "docs/archive.md".into(),
        "---\nid: doc-archive\ntype: doc\ntitle: docs/retired.md\n---\n# Archive\n\nOld logs.\n"
            .into(),
    );
    f.insert(
        "docs/agents.md".into(),
        "---\nid: doc-agents\ntype: doc\ntitle: CLAUDE.md\n---\n# Agents\n\nAgent notes.\n".into(),
    );
    corpus_from_files(&f)
}

/// FR-033 (with FR-011): a code span that reads as a path naming no file (US2 would list it as
/// unresolved) but is matched whole as a name is a name mention only, never an unresolved path.
/// Without `code_spans` the same span is the unresolved path (U1).
#[test]
fn fr033_unresolved_looking_span_matched_as_a_name_is_a_name_mention_only() {
    let r = all_mentions(&paths_with_names("code_spans = true\n"));
    for (line, column) in [(11, 18), (24, 8), (24, 32)] {
        let here = at(&r, "entries", "docs/missing.md", line, column);
        assert_eq!(here.len(), 1, "{line}:{column} {}", r["entries"]);
        assert_eq!(here[0]["kind"], "name");
        assert_eq!(here[0]["target"], "doc-archive");
        assert!(
            at(&r, "unresolved_paths", "docs/missing.md", line, column).is_empty(),
            "{line}:{column} {}",
            r["unresolved_paths"]
        );
    }
    // The other unresolved paths of the fixture stay (U5: no name, no key).
    assert_eq!(
        at(&r, "unresolved_paths", "docs/missing.md", 15, 17).len(),
        1,
        "{}",
        r["unresolved_paths"]
    );

    let r = all_mentions(&paths_with_names(""));
    let u = at(&r, "unresolved_paths", "docs/missing.md", 11, 18);
    assert_eq!(u.len(), 1, "{}", r["unresolved_paths"]);
    assert_eq!(u[0]["text"], "docs/retired.md");
    assert!(at(&r, "entries", "docs/missing.md", 11, 18).is_empty());

    // Strict paths: the matched span is no `path.unresolved` finding either; U5 still is.
    let c = paths_with_names("code_spans = true\nunresolved_paths = \"finding\"\n");
    let found: Vec<(String, u32, String)> = validate(&c)
        .result
        .findings
        .iter()
        .filter(|f| f.rule.as_str() == "path.unresolved" && f.path.as_str() == "docs/missing.md")
        .map(|f| (f.rule.as_str().to_string(), f.line, f.value.clone()))
        .collect();
    assert!(found.iter().all(|f| f.2 != "docs/retired.md"), "{found:?}");
    assert!(
        found
            .iter()
            .any(|f| f.1 == 15 && f.2 == "Docs/Decisions.md"),
        "{found:?}"
    );
}

/// FR-033 (with FR-004): a code span whose path is a self tie (P7) resolves as a path: it is
/// the ambiguous path, never a name mention of the document whose name it equals.
#[test]
fn fr033_self_tie_path_in_a_span_is_an_ambiguous_path_not_a_name() {
    let r = all_mentions(&paths_with_names("code_spans = true\n"));
    let file = "services/billing/CLAUDE.md";
    let a = at(&r, "ambiguous_paths", file, 11, 7);
    assert_eq!(a.len(), 1, "{}", r["ambiguous_paths"]);
    assert_eq!(a[0]["text"], "CLAUDE.md");
    assert!(
        at(&r, "entries", file, 11, 7).is_empty(),
        "{}",
        r["entries"]
    );
    assert!(at(&r, "unresolved_paths", file, 11, 7).is_empty());
    // The same name in plain text is a name mention (the path rule only).
    assert!(
        list(&r, "entries")
            .iter()
            .all(|e| e["kind"] != "name" || e["target"] != "doc-agents"),
        "{}",
        r["entries"]
    );
}

/// FR-031 text output: the heading entry of a set whose documents carry the value through two
/// field sources names them as carried through other name sources (`other_sources` 2); a field
/// entry's sections come through the heading source only.
#[test]
fn heading_entry_counts_the_other_name_sources() {
    let schema = r#"schema_version = 1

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
description = "Code."
required = false
kind = "string"
[doc_types.note.fields.label]
description = "Label."
required = false
kind = "string"

[ref_types.see-also]
description = "Related."
class = "soft"

[mentions]
addresses = "see-also"
names = ["code", "label", { headings = true }]
"#;
    let mut c = Corpus::new(parse_schema(schema).unwrap());
    for (p, t) in [
        (
            "notes/a.md",
            "---\nid: note-a\ntype: note\ntitle: A\ncode: Month close\n---\n# A\n\nText.\n",
        ),
        (
            "notes/b.md",
            "---\nid: note-b\ntype: note\ntitle: B\nlabel: Month close\n---\n# B\n\nText.\n",
        ),
        (
            "notes/c.md",
            "---\nid: note-c\ntype: note\ntitle: C\n---\n# C\n\n## Month close\n<!-- plumb:anchor close -->\n\nText.\n",
        ),
        (
            "notes/m.md",
            "---\nid: note-m\ntype: note\ntitle: M\n---\n# M\n\nSee Month close.\n",
        ),
    ] {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    let names = plumb_core::mentions::ambiguous_names(&c, &c.parse());
    let by_field: BTreeMap<&str, usize> = names
        .iter()
        .filter(|a| a.name == "Month close")
        .map(|a| (a.field.as_str(), a.other_sources))
        .collect();
    assert_eq!(
        by_field,
        BTreeMap::from([("#heading", 2), ("code", 1), ("label", 1)]),
        "{names:?}"
    );
}
