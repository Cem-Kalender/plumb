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
use self::markdown::parse_markdown_with;
use self::markers::MarkerKind;
use self::sections::{RejectedAnchor, Section, build_sections};
use crate::model::{Address, DocId, Location, RelPath};
use crate::schema::{DefiningForm, RefClass, Schema};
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
    /// 002 FR-038: the file starts a frontmatter block (parsable or not), so it declares a
    /// document.
    pub frontmatter_block: bool,
    /// 002 FR-038: lines of anchor and reference declarations the parser ignored, so they never
    /// reach the graph: misplaced and level-1 markers, markers malformed only in layout (several
    /// on a line, other content on the line, spread over lines), frontmatter `refs` entries of the wrong
    /// shape, and references inside a duplicate key that YAML parsing dropped. In line order.
    pub ignored_declarations: Vec<u32>,
    /// 004: how many of `ignored_declarations` declare a reference (a reference marker, or a
    /// frontmatter `refs` entry), the rest being anchor markers.
    pub ignored_references: usize,
    /// Syntax-level findings from parsing; semantic rules come from validation.
    pub findings: Vec<Finding>,
    /// False when part of the file could not be processed (malformed or unsupported frontmatter).
    pub complete: bool,
    /// data-model.md `Document.fingerprint` (FR-019, FR-020d; crate::canon).
    pub fingerprint: String,
    /// Source hash of the normalized content (FR-024; crate::canon::source_hash).
    pub src: String,
    /// 003 data-model.md `Document.text_blocks` (research R1), in source order, each with its
    /// owner (innermost section containing it, or the file).
    pub text_blocks: Vec<markdown::TextBlock>,
    /// 003 data-model.md `Document.mention_markers`: mention markers of marker blocks, in
    /// source order (inline ones are stored with their text block).
    pub mention_markers: Vec<markdown::MentionMarker>,
    /// 006 data-model.md `Document.code_spans` (research R4), in source order.
    pub code_spans: Vec<markdown::CodeSpan>,
    /// 006 data-model.md `Document.link_dests` (research R4), in source order.
    pub link_dests: Vec<markdown::LinkDest>,
    /// 006 data-model.md `Document.managed`: the byte range of plumb's well-formed managed
    /// block (research R1), excluded from everything plumb reads (FR-002).
    pub managed: Option<std::ops::Range<usize>>,
    /// 006 US6 (FR-050, FR-051): the entries of this register (table-row and list-item
    /// definitions of numberings with `entries = true`), sorted by key, then source offset.
    pub entries: Vec<Entry>,
    /// 006 US6: indices into `entries` sorted by source offset (for [`Document::entry_at`]).
    pub entry_order: Vec<usize>,
    /// 012 data-model.md `HeadingTitle` (research R3): every top-level heading of level 2–6,
    /// anchored or not, in source order.
    pub headings: Vec<HeadingTitle>,
    /// 012 FR-043: every plumb marker as parsing reads it, as (line, the comment as written),
    /// sorted by line (`ParsedMarkdown::plumb_markers`).
    pub plumb_markers: Vec<(u32, String)>,
}

/// 012 data-model.md `HeadingTitle`: one top-level heading of level 2–6 (anchored or not).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingTitle {
    /// 2–6.
    pub level: u8,
    /// The heading's line.
    pub line: u32,
    /// Source offset of the heading (`markdown::Heading.start`).
    pub start: usize,
    /// The rendered heading text (as `Section.heading_text`).
    pub text: String,
}

/// 006 US6 data-model.md "Entries": one table-row, list-item or (007) emphasis-line definition
/// of a numbering with `entries = true`. Its address is `<doc-id>@<key>` ([`Address::entry`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub numbering: String,
    /// The key as written (byte-exact, contracts/syntax.md).
    pub key: String,
    /// The entry's text and fingerprint range: the row's source line, or the list item from its
    /// marker to the next sibling item or the list's end (contracts/syntax.md); 007 FR-012: for
    /// an emphasis-line entry, its paragraph to the next heading, the next counting definition
    /// of any numbering of the document, or the document end.
    pub range: std::ops::Range<usize>,
    /// Line of the key.
    pub line: u32,
    /// Source byte offset of the key.
    pub at: usize,
    /// Index into `text_blocks` of the defining row or item.
    pub block: usize,
    /// The innermost section containing the entry (`sections` index), `None` for the file.
    pub owner: Option<usize>,
    /// Canonical fingerprint of the entry's range (FR-051, 001's canonicalization).
    pub fingerprint: String,
}

impl Document {
    pub fn file_address(&self) -> Option<Address> {
        self.id.as_ref().map(Address::file)
    }

    /// 006 US6: the address of entry `e` of this document (`None` without a valid ID).
    pub fn entry_address(&self, e: &Entry) -> Option<Address> {
        self.id.as_ref().map(|id| Address::entry(id, &e.key))
    }

    /// 006 US6: the address that contains entry `e`: its owner section, or the file.
    pub fn entry_owner(&self, e: &Entry) -> Option<Address> {
        let id = self.id.as_ref()?;
        Some(match e.owner {
            Some(i) => Address::section(id, &self.sections[i].anchor),
            None => Address::file(id),
        })
    }

    /// 006 US6: the entry whose row or list item contains source offset `at` (entries never
    /// overlap, except one block defining keys of two numberings: the first of those).
    pub fn entry_at(&self, at: usize) -> Option<&Entry> {
        let n = self
            .entry_order
            .partition_point(|&i| self.entries[i].range.start <= at);
        let start = self.entries[*self.entry_order.get(n.checked_sub(1)?)?]
            .range
            .start;
        self.entry_order[..n]
            .iter()
            .rev()
            .map(|&i| &self.entries[i])
            .take_while(|e| e.range.start == start)
            .filter(|e| e.range.contains(&at))
            .last()
    }

    /// The addresses that contain `addr` (an address of this document): for a section, its
    /// enclosing sections (in anchor order) and the file; for an entry (006 US6), its owner
    /// section, that section's enclosing sections and the file; nothing for the file.
    pub fn containers(&self, addr: &Address) -> Vec<Address> {
        let Some(id) = self.id.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let anchor = match (addr.anchor(), addr.entry_key()) {
            (Some(a), _) => Some(a.to_string()),
            (None, Some(k)) => match self.entry(k) {
                Some(Entry { owner: Some(i), .. }) => {
                    let a = self.sections[*i].anchor.as_str().to_string();
                    out.push(Address::section(id, &self.sections[*i].anchor));
                    Some(a)
                }
                _ => None,
            },
            (None, None) => return out,
        };
        if let Some(a) = anchor {
            for up in self.ancestors.get(&a).into_iter().flatten() {
                out.extend(Address::parse(&format!("{id}#{up}")));
            }
        }
        out.push(Address::file(id));
        out
    }

    /// 006 US6: the entry with key `key`, if exactly one is defined (a binary search: entries
    /// are sorted by key).
    pub fn entry(&self, key: &str) -> Option<&Entry> {
        let i = self.entries.partition_point(|e| e.key.as_str() < key);
        let first = self.entries.get(i).filter(|e| e.key == key)?;
        (self.entries.get(i + 1).is_none_or(|e| e.key != key)).then_some(first)
    }

    /// All references: frontmatter first, then section and entry markers in document order.
    pub fn references(&self) -> impl Iterator<Item = &Reference> {
        self.file_refs.iter().chain(self.section_refs.iter())
    }
}

/// 007 research R5: the misplaced-marker fix in a register of an entries numbering with
/// `emphasis-line` (an emphasis-line entry holds a marker anywhere inline in its text).
const EMPHASIS_MISPLACED_FIX: &str = "move the marker into the row, list item or emphasized-line entry it belongs to (inline, within the entry's text), or directly under the heading of its section";

/// Parse one file. `content` must already be normalized (see [`crate::normalize`]).
pub fn parse_document(path: &RelPath, content: &str, schema: &Schema) -> Document {
    let (entries, others) = entry_numberings(schema);
    parse_document_with(path, content, schema, &entries, &others)
}

/// 006 US6: the numberings with `entries = true`, compiled once for a parse of many files, and
/// (007 research R4) the other numberings.
pub fn entry_numberings(
    schema: &Schema,
) -> (
    Vec<crate::numbering::CompiledNumbering<'_>>,
    Vec<crate::numbering::CompiledNumbering<'_>>,
) {
    crate::numbering::compile(schema)
        .into_iter()
        .partition(|n| n.numbering.entries)
}

/// [`parse_document`] with the numberings compiled by the caller ([`entry_numberings`]): those
/// with entries, and the others (007 research R4: their definitions end emphasis-line entries,
/// so they are read only in a register of an entries numbering with `emphasis-line`).
pub fn parse_document_with(
    path: &RelPath,
    content: &str,
    schema: &Schema,
    entry_numberings: &[crate::numbering::CompiledNumbering<'_>],
    other_numberings: &[crate::numbering::CompiledNumbering<'_>],
) -> Document {
    let lines = LineIndex::new(content);
    // 012 US5 review nit 6: markers are collected only for `generated.marker`.
    let md = parse_markdown_with(content, &lines, !schema.corpus.generated.is_empty());
    let mut issues = md.issues;
    let mut rejected_anchors = Vec::new();
    let sections = build_sections(&md.headings, md.len, &mut issues, &mut rejected_anchors);
    let md_headings = md.headings;
    let text_blocks = assign_owners(md.text_blocks, &sections);
    let mention_markers = block_mention_markers(&md_headings, md.len, &sections);
    let mut plumb_markers = md.plumb_markers;
    plumb_markers.sort();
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
        frontmatter_block: false,
        // Mention markers are not declarations of the graph (003): a misplaced one is only its
        // finding.
        ignored_declarations: md
            .ignored_markers
            .iter()
            .filter(|(kind, _)| !matches!(kind, MarkerKind::Mention(_)))
            .map(|(_, line)| *line)
            .collect(),
        ignored_references: md
            .ignored_markers
            .iter()
            .filter(|(kind, _)| matches!(kind, MarkerKind::Ref { .. }))
            .count(),
        findings: Vec::new(),
        complete: true,
        fingerprint: String::new(),
        src: crate::canon::source_hash(&without(content, md.managed.as_ref())),
        text_blocks,
        mention_markers,
        code_spans: md.code_spans,
        link_dests: md.link_dests,
        managed: md.managed.clone(),
        entries: Vec::new(),
        entry_order: Vec::new(),
        headings: md_headings
            .iter()
            .filter(|h| (2..=6).contains(&h.level))
            .map(|h| HeadingTitle {
                level: h.level,
                line: h.line,
                start: h.start,
                text: h.text.clone(),
            })
            .collect(),
        plumb_markers,
    };
    // 006 research R4: the mentioning item of a path mention source is the innermost section
    // containing it, by source offset (as for text blocks).
    for s in &mut doc.code_spans {
        s.owner = innermost(&doc.sections, s.at);
    }
    for d in &mut doc.link_dests {
        d.owner = innermost(&doc.sections, d.at);
    }

    match &md.frontmatter {
        None => match unrecognized_frontmatter(content) {
            Some(issue) => {
                doc.complete = false;
                doc.frontmatter_block = true;
                issues.push(issue);
            }
            None => issues.push(Issue::new(
                RuleCode::FrontmatterMissing,
                1,
                "",
                "file has no frontmatter block",
                match &md.managed {
                    // FR-007a: plumb's block written before the frontmatter.
                    Some(m)
                        if content[..m.start].trim().is_empty()
                            && content[m.end..].trim_start().starts_with("---\n") =>
                    {
                        "move plumb's block below the frontmatter".to_string()
                    }
                    // FR-001a, US1 scenario 9: the frontmatter to add and the schema's types; no
                    // guess from the file name (Principle II).
                    _ => format!(
                        "start the file with a `---` block containing at least `id` and `type` (`---`, `id: <prefix>-<slug>`, `type: <document type>`, `---`; document types in plumb.toml: {}), or exclude it from the corpus in plumb.toml",
                        doc_type_list(schema)
                    ),
                },
            )),
        },
        Some(block) => {
            doc.frontmatter_block = true;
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

    let mut ignored = Vec::new();
    let fm_refs = match doc.frontmatter.as_ref().and_then(|r| r.get("refs")) {
        Some(entry) => frontmatter_refs(&entry.value, &mut issues, &mut ignored),
        None => Vec::new(),
    };
    // A duplicate `refs` key was dropped by YAML parsing (`frontmatter.duplicate-key`): every
    // reference it declared is ignored (002 FR-038). Its shape problems are not reported again.
    if let Some(YamlNode::Map { dropped, .. }) = &doc.frontmatter {
        for entry in dropped.iter().filter(|e| e.key == "refs") {
            let mut scratch = Vec::new();
            let refs = frontmatter_refs(&entry.value, &mut scratch, &mut ignored);
            ignored.extend(refs.into_iter().map(|(_, _, line)| line));
        }
    }
    doc.ignored_references += ignored.len();
    doc.ignored_declarations.extend(ignored);
    doc.ignored_declarations.sort_unstable();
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
    // 006 US6 (FR-050, FR-053): entries, and the inline reference markers inside them.
    // 007 FR-012 (research R4): in a register of an entries numbering with `emphasis-line`, an
    // emphasis-line entry runs to the next heading, the next counting definition of any
    // numbering of the document, or the document end.
    let emphasis_lines = entry_numberings
        .iter()
        .any(|n| n.has_form(DefiningForm::EmphasisLine) && n.is_register(&doc));
    let mut defs = Vec::new();
    for n in entry_numberings {
        defs.extend(crate::numbering::definitions_in(n, 0, &doc, content));
    }
    let mut ends: Vec<usize> = Vec::new();
    if emphasis_lines {
        // 007 contracts/cli.md "Fix texts": a reference marker on a line of its own (an HTML
        // block outside a heading's marker block) gets the emphasized-line fix too.
        for i in issues.iter_mut() {
            if i.rule == RuleCode::MarkerMisplaced && i.fix == markdown::REF_MISPLACED_FIX {
                i.fix = EMPHASIS_MISPLACED_FIX.to_string();
            }
        }
        ends.extend(defs.iter().map(|d| d.range.start));
        for n in other_numberings {
            ends.extend(
                crate::numbering::definitions_in(n, 0, &doc, content)
                    .iter()
                    .map(|d| d.range.start),
            );
        }
        ends.extend(md_headings.iter().map(|h| h.start));
        ends.sort_unstable();
    }
    for d in defs {
        if matches!(d.form, markdown::BlockForm::Heading { .. }) {
            continue;
        }
        let mut range = d.range;
        if d.defining_form == DefiningForm::EmphasisLine {
            let next = ends.partition_point(|&e| e <= range.start);
            range.end = ends.get(next).copied().unwrap_or(content.len());
        }
        doc.entries.push(Entry {
            numbering: d.numbering,
            key: d.key,
            range,
            line: d.line,
            at: d.at,
            block: d.block,
            owner: d.owner,
            fingerprint: String::new(),
        });
    }
    doc.entries
        .sort_by(|a, b| (&a.key, a.range.start).cmp(&(&b.key, b.range.start)));
    doc.entry_order = (0..doc.entries.len()).collect();
    doc.entry_order
        .sort_by_key(|&i| (doc.entries[i].range.start, i));
    let mut entry_refs = false;
    for r in md.inline_refs {
        match (doc.entry_at(r.at), &doc.id) {
            (Some(e), Some(id)) => {
                entry_refs = true;
                doc.section_refs.push(Reference {
                    source: Address::entry(id, &e.key),
                    target: r.target,
                    ref_type: r.ref_type,
                    origin: Origin::Marker,
                    loc: loc(r.line),
                });
            }
            (Some(_), None) => doc.unsourced_refs.push(UnsourcedRef {
                target: r.target,
                ref_type: r.ref_type,
                origin: Origin::Marker,
                loc: loc(r.line),
            }),
            (None, _) => {
                let mut issue = markdown::misplaced(r.line, &r.raw);
                if emphasis_lines {
                    issue.fix = EMPHASIS_MISPLACED_FIX.to_string();
                } else if entry_numberings.iter().any(|n| n.is_register(&doc)) {
                    // 006 US6: in a register with entries, an entry's row or item holds one.
                    issue.fix = "move the marker into the row or list item of the entry it belongs to (a row or item whose text starts with a key), or directly under the heading of its section".to_string();
                }
                issues.push(issue);
                doc.ignored_declarations.push(r.line);
                doc.ignored_references += 1;
            }
        }
    }
    if entry_refs {
        doc.section_refs.sort_by_key(|r| r.loc.line);
    }
    doc.ignored_declarations.sort_unstable();
    doc.unsourced_refs.sort_by_key(|r| r.loc.line);

    let fm = match (&doc.frontmatter, &md.frontmatter) {
        (Some(root), _) => crate::canon::FrontmatterInput::Parsed(root),
        (None, Some(block)) => crate::canon::FrontmatterInput::Raw(&block.text),
        (None, None) => crate::canon::FrontmatterInput::None,
    };
    let ranges: Vec<std::ops::Range<usize>> = doc
        .sections
        .iter()
        .map(|s| s.range.clone())
        .chain(doc.entries.iter().map(|e| e.range.clone()))
        .collect();
    let (file_fp, fps) = crate::canon::fingerprints(content, fm, &ranges, doc.managed.as_ref());
    doc.fingerprint = file_fp;
    let mut fps = fps.into_iter();
    for s in doc.sections.iter_mut() {
        s.fingerprint = fps.next().unwrap_or_default();
    }
    for e in doc.entries.iter_mut() {
        e.fingerprint = fps.next().unwrap_or_default();
    }
    doc.findings = issues.into_iter().map(|i| i.at(path)).collect();
    doc
}

/// The innermost section containing source offset `at` (sections in source order, nested
/// ranges), `None` for the file.
fn innermost(sections: &[Section], at: usize) -> Option<usize> {
    let before = sections.partition_point(|s| s.range.start <= at);
    (0..before).rev().find(|&i| sections[i].range.contains(&at))
}

/// 003: the mention lines of every heading's marker block as [`markdown::MentionMarker`]s with
/// section scope: the heading's own extent (to the next heading of the same or a higher level),
/// also for a heading without an anchor.
fn block_mention_markers(
    headings: &[markdown::Heading],
    len: usize,
    sections: &[Section],
) -> Vec<markdown::MentionMarker> {
    let mut out = Vec::new();
    for (i, h) in headings.iter().enumerate() {
        if h.mentions.is_empty() {
            continue;
        }
        let end = headings[i + 1..]
            .iter()
            .find(|n| n.level <= h.level)
            .map_or(len, |n| n.start);
        for (target, line, range) in &h.mentions {
            out.push(markdown::MentionMarker {
                target: target.clone(),
                scope: markdown::MentionScope::Section {
                    owner: innermost(sections, h.start),
                    range: h.start..end,
                },
                line: *line,
                range: range.clone(),
            });
        }
    }
    out
}

/// Set each block's owner: the innermost section whose range contains the block's start
/// (data-model.md `TextBlock.owner`). Blocks and sections are both in source order; sections
/// that start before the block are tried from the nearest one back, and the first that still
/// contains it is the innermost (nested ranges).
fn assign_owners(
    mut blocks: Vec<markdown::TextBlock>,
    sections: &[Section],
) -> Vec<markdown::TextBlock> {
    for b in &mut blocks {
        let at = b.start();
        let before = sections.partition_point(|s| s.range.start <= at);
        b.owner = (0..before).rev().find(|&i| sections[i].range.contains(&at));
    }
    blocks
}

/// `refs`: a map from reference type to a list of targets (contracts/markers.md, research R5).
/// A file whose first line is `---` attempted frontmatter even if pulldown-cmark did not
/// recognize a metadata block. Explain why it failed instead of reporting it as missing.
pub(crate) fn unrecognized_frontmatter(content: &str) -> Option<Issue> {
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
/// `ignored` receives the lines of declared references that are not returned (002 FR-038): a
/// `refs` value or a reference-type value of the wrong shape, an item that is not a target, and
/// the items of a duplicate reference-type key dropped by YAML parsing.
fn frontmatter_refs(
    node: &YamlNode,
    issues: &mut Vec<Issue>,
    ignored: &mut Vec<u32>,
) -> Vec<(String, String, u32)> {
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
    let YamlNode::Map {
        entries, dropped, ..
    } = node
    else {
        if !matches!(node, YamlNode::Null { .. }) {
            ignored.push(node.line());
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
                ignored.push(*line);
                issues.push(shape(
                    *line,
                    value,
                    &format!("`{}` is a single value, not a list", entry.key),
                ));
                continue;
            }
            other => {
                ignored.push(other.line());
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
                other => {
                    ignored.push(other.line());
                    issues.push(shape(
                        other.line(),
                        &entry.key,
                        &format!("an item of `{}` is {}", entry.key, other.kind_name()),
                    ))
                }
            }
        }
    }
    // A duplicate reference-type key inside `refs`: its items never became references.
    for entry in dropped {
        match &entry.value {
            YamlNode::Seq { items, .. } => ignored.extend(items.iter().map(YamlNode::line)),
            YamlNode::Null { .. } => {}
            other => ignored.push(other.line()),
        }
    }
    out
}

/// Parse every file of the corpus in parallel; the result is in `RelPath` order (rayon's
/// indexed collect preserves order), independent of thread scheduling.
/// Parse every file. 006 FR-006: plumb-owned files (only a managed block and whitespace) are
/// not documents; they are counted (second value).
pub fn parse_all(files: &[(&RelPath, &str)], schema: &Schema) -> (Vec<Document>, usize) {
    let (entries, others) = entry_numberings(schema);
    let parsed: Vec<Option<Document>> = files
        .par_iter()
        .map(|(path, content)| {
            (!markdown::plumb_owned(content))
                .then(|| parse_document_with(path, content, schema, &entries, &others))
        })
        .collect();
    let owned = parsed.iter().filter(|d| d.is_none()).count();
    (parsed.into_iter().flatten().collect(), owned)
}

/// The schema's document types, sorted, for fix hints.
fn doc_type_list(schema: &Schema) -> String {
    if schema.doc_types.is_empty() {
        return "none declared".into();
    }
    schema
        .doc_types
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// 006 FR-002: `content[range]` with plumb's managed block (as the corpus reads it) cut out:
/// the text plumb shows of a file or section (requirements, view, snapshot) never holds it.
pub fn text_outside_block(content: &str, range: std::ops::Range<usize>) -> String {
    text_outside(
        content,
        range,
        markdown::managed_block(content).ok().flatten().as_ref(),
    )
}

/// [`text_outside_block`] with the block already known (`Document.managed` of `content`).
pub fn text_outside(
    content: &str,
    range: std::ops::Range<usize>,
    managed: Option<&std::ops::Range<usize>>,
) -> String {
    match managed {
        Some(m) if m.start >= range.start && m.end <= range.end => {
            format!(
                "{}{}",
                &content[range.start..m.start],
                &content[m.end..range.end]
            )
        }
        _ => content[range].to_string(),
    }
}

/// 006 FR-002: the source hash of a file's normalized content with plumb's managed block left
/// out, exactly as [`Document::src`] is computed; every comparison with a lock `src` uses it.
pub fn file_src(content: &str) -> String {
    let managed = markdown::managed_block(content).ok().flatten();
    crate::canon::source_hash(&without(content, managed.as_ref()))
}

/// `content` with the byte range `managed` (plumb's block) left out.
pub(crate) fn without<'a>(
    content: &'a str,
    managed: Option<&std::ops::Range<usize>>,
) -> std::borrow::Cow<'a, str> {
    match managed {
        Some(m) => format!("{}{}", &content[..m.start], &content[m.end..]).into(),
        None => content.into(),
    }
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

    /// 012 T005 (research R3): `Document.headings` holds every top-level heading of level 2–6,
    /// anchored or not, in source order, nested and level-1 headings left out; a heading's
    /// `start` is the `range.start` of the `heading`-form definition block of the same heading.
    #[test]
    fn headings_are_top_level_titles_with_definition_offsets() {
        let mut toml = include_str!("../../../../examples/schema/plumb.toml").to_string();
        toml.push_str(
            "\n[numberings.dec]\ndescription = \"D.\"\npattern = \"B[1-9][0-9]*\"\nregisters = [\"rule-reg\"]\nforms = [\"heading\"]\n",
        );
        let schema = parse_schema(&toml).unwrap();
        let src = "---\nid: rule-reg\ntype: rule\ntitle: R\n---\n# R\n\n## B1 Crossing\n<!-- plumb:anchor crossing -->\n\nText.\n\n### Night *fares*\n\n> ## Quoted\n\n- item\n\n  ## Nested\n\n###### B2\n";
        let p = RelPath::new("r.md").unwrap();
        let d = parse_document(&p, src, &schema);
        let titles: Vec<(u8, u32, &str)> = d
            .headings
            .iter()
            .map(|h| (h.level, h.line, h.text.as_str()))
            .collect();
        assert_eq!(
            titles,
            [(2, 8, "B1 Crossing"), (3, 13, "Night fares"), (6, 21, "B2")]
        );
        let n = crate::numbering::compile(&schema)
            .into_iter()
            .find(|n| n.numbering.name == "dec")
            .unwrap();
        let defs = crate::numbering::definitions_in(&n, 0, &d, src);
        assert_eq!(defs.len(), 2);
        for (def, h) in defs.iter().zip([&d.headings[0], &d.headings[2]]) {
            assert_eq!(def.range.start, h.start, "{}", def.key);
            assert_eq!(def.line, h.line);
        }
    }

    /// 006 US6: table-row and list-item definitions of a numbering with `entries = true` are
    /// entries with their own ranges and fingerprints; a heading definition is none; a
    /// reference marker inside an entry is a reference of the entry, elsewhere misplaced.
    #[test]
    fn entries_and_inline_reference_markers() {
        let mut toml = include_str!("../../../../examples/schema/plumb.toml").to_string();
        toml.push_str(
            "\n[numberings.adr]\ndescription = \"D.\"\npattern = \"ADR-[0-9]+\"\nregisters = [\"rule-reg\"]\nentries = true\n",
        );
        let schema = parse_schema(&toml).unwrap();
        let src = "---\nid: rule-reg\ntype: rule\ntitle: R\n---\n# R\n\n## ADR-9 Old\n<!-- plumb:anchor old -->\n\n| Key | Text |\n|-----|------|\n| ADR-1 <!-- plumb:requires rule-x --> | One |\n| ADR-2 | Two |\n| note <!-- plumb:requires rule-y --> | Free |\n\n- ADR-3 Three\n  - nested\n- ADR-4 Four\n";
        let p = RelPath::new("r.md").unwrap();
        let d = parse_document(&p, src, &schema);
        let keys: Vec<(&str, u32, Option<usize>)> = d
            .entries
            .iter()
            .map(|e| (e.key.as_str(), e.line, e.owner))
            .collect();
        assert_eq!(
            keys,
            [
                ("ADR-1", 13, Some(0)),
                ("ADR-2", 14, Some(0)),
                ("ADR-3", 17, Some(0)),
                ("ADR-4", 19, Some(0)),
            ]
        );
        let e3 = d.entry("ADR-3").unwrap();
        assert_eq!(&src[e3.range.clone()], "- ADR-3 Three\n  - nested\n");
        assert_eq!(
            &src[d.entry("ADR-2").unwrap().range.clone()],
            "| ADR-2 | Two |\n"
        );
        assert!(d.entry("ADR-9").is_none(), "a heading defines no entry");
        assert_eq!(
            d.entry_at(e3.range.start + 3).map(|e| e.key.as_str()),
            Some("ADR-3")
        );
        let refs: Vec<(String, &str)> = d
            .references()
            .map(|r| (r.source.to_string(), r.target.as_str()))
            .collect();
        assert_eq!(refs, [("rule-reg@ADR-1".to_string(), "rule-x")]);
        let misplaced: Vec<u32> = d
            .findings
            .iter()
            .filter(|f| f.rule == RuleCode::MarkerMisplaced)
            .map(|f| f.line)
            .collect();
        assert_eq!(misplaced, [15]);
        assert_eq!(d.ignored_declarations, [15]);
        // Each entry has its own fingerprint; the marker does not change it.
        let plain = src.replace(" <!-- plumb:requires rule-x -->", "");
        let d2 = parse_document(&p, &plain, &schema);
        assert_eq!(
            d.entry("ADR-1").unwrap().fingerprint,
            d2.entry("ADR-1").unwrap().fingerprint
        );
        assert_ne!(
            d.entry("ADR-1").unwrap().fingerprint,
            d.entry("ADR-2").unwrap().fingerprint
        );
    }
}
