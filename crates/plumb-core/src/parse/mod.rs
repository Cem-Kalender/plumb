//! Parsing: per-file markdown + frontmatter → [`Document`], in parallel, sorted afterwards
//! (research R8).

pub mod frontmatter;
pub mod lines;
pub mod markdown;
pub mod markers;
pub mod sections;

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use self::frontmatter::{YamlNode, parse_frontmatter};
use self::lines::LineIndex;
use self::markdown::parse_markdown;
use self::markers::MarkerKind;
use self::sections::{RejectedAnchor, Section, build_sections};
use crate::model::{Address, DocId, Location, RelPath};
use crate::schema::{RefClass, Schema};
use crate::validate::finding::{Finding, Issue, RuleCode};

/// Where a reference was declared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Frontmatter,
    Marker,
}

/// data-model.md `Reference`. `target` is kept as written; it resolves to an [`Address`] only
/// if it matches `<id>[#<anchor>]` (otherwise `ref.malformed`, reported by validation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub source: Address,
    pub target: String,
    pub ref_type: String,
    pub origin: Origin,
    pub loc: Location,
}

impl Reference {
    /// The parsed target address, if it is grammatical.
    pub fn target_address(&self) -> Option<Address> {
        Address::parse(&self.target)
    }

    /// The class of this reference according to the schema (`None` for unknown types).
    pub fn class(&self, schema: &Schema) -> Option<RefClass> {
        schema.ref_types.get(&self.ref_type).map(|t| t.class)
    }
}

/// A declared reference that has no source address: its document has no valid ID, or its
/// heading has no valid anchor. It never becomes a graph edge, but validation still checks its
/// type, target syntax and resolution (FR-009, FR-012: nothing is silently skipped).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsourcedRef {
    pub target: String,
    pub ref_type: String,
    pub origin: Origin,
    pub loc: Location,
}

/// What a frontmatter key that must hold a scalar actually holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RawScalar {
    /// The key is not present.
    #[default]
    Absent,
    /// The key is present with an empty or `null` value.
    Null,
    /// The key holds a list or mapping (the `&str` names which).
    NotScalar(&'static str),
    /// The key holds a scalar, as written.
    Scalar(String),
}

impl RawScalar {
    fn of(node: &YamlNode) -> RawScalar {
        match node {
            YamlNode::Scalar { value, .. } => RawScalar::Scalar(value.clone()),
            YamlNode::Null { .. } => RawScalar::Null,
            other => RawScalar::NotScalar(other.kind_name()),
        }
    }

    /// The scalar text, if any.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            RawScalar::Scalar(s) => Some(s),
            _ => None,
        }
    }
}

/// A value of the terms field that is not a term: the field is not a list, or an item is not
/// a scalar. Validation reports it as `field.invalid` (US1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidTerms {
    pub line: u32,
    /// What was found instead (`a scalar`, `a mapping`, `null`, ...).
    pub found: &'static str,
}

/// A term declared by a document (FR-036).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermDecl {
    pub term: String,
    pub line: u32,
}

/// data-model.md `Document`. `id` is the validated, address-safe ID (`None` when the `id` key
/// is missing, not a scalar, or not in the slug grammar — `raw_id` keeps what was written, for
/// `id.missing`/`id.format`). References exist only when `id` is set (they need a source
/// address).
#[derive(Clone, Debug)]
pub struct Document {
    pub path: RelPath,
    pub id: Option<DocId>,
    /// The `id` value as written: absent, null, not a scalar, or the scalar.
    pub raw_id: RawScalar,
    pub id_line: u32,
    pub doc_type: Option<String>,
    /// The `type` value as written.
    pub raw_type: RawScalar,
    pub type_line: u32,
    /// The parsed frontmatter mapping; `None` when missing or not parsable into the subset.
    pub frontmatter: Option<YamlNode>,
    /// data-model.md `Document.file_refs`: from frontmatter `refs` (FR-007a).
    pub file_refs: Vec<Reference>,
    /// References from section markers (FR-007b), in document order.
    pub section_refs: Vec<Reference>,
    pub terms: Vec<TermDecl>,
    /// Terms-field values that are not terms (reported as `field.invalid`).
    pub invalid_terms: Vec<InvalidTerms>,
    pub sections: Vec<Section>,
    /// Anchor → the anchors of every section enclosing a section with that anchor (union when
    /// an anchor is declared twice). Built once with `sections`, so a self-reference check is a
    /// lookup, not a scan of the file's sections.
    pub ancestors: BTreeMap<String, BTreeSet<String>>,
    /// References without a source address (no valid ID, or a heading without a valid
    /// anchor), in document order.
    pub unsourced_refs: Vec<UnsourcedRef>,
    /// Anchor markers that cannot form an address; reported as `anchor.format` (US1).
    pub rejected_anchors: Vec<RejectedAnchor>,
    /// Syntax-level findings from parsing; semantic rules come from validation.
    pub findings: Vec<Finding>,
    /// False when part of the file could not be processed (malformed or unsupported frontmatter).
    pub complete: bool,
    /// data-model.md `Document.fingerprint` (FR-019, FR-020d; crate::canon).
    pub fingerprint: String,
    /// Source hash of the normalized content (FR-024; crate::canon::source_hash).
    pub src: String,
}

impl Document {
    pub fn file_address(&self) -> Option<Address> {
        self.id.as_ref().map(Address::file)
    }

    /// All references: frontmatter first, then section markers in document order.
    pub fn references(&self) -> impl Iterator<Item = &Reference> {
        self.file_refs.iter().chain(self.section_refs.iter())
    }
}

/// Parse one file. `content` must already be normalized (see [`crate::normalize`]).
pub fn parse_document(path: &RelPath, content: &str, schema: &Schema) -> Document {
    let lines = LineIndex::new(content);
    let md = parse_markdown(content, &lines);
    let mut issues = md.issues;
    let mut rejected_anchors = Vec::new();
    let sections = build_sections(&md.headings, md.len, &mut issues, &mut rejected_anchors);
    let md_headings = md.headings;
    let mut doc = Document {
        path: path.clone(),
        id: None,
        raw_id: RawScalar::Absent,
        id_line: 1,
        doc_type: None,
        raw_type: RawScalar::Absent,
        type_line: 1,
        frontmatter: None,
        file_refs: Vec::new(),
        section_refs: Vec::new(),
        unsourced_refs: Vec::new(),
        terms: Vec::new(),
        invalid_terms: Vec::new(),
        ancestors: sections.iter().fold(
            BTreeMap::new(),
            |mut m: BTreeMap<String, BTreeSet<String>>, s| {
                m.entry(s.anchor.as_str().to_string())
                    .or_default()
                    .extend(s.ancestors.iter().map(|a| a.as_str().to_string()));
                m
            },
        ),
        sections,
        rejected_anchors,
        findings: Vec::new(),
        complete: true,
        fingerprint: String::new(),
        src: crate::canon::source_hash(content),
    };

    match &md.frontmatter {
        None => match unrecognized_frontmatter(content) {
            Some(issue) => {
                doc.complete = false;
                issues.push(issue);
            }
            None => issues.push(Issue::new(
                RuleCode::FrontmatterMissing,
                1,
                "",
                "file has no frontmatter block",
                "start the file with a `---` block containing at least `id` and `type`, or exclude it from the corpus in plumb.toml",
            )),
        },
        Some(block) => {
            let (root, fm_issues) = parse_frontmatter(&block.text, block.first_line);
            if fm_issues.iter().any(|i| {
                matches!(i.rule, RuleCode::FrontmatterMalformed | RuleCode::FrontmatterUnsupported)
            }) {
                doc.complete = false;
            }
            issues.extend(fm_issues);
            doc.frontmatter = root;
        }
    }

    if let Some(root) = &doc.frontmatter {
        if let Some(entry) = root.get("id") {
            doc.id_line = entry.key_line;
            doc.raw_id = RawScalar::of(&entry.value);
            doc.id = doc.raw_id.as_str().and_then(DocId::new);
        }
        if let Some(entry) = root.get("type") {
            doc.type_line = entry.key_line;
            doc.raw_type = RawScalar::of(&entry.value);
            doc.doc_type = doc.raw_type.as_str().map(str::to_string);
        }
        if let Some(terms) = &schema.terms
            && let Some(entry) = root.get(&terms.field)
        {
            match &entry.value {
                YamlNode::Seq { items, .. } => {
                    for n in items {
                        match n.as_str() {
                            Some(t) => doc.terms.push(TermDecl {
                                term: t.to_string(),
                                line: n.line(),
                            }),
                            None => doc.invalid_terms.push(InvalidTerms {
                                line: n.line(),
                                found: n.kind_name(),
                            }),
                        }
                    }
                }
                other => doc.invalid_terms.push(InvalidTerms {
                    line: entry.key_line,
                    found: other.kind_name(),
                }),
            }
        }
    }

    let fm_refs = match doc.frontmatter.as_ref().and_then(|r| r.get("refs")) {
        Some(entry) => frontmatter_refs(&entry.value, &mut issues),
        None => Vec::new(),
    };
    let loc = |line: u32| Location {
        path: path.clone(),
        line,
    };
    match doc.id.clone() {
        Some(id) => {
            for (ref_type, target, line) in fm_refs {
                doc.file_refs.push(Reference {
                    source: Address::file(&id),
                    target,
                    ref_type,
                    origin: Origin::Frontmatter,
                    loc: loc(line),
                });
            }
            for section in &doc.sections {
                let source = Address::section(&id, &section.anchor);
                for r in &section.refs {
                    doc.section_refs.push(Reference {
                        source: source.clone(),
                        target: r.target.clone(),
                        ref_type: r.ref_type.clone(),
                        origin: Origin::Marker,
                        loc: loc(r.line),
                    });
                }
            }
        }
        None => {
            for (ref_type, target, line) in fm_refs {
                doc.unsourced_refs.push(UnsourcedRef {
                    target,
                    ref_type,
                    origin: Origin::Frontmatter,
                    loc: loc(line),
                });
            }
            for section in &doc.sections {
                for r in &section.refs {
                    doc.unsourced_refs.push(UnsourcedRef {
                        target: r.target.clone(),
                        ref_type: r.ref_type.clone(),
                        origin: Origin::Marker,
                        loc: loc(r.line),
                    });
                }
            }
        }
    }
    // Reference markers under headings that did not become sections (no anchor, or an anchor
    // that cannot form an address): reported by anchor.required / anchor.format, and their
    // own problems are reported independently.
    let section_headings: std::collections::BTreeSet<u32> =
        doc.sections.iter().map(|s| s.heading_line).collect();
    for h in md_headings
        .iter()
        .filter(|h| !section_headings.contains(&h.line))
    {
        for (marker, line) in &h.markers {
            if let MarkerKind::Ref { ref_type, target } = marker {
                doc.unsourced_refs.push(UnsourcedRef {
                    target: target.clone(),
                    ref_type: ref_type.clone(),
                    origin: Origin::Marker,
                    loc: loc(*line),
                });
            }
        }
    }
    doc.unsourced_refs.sort_by_key(|r| r.loc.line);

    let fm = match (&doc.frontmatter, &md.frontmatter) {
        (Some(root), _) => crate::canon::FrontmatterInput::Parsed(root),
        (None, Some(block)) => crate::canon::FrontmatterInput::Raw(&block.text),
        (None, None) => crate::canon::FrontmatterInput::None,
    };
    let ranges: Vec<std::ops::Range<usize>> =
        doc.sections.iter().map(|s| s.range.clone()).collect();
    let (file_fp, section_fps) = crate::canon::fingerprints(content, fm, &ranges);
    doc.fingerprint = file_fp;
    for (s, fp) in doc.sections.iter_mut().zip(section_fps) {
        s.fingerprint = fp;
    }
    doc.findings = issues.into_iter().map(|i| i.at(path)).collect();
    doc
}

/// `refs`: a map from reference type to a list of targets (contracts/markers.md, research R5).
/// A file whose first line is `---` attempted frontmatter even if pulldown-cmark did not
/// recognize a metadata block. Explain why it failed instead of reporting it as missing.
fn unrecognized_frontmatter(content: &str) -> Option<Issue> {
    let lines: Vec<&str> = content.lines().collect();
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return None;
    }
    let malformed = |line: u32, value: &str, message: &str, fix: &str| {
        Some(Issue::new(
            RuleCode::FrontmatterMalformed,
            line,
            value,
            message,
            fix,
        ))
    };
    let closing = lines
        .iter()
        .skip(1)
        .position(|l| matches!(l.trim_end(), "---" | "..."))
        .map(|i| i + 1);
    match closing {
        None => malformed(
            1,
            "---",
            "the frontmatter opened on this line is never closed",
            "add a closing `---` line after the frontmatter keys",
        ),
        Some(1) => malformed(
            1,
            "---",
            "frontmatter is empty",
            "add at least the `id` and `type` keys",
        ),
        Some(_) if lines[1].trim().is_empty() => malformed(
            2,
            "",
            "frontmatter must not start with a blank line",
            "remove the blank line after the opening `---`",
        ),
        Some(_) => malformed(
            1,
            "---",
            "the block starting on this line is not recognized as YAML frontmatter",
            "write the frontmatter as `---`, `key: value` lines, then `---`, with no blank first line",
        ),
    }
}

/// The `(ref_type, target, line)` items of `refs`, reporting shape problems. Independent of the
/// document's ID, so references of documents without a valid ID are checked too.
fn frontmatter_refs(node: &YamlNode, issues: &mut Vec<Issue>) -> Vec<(String, String, u32)> {
    let mut out = Vec::new();
    let shape = |line: u32, value: &str, what: &str| {
        Issue::new(
            RuleCode::RefMalformed,
            line,
            value,
            format!("`refs` must map each reference type to a list of targets; {what}"),
            "write `refs:` with one `<ref-type>:` key per type, each followed by `- <id>[#<anchor>]` items",
        )
    };
    let YamlNode::Map { entries, .. } = node else {
        if !matches!(node, YamlNode::Null { .. }) {
            issues.push(shape(
                node.line(),
                "refs",
                &format!("found {}", node.kind_name()),
            ));
        }
        return out;
    };
    for entry in entries {
        let items: Vec<&YamlNode> = match &entry.value {
            YamlNode::Seq { items, .. } => items.iter().collect(),
            YamlNode::Null { .. } => Vec::new(),
            YamlNode::Scalar { value, line, .. } => {
                issues.push(shape(
                    *line,
                    value,
                    &format!("`{}` is a single value, not a list", entry.key),
                ));
                continue;
            }
            other => {
                issues.push(shape(
                    other.line(),
                    &entry.key,
                    &format!("`{}` is {}", entry.key, other.kind_name()),
                ));
                continue;
            }
        };
        for item in items {
            match item {
                YamlNode::Scalar { value, line, .. } => {
                    out.push((entry.key.clone(), value.clone(), *line))
                }
                other => issues.push(shape(
                    other.line(),
                    &entry.key,
                    &format!("an item of `{}` is {}", entry.key, other.kind_name()),
                )),
            }
        }
    }
    out
}

/// Parse every file of the corpus in parallel; the result is in `RelPath` order (rayon's
/// indexed collect preserves order), independent of thread scheduling.
pub fn parse_all(files: &[(&RelPath, &str)], schema: &Schema) -> Vec<Document> {
    files
        .par_iter()
        .map(|(path, content)| parse_document(path, content, schema))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_schema;

    fn schema() -> Schema {
        parse_schema(include_str!("../../../../examples/schema/plumb.toml")).unwrap()
    }

    #[test]
    fn assembles_document() {
        let src = "---\nid: proc-a\ntype: procedure\ntitle: A\nrefs:\n  uses-term:\n    - def-x\n---\n# A\n\n## Step 1\n<!-- plumb:anchor step-1 -->\n<!-- plumb:requires rule-b#s -->\n\nDo it.\n";
        let p = RelPath::new("procedures/a.md").unwrap();
        let d = parse_document(&p, src, &schema());
        assert!(d.findings.is_empty(), "{:?}", d.findings);
        assert_eq!(d.id.as_ref().map(DocId::as_str), Some("proc-a"));
        assert_eq!((d.id_line, d.type_line), (2, 3));
        let refs: Vec<(String, &str, &str, u32)> = d
            .references()
            .map(|r| {
                (
                    r.source.to_string(),
                    r.ref_type.as_str(),
                    r.target.as_str(),
                    r.loc.line,
                )
            })
            .collect();
        assert_eq!(
            refs,
            [
                ("proc-a".to_string(), "uses-term", "def-x", 7),
                ("proc-a#step-1".to_string(), "requires", "rule-b#s", 13),
            ]
        );
    }

    #[test]
    fn missing_and_malformed_frontmatter() {
        let p = RelPath::new("a.md").unwrap();
        let d = parse_document(&p, "# Just text\n", &schema());
        assert_eq!(d.findings[0].rule, RuleCode::FrontmatterMissing);
        assert!(d.complete);
        let d = parse_document(&p, "---\nid: a\ntitle: \"open\n---\n", &schema());
        assert_eq!(d.findings[0].rule, RuleCode::FrontmatterMalformed);
        assert!(!d.complete);
        assert!(d.id.is_none());
    }

    #[test]
    fn invalid_id_is_kept_raw_but_not_addressable() {
        let p = RelPath::new("a.md").unwrap();
        let d = parse_document(
            &p,
            "---\nid: Proc_A\ntype: procedure\n---\n## S\n<!-- plumb:anchor s -->\n<!-- plumb:requires x -->\n",
            &schema(),
        );
        assert_eq!(d.raw_id, RawScalar::Scalar("Proc_A".into()));
        assert!(d.id.is_none());
        assert_eq!(d.references().count(), 0);
    }

    #[test]
    fn frontmatter_attempts_are_malformed_not_missing() {
        let p = RelPath::new("a.md").unwrap();
        let cases = [
            (
                "---\n\nid: x\ntype: rule\n---\n# T\n",
                2,
                "frontmatter must not start with a blank line",
            ),
            ("---\n---\n# T\n", 1, "frontmatter is empty"),
            (
                "---\nid: x\ntype: rule\n",
                1,
                "the frontmatter opened on this line is never closed",
            ),
        ];
        for (src, line, message) in cases {
            let d = parse_document(&p, src, &schema());
            let f = &d.findings[0];
            assert_eq!(
                (f.rule, f.line, f.message.as_str()),
                (RuleCode::FrontmatterMalformed, line, message),
                "{src:?}"
            );
            assert!(!d.complete);
        }
        // A thematic break that is not on line 1 is still "missing".
        let d = parse_document(&p, "# T\n---\n", &schema());
        assert_eq!(d.findings[0].rule, RuleCode::FrontmatterMissing);
    }

    #[test]
    fn refs_shape_errors() {
        let p = RelPath::new("a.md").unwrap();
        let src =
            "---\nid: a\ntype: rule\nrefs:\n  uses-term: def-x\n  see-also:\n    - [x]\n---\n";
        let d = parse_document(&p, src, &schema());
        let got: Vec<(&str, u32, &str)> = d
            .findings
            .iter()
            .map(|f| (f.rule.as_str(), f.line, f.value.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("ref.malformed", 5, "def-x"),
                ("ref.malformed", 7, "see-also")
            ]
        );
    }

    #[test]
    fn id_absent_null_and_not_scalar_are_distinct() {
        let p = RelPath::new("a.md").unwrap();
        let cases = [
            ("---\ntype: rule\n---\n", RawScalar::Absent),
            ("---\nid:\ntype: rule\n---\n", RawScalar::Null),
            (
                "---\nid: [a, b]\ntype: rule\n---\n",
                RawScalar::NotScalar("a list"),
            ),
            (
                "---\nid: rule-a\ntype: rule\n---\n",
                RawScalar::Scalar("rule-a".into()),
            ),
        ];
        for (src, want) in cases {
            assert_eq!(parse_document(&p, src, &schema()).raw_id, want, "{src:?}");
        }
        let d = parse_document(&p, "---\nid: a\ntype:\n  x: 1\n---\n", &schema());
        assert_eq!(d.raw_type, RawScalar::NotScalar("a mapping"));
        assert!(d.doc_type.is_none());
    }

    #[test]
    fn non_list_terms_are_recorded_not_ignored() {
        let p = RelPath::new("d.md").unwrap();
        let d = parse_document(
            &p,
            "---\nid: def-a\ntype: definition\ndefines: invoice\n---\n",
            &schema(),
        );
        assert!(d.terms.is_empty());
        assert_eq!(
            d.invalid_terms,
            [InvalidTerms {
                line: 4,
                found: "a scalar"
            }]
        );
        let d = parse_document(
            &p,
            "---\nid: def-a\ntype: definition\ndefines:\n  - invoice\n  - [x]\n---\n",
            &schema(),
        );
        assert_eq!(d.terms.len(), 1);
        assert_eq!(
            d.invalid_terms,
            [InvalidTerms {
                line: 6,
                found: "a list"
            }]
        );
    }
}
