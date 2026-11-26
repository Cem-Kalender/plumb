//! The pulldown-cmark pass (research R1): frontmatter block, headings, and marker blocks
//! directly under headings (FR-007c). Markers are recognized only in HTML blocks; anything in
//! code is content (FR-007e).

use std::ops::Range;

use pulldown_cmark::{Event, MetadataBlockKind, Options, Parser, Tag, TagEnd};

use super::lines::LineIndex;
use super::markers::{LineClass, MarkerKind, classify_line, contains_plumb_comment};
use crate::validate::finding::{Issue, RuleCode};

/// The frontmatter block as found by pulldown-cmark.
#[derive(Clone, Debug)]
pub struct FrontmatterBlock {
    pub text: String,
    /// File line of the first YAML line (the line after the opening `---`).
    pub first_line: u32,
}

/// A heading with the markers of its marker block.
#[derive(Clone, Debug)]
pub struct Heading {
    pub level: u8,
    pub line: u32,
    pub start: usize,
    pub text: String,
    pub markers: Vec<(MarkerKind, u32)>,
}

/// Result of the markdown pass over one file.
#[derive(Clone, Debug)]
pub struct ParsedMarkdown {
    pub frontmatter: Option<FrontmatterBlock>,
    pub headings: Vec<Heading>,
    pub issues: Vec<Issue>,
    pub len: usize,
}

/// pulldown-cmark options used everywhere plumb parses markdown.
pub fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

fn misplaced(line: u32, text: &str) -> Issue {
    Issue::new(
        RuleCode::MarkerMisplaced,
        line,
        text.trim(),
        "marker is not in a heading's marker block, so it is ignored",
        "move the marker directly under the heading of the section it belongs to",
    )
}

fn malformed(line: u32, text: &str, reason: &str) -> Issue {
    Issue::new(
        RuleCode::MarkerMalformed,
        line,
        text.trim(),
        format!("malformed plumb marker: {reason}"),
        "write the marker as `<!-- plumb:<keyword> <argument> -->` on its own line",
    )
}

fn level1(line: u32, text: &str) -> Issue {
    Issue::new(
        RuleCode::MarkerLevel1,
        line,
        text.trim(),
        "markers are not allowed under a level-1 (`#`) heading",
        "declare file-level references in the frontmatter `refs` map instead",
    )
}

pub fn parse_markdown(src: &str, lines: &LineIndex) -> ParsedMarkdown {
    let mut out = ParsedMarkdown {
        frontmatter: None,
        headings: Vec::new(),
        issues: Vec::new(),
        len: src.len(),
    };
    // Index of the heading whose marker block is still open, and the source offset where the
    // zone's last element (the heading or a marker block) ended. Any non-blank source text
    // between that offset and the next HTML block closes the zone, even if it produced no
    // event (e.g. a link reference definition).
    let mut zone: Option<usize> = None;
    let mut zone_end: usize = 0;
    let mut in_metadata = false;
    let mut in_heading: Option<Heading> = None;
    let mut html_block: Option<Range<usize>> = None;
    let mut first = true;

    for (event, range) in Parser::new_ext(src, options()).into_offset_iter() {
        let is_first = std::mem::replace(&mut first, false);
        if in_metadata {
            match event {
                Event::Text(text) => {
                    out.frontmatter = Some(FrontmatterBlock {
                        text: text.into_string(),
                        first_line: lines.line(range.start),
                    });
                }
                Event::End(TagEnd::MetadataBlock(_)) => in_metadata = false,
                _ => {}
            }
            continue;
        }
        if html_block.is_some() {
            if let Event::End(TagEnd::HtmlBlock) = event {
                let block = html_block.take().unwrap_or_default();
                if src
                    .get(zone_end..block.start)
                    .is_none_or(|gap| !gap.trim().is_empty())
                {
                    zone = None;
                }
                zone_end = block.end;
                zone = html_block_markers(src, block, lines, zone, &mut out);
            }
            continue;
        }
        if let Some(h) = in_heading.as_mut() {
            match event {
                Event::End(TagEnd::Heading(_)) => {
                    let h = in_heading.take().expect("in heading");
                    out.headings.push(h);
                    zone = Some(out.headings.len() - 1);
                    zone_end = range.end;
                }
                Event::Text(t) | Event::Code(t) => h.text.push_str(&t),
                Event::SoftBreak | Event::HardBreak => h.text.push(' '),
                Event::InlineHtml(html) => inline_html(&html, lines.line(range.start), &mut out),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) if is_first => {
                in_metadata = true;
            }
            Event::Start(Tag::Heading { level, .. }) => {
                zone = None;
                in_heading = Some(Heading {
                    level: level as u8,
                    line: lines.line(range.start),
                    start: range.start,
                    text: String::new(),
                    markers: Vec::new(),
                });
            }
            Event::Start(Tag::HtmlBlock) => html_block = Some(range),
            Event::InlineHtml(html) => {
                zone = None;
                inline_html(&html, lines.line(range.start), &mut out);
            }
            Event::Start(_) | Event::Rule | Event::DisplayMath(_) => zone = None,
            _ => {}
        }
    }
    for h in &mut out.headings {
        h.text = h.text.trim().to_string();
    }
    out
}

/// A `plumb:` comment inside a paragraph or heading text: never a marker.
fn inline_html(html: &str, line: u32, out: &mut ParsedMarkdown) {
    if !contains_plumb_comment(html) {
        return;
    }
    match classify_line(html) {
        LineClass::Marker(_) => out.issues.push(misplaced(line, html)),
        LineClass::Malformed(reason) => out.issues.push(malformed(line, html, &reason)),
        LineClass::NotPlumb => {}
    }
}

/// Process one HTML block. Returns the marker-zone state after the block.
fn html_block_markers(
    src: &str,
    block: Range<usize>,
    lines: &LineIndex,
    zone: Option<usize>,
    out: &mut ParsedMarkdown,
) -> Option<usize> {
    let text = &src[block.clone()];
    let first_line = lines.line(block.start);
    let classified: Vec<(u32, &str, LineClass)> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| (first_line + i as u32, l, classify_line(l)))
        .collect();
    let all_markerish = classified
        .iter()
        .all(|(_, _, c)| !matches!(c, LineClass::NotPlumb));
    let zone = if all_markerish { zone } else { None };
    for (line, raw, class) in classified {
        match class {
            LineClass::NotPlumb => {}
            LineClass::Malformed(reason) => out.issues.push(malformed(line, raw, &reason)),
            LineClass::Marker(kind) => match zone {
                Some(h) if out.headings[h].level == 1 => out.issues.push(level1(line, raw)),
                Some(h) => out.headings[h].markers.push((kind, line)),
                None => out.issues.push(misplaced(line, raw)),
            },
        }
    }
    zone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> ParsedMarkdown {
        parse_markdown(src, &LineIndex::new(src))
    }

    fn issues(p: &ParsedMarkdown) -> Vec<(&'static str, u32)> {
        p.issues.iter().map(|i| (i.rule.as_str(), i.line)).collect()
    }

    #[test]
    fn frontmatter_and_marker_block() {
        let src = "---\nid: a\ntype: rule\n---\n# Title\n\n## Grace\n<!-- plumb:anchor grace -->\n\n<!-- plumb:requires reg-x#a -->\n\nText.\n<!-- plumb:anchor late -->\n";
        let p = parse(src);
        let fm = p.frontmatter.as_ref().unwrap();
        assert_eq!(fm.first_line, 2);
        assert!(fm.text.contains("id: a"));
        assert_eq!(p.headings.len(), 2);
        let h = &p.headings[1];
        assert_eq!((h.level, h.line, h.text.as_str()), (2, 7, "Grace"));
        assert_eq!(h.markers.len(), 2);
        assert_eq!(h.markers[1].1, 10);
        // The marker after the paragraph is misplaced (an HTML block can interrupt a paragraph).
        assert_eq!(issues(&p), [("marker.misplaced", 13)]);
    }

    #[test]
    fn markers_in_code_are_content() {
        let src = "## A\n<!-- plumb:anchor a -->\n\n```\n<!-- plumb:anchor x -->\n```\n\n    <!-- plumb:anchor y -->\n\nUse `<!-- plumb:anchor z -->` like this.\n";
        let p = parse(src);
        assert!(p.issues.is_empty(), "{:?}", p.issues);
        assert_eq!(p.headings[0].markers.len(), 1);
    }

    #[test]
    fn level1_inline_malformed_and_before_heading() {
        let src = "<!-- plumb:anchor top -->\n\n# T\n<!-- plumb:anchor t -->\n\n## B\n<!-- plumb:requires -->\n<!-- plumb:anchor b -->\n\nSee <!-- plumb:anchor c --> inline.\n";
        let p = parse(src);
        assert_eq!(
            issues(&p),
            [
                ("marker.misplaced", 1),
                ("marker.level1", 4),
                ("marker.malformed", 7),
                ("marker.misplaced", 10)
            ]
        );
        // The malformed marker does not close the zone: the anchor after it still attaches.
        assert_eq!(p.headings[1].markers.len(), 1);
    }

    #[test]
    fn eventless_content_closes_zone() {
        // A link reference definition produces no event but is content between the heading
        // and the marker, so the marker is misplaced.
        let src = "## A\n[x]: https://example.com\n<!-- plumb:anchor a -->\n\n## B\n<!-- plumb:anchor b -->\n\n[y]: https://example.com\n\n<!-- plumb:requires rule-x -->\n";
        let p = parse(src);
        assert_eq!(
            issues(&p),
            [("marker.misplaced", 3), ("marker.misplaced", 10)]
        );
        assert!(p.headings[0].markers.is_empty());
        assert_eq!(p.headings[1].markers.len(), 1);
    }

    #[test]
    fn mixed_html_block_closes_zone() {
        let src = "## A\n<div>\n<!-- plumb:anchor a -->\n</div>\n";
        let p = parse(src);
        assert_eq!(issues(&p), [("marker.misplaced", 3)]);
        assert!(p.headings[0].markers.is_empty());
    }

    #[test]
    fn no_frontmatter_when_not_first() {
        let p = parse("# T\n\n---\nid: a\n---\n");
        assert!(p.frontmatter.is_none());
    }
}
