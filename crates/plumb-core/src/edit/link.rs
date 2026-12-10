//! `plumb link <source> <ref-type> <target>` (FR-035): a frontmatter `refs` entry for a file
//! source, a marker line at the end of the heading's marker block for a section source, and
//! (006 US6) an inline reference marker in the row or list item of an entry source.
//! Idempotent: an identical reference already there changes nothing.
//!
//! Refusals are the findings validation would give: the source must be an existing,
//! unambiguous address (refused like an unknown target otherwise); a target that cannot be
//! written as a reference and a reference type that is not a name are refused directly; for
//! everything else the edit is applied in memory and validated, and any finding the new
//! reference introduces (unknown type, target or anchor, self reference, ambiguity, a `forbid`
//! constraint, a disallowed cycle, …) is the refusal, with validation's suggestion.

use std::collections::BTreeMap;

use super::{
    Edit, EditPlan, FileEdit, LineEdits, Refusal, refs_items, unknown_address, write_refs_list,
};
use crate::hints::closest;
use crate::model::{Address, DocId, is_slug};
use crate::parse::Document;
use crate::parse::markdown::BlockForm;
use crate::validate::finding::{Finding, RuleCode};
use crate::validate::validate_parsed;
use crate::{Corpus, Parsed};

/// Findings of `after` that `before` does not have, compared as multisets by (rule, path,
/// value) so that lines shifted by the insertion do not count.
pub(crate) fn introduced(before: &[Finding], after: &[Finding]) -> Vec<Finding> {
    let mut count: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
    for f in before {
        *count
            .entry((f.rule.as_str(), f.path.as_str(), f.value.as_str()))
            .or_default() += 1;
    }
    after
        .iter()
        .filter(
            |f| match count.get_mut(&(f.rule.as_str(), f.path.as_str(), f.value.as_str())) {
                Some(n) if *n > 0 => {
                    *n -= 1;
                    false
                }
                _ => true,
            },
        )
        .cloned()
        .collect()
}

/// research R11 (a), before parsing: the reference type is a name, the target and the source
/// are addresses. Returns the parsed source.
pub(crate) fn syntax_checks(
    corpus: &Corpus,
    source: &str,
    ref_type: &str,
    target: &str,
) -> Result<Address, Box<Refusal>> {
    if !is_slug(ref_type) {
        return Err(Box::new(
            Refusal::arg(
                RuleCode::RefUnknownType,
                ref_type,
                format!("unknown reference type `{ref_type}`"),
                "use a reference type declared in plumb.toml",
            )
            .suggest(closest(
                ref_type,
                corpus.schema.ref_types.keys().map(String::as_str),
            )),
        ));
    }
    if Address::parse(target).is_none() {
        return Err(Box::new(Refusal::arg(
            RuleCode::RefMalformed,
            target,
            format!("`{target}` is not a valid target `<id>[#<anchor>]`"),
            "write the target as an ID, optionally followed by `#<anchor>`, in lowercase letters, digits and hyphens",
        )));
    }
    Address::parse(source).ok_or_else(|| {
        Box::new(Refusal::arg(
            RuleCode::RefMalformed,
            source,
            format!("`{source}` is not an address `<id>[#<anchor>]`"),
            "pass the source as an ID, optionally followed by `#<anchor>`",
        ))
    })
}

/// research R11 (a), on the parsed corpus: the source exists and is unambiguous. Returns the
/// source's document.
pub(crate) fn source_document<'p>(
    parsed: &'p Parsed,
    schema: &crate::schema::Schema,
    src: &Address,
    source: &str,
) -> Result<&'p Document, Box<Refusal>> {
    let g = &parsed.graph;
    if g.is_ambiguous(src) {
        return Err(Box::new(Refusal::arg(
            RuleCode::RefAmbiguousTarget,
            source,
            format!("`{source}` is declared more than once, so a reference cannot be added to it"),
            "make it unique first (see `plumb validate`)",
        )));
    }
    if g.node(src).is_none() {
        return Err(Box::new(unknown_address(parsed, schema, src, source)));
    }
    Ok(parsed
        .documents
        .iter()
        .find(|d| d.id.as_ref().map(DocId::as_str) == Some(src.doc_id()))
        .expect("a node has a document"))
}

/// research R11 (b): the pure text edit of `link` on the source's file `text` (parsed as `d`):
/// a frontmatter `refs` entry for a file source, a marker line at the end of the heading's
/// marker block for a section source. `None` when an identical reference is already there.
pub(crate) fn text_edit(
    d: &Document,
    text: &str,
    src: &Address,
    ref_type: &str,
    target: &str,
) -> Result<Option<FileEdit>, Box<Refusal>> {
    let mut le = LineEdits::default();
    if let Some(key) = src.entry_key() {
        return Ok(entry_edit(d, text, src, key, ref_type, target));
    }
    match src.anchor() {
        None => {
            let mut items = refs_items(d, ref_type).unwrap_or_default();
            if items.iter().any(|i| i == target) {
                return Ok(None);
            }
            items.push(target.to_string());
            write_refs_list(d, text, ref_type, items, &mut le)?;
        }
        Some(a) => {
            let s = d
                .sections
                .iter()
                .find(|s| s.anchor.as_str() == a)
                .expect("a section node has a section");
            if s.refs
                .iter()
                .any(|r| r.ref_type == ref_type && r.target == target)
            {
                return Ok(None);
            }
            let last = s.refs.iter().map(|r| r.line).fold(s.anchor_line, u32::max);
            le.insert(last + 1, format!("<!-- plumb:{ref_type} {target} -->\n"));
        }
    }
    Ok(le.into_file_edit(&d.path, text))
}

/// 006 US6 (FR-053, contracts/syntax.md): an inline reference marker at the end of an entry's
/// first table cell, or at the end of its list item's first line. `None` when an identical
/// reference is already declared by the entry.
fn entry_edit(
    d: &Document,
    text: &str,
    src: &Address,
    key: &str,
    ref_type: &str,
    target: &str,
) -> Option<FileEdit> {
    if d.section_refs
        .iter()
        .any(|r| r.source == *src && r.ref_type == ref_type && r.target == target)
    {
        return None;
    }
    let e = d.entry(key).expect("an entry node has an entry");
    let block = &d.text_blocks[e.block];
    let line_end = text[e.at..].find('\n').map_or(text.len(), |i| e.at + i);
    let at = match block.form {
        BlockForm::TableRow { .. } => first_cell_end(text, e.at, line_end),
        _ => line_end,
    };
    // Before the whitespace that ends the cell or line.
    let mut at = at - (text[..at].len() - text[..at].trim_end_matches([' ', '\t']).len());
    // 007 research R5: an emphasis-line entry (a paragraph) whose first line ends in a backslash
    // hard break keeps it: the marker goes before the `\` (an odd run of backslashes ends in
    // the hard break; an even run is escaped backslashes).
    if block.form == BlockForm::Paragraph
        && at == line_end
        && line_end < text.len()
        && (text[..at].len() - text[..at].trim_end_matches('\\').len()) % 2 == 1
    {
        at -= 1;
    }
    Some(FileEdit {
        path: d.path.clone(),
        kind: "modify",
        before: text.to_string(),
        edits: vec![super::ByteEdit {
            start: at,
            end: at,
            text: format!(" <!-- plumb:{ref_type} {target} -->"),
        }],
        raw: false,
    })
}

/// The offset of the `|` that ends the first cell of the table row whose source line holds
/// offset `at` (the line's end when none does). As in GFM tables, only an escaped pipe (`\|`)
/// stays inside a cell, also inside a code span, so the scan starts at the row's start, after
/// an optional leading pipe, and ignores backticks.
fn first_cell_end(text: &str, at: usize, line_end: usize) -> usize {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let bytes = text.as_bytes();
    let mut i = line_start;
    while i < line_end && matches!(bytes[i], b' ' | b'\t') {
        i += 1;
    }
    if i < line_end && bytes[i] == b'|' {
        i += 1;
    }
    while i < line_end {
        match bytes[i] {
            b'\\' => i += 1,
            b'|' => return i,
            _ => {}
        }
        i += 1;
    }
    line_end
}

pub fn link(corpus: &Corpus, source: &str, ref_type: &str, target: &str) -> Edit {
    if let Some(e) = Edit::input_errors(corpus) {
        return e;
    }
    let src = match syntax_checks(corpus, source, ref_type, target) {
        Ok(src) => src,
        Err(r) => return Edit::refused(*r),
    };
    let parsed = corpus.parse();
    let d = match source_document(&parsed, &corpus.schema, &src, source) {
        Ok(d) => d,
        Err(r) => return Edit::refused(*r),
    };
    let text = &corpus.files()[&d.path];
    let file = match text_edit(d, text, &src, ref_type, target) {
        Ok(Some(f)) => f,
        Ok(None) => return Edit::planned(EditPlan::default()),
        Err(r) => return Edit::refused(*r),
    };
    let plan = EditPlan {
        files: vec![file],
        ..EditPlan::default()
    };
    // 012 FR-042: never into a generated file.
    if let Some(r) = super::generated_refusal(corpus, &plan.files, super::GENERATED_LINK_FIX, false)
    {
        return Edit::refused(r);
    }
    let before = validate_parsed(corpus, &parsed).result.findings;
    let applied = plan.apply(corpus);
    let applied_parsed = applied.parse();
    let after = validate_parsed(&applied, &applied_parsed).result.findings;
    if let Some(f) = introduced(&before, &after).first() {
        return Edit::refused(Refusal::from(f));
    }
    // 006 US6: the written reference must be read back as one (never a silent success).
    let declared = applied_parsed
        .documents
        .iter()
        .filter(|x| x.path == d.path)
        .flat_map(|x| x.references())
        .any(|r| r.source == src && r.ref_type == ref_type && r.target == target);
    if !declared {
        return Edit::refused(Refusal::arg(
            RuleCode::MarkerMisplaced,
            source,
            format!(
                "plumb cannot write a reference marker into `{source}` that it would read back; nothing was changed"
            ),
            "add the reference by hand, then run plumb validate",
        ));
    }
    Edit::planned(plan)
}
