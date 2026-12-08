//! 011 T018 (US3; spec FR-020–FR-024, rows T1–T17 and T20–T23; data-model.md `CommonTerm`,
//! `MentionsResult.common_terms`, `MentionsConfig.quiet_terms`, finding `quiet-term.unknown`;
//! research R4, R5): one test per row of the spec's US3 table, on small in-memory corpora, named
//! after the row. Every expectation is written by hand from the spec table. Row T18 is tested in
//! `crates/plumb-related/tests/related_quiet_terms.rs` (plumb-core cannot depend on
//! plumb-related), row T19 (the rendered setting line) in `crates/plumb/tests/cli_common_terms.rs`.
//!
//! Corpora: definitions `definitions/<slug>.md` (ID `def-<slug>`, declaring their terms in
//! `defines`) and rules `rules/<slug>.md` (ID `rule-<slug>`), every body on line 7 onwards.

use plumb_core::Corpus;
use plumb_core::mentions::{MentionsRequest, mentions};
use plumb_core::model::RelPath;
use plumb_core::schema::{SchemaError, parse_schema};
use plumb_core::validate::validate;
use serde_json::{Value, json};

const SCHEMA: &str = r#"schema_version = 1

[corpus]
include = ["**/*.md"]

[terms]
field = "defines"
description = "Terms this document is the single authoritative definition of."

[doc_types.definition]
description = "The single authoritative definition of one or more terms."
id_prefix = "def"
dir = "definitions"
[doc_types.definition.fields.title]
description = "The primary term."
required = true
kind = "string"

[doc_types.rule]
description = "An internal rule."
id_prefix = "rule"
dir = "rules"
[doc_types.rule.fields.title]
description = "Short title."
required = true
kind = "string"

[ref_types.uses-term]
description = "The source uses a term defined by the target."
class = "soft"

[mentions]
"#;

/// `[mentions]` with term mentions on.
const TERMS: &str = "terms = \"uses-term\"\n";

/// The schema with `tail` as the body of `[mentions]`.
fn schema_text(tail: &str) -> String {
    format!("{SCHEMA}{tail}")
}

/// A definition declaring `terms`, with `body`.
fn def(slug: &str, terms: &[&str], body: &str) -> (String, String) {
    let defines: String = terms.iter().map(|t| format!("  - {t}\n")).collect();
    (
        format!("definitions/{slug}.md"),
        format!(
            "---\nid: def-{slug}\ntype: definition\ntitle: {slug}\ndefines:\n{defines}---\n\n{body}\n"
        ),
    )
}

/// A rule with `body`, and `refs` frontmatter lines (`uses-term` targets).
fn rule_refs(slug: &str, refs: &[&str], body: &str) -> (String, String) {
    let refs = if refs.is_empty() {
        String::new()
    } else {
        let list: String = refs.iter().map(|r| format!("    - {r}\n")).collect();
        format!("refs:\n  uses-term:\n{list}")
    };
    (
        format!("rules/{slug}.md"),
        format!("---\nid: rule-{slug}\ntype: rule\ntitle: {slug}\n{refs}---\n\n{body}\n"),
    )
}

fn rule(slug: &str, body: &str) -> (String, String) {
    rule_refs(slug, &[], body)
}

/// The corpus of `files` under the schema with `[mentions]` body `tail`, with `notlinks`
/// (record lines) as `plumb.notlinks`.
fn kb_with(tail: &str, files: &[(String, String)], notlinks: &str) -> Corpus {
    let mut c = Corpus::new(parse_schema(&schema_text(tail)).unwrap());
    for (p, t) in files {
        c.insert_file(RelPath::new(p).unwrap(), t);
    }
    if !notlinks.is_empty() {
        c.set_notlinks(&format!("{{\"plumb_notlinks\":1}}\n{notlinks}"), false);
    }
    c
}

fn kb(tail: &str, files: &[(String, String)]) -> Corpus {
    kb_with(tail, files, "")
}

/// `plumb mentions` (narrowed to `targets`, with `all`) as JSON.
fn run_on(c: &Corpus, targets: &[&str], all: bool) -> Value {
    let targets: Vec<String> = targets.iter().map(|t| t.to_string()).collect();
    let r = mentions(
        c,
        &MentionsRequest {
            targets: &targets,
            touched: false,
            all,
        },
    );
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.result.refused.is_none(), "{:?}", r.result.refused);
    serde_json::to_value(&r.result).unwrap()
}

fn run(c: &Corpus) -> Value {
    run_on(c, &[], false)
}

/// `common_terms` of a run (`[]` when omitted).
fn common(r: &Value) -> Value {
    r.get("common_terms").cloned().unwrap_or(json!([]))
}

fn ct(term: &str, defined_in: &str, documents: u64, scanned: u64, mentions: u64) -> Value {
    json!({"term": term, "defined_in": defined_in, "documents": documents,
        "scanned": scanned, "mentions": mentions})
}

/// The term mentions of a run (`entries` of kind `term`) as (path, line, column, target, text,
/// status).
fn term_mentions(r: &Value) -> Vec<(String, u64, u64, String, String, String)> {
    r["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"] == "term")
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["line"].as_u64().unwrap(),
                e["column"].as_u64().unwrap(),
                e["target"].as_str().unwrap().to_string(),
                e["text"].as_str().unwrap().to_string(),
                e["status"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

/// The validation findings as JSON (rule, path, line, value, …).
fn findings(c: &Corpus) -> Vec<Value> {
    let v = validate(c);
    assert!(v.errors.is_empty(), "{:?}", v.errors);
    v.result
        .findings
        .iter()
        .map(|f| serde_json::to_value(f).unwrap())
        .collect()
}

/// The schema errors of `tail` (it must not parse).
fn schema_errors(tail: &str) -> Vec<SchemaError> {
    parse_schema(&schema_text(tail)).expect_err("a schema error")
}

/// Nine documents with usable IDs: the definitions `def-ledger` (`Ledger`), `def-batch`
/// (`Batch`), and seven rules `r1`…`r7`; rule `ri` writes `bodies[i-1]`.
fn nine(bodies: [&str; 7]) -> Vec<(String, String)> {
    let mut files = vec![
        def("ledger", &["Ledger"], "The book of postings."),
        def("batch", &["Batch"], "A group of postings."),
    ];
    for (i, b) in bodies.iter().enumerate() {
        files.push(rule(&format!("r{}", i + 1), b));
    }
    files
}

#[test]
fn t01_four_of_nine_is_common() {
    let c = kb(
        TERMS,
        &nine([
            "The Ledger.",
            "The Ledger, the Ledger.",
            "A Ledger.",
            "Ledger again.",
            "Calm water.",
            "Calm water.",
            "Calm water.",
        ]),
    );
    let r = run(&c);
    assert_eq!(common(&r), json!([ct("Ledger", "def-ledger", 4, 9, 5)]));
    // Advisory (FR-022): the mentions and counts are as without the rule.
    assert_eq!(r["counts"]["unlinked"], 5);
    assert_eq!(term_mentions(&r).len(), 5);
}

#[test]
fn t02_three_of_nine_is_not() {
    let c = kb(
        TERMS,
        &nine([
            "The Ledger.",
            "The Ledger, the Ledger, the Ledger.",
            "A Ledger.",
            "Calm water.",
            "Calm water.",
            "Calm water.",
            "Calm water.",
        ]),
    );
    let r = run(&c);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
    assert_eq!(r["counts"]["unlinked"], 5);
}

#[test]
fn t03_linked_and_dismissed_do_not_count() {
    // `Ledger` in five rules: three link to its definition, two are recorded as not a link.
    let mut files = vec![
        def("ledger", &["Ledger"], "The book of postings."),
        def("batch", &["Batch"], "A group of postings."),
    ];
    for i in 1..=3 {
        files.push(rule_refs(&format!("r{i}"), &["def-ledger"], "The Ledger."));
    }
    for i in 4..=5 {
        files.push(rule(&format!("r{i}"), "The Ledger."));
    }
    for i in 6..=7 {
        files.push(rule(&format!("r{i}"), "Calm water."));
    }
    let notlinks = "{\"from\":\"rule-r4\",\"to\":\"def-ledger\",\"text\":\"Ledger\",\"reason\":\"the book\"}\n\
                    {\"from\":\"rule-r5\",\"to\":\"def-ledger\",\"text\":\"Ledger\",\"reason\":\"the book\"}\n";
    let c = kb_with(TERMS, &files, notlinks);
    let r = run_on(&c, &[], true);
    assert_eq!(r["counts"]["linked"], 3);
    assert_eq!(r["counts"]["dismissed"], 2);
    assert_eq!(r["counts"]["unlinked"], 0);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
}

#[test]
fn t04_terms_off_no_common_terms() {
    let bodies = [
        "The Ledger.",
        "The Ledger.",
        "The Ledger.",
        "The Ledger.",
        "The Ledger.",
        "The Ledger.",
        "The Ledger.",
    ];
    let c = kb("", &nine(bodies));
    let r = run(&c);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
    assert_eq!(term_mentions(&r), vec![]);
}

#[test]
fn t05_equal_d_ordered_by_term() {
    // N = 9: `Weir` and `Batch` in 4 documents each, `Ledger` in 5: D descending, then term.
    let mut files = vec![
        def("ledger", &["Ledger"], "The book of postings."),
        def("batch", &["Batch"], "A group of postings."),
        def("weir", &["Weir"], "A low dam."),
    ];
    let bodies = [
        "Weir, Batch and Ledger.",
        "Weir, Batch and Ledger.",
        "Weir, Batch and Ledger.",
        "Weir and Batch and Batch.",
        "The Ledger, the Ledger.",
        "The Ledger.",
    ];
    for (i, b) in bodies.iter().enumerate() {
        files.push(rule(&format!("r{}", i + 1), b));
    }
    let r = run(&kb(TERMS, &files));
    assert_eq!(
        common(&r),
        json!([
            ct("Ledger", "def-ledger", 5, 9, 6),
            ct("Batch", "def-batch", 4, 9, 5),
            ct("Weir", "def-weir", 4, 9, 4),
        ])
    );
}

/// N = 9, `Ledger` open in r1–r4 (common), r5–r7 without it.
fn four_ledgers() -> Corpus {
    kb(
        TERMS,
        &nine([
            "The Ledger.",
            "The Ledger, the Ledger.",
            "A Ledger.",
            "Ledger again.",
            "Calm water.",
            "A Batch of water.",
            "Calm water.",
        ]),
    )
}

#[test]
fn t06_narrowed_without_its_mention_not_listed() {
    let c = four_ledgers();
    let r = run_on(&c, &["rule-r6"], false);
    // The narrowed result holds the Batch mention only (Batch is not common: D = 1).
    assert_eq!(r["counts"]["unlinked"], 1);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
    let r = run_on(&c, &["rules/r5.md"], true);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
}

#[test]
fn t07_narrowed_with_its_mention_listed_corpus_wide() {
    let c = four_ledgers();
    let r = run_on(&c, &["rule-r3"], false);
    assert_eq!(r["counts"]["unlinked"], 1);
    // D, N and M are corpus-wide (FR-023).
    assert_eq!(common(&r), json!([ct("Ledger", "def-ledger", 4, 9, 5)]));
    let r = run_on(&c, &["rules/r2.md", "rule-r6"], false);
    assert_eq!(common(&r), json!([ct("Ledger", "def-ledger", 4, 9, 5)]));
}

#[test]
fn t08_single_document_never_common() {
    // N = 1: the one document declares the term and writes it (its own term is no mention).
    let c = kb(
        TERMS,
        &[def(
            "ledger",
            &["Ledger"],
            "The Ledger, the Ledger, the Ledger.",
        )],
    );
    let r = run(&c);
    assert!(r.get("common_terms").is_none(), "{}", r["common_terms"]);
    assert_eq!(r["counts"]["unlinked"], 0);
}

/// N = 9, `Ledger` and `Batch` each open in 4 documents (both common).
fn two_common() -> Vec<(String, String)> {
    nine([
        "The Ledger and a Batch.",
        "The Ledger, the Ledger and a Batch.",
        "A Ledger and a Batch, a Batch.",
        "Ledger and Batch again.",
        "Calm water.",
        "Calm water.",
        "Calm water.",
    ])
}

#[test]
fn t09_quiet_term_no_mentions_not_common() {
    let loud = run(&kb(TERMS, &two_common()));
    assert_eq!(
        common(&loud),
        json!([
            ct("Batch", "def-batch", 4, 9, 5),
            ct("Ledger", "def-ledger", 4, 9, 5)
        ])
    );
    let quiet = kb(
        &format!("{TERMS}quiet_terms = [\"Ledger\"]\n"),
        &two_common(),
    );
    let r = run(&quiet);
    assert!(
        term_mentions(&r).iter().all(|m| m.3 != "def-ledger"),
        "{:?}",
        term_mentions(&r)
    );
    let batch_loud: Vec<_> = term_mentions(&loud)
        .into_iter()
        .filter(|m| m.3 == "def-batch")
        .collect();
    assert_eq!(term_mentions(&r), batch_loud);
    assert_eq!(r["counts"]["unlinked"], 5);
    assert_eq!(common(&r), json!([ct("Batch", "def-batch", 4, 9, 5)]));
    assert_eq!(r["config"]["quiet_terms"], json!(["Ledger"]));
    // Also with `all`: no mention of it in any status.
    let r = run_on(&quiet, &[], true);
    assert!(term_mentions(&r).iter().all(|m| m.3 != "def-ledger"));
    // FR-022: validation is unchanged.
    assert_eq!(findings(&quiet), findings(&kb(TERMS, &two_common())));
    assert_eq!(findings(&quiet), Vec::<Value>::new());
}

#[test]
fn t10_quiet_entry_matched_normalized() {
    let files = vec![
        def("gate", &["Sluice  gate"], "A gate in a channel."),
        rule("r1", "The sluice GATE opens.\nThe Sluice\ngate closes."),
    ];
    assert_eq!(term_mentions(&run(&kb(TERMS, &files))).len(), 2);
    let c = kb(
        &format!("{TERMS}quiet_terms = [\"  SLUICE   Gate \"]\n"),
        &files,
    );
    let r = run_on(&c, &[], true);
    assert_eq!(term_mentions(&r), vec![]);
    assert_eq!(r["config"]["quiet_terms"], json!(["  SLUICE   Gate "]));
    assert_eq!(findings(&c), Vec::<Value>::new());
}

#[test]
fn t11_undeclared_quiet_term_is_a_finding() {
    let tail = format!("{TERMS}quiet_terms = [\"Batch\", \"ledgr\"]\n");
    let text = schema_text(&tail);
    let line = text
        .lines()
        .position(|l| l.starts_with("quiet_terms"))
        .unwrap()
        + 1;
    assert!(line > 1);
    let mut c = Corpus::new(parse_schema(&text).unwrap());
    for (p, t) in [
        def("ledger", &["Ledger"], "The book."),
        def("batch", &["Batch"], "A group."),
    ] {
        c.insert_file(RelPath::new(&p).unwrap(), &t);
    }
    assert_eq!(
        findings(&c),
        vec![json!({
            "rule": "quiet-term.unknown",
            "path": "plumb.toml",
            "line": line,
            "value": "ledgr",
            "message": "quiet term `ledgr` is declared by no document",
            "fix": "remove it from [mentions] quiet_terms in plumb.toml, or declare the term in a document's `defines`",
            "suggestion": "Ledger",
            "related": [],
            "escalation_question": null
        })]
    );
    let v = validate(&c);
    assert_eq!(v.result.counts.get("quiet-term.unknown"), Some(&1));
}

#[test]
fn t12_quiet_terms_without_terms_is_a_schema_error() {
    let errors = schema_errors("quiet_terms = [\"Ledger\"]\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].key, "mentions.quiet_terms");
    assert_eq!(errors[0].code, "quiet-terms-without-terms");
}

#[test]
fn t13_duplicate_definition_unchanged() {
    let files = vec![
        def("ledger", &["Ledger"], "The book."),
        def("ledger-two", &["Ledger"], "The book again."),
        rule("r1", "The Ledger."),
    ];
    let loud = findings(&kb(TERMS, &files));
    let quiet = findings(&kb(&format!("{TERMS}quiet_terms = [\"Ledger\"]\n"), &files));
    assert_eq!(loud.len(), 1, "{loud:?}");
    assert_eq!(loud[0]["rule"], "term.duplicate");
    assert_eq!(quiet, loud);
}

#[test]
fn t14_uses_term_reference_unchanged() {
    let files = vec![
        def("ledger", &["Ledger"], "The book."),
        rule_refs("r1", &["def-ledger"], "The Ledger."),
    ];
    let loud = kb(TERMS, &files);
    let quiet = kb(&format!("{TERMS}quiet_terms = [\"Ledger\"]\n"), &files);
    assert_eq!(findings(&quiet), Vec::<Value>::new());
    assert_eq!(findings(&quiet), findings(&loud));
    let edges = |c: &Corpus| {
        let p = c.parse();
        p.graph
            .edges()
            .into_iter()
            .map(|(f, t, _)| (f.to_string(), t.to_string()))
            .collect::<Vec<_>>()
    };
    assert!(edges(&quiet).contains(&("rule-r1".to_string(), "def-ledger".to_string())));
    assert_eq!(edges(&quiet), edges(&loud));
}

#[test]
fn t15_listed_twice_is_a_schema_error() {
    let errors = schema_errors(&format!(
        "{TERMS}quiet_terms = [\"Ledger\", \"Batch\", \" ledger\"]\n"
    ));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].key, "mentions.quiet_terms");
    assert_eq!(errors[0].code, "duplicate-quiet-term");
}

#[test]
fn t16_quiet_term_hides_the_shorter_term_inside_it() {
    let files = vec![
        def("batch", &["batch"], "A group."),
        def("batch-job", &["batch job"], "A scheduled group."),
        rule("r1", "The batch job runs.\nEach batch is small."),
    ];
    let loud = run(&kb(TERMS, &files));
    assert_eq!(
        term_mentions(&loud),
        vec![
            (
                "rules/r1.md".to_string(),
                7,
                5,
                "def-batch-job".to_string(),
                "batch job".to_string(),
                "unlinked".to_string()
            ),
            (
                "rules/r1.md".to_string(),
                8,
                6,
                "def-batch".to_string(),
                "batch".to_string(),
                "unlinked".to_string()
            ),
        ]
    );
    let quiet = run_on(
        &kb(&format!("{TERMS}quiet_terms = [\"batch job\"]\n"), &files),
        &[],
        true,
    );
    // No `batch` inside `batch job`; `batch` elsewhere still mentioned.
    assert_eq!(
        term_mentions(&quiet),
        vec![(
            "rules/r1.md".to_string(),
            8,
            6,
            "def-batch".to_string(),
            "batch".to_string(),
            "unlinked".to_string()
        )]
    );
}

#[test]
fn t17_marker_covering_only_quiet_occurrences_is_unused() {
    let files = vec![
        def("ledger", &["Ledger"], "The book."),
        rule(
            "r1",
            "The Ledger closes. <!-- plumb:mention def-ledger -->\n\nCalm water.",
        ),
    ];
    let loud = run_on(&kb(TERMS, &files), &[], true);
    assert_eq!(loud["counts"]["marked"], 1);
    assert_eq!(loud["unused_markers"], json!([]));
    let quiet = run_on(
        &kb(&format!("{TERMS}quiet_terms = [\"Ledger\"]\n"), &files),
        &[],
        true,
    );
    assert_eq!(quiet["counts"]["marked"], 0);
    assert_eq!(term_mentions(&quiet), vec![]);
    assert_eq!(
        quiet["unused_markers"],
        json!([{"path": "rules/r1.md", "line": 7, "target": "def-ledger", "scope": "inline",
            "reason": "covers-nothing"}])
    );
}

#[test]
fn t20_empty_quiet_entry_is_a_schema_error() {
    for list in ["[\"\"]", "[\"  \"]", "[\"Ledger\", \" \\t \"]"] {
        let errors = schema_errors(&format!("{TERMS}quiet_terms = {list}\n"));
        assert_eq!(errors.len(), 1, "{list}: {errors:?}");
        assert_eq!(errors[0].key, "mentions.quiet_terms", "{list}");
        assert_eq!(errors[0].code, "invalid-value", "{list}");
    }
}

#[test]
fn t21_quiet_terms_not_a_list_is_a_schema_error() {
    for value in ["\"Ledger\"", "[1]", "[\"Ledger\", 2]", "{ a = \"Ledger\" }"] {
        let errors = schema_errors(&format!("{TERMS}quiet_terms = {value}\n"));
        assert_eq!(errors.len(), 1, "{value}: {errors:?}");
        assert_eq!(errors[0].key, "mentions.quiet_terms", "{value}");
        assert_eq!(errors[0].code, "invalid-value", "{value}");
    }
}

#[test]
fn t22_quiet_term_the_index_drops_changes_no_scan() {
    let files = vec![
        def("batch", &["batch"], "A group."),
        def("job-one", &["batch job"], "A scheduled group."),
        def("job-two", &["batch job"], "Another scheduled group."),
        rule("r1", "The batch job runs."),
    ];
    let loud = kb(TERMS, &files);
    let quiet = kb(&format!("{TERMS}quiet_terms = [\"batch job\"]\n"), &files);
    let want = vec![(
        "rules/r1.md".to_string(),
        7,
        5,
        "def-batch".to_string(),
        "batch".to_string(),
        "unlinked".to_string(),
    )];
    assert_eq!(term_mentions(&run_on(&loud, &[], true)), want);
    assert_eq!(term_mentions(&run_on(&quiet, &[], true)), want);
    // The duplicate definition is unchanged and the entry is a declared term (no
    // `quiet-term.unknown`).
    let f = findings(&quiet);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["rule"], "term.duplicate");
    assert_eq!(f, findings(&loud));
}

#[test]
fn t23_spelling_is_the_first_declaration() {
    let mut files = vec![def("ledger", &["Ledger", "LEDGER"], "The book.")];
    for i in 1..=4 {
        files.push(rule(&format!("r{i}"), "The ledger and the LEDGER."));
    }
    let c = kb(&format!("{TERMS}quiet_terms = [\"Ledgr\"]\n"), &files);
    // N = 5, D = 4.
    assert_eq!(
        common(&run(&c)),
        json!([ct("Ledger", "def-ledger", 4, 5, 8)])
    );
    let f = findings(&c);
    // `term.duplicate` needs two files: one file declaring twice is no finding.
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0]["rule"], "quiet-term.unknown");
    assert_eq!(f[0]["value"], "Ledgr");
    assert_eq!(f[0]["suggestion"], "Ledger");
}
