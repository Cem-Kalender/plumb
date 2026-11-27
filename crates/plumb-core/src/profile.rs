//! The reference profile and constraint suggestions (003 US3; FR-021–FR-025; research R8;
//! data-model.md "Reference profile").
//!
//! - **Counts** come from the references that constraints count
//!   ([`crate::validate::constraints::counted_references`]: graph edges from frontmatter and every
//!   section marker of a document), so a suggested `min`/`max`/`forbid` is checked by exactly
//!   the counts it was computed from: adding every suggestion to the schema creates no finding
//!   on the same corpus (SC-009). The document type of a section is its file's; untyped
//!   documents (and documents of an undeclared type) are `(none)`.
//! - **Suggestions** (FR-023, fixed rules): `forbid` for every pair of declared types with no
//!   reference where the source is a source type or the target a target type of the reference
//!   type (both counted over typed → typed pairs only); `min = 1` when every document of the
//!   source type has one; `max = 1` when none has more than one. A suggestion already stated
//!   by a constraint with the same `from` and `to` and the same or a stricter limit is left
//!   out: a selector equal to the type states any limit, a `class:` selector covering the
//!   type states `forbid` and `max` only (a class-level minimum says nothing about one type).
//! - Nothing is written (FR-024): suggestions are text to copy.
//!
//! One pass over the counted references, then work proportional to the schema (types²) and the
//! occurring pairs.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::impact::TargetError;
use crate::model::{Address, RelPath};
use crate::schema::{ConstraintKind, RefClass, Schema, Selector};
use crate::validate::constraints::counted_references;
use crate::validate::finding::RuleCode;
use crate::{Corpus, InputError, hints};

/// The type name of an untyped document (data-model.md `ProfilePair.from_type`).
pub const NONE_TYPE: &str = "(none)";

/// What to profile.
pub struct ProfileRequest<'a> {
    /// Only this reference type (`--ref-type`); all when `None`.
    pub ref_type: Option<&'a str>,
}

/// data-model.md `ProfilePair.per_document`: the number of references of the pair per document
/// of the source type, over all documents of that type (including those with none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PerDocument {
    pub min: usize,
    pub max: usize,
}

/// data-model.md `ProfilePair.by_kind`: the references by source and target node kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ByKind {
    pub file_to_file: usize,
    pub file_to_section: usize,
    pub section_to_file: usize,
    pub section_to_section: usize,
}

/// An example reference of a pair: source address, target address, and where it is declared.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ProfileExample {
    pub from: Address,
    pub to: Address,
    pub path: RelPath,
    pub line: u32,
}

/// data-model.md `ProfilePair`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ProfilePair {
    /// The source document's type; `(none)` for an untyped document.
    pub from_type: String,
    /// The target document's type; `(none)` for an untyped document.
    pub to_type: String,
    /// The number of references.
    pub count: usize,
    /// The number of distinct source documents.
    pub sources: usize,
    pub per_document: PerDocument,
    pub by_kind: ByKind,
    /// Up to 3 references, the smallest by (`from`, `to`).
    pub examples: Vec<ProfileExample>,
    /// The descriptions of the schema constraints that apply to the pair, in schema order.
    pub constraints: Vec<String>,
}

/// data-model.md `RefTypeProfile`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct RefTypeProfile {
    pub ref_type: String,
    pub class: RefClass,
    /// The number of references of this type.
    pub total: usize,
    /// Sorted by (`from_type`, `to_type`).
    pub pairs: Vec<ProfilePair>,
}

/// data-model.md `ConstraintSuggestion.rule`; the declaration order is the sort order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SuggestionRule {
    Forbid,
    Min,
    Max,
}

/// data-model.md `ConstraintSuggestion`: a `[[constraints]]` block to copy, never applied.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ConstraintSuggestion {
    pub rule: SuggestionRule,
    pub ref_type: String,
    pub from: String,
    pub to: String,
    pub description: String,
    /// The complete `[[constraints]]` block (contracts/syntax.md), ending with a newline.
    pub toml: String,
}

/// The `result` object of `ref-profile` (003 contracts/output-json.md).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ProfileResult {
    /// Every reference type of the schema (or the one asked for), by name.
    pub ref_types: Vec<RefTypeProfile>,
    /// Sorted by (`ref_type`, `from`, `to`, `rule`), rule order forbid, min, max.
    pub suggestions: Vec<ConstraintSuggestion>,
    /// Declared documents, sections and references missing from the graph (their references
    /// are not counted): run `plumb validate`.
    pub graph_findings: usize,
    /// Set when `--ref-type` names no reference type of the schema; the lists are then empty.
    pub refused: Option<TargetError>,
}

/// A profile run: the result, whether all input was processed, and the input errors.
#[derive(Clone, Debug)]
pub struct Profile {
    pub result: ProfileResult,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

/// One (reference type, source type, target type) while counting.
#[derive(Default)]
struct PairAcc {
    count: usize,
    by_kind: ByKind,
    /// Source documents with at least one reference of the pair.
    sources: usize,
    /// The smallest and largest non-zero count per source document.
    min_nonzero: usize,
    max: usize,
    /// The smallest examples, at most 3, sorted.
    examples: Vec<ProfileExample>,
}

/// The reference profile of the corpus (FR-021–FR-023).
pub fn ref_profile(corpus: &Corpus, req: &ProfileRequest<'_>) -> Profile {
    let schema = &corpus.schema;
    let parsed = corpus.parse();
    let mut result = ProfileResult {
        ref_types: Vec::new(),
        suggestions: Vec::new(),
        graph_findings: crate::impact::dropped_declarations(corpus, &parsed),
        refused: None,
    };
    let selected: Vec<&str> = match req.ref_type {
        Some(name) if !schema.ref_types.contains_key(name) => {
            result.refused = Some(unknown_ref_type(schema, name));
            Vec::new()
        }
        Some(name) => vec![name],
        None => schema.ref_types.keys().map(String::as_str).collect(),
    };
    if !selected.is_empty() {
        let counted = counted_references(&parsed.documents, schema, &parsed.graph);
        // Documents per source type (the population of `per_document`).
        let mut docs_of: BTreeMap<&str, usize> = BTreeMap::new();
        let mut acc: BTreeMap<(&str, &str, &str), PairAcc> = BTreeMap::new();
        let wanted: BTreeSet<&str> = selected.iter().copied().collect();
        for c in &counted {
            crate::work::step(1);
            let from_type = c.doc_type.unwrap_or(NONE_TYPE);
            crate::work::lookup(docs_of.len());
            *docs_of.entry(from_type).or_default() += 1;
            // This document's references per pair.
            let mut mine: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
            for (r, to_type) in &c.refs {
                crate::work::step(1);
                crate::work::lookup(wanted.len());
                let Some(rt) = wanted.get(r.ref_type.as_str()).copied() else {
                    continue;
                };
                let Some(to) = r.target_address() else {
                    continue;
                };
                let key = (rt, from_type, to_type.unwrap_or(NONE_TYPE));
                crate::work::lookup(mine.len());
                *mine.entry(key).or_default() += 1;
                crate::work::lookup(acc.len());
                let a = acc.entry(key).or_default();
                a.count += 1;
                match (r.source.is_file(), to.is_file()) {
                    (true, true) => a.by_kind.file_to_file += 1,
                    (true, false) => a.by_kind.file_to_section += 1,
                    (false, true) => a.by_kind.section_to_file += 1,
                    (false, false) => a.by_kind.section_to_section += 1,
                }
                let e = ProfileExample {
                    from: r.source.clone(),
                    to,
                    path: r.loc.path.clone(),
                    line: r.loc.line,
                };
                // Keep the 3 smallest: constant work per reference.
                if a.examples.len() < 3 || a.examples.last().is_some_and(|l| e < *l) {
                    let at = a.examples.partition_point(|x| *x < e);
                    a.examples.insert(at, e);
                    a.examples.truncate(3);
                }
            }
            for (key, n) in mine {
                crate::work::lookup(acc.len());
                let a = acc.get_mut(&key).expect("counted above");
                a.min_nonzero = if a.sources == 0 {
                    n
                } else {
                    a.min_nonzero.min(n)
                };
                a.sources += 1;
                a.max = a.max.max(n);
            }
        }
        for rt in &selected {
            let ty = &schema.ref_types[*rt];
            let pairs: Vec<ProfilePair> = acc
                .range((*rt, "", "")..)
                .take_while(|((r, _, _), _)| r == rt)
                .map(|((_, from, to), a)| {
                    crate::work::step(1);
                    let population = docs_of.get(from).copied().unwrap_or(0);
                    ProfilePair {
                        from_type: from.to_string(),
                        to_type: to.to_string(),
                        count: a.count,
                        sources: a.sources,
                        per_document: PerDocument {
                            min: if a.sources == population {
                                a.min_nonzero
                            } else {
                                0
                            },
                            max: a.max,
                        },
                        by_kind: a.by_kind.clone(),
                        examples: a.examples.clone(),
                        constraints: schema
                            .constraints
                            .iter()
                            .filter(|c| c.from == *from && c.to == *to && covers(c, rt, ty.class))
                            .map(|c| c.description.clone())
                            .collect(),
                    }
                })
                .collect();
            result
                .suggestions
                .extend(suggest(schema, rt, ty.class, &pairs));
            result.ref_types.push(RefTypeProfile {
                ref_type: rt.to_string(),
                class: ty.class,
                total: pairs.iter().map(|p| p.count).sum(),
                pairs,
            });
        }
        result.suggestions.sort_by(|a, b| {
            (&a.ref_type, &a.from, &a.to, a.rule).cmp(&(&b.ref_type, &b.from, &b.to, b.rule))
        });
    }
    let mut errors = corpus.input_errors.clone();
    errors.sort();
    Profile {
        result,
        complete: corpus.input_errors.is_empty() && parsed.documents.iter().all(|d| d.complete),
        errors,
    }
}

/// Whether constraint `c`'s selector covers reference type `rt` (its name or its class).
fn covers(c: &crate::schema::Constraint, rt: &str, class: RefClass) -> bool {
    match &c.selector {
        Selector::RefType(name) => name == rt,
        Selector::Class(k) => *k == class,
    }
}

/// FR-023 for one reference type, over its occurring pairs (sorted).
fn suggest(
    schema: &Schema,
    rt: &str,
    class: RefClass,
    pairs: &[ProfilePair],
) -> Vec<ConstraintSuggestion> {
    let declared = |t: &str| schema.doc_types.contains_key(t);
    let typed: Vec<&ProfilePair> = pairs
        .iter()
        .filter(|p| declared(&p.from_type) && declared(&p.to_type))
        .collect();
    let occurs: BTreeSet<(&str, &str)> = typed
        .iter()
        .map(|p| (p.from_type.as_str(), p.to_type.as_str()))
        .collect();
    let sources: BTreeSet<&str> = typed.iter().map(|p| p.from_type.as_str()).collect();
    let targets: BTreeSet<&str> = typed.iter().map(|p| p.to_type.as_str()).collect();
    // Already stated: same from/to, selector the type or its class, same or stricter limit.
    let stated = |from: &str, to: &str, rule: SuggestionRule| {
        schema.constraints.iter().any(|c| {
            c.from == from
                && c.to == to
                && covers(c, rt, class)
                && match (rule, c.kind) {
                    (SuggestionRule::Forbid, k) => {
                        matches!(k, ConstraintKind::Forbid | ConstraintKind::Max(0))
                    }
                    // A class-level minimum does not imply one for this type (lead decision,
                    // FR-023): only a constraint naming the type states it.
                    (SuggestionRule::Min, k) => {
                        matches!(&c.selector, Selector::RefType(n) if n == rt)
                            && matches!(k, ConstraintKind::Min(m) if m >= 1)
                    }
                    (SuggestionRule::Max, k) => {
                        matches!(k, ConstraintKind::Forbid)
                            || matches!(k, ConstraintKind::Max(m) if m <= 1)
                    }
                }
        })
    };
    let mut out = Vec::new();
    for from in schema.doc_types.keys() {
        for to in schema.doc_types.keys() {
            crate::work::step(1);
            let (from, to) = (from.as_str(), to.as_str());
            if (sources.contains(from) || targets.contains(to))
                && !occurs.contains(&(from, to))
                && !stated(from, to, SuggestionRule::Forbid)
            {
                out.push(suggestion(SuggestionRule::Forbid, rt, from, to));
            }
        }
    }
    for p in typed {
        let (from, to) = (p.from_type.as_str(), p.to_type.as_str());
        if p.per_document.min >= 1 && !stated(from, to, SuggestionRule::Min) {
            out.push(suggestion(SuggestionRule::Min, rt, from, to));
        }
        if p.per_document.max == 1 && !stated(from, to, SuggestionRule::Max) {
            out.push(suggestion(SuggestionRule::Max, rt, from, to));
        }
    }
    out
}

/// A suggestion with its generated description (research R8) and TOML block (contracts/
/// syntax.md: keys `description`, `from`, `to`, `selector`, then the limit).
fn suggestion(rule: SuggestionRule, rt: &str, from: &str, to: &str) -> ConstraintSuggestion {
    let (description, limit) = match rule {
        SuggestionRule::Forbid => (
            format!(
                "No document of type {from} has a reference of type {rt} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "forbid = true",
        ),
        SuggestionRule::Min => (
            format!(
                "Every document of type {from} has at least one reference of type {rt} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "min = 1",
        ),
        SuggestionRule::Max => (
            format!(
                "No document of type {from} has more than one reference of type {rt} to a document of type {to} (observed by plumb ref-profile)."
            ),
            "max = 1",
        ),
    };
    let toml = format!(
        "[[constraints]]\ndescription = {}\nfrom = {}\nto = {}\nselector = {}\n{limit}\n",
        toml_string(&description),
        toml_string(from),
        toml_string(to),
        toml_string(rt)
    );
    ConstraintSuggestion {
        rule,
        ref_type: rt.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        description,
        toml,
    }
}

/// A TOML basic string: `"` and `\` escaped, control characters as `\b`, `\t`, `\n`, `\f`,
/// `\r` or `\uXXXX`.
fn toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `--ref-type` names no reference type of the schema (FR-024: exit 1 with a suggestion).
fn unknown_ref_type(schema: &Schema, name: &str) -> TargetError {
    let names: Vec<&str> = schema.ref_types.keys().map(String::as_str).collect();
    TargetError {
        rule: RuleCode::RefUnknownType,
        value: name.to_string(),
        message: format!("no reference type `{name}` in the schema"),
        fix: format!("pass a reference type of the schema: {}", names.join(", ")),
        suggestion: hints::closest(name, names.iter().copied()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_schema;

    const SCHEMA: &str = include_str!("../../../examples/schema/plumb.toml");

    #[test]
    fn toml_strings_are_escaped() {
        assert_eq!(toml_string("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
        let parsed: toml::Value =
            toml::from_str(&format!("x = {}", toml_string("a\"b\\c\nd\u{1}"))).unwrap();
        assert_eq!(parsed["x"].as_str(), Some("a\"b\\c\nd\u{1}"));
    }

    /// A chain of `n` rules (each requires the previous one), every rule with 3 sections.
    fn chain(n: usize) -> Corpus {
        let mut c = Corpus::new(parse_schema(SCHEMA).unwrap());
        for i in 0..n {
            let refs = if i == 0 {
                String::new()
            } else {
                format!("refs:\n  requires:\n    - rule-c{:06}\n", i - 1)
            };
            c.insert_file(
                RelPath::new(&format!("rules/c{i:06}.md")).unwrap(),
                &format!(
                    "---\nid: rule-c{i:06}\ntype: rule\ntitle: C\n{refs}---\n# C\n\n## A\n<!-- plumb:anchor a -->\n\nA.\n\n## B\n<!-- plumb:anchor b -->\n<!-- plumb:requires rule-c000000#a -->\n\nB.\n"
                ),
            );
        }
        c
    }

    /// The profile's work grows linearly with the corpus (Principle VI): one pass over the
    /// counted references, then schema-sized work. A quadratic step (e.g. scanning all
    /// references per document) makes the 4× corpus cost about 16× and fails this test.
    #[test]
    fn work_is_linear() {
        let measure = |n: usize| {
            let c = chain(n);
            crate::work::take();
            let p = ref_profile(&c, &ProfileRequest { ref_type: None });
            let w = crate::work::take();
            let requires = p
                .result
                .ref_types
                .iter()
                .find(|t| t.ref_type == "requires")
                .unwrap();
            // n - 1 frontmatter references plus n section references (rule-c000000#b to its
            // sibling section counts; only a reference to an enclosing item is a self-reference).
            assert_eq!(requires.total, 2 * n - 1);
            w
        };
        let (small, large) = (measure(500), measure(2000));
        eprintln!(
            "ref profile: work {small} → {large} ({:.2}×)",
            large as f64 / small as f64
        );
        assert!(small > 0);
        assert!(large <= small * 6, "work grew {small} → {large}");
    }
}
