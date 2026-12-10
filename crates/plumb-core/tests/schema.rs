//! T009: every schema-error fixture produces exactly its expected errors (key, code, message).

use std::fs;
use std::path::Path;

use plumb_core::schema::parse_schema;
use serde_json::Value;

#[test]
fn schema_error_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/schema-errors");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    assert!(dirs.len() >= 11, "expected the schema-error fixtures");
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
        assert_eq!(got, expected, "fixture {}", dir.display());
    }
}

/// 003 T005: every `[mentions]` schema-error fixture produces exactly its hand-written errors
/// (contracts/syntax.md), and the valid table parses into the configuration it states.
#[test]
fn mentions_schema_error_fixtures() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mentions-schema-errors");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| !p.ends_with("valid"))
        .collect();
    dirs.sort();
    let names: Vec<&str> = dirs
        .iter()
        .map(|d| d.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            // 006 FR-027: the table form of `[mentions] names`.
            "bad-case",
            "duplicate-name-field",
            "duplicate-name-table",
            "empty-scope",
            "reserved-name",
            "terms-without-terms",
            "unknown-field",
            "unknown-key",
            "unknown-name-key",
            "unknown-ref-type",
            "unknown-scope-type"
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
        assert_eq!(got, expected, "fixture {}", dir.display());
    }
}

#[test]
fn mentions_table_parses_all_keys() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let text = fs::read_to_string(root.join("mentions-schema-errors/valid/plumb.toml")).unwrap();
    let s = parse_schema(&text).unwrap();
    assert_eq!(s.mentions.addresses.as_deref(), Some("see-also"));
    assert_eq!(s.mentions.terms.as_deref(), Some("uses-term"));
    assert_eq!(
        s.mentions.names,
        [plumb_core::schema::NameSource::exact("title")]
    );
    // Without the table: no suggested types, no names (only address mentions).
    let example = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap();
    let s = parse_schema(&example).unwrap();
    assert_eq!(s.mentions, plumb_core::schema::MentionsConfig::default());
    assert_eq!(s.mentions.addresses, None);
    assert_eq!(s.mentions.terms, None);
    assert!(s.mentions.names.is_empty());
}

/// examples/schema/plumb.toml and the copy in contracts/schema-toml.md must stay identical.
#[test]
fn example_schema_matches_contract() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = fs::read_to_string(root.join("examples/schema/plumb.toml")).unwrap();
    let contract =
        fs::read_to_string(root.join("specs/001-plumb-consistency-cli/contracts/schema-toml.md"))
            .unwrap();
    let start = contract.find("```toml\n").unwrap() + "```toml\n".len();
    let end = start + contract[start..].find("```").unwrap();
    assert_eq!(&contract[start..end], example);
}

/// Fixture schemas (relative to `tests/fixtures`) that deliberately do not extend the example
/// schema, with the reason. Each must exist and must really deviate (checked below), so this
/// list cannot hide drift or go stale.
const DELIBERATE_DEVIATIONS: [(&str, &str); 27] = [
    (
        "ab012-superseded-errors/chain/plumb.toml",
        "the ab012-superseded schema for row S10 on disk (012 review 012-us6-1)",
    ),
    (
        "ab012-superseded-errors/mutual/plumb.toml",
        "the ab012-superseded schema for row S16 on disk (012 review 012-us6-1)",
    ),
    (
        "ab012-superseded-errors/hints/plumb.toml",
        "the ab012-superseded schema for row S20 (012 review 012-us6-1)",
    ),
    (
        "ab012-superseded/plumb.toml",
        "a small schema (register, note; requires, see-also, supersedes with `replaces = true`; numbering `dec` with entries) whose files plant the hand-written rows S1-S19 (012 T042)",
    ),
    (
        "ab012-superseded-errors/not-a-bool/plumb.toml",
        "the ab012-superseded schema with `replaces = \"yes\"` for row S12 (012 T042)",
    ),
    (
        "ab012-superseded-errors/unknown-target/plumb.toml",
        "the ab012-superseded schema for row S15 (012 T042)",
    ),
    (
        "ab012-generated/plumb.toml",
        "a small schema (api, note, see-also) with `[corpus] generated = [\"api/**\"]` whose files plant the hand-written rows G1-G20 (012 T036)",
    ),
    (
        "ab012-generated-errors/markers/plumb.toml",
        "the ab012-generated schema varied for row G9/G10 (012 T036)",
    ),
    (
        "ab012-generated-errors/unknown-glob/plumb.toml",
        "the ab012-generated schema varied for row G11 (012 T036)",
    ),
    (
        "ab012-generated-errors/not-a-list/plumb.toml",
        "the ab012-generated schema varied for row G12 (012 T036)",
    ),
    (
        "ab012-generated-errors/empty-entry/plumb.toml",
        "the ab012-generated schema varied for row G12 (012 T036)",
    ),
    (
        "ab012-generated-errors/bad-glob/plumb.toml",
        "the ab012-generated schema varied for row G12 (012 T036)",
    ),
    (
        "ab012-generated-errors/duplicate/plumb.toml",
        "the ab012-generated schema varied for row G12 (012 T036)",
    ),
    (
        "ab012-paths/plumb.toml",
        "the example schema whose `[corpus] exclude` names `ROWS.md` instead of `README.md`: the \
         fixture's `README.md` is the corpus file of `doc-root` (012 US4, rows PA10-PA12)",
    ),
    (
        "view-nist/plumb.toml",
        "a copy of nist-slice's schema plus `[view]` (004 T009)",
    ),
    (
        "view-hostile/plumb.toml",
        "a small schema whose folder and enum values hold hostile text on purpose (004 T011)",
    ),
    (
        "mentions-names/plumb.toml",
        "control codes and string-list aliases as `[mentions] names`, a NIST-like domain (003 \
         T018)",
    ),
    (
        "nist-slice/plumb.toml",
        "the agent eval's NIST schema plus `code` fields and `[mentions]`, a different domain \
         (003 T016)",
    ),
    (
        "nist-slice-wrong-enhances/plumb.toml",
        "the same schema as nist-slice (003 T016)",
    ),
    (
        "mentions-schema-errors/terms-without-terms/plumb.toml",
        "the example schema without `[terms]`, for the `terms-without-terms` error of `[mentions]` \
         (003 T005)",
    ),
    (
        "hooks/changes/invalid-schema/files/plumb.toml",
        "a plumb.toml that does not parse, for the hook adapters' error paths (US5)",
    ),
    (
        "guide/changed/plumb.toml",
        "changes one description to show that `plumb guide` output follows it (US8)",
    ),
    (
        "guide/kinds/plumb.toml",
        "a minimal schema covering every guide rendering branch (field kinds, no terms, \
         allow_cycles, class selector, max) that the example schema lacks (US8)",
    ),
    (
        "guide/decision-rules/no-hard/plumb.toml",
        "a schema without hard reference types, for the guide's decision rules naming no type \
         (002 US7 scenario 2)",
    ),
    (
        "semantic-anchor/plumb.toml",
        "a small schema (policy, regulation, note) with `[anchor] max_len = 60` instead of the \
         example's 40, above FR-004's 48-byte cut so row A15 shows the cut, whose files' line \
         numbers are the hand-written rows A1-A23 of `plumb anchor` (010 T005)",
    ),
    (
        "semantic-related/plumb.toml",
        "a small schema (seven types, three reference types, one `min` constraint, one \
         numbering) whose files plant the hand-written rows R1-R27 of `plumb related` (010 T014)",
    ),
    (
        "semantic-gold/plumb.toml",
        "the gold corpus of the semantic evaluation (five types, three reference types, one \
         numbering), an invented domain whose truth set is expected/gold.json (010 T026)",
    ),
];

/// Fixture schemas are the example schema, possibly extended (extra types, fields, constraints):
/// every TOML line of examples/schema/plumb.toml (blank and comment-only lines aside) appears in
/// each fixture's plumb.toml, in order, so
/// a change to the example (such as a new exclude pattern) cannot silently drift. Exceptions are
/// listed in `DELIBERATE_DEVIATIONS`.
#[test]
fn fixture_schemas_extend_the_example_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = fs::read_to_string(root.join("examples/schema/plumb.toml")).unwrap();
    let mut checked = 0;
    // Every fixture schema at any depth (e.g. terms/broken), except the deliberately invalid
    // ones under schema-errors and the un-onboarded repositories of agent-ready (009: `plumb
    // init` drafts their schema, which does not extend the example).
    let mut dirs = vec![root.join("tests/fixtures")];
    let mut schemas = Vec::new();
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() && !p.ends_with("schema-errors") && !p.ends_with("agent-ready") {
                schemas.push(p.join("plumb.toml"));
                dirs.push(p);
            }
        }
    }
    schemas.sort();
    // Lines that carry no TOML (blank lines and comment-only lines, such as the example's
    // commented `[mentions]` table, 011 T025) are not compared: a fixture need not repeat them.
    let extends = |text: &str| -> Result<(), String> {
        let mut lines = text.lines();
        for want in example.lines().filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        }) {
            if !lines.any(|l| l == want) {
                return Err(format!("missing or out of order: {want:?}"));
            }
        }
        Ok(())
    };
    let fixtures = root.join("tests/fixtures");
    for (rel, reason) in DELIBERATE_DEVIATIONS {
        let text = fs::read_to_string(fixtures.join(rel))
            .unwrap_or_else(|e| panic!("listed deviation {rel} ({reason}) is not readable: {e}"));
        assert!(
            extends(&text).is_err(),
            "{rel} is listed as a deliberate deviation ({reason}) but extends the example \
             schema: remove it from DELIBERATE_DEVIATIONS"
        );
    }
    for path in schemas {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let rel = path.strip_prefix(&fixtures).unwrap();
        if DELIBERATE_DEVIATIONS
            .iter()
            .any(|(d, _)| Path::new(d) == rel)
        {
            continue;
        }
        if let Err(e) = extends(&text) {
            panic!("{}: {e}", path.display());
        }
        checked += 1;
    }
    assert!(checked >= 12, "{checked}");
}

/// 004 T007: every `[view]` schema-error fixture produces exactly its hand-written errors
/// (contracts/config.md), and the valid tables parse into the configuration the README states.
#[test]
fn view_schema_error_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/view-errors");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.is_dir()
                && !p
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("valid")
        })
        .collect();
    dirs.sort();
    let names: Vec<&str> = dirs
        .iter()
        .map(|d| d.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "duplicate",
            "invalid-exclude-entry",
            "invalid-exclude-type",
            "invalid-group-by-empty",
            "invalid-group-by-type",
            "invalid-hide-ref-types-type",
            "invalid-title-empty",
            "invalid-title-type",
            "list-field",
            "not-a-table",
            "several",
            "unknown-field",
            "unknown-key",
            "unknown-ref-type",
            "unknown-value",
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
        assert_eq!(got, expected, "fixture {}", dir.display());
    }
}

#[test]
fn view_table_parses_all_keys() {
    use plumb_core::coverage::{Condition, Op};
    use plumb_core::schema::{GroupKey, ViewConfig};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/view-errors");
    let s = parse_schema(&fs::read_to_string(root.join("valid/plumb.toml")).unwrap()).unwrap();
    assert_eq!(
        s.view,
        ViewConfig {
            title: "Invoicing".into(),
            group_by: vec![
                GroupKey::Field("family".into()),
                GroupKey::Type,
                GroupKey::Dir
            ],
            exclude: vec![
                Condition {
                    field: "status".into(),
                    op: Op::Eq,
                    value: "withdrawn".into()
                },
                Condition {
                    field: "tags".into(),
                    op: Op::Ne,
                    value: "core".into()
                },
            ],
            hide_ref_types: vec!["requires".into(), "see-also".into()],
            configured: true,
        }
    );
    let s =
        parse_schema(&fs::read_to_string(root.join("valid-string-group-by/plumb.toml")).unwrap())
            .unwrap();
    assert_eq!(
        s.view,
        ViewConfig {
            title: "Knowledge graph".into(),
            group_by: vec![GroupKey::Type],
            exclude: vec![],
            hide_ref_types: vec![],
            configured: true,
        }
    );
    // Without the table: the defaults, not configured.
    let example = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/schema/plumb.toml"),
    )
    .unwrap();
    let s = parse_schema(&example).unwrap();
    assert_eq!(
        s.view,
        ViewConfig {
            title: "Knowledge graph".into(),
            group_by: vec![GroupKey::Dir],
            exclude: vec![],
            hide_ref_types: vec![],
            configured: false,
        }
    );
    assert_eq!(s.view, ViewConfig::default());
}

/// 006 FR-027 (contracts/schema-toml.md): the table form of `[mentions] names` with `scope`
/// (path globs and `type:` entries) and `case`; the string form keeps 003's meaning.
#[test]
fn names_table_form() {
    use plumb_core::schema::{CaseRule, NameSource, Scope};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let text = fs::read_to_string(root.join("names-scoped/plumb.toml")).unwrap();
    let s = parse_schema(&text).unwrap();
    let listed = |globs: &[&str], types: &[&str]| Scope::Listed {
        globs: globs.iter().map(|g| g.to_string()).collect(),
        doc_types: types.iter().map(|t| t.to_string()).collect(),
    };
    assert_eq!(
        s.mentions.names,
        [
            NameSource {
                field: "label".into(),
                scope: listed(&["policies/**"], &[]),
                case: CaseRule::Exact,
            },
            NameSource {
                field: "short".into(),
                scope: listed(&[], &["rule"]),
                case: CaseRule::Exact,
            },
            NameSource {
                field: "word".into(),
                scope: Scope::All,
                case: CaseRule::Ignore,
            },
        ]
    );
}

// ---- 007 T008: `forms`, `sections` and `[mentions] path_roots` (contracts/schema-toml.md) ----

fn register_precision(rel: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(rel)
}

/// Every schema of `register-precision-errors/schemas/` gives exactly the errors (key, code)
/// of `expected/schema-errors.json`, the suggestion where one is listed, and `valid.toml`
/// none; every error message is non-empty.
#[test]
fn register_precision_schema_errors() {
    let root = register_precision("register-precision-errors");
    let expected: Value = serde_json::from_str(
        &fs::read_to_string(root.join("expected/schema-errors.json")).unwrap(),
    )
    .unwrap();
    let expected = expected.as_object().unwrap();
    let mut files: Vec<String> = fs::read_dir(root.join("schemas"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let mut keys: Vec<String> = expected.keys().cloned().collect();
    keys.sort();
    assert_eq!(files, keys, "one expectation per schema file");
    assert!(files.len() >= 30, "{} schema cases", files.len());
    for file in files {
        let text = fs::read_to_string(root.join("schemas").join(&file)).unwrap();
        let want = expected[&file].as_array().unwrap();
        let got = match parse_schema(&text) {
            Ok(_) => Vec::new(),
            Err(errors) => errors,
        };
        let pairs: Vec<(String, String)> = got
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
        assert_eq!(pairs, want_pairs, "{file}: {got:?}");
        for (e, w) in got.iter().zip(want) {
            assert!(!e.message.is_empty(), "{file}");
            if let Some(s) = w.get("suggestion").and_then(Value::as_str) {
                assert!(
                    e.message.contains(&format!("(did you mean `{s}`?)")),
                    "{file}: {}",
                    e.message
                );
            }
        }
    }
}

/// The fixture schemas parse with the declared values; absent keys give the defaults
/// (006 forms, no sections, no path roots), and writing the default forms explicitly is the
/// same as omitting them.
#[test]
fn register_precision_schemas_parse() {
    use plumb_core::schema::DefiningForm;
    let read = |rel: &str| {
        parse_schema(&fs::read_to_string(register_precision(rel)).unwrap())
            .unwrap_or_else(|e| panic!("{rel}: {e:?}"))
    };
    let full = read("register-precision/plumb.toml");
    let adr = &full.numberings["adr"];
    assert_eq!(
        adr.forms.iter().copied().collect::<Vec<_>>(),
        [DefiningForm::TableRow]
    );
    assert_eq!(
        adr.sections.iter().map(|a| a.as_str()).collect::<Vec<_>>(),
        ["decisions-log#adr-log"]
    );
    let rfc = &full.numberings["rfc"];
    assert_eq!(
        rfc.forms.iter().copied().collect::<Vec<_>>(),
        [DefiningForm::EmphasisLine]
    );
    assert!(rfc.sections.is_empty() && rfc.entries);
    assert_eq!(full.mentions.path_roots.len(), 1);
    assert_eq!(full.mentions.path_roots[0].dir, "services/billing");
    assert!(
        full.mentions.path_roots[0]
            .description
            .starts_with("Billing service sub-project")
    );

    let none = read("register-precision/variants/none.toml");
    for n in none.numberings.values() {
        assert_eq!(n.forms, DefiningForm::default_set(), "{}", n.name);
        assert!(n.sections.is_empty());
    }
    assert!(none.mentions.path_roots.is_empty());
    let us3 = read("register-precision/variants/us3.toml");
    assert!(us3.numberings.is_empty());
    assert_eq!(us3.mentions.path_roots, full.mentions.path_roots);
    read("register-precision/variants/us1.toml");
    read("register-precision/variants/us2.toml");
    read("register-precision-errors/plumb.toml");

    // Forms are a set: order is free, and the default written out equals the default.
    let base =
        fs::read_to_string(register_precision("register-precision/variants/none.toml")).unwrap();
    let explicit = base.replace(
        "registers = [\"decisions-log\"]",
        "registers = [\"decisions-log\"]\nforms = [\"heading\", \"table-row\", \"list-item\"]",
    );
    assert_ne!(explicit, base);
    assert_eq!(parse_schema(&explicit).unwrap(), none);

    // Several path roots are sorted by `dir`.
    let roots = base.replace(
        "addresses = \"see-also\"",
        "addresses = \"see-also\"\npath_roots = [\n  { dir = \"services/billing\", description = \"Billing.\" },\n  { dir = \"services\", description = \"All services.\" },\n]",
    );
    let s = parse_schema(&roots).unwrap();
    assert_eq!(
        s.mentions
            .path_roots
            .iter()
            .map(|r| r.dir.as_str())
            .collect::<Vec<_>>(),
        ["services", "services/billing"]
    );
}

// ---- 008 T011: `[mentions] unresolved_paths` (contracts/schema-toml.md "US2") ----

/// `"advisory"` (the default) and `"finding"` are accepted; any other value or type is
/// `invalid-value` at `mentions.unresolved_paths`. (The `errors/` schemas of
/// `resolution-paths` are checked in `resolution_unresolved.rs`.)
#[test]
fn unresolved_paths_values() {
    use plumb_core::schema::PathRule;
    let base = fs::read_to_string(register_precision("resolution-paths/plumb.toml")).unwrap();
    let with = |v: &str| {
        base.replace(
            "addresses = \"see-also\"",
            &format!("addresses = \"see-also\"\nunresolved_paths = {v}"),
        )
    };
    let default = parse_schema(&base).unwrap();
    assert_eq!(default.mentions.unresolved_paths, PathRule::Advisory);
    assert_eq!(parse_schema(&with("\"advisory\"")).unwrap(), default);
    assert_eq!(
        parse_schema(&with("\"finding\""))
            .unwrap()
            .mentions
            .unresolved_paths,
        PathRule::Finding
    );
    for bad in ["\"strict\"", "\"Finding\"", "true", "1", "[\"finding\"]"] {
        let errors = parse_schema(&with(bad)).unwrap_err();
        let pairs: Vec<(String, &str)> = errors.iter().map(|e| (e.key.clone(), e.code)).collect();
        assert_eq!(
            pairs,
            [("mentions.unresolved_paths".to_string(), "invalid-value")],
            "{bad}"
        );
    }
}
