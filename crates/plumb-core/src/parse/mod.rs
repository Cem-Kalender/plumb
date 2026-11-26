//! Parsing: per-file markdown + frontmatter → [`Document`], in parallel, sorted afterwards
//! (research R8).

pub mod frontmatter;
pub mod lines;
pub mod markdown;
pub mod markers;
pub mod sections;

use rayon::prelude::*;

use self::frontmatter::{YamlNode, parse_frontmatter};
use self::lines::LineIndex;
use self::markdown::parse_markdown;
use self::sections::{Section, build_sections};
use crate::model::{Address, Location, RelPath};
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

/// A term declared by a document (FR-036).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TermDecl {
    pub term: String,
    pub line: u32,
}

/// data-model.md `Document`. `id` and `doc_type` are `None` when missing or not a scalar.
/// References exist only when the document has an ID (they need a source address).
#[derive(Clone, Debug)]
pub struct Document {
    pub path: RelPath,
    pub id: Option<String>,
    pub id_line: u32,
    pub doc_type: Option<String>,
    pub type_line: u32,
    /// The parsed frontmatter mapping; `None` when missing or not parsable into the subset.
    pub frontmatter: Option<YamlNode>,
    /// data-model.md `Document.file_refs`: from frontmatter `refs` (FR-007a).
    pub file_refs: Vec<Reference>,
    /// References from section markers (FR-007b), in document order.
    pub section_refs: Vec<Reference>,
    pub terms: Vec<TermDecl>,
    pub sections: Vec<Section>,
    /// Syntax-level findings from parsing; semantic rules come from validation.
    pub findings: Vec<Finding>,
    /// False when part of the file could not be processed (malformed or unsupported frontmatter).
    pub complete: bool,
}

impl Document {
    pub fn file_address(&self) -> Option<Address> {
        self.id.as_deref().map(Address::file)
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
    let sections = build_sections(&md.headings, md.len, &mut issues);
    let mut doc = Document {
        path: path.clone(),
        id: None,
        id_line: 1,
        doc_type: None,
        type_line: 1,
        frontmatter: None,
        file_refs: Vec::new(),
        section_refs: Vec::new(),
        terms: Vec::new(),
        sections,
        findings: Vec::new(),
        complete: true,
    };

    match &md.frontmatter {
        None => issues.push(Issue::new(
            RuleCode::FrontmatterMissing,
            1,
            "",
            "file has no frontmatter block",
            "start the file with a `---` block containing at least `id` and `type`, or exclude it from the corpus in plumb.toml",
        )),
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
            doc.id = entry.value.as_str().map(str::to_string);
        }
        if let Some(entry) = root.get("type") {
            doc.type_line = entry.key_line;
            doc.doc_type = entry.value.as_str().map(str::to_string);
        }
        if let Some(terms) = &schema.terms
            && let Some(entry) = root.get(&terms.field)
            && let YamlNode::Seq { items, .. } = &entry.value
        {
            doc.terms = items
                .iter()
                .filter_map(|n| {
                    n.as_str().map(|t| TermDecl {
                        term: t.to_string(),
                        line: n.line(),
                    })
                })
                .collect();
        }
    }

    if let Some(id) = doc.id.clone() {
        if let Some(entry) = doc.frontmatter.as_ref().and_then(|r| r.get("refs")) {
            doc.file_refs = frontmatter_refs(path, &id, &entry.value, &mut issues);
        }
        for section in &doc.sections {
            let source = Address::section(&id, &section.anchor);
            for r in &section.refs {
                doc.section_refs.push(Reference {
                    source: source.clone(),
                    target: r.target.clone(),
                    ref_type: r.ref_type.clone(),
                    origin: Origin::Marker,
                    loc: Location {
                        path: path.clone(),
                        line: r.line,
                    },
                });
            }
        }
    }

    doc.findings = issues.into_iter().map(|i| i.at(path)).collect();
    doc
}

/// `refs`: a map from reference type to a list of targets (contracts/markers.md, research R5).
fn frontmatter_refs(
    path: &RelPath,
    id: &str,
    node: &YamlNode,
    issues: &mut Vec<Issue>,
) -> Vec<Reference> {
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
                YamlNode::Scalar { value, line, .. } => out.push(Reference {
                    source: Address::file(id),
                    target: value.clone(),
                    ref_type: entry.key.clone(),
                    origin: Origin::Frontmatter,
                    loc: Location {
                        path: path.clone(),
                        line: *line,
                    },
                }),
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
        assert_eq!(d.id.as_deref(), Some("proc-a"));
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
}
