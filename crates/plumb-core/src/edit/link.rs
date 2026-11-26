//! `plumb link <source> <ref-type> <target>` (FR-035): a frontmatter `refs` entry for a file
//! source, a marker line at the end of the heading's marker block for a section source.
//! Idempotent: an identical reference already there changes nothing.
//!
//! Refusals are the findings validation would give: the source must be an existing,
//! unambiguous address (refused like an unknown target otherwise); a target that cannot be
//! written as a reference and a reference type that is not a name are refused directly; for
//! everything else the edit is applied in memory and validated, and any finding the new
//! reference introduces (unknown type, target or anchor, self reference, ambiguity, a `forbid`
//! constraint, a disallowed cycle, …) is the refusal, with validation's suggestion.

use std::collections::BTreeMap;

use super::{Edit, EditPlan, LineEdits, Refusal, refs_items, unknown_address, write_refs_list};
use crate::Corpus;
use crate::hints::closest;
use crate::model::{Address, DocId, is_slug};
use crate::validate::finding::{Finding, RuleCode};
use crate::validate::{validate, validate_parsed};

/// Findings of `after` that `before` does not have, compared as multisets by (rule, path,
/// value) so that lines shifted by the insertion do not count.
fn introduced(before: &[Finding], after: &[Finding]) -> Vec<Finding> {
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

pub fn link(corpus: &Corpus, source: &str, ref_type: &str, target: &str) -> Edit {
    if let Some(e) = Edit::input_errors(corpus) {
        return e;
    }
    if !is_slug(ref_type) {
        return Edit::refused(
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
        );
    }
    if Address::parse(target).is_none() {
        return Edit::refused(Refusal::arg(
            RuleCode::RefMalformed,
            target,
            format!("`{target}` is not a valid target `<id>[#<anchor>]`"),
            "write the target as an ID, optionally followed by `#<anchor>`, in lowercase letters, digits and hyphens",
        ));
    }
    let Some(src) = Address::parse(source) else {
        return Edit::refused(Refusal::arg(
            RuleCode::RefMalformed,
            source,
            format!("`{source}` is not an address `<id>[#<anchor>]`"),
            "pass the source as an ID, optionally followed by `#<anchor>`",
        ));
    };
    let parsed = corpus.parse();
    let g = &parsed.graph;
    if g.is_ambiguous(&src) {
        return Edit::refused(Refusal::arg(
            RuleCode::RefAmbiguousTarget,
            source,
            format!("`{source}` is declared more than once, so a reference cannot be added to it"),
            "make it unique first (see `plumb validate`)",
        ));
    }
    if g.node(&src).is_none() {
        return Edit::refused(unknown_address(g, &src, source));
    }
    let d = parsed
        .documents
        .iter()
        .find(|d| d.id.as_ref().map(DocId::as_str) == Some(src.doc_id()))
        .expect("a node has a document");
    let text = &corpus.files()[&d.path];
    let mut le = LineEdits::default();
    match src.anchor() {
        None => {
            let mut items = refs_items(d, ref_type).unwrap_or_default();
            if items.iter().any(|i| i == target) {
                return Edit::planned(EditPlan::default());
            }
            items.push(target.to_string());
            if let Err(r) = write_refs_list(d, text, ref_type, items, &mut le) {
                return Edit::refused(*r);
            }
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
                return Edit::planned(EditPlan::default());
            }
            let last = s.refs.iter().map(|r| r.line).fold(s.anchor_line, u32::max);
            le.insert(last + 1, format!("<!-- plumb:{ref_type} {target} -->\n"));
        }
    }
    let plan = EditPlan {
        files: le.into_file_edit(&d.path, text).into_iter().collect(),
        ..EditPlan::default()
    };
    let before = validate_parsed(corpus, &parsed).result.findings;
    let after = validate(&plan.apply(corpus)).result.findings;
    match introduced(&before, &after).first() {
        Some(f) => Edit::refused(Refusal::from(f)),
        None => Edit::planned(plan),
    }
}
