//! The pulldown-cmark pass (research R1): frontmatter block, headings, and marker blocks
//! directly under headings (FR-007c). Markers are recognized only in HTML blocks; anything in
//! code is content (FR-007e).

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, MetadataBlockKind, Options, Parser, Tag, TagEnd};

use super::lines::LineIndex;
use super::markers::{LineClass, MarkerKind, plumb_comments};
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
    /// 003: mention lines of the marker block, with their source ranges.
    pub mentions: Vec<(String, u32, Range<usize>)>,
}

/// Result of the markdown pass over one file.
#[derive(Clone, Debug)]
pub struct ParsedMarkdown {
    pub frontmatter: Option<FrontmatterBlock>,
    pub headings: Vec<Heading>,
    pub issues: Vec<Issue>,
    pub len: usize,
    /// Markers that are ignored because they are misplaced, under a level-1 heading or malformed
    /// only in layout (`marker.misplaced`, `marker.level1`, and `marker.malformed` when the
    /// comment on its own would declare an anchor or reference), with their lines:
    /// declarations that are not in the graph (002 FR-038).
    pub ignored_markers: Vec<(MarkerKind, u32)>,
    /// 003 research R1: the text blocks of the file, in source order (owners are assigned in
    /// document assembly, once the sections are known).
    pub text_blocks: Vec<TextBlock>,
    /// 006 research R4: inline code spans outside code blocks, in source order.
    pub code_spans: Vec<CodeSpan>,
    /// 006 research R4: link and image destinations (not autolinks), in source order.
    pub link_dests: Vec<LinkDest>,
}

/// 006 data-model.md `CodeSpan`: an inline code span, a path mention source (research R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSpan {
    /// `CodeSpan.text`: the content with leading and trailing spaces removed.
    pub text: String,
    /// `CodeSpan.at`: source byte offset of the (trimmed) content.
    pub at: usize,
}

/// 006 data-model.md `LinkDest`: the destination of a link or image (research R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDest {
    /// `LinkDest.dest`: the destination as written (not percent-decoded), without the fragment.
    pub dest: String,
    /// `LinkDest.fragment`: the text after the first `#`, if any.
    pub fragment: Option<String>,
    /// `LinkDest.at`: source byte offset of the destination for an inline link, of the link
    /// itself for a reference-style link.
    pub at: usize,
}

/// 003 data-model.md `TextBlock` (research R1): the scannable text of one paragraph, heading,
/// table row or tight list item. Excluded inline elements (code spans, inline HTML, autolinks,
/// images, footnote references) are one `\u{0}` boundary each, table cells end with one, and
/// soft and hard breaks are one space. Code blocks, HTML blocks (all marker blocks) and
/// frontmatter produce no block; link text is included, link destinations are not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextBlock {
    /// `TextBlock.owner`: index into `Document.sections` of the innermost section containing
    /// the block, `None` for the file (set in document assembly).
    pub owner: Option<usize>,
    /// `TextBlock.text`.
    pub text: String,
    /// `TextBlock.offsets`: run-length map from block-text offset to source byte offset. Each
    /// entry `(b, s)` starts a run: block offset `b + k` is source offset `s + k` until the next
    /// entry. Sorted by `b`; the first entry has `b == 0`.
    pub offsets: Vec<(u32, u32)>,
    /// `TextBlock.inline_markers`: inline mention markers in this block (research R4).
    pub inline_markers: Vec<MentionMarker>,
}

/// 003 data-model.md `MentionMarker.scope`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MentionScope {
    /// Inline form: the mentions of the block the marker is written in.
    Block,
    /// Marker-block form: the mentions in the heading's section and its subsections. `range` is
    /// the source range of that heading's section (heading start to the next heading of the
    /// same or a higher level), also when the heading has no anchor; `owner` is the innermost
    /// anchored section containing the heading (`Document.sections` index), `None` for the file.
    Section {
        owner: Option<usize>,
        range: Range<usize>,
    },
}

/// 003 data-model.md `MentionMarker` (research R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionMarker {
    /// `MentionMarker.target`: as written (`<id>[#<anchor>]`, grammatical).
    pub target: String,
    /// `MentionMarker.scope`.
    pub scope: MentionScope,
    /// `MentionMarker.line`.
    pub line: u32,
    /// `MentionMarker.range`: source byte range of the comment (for `rename-id`).
    pub range: Range<usize>,
}

impl TextBlock {
    /// The source byte offset of block-text byte offset `pos`.
    pub fn source_offset(&self, pos: usize) -> usize {
        let i = self.offsets.partition_point(|(b, _)| *b as usize <= pos);
        let (b, s) = self.offsets[i.max(1) - 1];
        s as usize + pos.saturating_sub(b as usize)
    }

    /// The source byte offset where the block starts.
    pub fn start(&self) -> usize {
        self.offsets.first().map_or(0, |(_, s)| *s as usize)
    }
}

/// Builds [`TextBlock`]s from the events of the single markdown pass (research R1).
#[derive(Default)]
struct TextCollector {
    blocks: Vec<TextBlock>,
    current: Option<TextBlock>,
    /// The current block was opened by a block tag (paragraph, heading, table row), not by
    /// text directly in a list item.
    explicit: bool,
    in_code: bool,
    /// Depth of excluded inline containers (images, autolinks) whose text is not scanned.
    skip: usize,
    /// Open links: `true` for autolinks (excluded), `false` for links (text included).
    links: Vec<bool>,
    /// 006: path mention sources (research R4).
    code_spans: Vec<CodeSpan>,
    link_dests: Vec<LinkDest>,
}

/// Where the trimmed content of the code span at `range` starts in `src`.
fn code_content_start(src: &str, range: &Range<usize>) -> usize {
    let raw = src.get(range.clone()).unwrap_or("");
    let ticks = raw.bytes().take_while(|b| *b == b'`').count();
    let inner = &raw[ticks..];
    range.start + ticks + (inner.len() - inner.trim_start_matches([' ', '\n']).len())
}

/// Where the destination `dest` of the inline link or image at `range` starts in `src`: after
/// the last `](` (plus an optional `<` and whitespace) that is followed by it; the link's start
/// when none is.
fn dest_start(src: &str, range: &Range<usize>, dest: &str) -> usize {
    let raw = src.get(range.clone()).unwrap_or("");
    raw.match_indices("](")
        .map(|(i, _)| {
            let after = &raw[i + 2..];
            let rest = after.trim_start().trim_start_matches('<');
            i + 2 + (after.len() - rest.len())
        })
        .filter(|&i| raw[i..].starts_with(dest))
        .last()
        .map_or(range.start, |i| range.start + i)
}

impl TextCollector {
    /// Record the destination of a link or image (not an autolink) as a path mention source.
    fn dest(&mut self, link_type: LinkType, dest_url: &str, range: &Range<usize>, src: &str) {
        if self.in_code || self.skip > 0 {
            return;
        }
        let at = match link_type {
            LinkType::Autolink | LinkType::Email => return,
            LinkType::Inline => dest_start(src, range, dest_url),
            _ => range.start,
        };
        let (dest, fragment) = match dest_url.split_once('#') {
            Some((d, f)) => (d.to_string(), Some(f.to_string())),
            None => (dest_url.to_string(), None),
        };
        self.link_dests.push(LinkDest { dest, fragment, at });
    }

    fn open(&mut self, explicit: bool) {
        self.close();
        self.current = Some(TextBlock::default());
        self.explicit = explicit;
    }

    fn close(&mut self) {
        // A block with no scannable text is dropped unless it carries inline mention markers
        // (rename-id rewrites them; they mark nothing there).
        if let Some(b) = self.current.take()
            && (b.text.chars().any(|c| c != '\0' && !c.is_whitespace())
                || !b.inline_markers.is_empty())
        {
            self.blocks.push(b);
        }
    }

    fn block(&mut self) -> &mut TextBlock {
        if self.current.is_none() {
            self.open(false);
        }
        self.current.as_mut().expect("block is open")
    }

    /// Append `text` that starts at source offset `at`; `exact` when it is the source slice
    /// itself (otherwise every byte maps to `at`, e.g. a decoded entity).
    fn push(&mut self, text: &str, at: usize, exact: bool) {
        if self.in_code || self.skip > 0 || text.is_empty() {
            return;
        }
        let b = self.block();
        let pos = b.text.len() as u32;
        let at = at as u32;
        if exact {
            let continues = b
                .offsets
                .last()
                .is_some_and(|(pb, ps)| pos - pb == at.wrapping_sub(*ps) && at >= *ps);
            if !continues {
                b.offsets.push((pos, at));
            }
        } else {
            for (i, _) in text.char_indices() {
                b.offsets.push((pos + i as u32, at));
            }
        }
        b.text.push_str(text);
    }

    fn event(&mut self, event: &Event<'_>, range: &Range<usize>, src: &str, lines: &LineIndex) {
        match event {
            Event::Start(Tag::Paragraph | Tag::Heading { .. } | Tag::TableHead | Tag::TableRow) => {
                self.open(true)
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::TableHead | TagEnd::TableRow,
            ) => self.close(),
            Event::Start(Tag::TableCell) => {}
            Event::End(TagEnd::TableCell) => self.push("\0", range.end, true),
            Event::Start(Tag::CodeBlock(_)) => {
                self.close();
                self.in_code = true;
            }
            Event::End(TagEnd::CodeBlock) => self.in_code = false,
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => {
                self.dest(*link_type, dest_url, range, src);
                self.push("\0", range.start, true);
                self.skip += 1;
            }
            Event::End(TagEnd::Image) => self.skip = self.skip.saturating_sub(1),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => {
                self.dest(*link_type, dest_url, range, src);
                let auto = matches!(link_type, LinkType::Autolink | LinkType::Email);
                if auto {
                    self.push("\0", range.start, true);
                    self.skip += 1;
                }
                self.links.push(auto);
            }
            Event::End(TagEnd::Link) => {
                if self.links.pop() == Some(true) {
                    self.skip = self.skip.saturating_sub(1);
                }
            }
            Event::Start(
                Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Superscript
                | Tag::Subscript,
            )
            | Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Superscript
                | TagEnd::Subscript,
            ) => {}
            Event::Text(t) => {
                let exact = src.get(range.clone()) == Some(t.as_ref());
                self.push(t, range.start, exact);
            }
            Event::InlineHtml(html) => {
                if !self.in_code && self.skip == 0 {
                    for c in plumb_comments(html) {
                        if let LineClass::Marker(MarkerKind::Mention(target)) = c.class {
                            let at = range.start + c.range.start..range.start + c.range.end;
                            self.block().inline_markers.push(MentionMarker {
                                target,
                                scope: MentionScope::Block,
                                line: lines.line(at.start),
                                range: at,
                            });
                        }
                    }
                }
                self.push("\0", range.start, true);
            }
            Event::Code(t) => {
                if !self.in_code && self.skip == 0 {
                    self.code_spans.push(CodeSpan {
                        text: t.trim_matches(' ').to_string(),
                        at: code_content_start(src, range),
                    });
                }
                self.push("\0", range.start, true)
            }
            Event::InlineMath(_) | Event::FootnoteReference(_) => {
                self.push("\0", range.start, true)
            }
            Event::SoftBreak | Event::HardBreak => {
                if self.current.is_some() {
                    self.push(" ", range.start, true);
                }
            }
            // Any other block-level start or end ends text read directly in a list item.
            _ => {
                if !self.explicit {
                    self.close();
                }
            }
        }
    }
}

/// pulldown-cmark options used everywhere plumb parses markdown.
pub fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
}

/// Whether a plumb comment (closed or not) uses the `mention` keyword (003): its fix hints
/// name the mention marker's own forms (contracts/syntax.md), not a reference marker's.
fn is_mention(raw: &str) -> bool {
    let inner = raw.strip_prefix("<!--").unwrap_or(raw).trim_start();
    inner.strip_prefix("plumb:mention").is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with("--")
    })
}

/// The two places a mention marker may stand (contracts/syntax.md "Mention marker grammar").
const MENTION_FORMS: &str = "inline in the paragraph, heading, list item or table row that names the item (mentions in that block), or alone on a line of the marker block directly under a level-2 to level-6 heading (mentions in that section)";

fn misplaced(line: u32, text: &str) -> Issue {
    let fix = if is_mention(text) {
        format!("write the mention marker {MENTION_FORMS}")
    } else {
        "move the marker directly under the heading of the section it belongs to".to_string()
    };
    Issue::new(
        RuleCode::MarkerMisplaced,
        line,
        text.trim(),
        "marker is not in a heading's marker block, so it is ignored",
        fix,
    )
}

fn malformed(line: u32, text: &str, reason: &str) -> Issue {
    let fix = if is_mention(text) {
        format!(
            "write the mention marker as `<!-- plumb:mention <id>[#<anchor>] -->` on one line, {MENTION_FORMS}"
        )
    } else {
        "write the marker as `<!-- plumb:<keyword> <argument> -->` on its own line".to_string()
    };
    Issue::new(
        RuleCode::MarkerMalformed,
        line,
        text.trim(),
        format!("malformed plumb marker: {reason}"),
        fix,
    )
}

fn level1(line: u32, text: &str) -> Issue {
    let fix = if is_mention(text) {
        format!("write the mention marker {MENTION_FORMS}")
    } else {
        "declare file-level references in the frontmatter `refs` map instead".to_string()
    };
    Issue::new(
        RuleCode::MarkerLevel1,
        line,
        text.trim(),
        "markers are not allowed under a level-1 (`#`) heading",
        fix,
    )
}

/// One `Html` event of an HTML block: its source offset and its text (container prefixes
/// already stripped by the parser).
type HtmlPiece = (usize, String);

pub fn parse_markdown(src: &str, lines: &LineIndex) -> ParsedMarkdown {
    let mut out = ParsedMarkdown {
        frontmatter: None,
        headings: Vec::new(),
        issues: Vec::new(),
        len: src.len(),
        ignored_markers: Vec::new(),
        text_blocks: Vec::new(),
        code_spans: Vec::new(),
        link_dests: Vec::new(),
    };
    let mut collector = TextCollector::default();
    // Index of the heading whose marker block is still open, and the source offset where the
    // zone's last element (the heading or a marker block) ended. Any non-blank source text
    // between that offset and the next HTML block closes the zone, even if it produced no
    // event (e.g. a link reference definition).
    let mut zone: Option<usize> = None;
    let mut zone_end: usize = 0;
    let mut in_metadata = false;
    // The heading being read, and whether it is nested in a container.
    let mut in_heading: Option<(Heading, bool)> = None;
    // The HTML block being read: its source range and its `Html` pieces (container prefixes
    // such as `> ` are already stripped by the parser) with their source offsets.
    let mut html_block: Option<(Range<usize>, Vec<HtmlPiece>)> = None;
    // Nesting depth of containers (blockquotes, lists, items, footnotes, definition lists).
    // Headings inside containers are not sections (contracts/markers.md, FR-007c).
    let mut containers: usize = 0;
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
        if let Some((_, pieces)) = html_block.as_mut() {
            match event {
                Event::Html(text) => pieces.push((range.start, text.into_string())),
                Event::End(TagEnd::HtmlBlock) => {
                    let (block, pieces) = html_block.take().unwrap_or_default();
                    if src
                        .get(zone_end..block.start)
                        .is_none_or(|gap| !gap.trim().is_empty())
                    {
                        zone = None;
                    }
                    zone_end = block.end;
                    zone = html_block_markers(&pieces, lines, zone, &mut out);
                }
                _ => {}
            }
            continue;
        }
        collector.event(&event, &range, src, lines);
        if let Some((h, _)) = in_heading.as_mut() {
            match event {
                Event::End(TagEnd::Heading(_)) => {
                    let (h, nested) = in_heading.take().expect("in heading");
                    if !nested {
                        out.headings.push(h);
                        zone = Some(out.headings.len() - 1);
                        zone_end = range.end;
                    }
                }
                Event::Text(t) | Event::Code(t) => h.text.push_str(&t),
                Event::SoftBreak | Event::HardBreak => h.text.push(' '),
                Event::InlineHtml(html) => inline_html(&html, range.start, lines, &mut out),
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
                let heading = Heading {
                    level: level as u8,
                    line: lines.line(range.start),
                    start: range.start,
                    text: String::new(),
                    markers: Vec::new(),
                    mentions: Vec::new(),
                };
                in_heading = Some((heading, containers > 0));
            }
            Event::Start(Tag::HtmlBlock) => html_block = Some((range, Vec::new())),
            Event::InlineHtml(html) => {
                zone = None;
                inline_html(&html, range.start, lines, &mut out);
            }
            Event::Start(
                Tag::BlockQuote(_)
                | Tag::List(_)
                | Tag::Item
                | Tag::FootnoteDefinition(_)
                | Tag::DefinitionList
                | Tag::DefinitionListTitle
                | Tag::DefinitionListDefinition,
            ) => {
                containers += 1;
                zone = None;
            }
            Event::End(
                TagEnd::BlockQuote(_)
                | TagEnd::List(_)
                | TagEnd::Item
                | TagEnd::FootnoteDefinition
                | TagEnd::DefinitionList
                | TagEnd::DefinitionListTitle
                | TagEnd::DefinitionListDefinition,
            ) => containers = containers.saturating_sub(1),
            Event::Start(_) | Event::Rule | Event::DisplayMath(_) => zone = None,
            _ => {}
        }
    }
    for h in &mut out.headings {
        h.text = h.text.trim().to_string();
    }
    collector.close();
    out.text_blocks = collector.blocks;
    out.code_spans = collector.code_spans;
    out.link_dests = collector.link_dests;
    out
}

/// Plumb comments inside a paragraph or heading text (inline HTML): never markers, except a
/// mention marker (003), which the text collector records. `start` is the source offset of the
/// inline HTML event.
fn inline_html(html: &str, start: usize, lines: &LineIndex, out: &mut ParsedMarkdown) {
    for c in plumb_comments(html) {
        let line = lines.line(start + c.range.start);
        let raw = &html[c.range.clone()];
        match c.class {
            // 003: an inline mention marker is valid (recorded with its text block).
            LineClass::Marker(MarkerKind::Mention(_)) => {}
            LineClass::Marker(kind) => {
                out.issues.push(misplaced(line, raw));
                out.ignored_markers.push((kind, line));
            }
            LineClass::Malformed(reason) => {
                out.issues.push(malformed(line, raw, &reason));
                if let Some(kind) = super::markers::intended_marker(raw) {
                    out.ignored_markers.push((kind, line));
                }
            }
            LineClass::NotPlumb => {}
        }
    }
}

/// Process one HTML block: every plumb comment in its text (single- or multi-line). The block
/// belongs to the open marker zone only if it consists of plumb comments and whitespace.
/// Returns the marker-zone state after the block.
fn html_block_markers(
    pieces: &[HtmlPiece],
    lines: &LineIndex,
    zone: Option<usize>,
    out: &mut ParsedMarkdown,
) -> Option<usize> {
    // The block's text without container prefixes, and where each piece starts in it and in
    // the source, to map a position in the text back to a source line.
    let mut text = String::new();
    let mut map: Vec<(usize, usize)> = Vec::new();
    for (src_start, piece) in pieces {
        map.push((text.len(), *src_start));
        text.push_str(piece);
    }
    let src_of = |pos: usize| {
        let (text_start, src_start) = map
            .iter()
            .rev()
            .find(|(t, _)| *t <= pos)
            .copied()
            .unwrap_or((0, 0));
        src_start + (pos - text_start)
    };
    let line_of = |pos: usize| lines.line(src_of(pos));
    let text = text.as_str();
    let found = plumb_comments(text);
    let mut rest = String::with_capacity(text.len());
    let mut pos = 0;
    for c in &found {
        rest.push_str(&text[pos..c.range.start]);
        pos = c.range.end;
    }
    rest.push_str(&text[pos..]);
    let zone = if rest.trim().is_empty() { zone } else { None };
    for c in found {
        let line = line_of(c.range.start);
        let raw = &text[c.range.clone()];
        match c.class {
            LineClass::NotPlumb => {}
            LineClass::Malformed(reason) => {
                out.issues.push(malformed(line, raw, &reason));
                if let Some(kind) = super::markers::intended_marker(raw) {
                    out.ignored_markers.push((kind, line));
                }
            }
            LineClass::Marker(kind) => match zone {
                Some(h) if out.headings[h].level == 1 => {
                    out.issues.push(level1(line, raw));
                    out.ignored_markers.push((kind, line));
                }
                Some(h) => match kind {
                    MarkerKind::Mention(target) => {
                        let at = src_of(c.range.start)..src_of(c.range.start) + c.range.len();
                        out.headings[h].mentions.push((target, line, at));
                    }
                    kind => out.headings[h].markers.push((kind, line)),
                },
                None => {
                    out.issues.push(misplaced(line, raw));
                    out.ignored_markers.push((kind, line));
                }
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
    fn multi_line_plumb_comments_are_reported() {
        let cases = [
            (
                "## A\n<!--\nplumb:requires rule-b\n-->\n",
                vec![("marker.malformed", 2)],
            ),
            (
                "## A\n<div>\n<!--\n  plumb:anchor c -->\n</div>\n",
                vec![("marker.malformed", 3)],
            ),
            (
                "Text <!--\nplumb:anchor x\n--> more\n",
                vec![("marker.malformed", 1)],
            ),
            (
                "Text <!-- plumb:anchor x --> and <!-- plumb:x -->\n",
                vec![("marker.misplaced", 1), ("marker.malformed", 1)],
            ),
            (
                "## A\n<!-- plumb:anchor a --><!-- plumb:anchor b -->\n",
                vec![("marker.malformed", 2), ("marker.malformed", 2)],
            ),
            // An ordinary comment is content: before the marker it closes the zone.
            (
                "## A\n<!-- a note -->\n<!-- plumb:anchor a -->\n",
                vec![("marker.misplaced", 3)],
            ),
        ];
        for (src, want) in cases {
            assert_eq!(issues(&parse(src)), want, "{src:?}");
        }
        // Escaped comments are text, not HTML: nothing to report.
        assert!(parse("\\<!-- plumb:anchor x -->\n").issues.is_empty());
    }

    #[test]
    fn plumb_comments_inside_containers() {
        let cases: [(&str, Vec<(&str, u32)>); 9] = [
            (
                "> <!--\n> plumb:anchor x2\n> -->\n",
                vec![("marker.malformed", 1)],
            ),
            (
                "> a <!--\n> plumb:anchor x1 -->\n",
                vec![("marker.malformed", 1)],
            ),
            (
                "- item\n\n  <!--\n  plumb:anchor x3\n  -->\n",
                vec![("marker.malformed", 3)],
            ),
            (
                "> - q <!--\n>   plumb:anchor x4 -->\n",
                vec![("marker.malformed", 1)],
            ),
            (
                "> > <!--\n> > plumb:anchor x5\n> > -->\n",
                vec![("marker.malformed", 1)],
            ),
            (
                "- > <!--\n  > plumb:anchor x6 -->\n",
                vec![("marker.malformed", 1)],
            ),
            // Valid single-line markers inside containers are never in a marker zone.
            (
                "## A\n> <!-- plumb:anchor q -->\n",
                vec![("marker.misplaced", 2)],
            ),
            (
                "## A\n- <!-- plumb:requires rule-x -->\n",
                vec![("marker.misplaced", 2)],
            ),
            (
                "## A\n<!-- plumb:anchor a -->\n\n> <!-- n -->\n> <!--\n> plumb:x y\n> -->\n",
                vec![("marker.malformed", 5)],
            ),
        ];
        for (src, want) in cases {
            assert_eq!(issues(&parse(src)), want, "{src:?}");
        }
    }

    #[test]
    fn nested_headings_are_not_sections() {
        // A heading in a list item or blockquote is content: not a heading for sections, and
        // markers under it are misplaced.
        for (src, line) in [
            ("- ## L\n  <!-- plumb:anchor l -->\n", 2),
            ("> ## Q\n> <!-- plumb:anchor q -->\n", 2),
            ("- ## L\n\n<!-- plumb:anchor z -->\n", 3),
            ("1. ### N\n   <!-- plumb:requires rule-x -->\n", 2),
        ] {
            let p = parse(src);
            assert!(p.headings.is_empty(), "{src:?}");
            assert_eq!(issues(&p), [("marker.misplaced", line)], "{src:?}");
        }
        // A nested heading neither opens nor closes a section: A runs until B.
        let src = "## A\n<!-- plumb:anchor a -->\n\n> # Quoted\n\n- ## Listed\n\ntext\n## B\n<!-- plumb:anchor b -->\n";
        let p = parse(src);
        assert!(p.issues.is_empty(), "{:?}", p.issues);
        let texts: Vec<&str> = p.headings.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts, ["A", "B"]);
        let mut issues = Vec::new();
        let sections = super::super::sections::build_sections(
            &p.headings,
            src.len(),
            &mut issues,
            &mut Vec::new(),
        );
        assert!(src[sections[0].range.clone()].contains("text"));
        assert!(src[sections[0].range.clone()].contains("> # Quoted"));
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
