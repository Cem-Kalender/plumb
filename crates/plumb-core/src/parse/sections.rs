//! Section building (data-model.md `Section`): anchored headings of level 2–6; a section runs
//! from its heading to the next heading of the same or higher level; `parent` is the nearest
//! enclosing anchored section. Unanchored headings fold into the enclosing section.

use std::ops::Range;

use super::markdown::Heading;
use super::markers::MarkerKind;
use crate::model::AnchorId;
use crate::validate::finding::{Issue, RuleCode};

/// A section reference marker before the source address is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawRef {
    pub ref_type: String,
    pub target: String,
    pub line: u32,
}

/// An anchor marker whose argument does not match the anchor grammar, so it cannot be part of
/// an address. The heading is treated as unanchored (it never becomes a graph node or lock
/// entry); validation reports `anchor.format` for it (US1). Its references are not processed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedAnchor {
    pub value: String,
    pub line: u32,
    pub heading_line: u32,
    /// Number of reference markers under the heading that are ignored because of it.
    pub ignored_refs: usize,
}

/// data-model.md `Section`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub anchor: AnchorId,
    pub anchor_line: u32,
    /// data-model.md `Section.level`: 2–6.
    pub level: u8,
    pub heading_line: u32,
    pub heading_text: String,
    /// data-model.md `Section.range`: heading start → next heading of same or higher level.
    pub range: Range<usize>,
    /// data-model.md `Section.parent`: nearest enclosing anchored section.
    pub parent: Option<AnchorId>,
    /// All enclosing anchored sections, nearest first (`ancestors[0]` is `parent`). Used when
    /// an ancestor's anchor is ambiguous (declared twice) and must be skipped.
    pub ancestors: Vec<AnchorId>,
    /// data-model.md `Section.refs` (raw, resolved in document assembly).
    pub refs: Vec<RawRef>,
    /// data-model.md `Section.fingerprint`: over the canonical rendering of `range`, markers
    /// removed, subsections included (crate::canon). Set in document assembly.
    pub fingerprint: String,
}

pub fn build_sections(
    headings: &[Heading],
    len: usize,
    issues: &mut Vec<Issue>,
    rejected: &mut Vec<RejectedAnchor>,
) -> Vec<Section> {
    let mut sections = Vec::new();
    // (level, anchor) of the open headings.
    let mut stack: Vec<(u8, Option<AnchorId>)> = Vec::new();
    for (i, h) in headings.iter().enumerate() {
        while stack.last().is_some_and(|(lvl, _)| *lvl >= h.level) {
            stack.pop();
        }
        let ancestors: Vec<AnchorId> = stack.iter().rev().filter_map(|(_, a)| a.clone()).collect();
        let parent = ancestors.first().cloned();
        // The first anchor marker is the heading's anchor, valid or not.
        let mut anchor_marker: Option<(String, u32)> = None;
        let mut refs = Vec::new();
        for (marker, line) in &h.markers {
            match marker {
                MarkerKind::Anchor(a) if anchor_marker.is_none() => {
                    anchor_marker = Some((a.clone(), *line))
                }
                MarkerKind::Anchor(a) => issues.push(Issue::new(
                    RuleCode::AnchorMultiple,
                    *line,
                    a.clone(),
                    format!(
                        "heading already has the anchor `{}`",
                        anchor_marker.as_ref().map(|x| x.0.as_str()).unwrap_or("")
                    ),
                    "remove the extra anchor marker; a heading has exactly one anchor",
                )),
                MarkerKind::Ref { ref_type, target } => {
                    refs.push(RawRef {
                        ref_type: ref_type.clone(),
                        target: target.clone(),
                        line: *line,
                    });
                }
                // 003: not a reference; recorded as a mention marker in document assembly.
                MarkerKind::Mention(_) => {}
            }
        }
        let anchor = match &anchor_marker {
            None => {
                if !refs.is_empty() {
                    issues.push(Issue::new(
                        RuleCode::AnchorRequired,
                        h.line,
                        h.text.clone(),
                        "this heading declares references but has no anchor, so they are ignored",
                        "add `<!-- plumb:anchor <anchor-id> -->` as the first line under the heading",
                    ));
                }
                None
            }
            Some((raw, line)) => match AnchorId::new(raw) {
                Some(id) => Some((id, *line)),
                None => {
                    rejected.push(RejectedAnchor {
                        value: raw.clone(),
                        line: *line,
                        heading_line: h.line,
                        ignored_refs: refs.len(),
                    });
                    None
                }
            },
        };
        stack.push((h.level, anchor.as_ref().map(|(a, _)| a.clone())));
        if let Some((anchor, anchor_line)) = anchor {
            let end = headings[i + 1..]
                .iter()
                .find(|n| n.level <= h.level)
                .map_or(len, |n| n.start);
            sections.push(Section {
                anchor,
                anchor_line,
                level: h.level,
                heading_line: h.line,
                heading_text: h.text.clone(),
                range: h.start..end,
                fingerprint: String::new(),
                parent,
                ancestors,
                refs,
            });
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::super::lines::LineIndex;
    use super::super::markdown::parse_markdown;
    use super::*;

    #[test]
    fn ranges_parents_and_unanchored_headings() {
        let src = "# T\n## A\n<!-- plumb:anchor a -->\n### Plain\ntext\n#### Deep\n<!-- plumb:anchor deep -->\n## B\n<!-- plumb:anchor b -->\n### C\n<!-- plumb:anchor c -->\n";
        let p = parse_markdown(src, &LineIndex::new(src));
        let mut issues = Vec::new();
        let s = build_sections(&p.headings, src.len(), &mut issues, &mut Vec::new());
        assert!(issues.is_empty());
        let got: Vec<(&str, Option<&str>, &str)> = s
            .iter()
            .map(|x| {
                (
                    x.anchor.as_str(),
                    x.parent.as_ref().map(AnchorId::as_str),
                    &src[x.range.clone()],
                )
            })
            .collect();
        assert_eq!(got[0].0, "a");
        assert_eq!(got[0].1, None);
        assert!(got[0].2.starts_with("## A") && got[0].2.ends_with("<!-- plumb:anchor deep -->\n"));
        assert_eq!((got[1].0, got[1].1), ("deep", Some("a"))); // skips the unanchored ### Plain
        assert_eq!((got[2].0, got[2].1), ("b", None));
        assert_eq!((got[3].0, got[3].1), ("c", Some("b")));
        assert!(got[3].2.ends_with("anchor c -->\n"));
    }

    #[test]
    fn multiple_anchors_and_refs_without_anchor() {
        let src = "## A\n<!-- plumb:anchor a -->\n<!-- plumb:anchor b -->\n## B\n<!-- plumb:requires x -->\n";
        let p = parse_markdown(src, &LineIndex::new(src));
        let mut issues = Vec::new();
        let s = build_sections(&p.headings, src.len(), &mut issues, &mut Vec::new());
        assert_eq!(s.len(), 1);
        let got: Vec<(&str, u32, &str)> = issues
            .iter()
            .map(|i| (i.rule.as_str(), i.line, i.value.as_str()))
            .collect();
        assert_eq!(
            got,
            [("anchor.multiple", 3, "b"), ("anchor.required", 4, "B")]
        );
    }

    #[test]
    fn address_breaking_anchor_is_rejected_not_a_section() {
        let src = "## A\n<!-- plumb:anchor a#b -->\n<!-- plumb:requires x -->\n### Sub\n<!-- plumb:anchor sub -->\n";
        let p = parse_markdown(src, &LineIndex::new(src));
        let (mut issues, mut rejected) = (Vec::new(), Vec::new());
        let s = build_sections(&p.headings, src.len(), &mut issues, &mut rejected);
        // No anchor.required cascade: the heading has an anchor marker, just an invalid one.
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(
            rejected,
            [RejectedAnchor {
                value: "a#b".into(),
                line: 2,
                heading_line: 1,
                ignored_refs: 1
            }]
        );
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].anchor.as_str(), "sub");
        assert_eq!(
            s[0].parent, None,
            "the rejected heading is not an anchored parent"
        );
    }
}
