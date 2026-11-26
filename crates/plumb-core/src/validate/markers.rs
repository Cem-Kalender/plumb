//! Anchor rules on parsed sections (`anchor.format`, `anchor.duplicate`; data-model.md
//! `AnchorFormat.max_len`, `Section.level`). Marker placement rules (`marker.*`,
//! `anchor.multiple`, `anchor.required`) come from the parser.

use std::collections::BTreeMap;

use super::finding::{Issue, RuleCode};
use super::{Hint, Pending};
use crate::model::{Location, is_slug};
use crate::parse::Document;
use crate::schema::Schema;

pub fn check(docs: &[Document], schema: &Schema, out: &mut Vec<Pending>) {
    let max = schema.anchor.max_len;
    for d in docs {
        let mut by_anchor: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
        for s in &d.sections {
            by_anchor
                .entry(s.anchor.as_str())
                .or_default()
                .push(s.anchor_line);
            if !is_slug(&s.anchor) || s.anchor.len() > max {
                let fixed = crate::hints::slugify(&s.anchor);
                let hint = if is_slug(&fixed) && fixed.len() <= max && fixed != s.anchor {
                    Hint::Exact(fixed)
                } else {
                    Hint::None
                };
                out.push(Pending::new(
                    Issue::new(
                        RuleCode::AnchorFormat,
                        s.anchor_line,
                        s.anchor.as_str(),
                        format!(
                            "anchor `{}` must be lowercase letters, digits and single hyphens, at most {max} characters; it cannot be referenced",
                            s.anchor
                        ),
                        "rename the anchor (plumb rename-id renames it everywhere)",
                    )
                    .at(&d.path),
                    hint,
                ));
            }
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
