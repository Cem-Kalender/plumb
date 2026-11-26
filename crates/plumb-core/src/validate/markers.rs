//! Anchor rules on parsed sections (`anchor.format`, `anchor.duplicate`; data-model.md
//! `AnchorFormat.max_len`, `Section.level`). Marker placement rules (`marker.*`,
//! `anchor.multiple`, `anchor.required`) come from the parser.

use std::collections::BTreeMap;

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::model::{Location, is_slug};
use crate::parse::Document;
use crate::schema::Schema;

/// `addressable`: the anchor is a section (too long but a valid address), so `plumb rename-id`
/// can rename it; a rejected anchor never became an address and must be edited by hand.
fn format_finding(
    d: &Document,
    anchor: &str,
    line: u32,
    max: usize,
    ignored: usize,
    addressable: bool,
) -> Pending {
    let fixed = crate::hints::slugify(anchor);
    let hint = if is_slug(&fixed) && fixed.len() <= max && fixed != anchor {
        Hint::Exact(fixed)
    } else {
        Hint::None
    };
    let mut message = format!(
        "anchor `{anchor}` must be lowercase letters, digits and single hyphens, at most {max} characters; it cannot be referenced"
    );
    if ignored > 0 {
        message.push_str(&format!(
            ", and the {ignored} reference marker(s) under its heading are ignored"
        ));
    }
    Pending::new(
        Issue::new(
            RuleCode::AnchorFormat,
            line,
            anchor,
            message,
            if addressable {
                "rename the anchor to the slug form (plumb rename-id renames it everywhere)"
            } else {
                "edit the anchor marker to the slug form; until then nothing can reference this section"
            },
        )
        .at(&d.path),
        hint,
    )
}

pub fn check(docs: &[Document], schema: &Schema, out: &mut Vec<Pending>) {
    let max = schema.anchor.max_len;
    for d in docs {
        let mut by_anchor: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for s in &d.sections {
            by_anchor
                .entry(s.anchor.as_str())
                .or_default()
                .push(s.anchor_line);
            if s.anchor.as_str().len() > max {
                out.push(format_finding(
                    d,
                    s.anchor.as_str(),
                    s.anchor_line,
                    max,
                    0,
                    true,
                ));
            }
        }
        // Anchors that cannot form an address never became sections (FR-006): their reference
        // markers are ignored, and only this finding reports it (no anchor.required cascade).
        for r in &d.rejected_anchors {
            out.push(format_finding(
                d,
                &r.value,
                r.line,
                max,
                r.ignored_refs,
                false,
            ));
        }
        for (anchor, lines) in by_anchor {
            if lines.len() < 2 {
                continue;
            }
            for line in &lines {
                let mut f = Issue::new(
                    RuleCode::AnchorDuplicate,
                    *line,
                    anchor,
                    format!(
                        "anchor `{anchor}` is declared {} times in this file",
                        lines.len()
                    ),
                    "give each section of the file its own anchor",
                )
                .at(&d.path);
                f.related = lines
                    .iter()
                    .filter(|l| *l != line)
                    .map(|l| Location {
                        path: d.path.clone(),
                        line: *l,
                    })
                    .collect();
                out.push(Pending::plain(f));
            }
        }
    }
}
