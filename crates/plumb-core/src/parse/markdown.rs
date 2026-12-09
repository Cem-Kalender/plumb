//! The pulldown-cmark pass (research R1): frontmatter block, headings, and marker blocks
//! directly under headings (FR-007c). Markers are recognized only in HTML blocks; anything in
//! code is content (FR-007e).

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, MetadataBlockKind, Options, Parser, Tag, TagEnd};

use super::lines::LineIndex;
use super::markers::{LineClass, MarkerKind, plumb_comments};
use crate::managed_block::{Damage, Style, classify};
use crate::validate::finding::{Issue, RuleCode};

/// The block containers (blockquote, list, list item, footnote, definition list and its parts)
/// as a `Tag` pattern: a heading or marker inside one is nested. One set for every pass that
/// tracks container depth (here and `edit::anchor`'s headings pass).
macro_rules! container_start {
    () => {
        pulldown_cmark::Tag::BlockQuote(_)
            | pulldown_cmark::Tag::List(_)
            | pulldown_cmark::Tag::Item
            | pulldown_cmark::Tag::FootnoteDefinition(_)
            | pulldown_cmark::Tag::DefinitionList
            | pulldown_cmark::Tag::DefinitionListTitle
            | pulldown_cmark::Tag::DefinitionListDefinition
    };
}
pub(crate) use container_start;

/// The ends of [`container_start`]'s containers, as a `TagEnd` pattern.
macro_rules! container_end {
    () => {
        pulldown_cmark::TagEnd::BlockQuote(_)
            | pulldown_cmark::TagEnd::List(_)
            | pulldown_cmark::TagEnd::Item
            | pulldown_cmark::TagEnd::FootnoteDefinition
            | pulldown_cmark::TagEnd::DefinitionList
            | pulldown_cmark::TagEnd::DefinitionListTitle
            | pulldown_cmark::TagEnd::DefinitionListDefinition
    };
}
pub(crate) use container_end;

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
    /// 006 research R1: the byte range of plumb's well-formed managed block (FR-002).
    pub managed: Option<Range<usize>>,
    /// 006 US6 (FR-053): reference markers written inline in a paragraph, list item or table
    /// row (not a heading), in source order. Document assembly makes the ones inside an entry
    /// references of that entry and reports the others as `marker.misplaced`.
    pub inline_refs: Vec<InlineRef>,
    /// 012 FR-043: every plumb marker as parsing reads it (anchor, reference and mention markers,
    /// well-formed, misplaced or malformed; not those inside plumb's managed block), as (line,
    /// the comment as written), in source order.
    pub plumb_markers: Vec<(u32, String)>,
    /// Whether [`ParsedMarkdown::plumb_markers`] is collected: only when the schema declares
    /// `[corpus] generated` (its only reader, `validate/generated.rs`); otherwise it stays empty.
    pub collect_plumb_markers: bool,
}

/// 006 US6: an inline reference marker outside a heading (see [`ParsedMarkdown::inline_refs`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineRef {
    pub ref_type: String,
    pub target: String,
    pub line: u32,
    /// Source byte offset of the comment.
    pub at: usize,
    /// The comment as written.
    pub raw: String,
}

/// 006 data-model.md `CodeSpan`: an inline code span, a path mention source (research R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeSpan {
    /// `CodeSpan.owner`: index into `Document.sections` of the innermost section containing
    /// `at`, `None` for the file (set in document assembly, by source offset).
    pub owner: Option<usize>,
    /// `CodeSpan.block`: index into the file's text blocks of the block the span is in (kept
    /// even when the span is its only content).
    pub block: usize,
    /// `CodeSpan.text`: the content with leading and trailing spaces removed.
    pub text: String,
    /// `CodeSpan.at`: source byte offset of the (trimmed) content.
    pub at: usize,
    pub line: u32,
    /// 1-based, in Unicode scalar values.
    pub column: u32,
}

/// 006 data-model.md `LinkDest`: the destination of a link or image (research R4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDest {
    /// `LinkDest.owner`: as [`CodeSpan::owner`].
    pub owner: Option<usize>,
    /// `LinkDest.block`: as [`CodeSpan::block`].
    pub block: usize,
    /// `LinkDest.dest`: the destination as written (not percent-decoded), without the fragment.
    pub dest: String,
    /// `LinkDest.fragment`: the text after the first `#`, if any.
    pub fragment: Option<String>,
    /// `LinkDest.at`: source byte offset of the destination for an inline link, of the link
    /// itself for a reference-style link.
    pub at: usize,
    pub line: u32,
    /// 1-based, in Unicode scalar values.
    pub column: u32,
}

/// 006 data-model.md `TextBlock.form` (research R7): what kind of block the text is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockForm {
    /// A paragraph (including a list item's later paragraphs).
    #[default]
    Paragraph,
    Heading {
        level: u8,
    },
    /// A table row; `header` for the header row.
    TableRow {
        header: bool,
    },
    /// The first text of a list item (tight item text or a loose item's first paragraph);
    /// `top_level` when its list is not inside a blockquote, list item or footnote.
    ListItem {
        top_level: bool,
    },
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
    /// 006 `TextBlock.form` (research R7).
    pub form: BlockForm,
    /// 006 `TextBlock.range`: source range of the paragraph, heading or table row; for a list
    /// item, from its marker to the start of the next sibling item or the list's end.
    pub range: Range<usize>,
    /// 006 FR-031: the block is not inside a blockquote, list item, footnote or definition
    /// list (for a list item's own text: its list is not; `BlockForm::ListItem.top_level`).
    pub top_level: bool,
    /// 007 `TextBlock.lead_emphasis` (research R3): for a paragraph whose first inline element
    /// is emphasis or strong emphasis, the block-text range of that (outermost) element; `None`
    /// for every other block.
    pub lead_emphasis: Option<Range<u32>>,
    /// 0.1.4 (007 FR-010 (b) rule 2): for a paragraph whose first line starts with strong
    /// emphasis (a title: its first inline element is strong emphasis, or emphasis whose first
    /// content is strong emphasis, as in `***Title***`) and whose second line (after the first
    /// soft or hard break outside any inline element) starts with emphasis or strong emphasis,
    /// the block-text range of that (outermost) second-line element; `None` otherwise.
    pub title_emphasis: Option<Range<u32>>,
    /// 0.1.4: with `title_emphasis`, the source offset where the paragraph's second physical
    /// line ends (its line ending, or the end of the source); a key by the title-line rule must
    /// start before it. 0 otherwise.
    pub title_line_end: usize,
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
    /// 006: the current block holds a code span or link destination, so it is kept.
    sources: bool,
    /// 006 (research R7): open blockquotes, list items, footnotes and definition lists.
    depth: usize,
    /// Open lists: whether the list is at top level, and its last item so far.
    lists: Vec<(bool, Option<usize>)>,
    /// Open list items, innermost last.
    items: Vec<OpenItem>,
    /// End offset of every list item (by item number): the next sibling's start or the list's
    /// end once known.
    item_ends: Vec<usize>,
    /// The item number of the current block when it is a list item's first text.
    current_item: Option<usize>,
    /// (kept block index, item number) for the blocks that are a list item's first text.
    block_items: Vec<(usize, usize)>,
    /// 007 (research R3): reading the current paragraph's leading emphasis.
    lead: Lead,
}

/// 007 research R3: where the collector is in recognizing a paragraph's leading emphasis.
#[derive(Clone, Copy, Default)]
enum Lead {
    /// Not in a paragraph's first inline element.
    #[default]
    Off,
    /// A paragraph just opened: its first inline event decides.
    Expect,
    /// Inside the leading emphasis, at this nesting depth of emphasis and strong emphasis;
    /// `title` while it can still be a title (it starts with strong emphasis and holds no line
    /// break so far).
    In { depth: u32, title: bool },
    /// 0.1.4: the leading emphasis is a title; the rest of the first line is read, at this
    /// nesting depth of inline elements. A break at depth 0 ends the first line; one inside an
    /// element ends the recognition.
    Title(u32),
    /// 0.1.4: the first line ended after a title: the second line's first inline event decides
    /// (source offset where the second line ends).
    Expect2(usize),
    /// 0.1.4: inside the second line's leading emphasis (nesting depth, block-text start,
    /// source offset where the second line ends).
    In2(u32, u32, usize),
}

/// 0.1.4: the start of an inline element that can hold a line break.
fn inline_start(event: &Event<'_>) -> bool {
    matches!(
        event,
        Event::Start(
            Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Superscript
                | Tag::Subscript
                | Tag::Link { .. }
                | Tag::Image { .. }
        )
    )
}

/// 0.1.4: the end of an element [`inline_start`] opens.
fn inline_end(event: &Event<'_>) -> bool {
    matches!(
        event,
        Event::End(
            TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Superscript
                | TagEnd::Subscript
                | TagEnd::Link
                | TagEnd::Image
        )
    )
}

/// A list item being read (research R7).
struct OpenItem {
    id: usize,
    start: usize,
    top_level: bool,
    /// `depth` inside the item: a block at this depth is the item's own text.
    depth: usize,
    /// The item's first text block has been opened.
    claimed: bool,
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
        let block = self.source_block(range.start);
        self.link_dests.push(LinkDest {
            owner: None,
            block,
            dest,
            fragment,
            at,
            line: 0,
            column: 0,
        });
    }

    /// The index the current block will have once kept (opening one at `at` if needed), and
    /// mark it as holding a path mention source.
    fn source_block(&mut self, at: usize) -> usize {
        self.block(at);
        self.sources = true;
        self.blocks.len()
    }

    /// Open a block of `form` over `range`. A paragraph (or text read directly in a list item)
    /// that is the first text of the innermost open item becomes that item's block.
    fn open(&mut self, explicit: bool, form: BlockForm, range: Range<usize>) {
        self.close();
        let (form, range) = match (form, self.items.last_mut()) {
            (BlockForm::Paragraph, Some(item)) if !item.claimed && item.depth == self.depth => {
                item.claimed = true;
                self.current_item = Some(item.id);
                (
                    BlockForm::ListItem {
                        top_level: item.top_level,
                    },
                    item.start..self.item_ends[item.id],
                )
            }
            (form, _) => (form, range),
        };
        let top_level = match form {
            BlockForm::ListItem { top_level } => top_level,
            _ => self.depth == 0,
        };
        self.current = Some(TextBlock {
            form,
            range,
            top_level,
            ..TextBlock::default()
        });
        self.explicit = explicit;
    }

    fn close(&mut self) {
        self.lead = Lead::Off;
        // A block with no scannable text is dropped unless it carries inline mention markers
        // (rename-id rewrites them; they mark nothing there) or a code span or link destination
        // (006: a path mention's block, research R4).
        let sources = std::mem::take(&mut self.sources);
        let item = self.current_item.take();
        if let Some(b) = self.current.take()
            && (b.text.chars().any(|c| c != '\0' && !c.is_whitespace())
                || !b.inline_markers.is_empty()
                || sources)
        {
            self.blocks.push(b);
            if let Some(item) = item {
                self.block_items.push((self.blocks.len() - 1, item));
            }
        }
    }

    /// The current block, opened at source offset `at` when none is (text read directly in a
    /// list item).
    fn block(&mut self, at: usize) -> &mut TextBlock {
        if self.current.is_none() {
            self.open(false, BlockForm::Paragraph, at..at);
        }
        self.current.as_mut().expect("block is open")
    }

    /// Track lists, items and other containers (research R7), before the event is read.
    fn containers(&mut self, event: &Event<'_>, range: &Range<usize>, src: &str) {
        match event {
            Event::Start(Tag::List(_)) => self.lists.push((self.depth == 0, None)),
            Event::End(TagEnd::List(_)) => {
                if let Some((_, Some(last))) = self.lists.pop() {
                    self.item_ends[last] = range.end;
                }
            }
            Event::Start(Tag::Item) => {
                let id = self.item_ends.len();
                self.item_ends.push(range.end);
                let mut top_level = false;
                if let Some((top, last)) = self.lists.last_mut() {
                    if let Some(prev) = last.replace(id) {
                        // The sibling's line start when only indentation precedes its marker.
                        let line = src[..range.start].rfind('\n').map_or(0, |i| i + 1);
                        self.item_ends[prev] = if src[line..range.start].trim().is_empty() {
                            line
                        } else {
                            range.start
                        };
                    }
                    top_level = *top;
                }
                self.depth += 1;
                self.items.push(OpenItem {
                    id,
                    start: range.start,
                    top_level,
                    depth: self.depth,
                    claimed: false,
                });
            }
            Event::End(TagEnd::Item) => {
                self.items.pop();
                self.depth = self.depth.saturating_sub(1);
            }
            Event::Start(
                Tag::BlockQuote(_)
                | Tag::FootnoteDefinition(_)
                | Tag::DefinitionList
                | Tag::DefinitionListTitle
                | Tag::DefinitionListDefinition,
            ) => self.depth += 1,
            Event::End(
                TagEnd::BlockQuote(_)
                | TagEnd::FootnoteDefinition
                | TagEnd::DefinitionList
                | TagEnd::DefinitionListTitle
                | TagEnd::DefinitionListDefinition,
            ) => self.depth = self.depth.saturating_sub(1),
            _ => {}
        }
    }

    /// The kept blocks, list item ranges completed (without trailing blank lines).
    fn finish(mut self, src: &str) -> (Vec<TextBlock>, Vec<CodeSpan>, Vec<LinkDest>) {
        self.close();
        for &(bi, id) in &self.block_items {
            let b = &mut self.blocks[bi];
            let mut end = self.item_ends[id];
            while end > b.range.start + 1 && src[..end].ends_with("\n\n") {
                end -= 1;
            }
            b.range.end = end;
        }
        (self.blocks, self.code_spans, self.link_dests)
    }

    /// Append `text` that starts at source offset `at`; `exact` when it is the source slice
    /// itself (otherwise every byte maps to `at`, e.g. a decoded entity).
    fn push(&mut self, text: &str, at: usize, exact: bool) {
        if self.in_code || self.skip > 0 || text.is_empty() {
            return;
        }
        let b = self.block(at);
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

    /// 007 research R3: follow the current paragraph's leading emphasis, before the event is
    /// read; 0.1.4: and, after a title, the second line's leading emphasis.
    fn lead(&mut self, event: &Event<'_>, range: &Range<usize>, src: &str) {
        let emphasis_start = matches!(event, Event::Start(Tag::Emphasis | Tag::Strong));
        let emphasis_end = matches!(event, Event::End(TagEnd::Emphasis | TagEnd::Strong));
        let brk = matches!(event, Event::SoftBreak | Event::HardBreak);
        let len = self.current.as_ref().map_or(0, |b| b.text.len() as u32);
        self.lead = match self.lead {
            Lead::Off => return,
            Lead::Expect if emphasis_start => Lead::In {
                depth: 1,
                title: matches!(event, Event::Start(Tag::Strong)),
            },
            Lead::Expect => Lead::Off,
            Lead::In { depth, title } if emphasis_start => Lead::In {
                depth: depth + 1,
                // `***Title***`: emphasis whose first content is strong emphasis.
                title: title
                    || (depth == 1 && len == 0 && matches!(event, Event::Start(Tag::Strong))),
            },
            Lead::In { depth: 1, title } if emphasis_end => {
                if let Some(b) = self.current.as_mut() {
                    b.lead_emphasis = Some(0..len);
                }
                if title { Lead::Title(0) } else { Lead::Off }
            }
            Lead::In { depth, title } if emphasis_end => Lead::In {
                depth: depth - 1,
                title,
            },
            Lead::In { depth, .. } if brk => Lead::In {
                depth,
                title: false,
            },
            // 0.1.4: the first line ends here only when the paragraph's source up to this break
            // holds no line ending (any inline construct whose source spans a line ending puts
            // it earlier).
            Lead::Title(0)
                if brk
                    && self.current.as_ref().is_some_and(|b| {
                        src.get(b.range.start..range.start)
                            .is_some_and(|t| !t.contains(['\n', '\r']))
                    }) =>
            {
                // The second line: from the break's end to the next line ending.
                let end = src
                    .get(range.end..)
                    .and_then(|t| t.find(['\n', '\r']))
                    .map_or(src.len(), |i| range.end + i);
                Lead::Expect2(end)
            }
            // The first line ends inside an inline element (its second line starts inside it),
            // or earlier than this break.
            Lead::Title(_) if brk => Lead::Off,
            Lead::Title(d) if inline_start(event) => Lead::Title(d + 1),
            Lead::Title(d) if inline_end(event) => Lead::Title(d.saturating_sub(1)),
            Lead::Expect2(end) if emphasis_start => Lead::In2(1, len, end),
            Lead::Expect2(_) => Lead::Off,
            Lead::In2(d, start, end) if emphasis_start => Lead::In2(d + 1, start, end),
            Lead::In2(1, start, end) if emphasis_end => {
                if let Some(b) = self.current.as_mut() {
                    b.title_emphasis = Some(start..len);
                    b.title_line_end = end;
                }
                Lead::Off
            }
            Lead::In2(d, start, end) if emphasis_end => Lead::In2(d - 1, start, end),
            lead => lead,
        };
    }

    fn event(&mut self, event: &Event<'_>, range: &Range<usize>, src: &str, lines: &LineIndex) {
        self.containers(event, range, src);
        self.lead(event, range, src);
        match event {
            Event::Start(Tag::Paragraph) => {
                self.open(true, BlockForm::Paragraph, range.clone());
                if self
                    .current
                    .as_ref()
                    .is_some_and(|b| b.form == BlockForm::Paragraph)
                {
                    self.lead = Lead::Expect;
                }
            }
            Event::Start(Tag::Heading { level, .. }) => self.open(
                true,
                BlockForm::Heading {
                    level: *level as u8,
                },
                range.clone(),
            ),
            Event::Start(Tag::TableHead) => {
                self.open(true, BlockForm::TableRow { header: true }, range.clone())
            }
            Event::Start(Tag::TableRow) => {
                self.open(true, BlockForm::TableRow { header: false }, range.clone())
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
                            self.block(range.start).inline_markers.push(MentionMarker {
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
                    let block = self.source_block(range.start);
                    self.code_spans.push(CodeSpan {
                        owner: None,
                        block,
                        text: t.trim_matches(' ').to_string(),
                        at: code_content_start(src, range),
                        line: 0,
                        column: 0,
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

/// 006 research R1, R2 (FR-002a): plumb's managed block as the corpus reads it. A begin or end
/// marker counts only as a top-level HTML block whose only content is that marker line; marker
/// lines in code, blockquotes or list items are content. The markers found are classified with
/// 005's damage cases ([`crate::managed_block::classify`]): `Ok(Some(range))` from the begin
/// line's start to the end line's end (line break included), `Ok(None)` without markers, or the
/// damage with the source offset of the first offending marker line.
pub fn managed_block(src: &str) -> Result<Option<Range<usize>>, (Damage, usize)> {
    if !(src.contains("<!-- >>> plumb") || src.contains("<!-- <<< plumb")) {
        return Ok(None);
    }
    let style = Style::Markdown;
    let line_start = |at: usize| src[..at].rfind('\n').map_or(0, |i| i + 1);
    let line_end = |at: usize| src[at..].find('\n').map_or(src.len(), |i| at + i + 1);
    let (mut begins, mut ends) = (Vec::new(), Vec::new());
    let mut depth = 0usize;
    let mut html: Option<(usize, String)> = None;
    for (event, range) in Parser::new_ext(src, options()).into_offset_iter() {
        if let Some((start, text)) = html.as_mut() {
            match event {
                Event::Html(t) => text.push_str(&t),
                Event::End(TagEnd::HtmlBlock) => {
                    let (start, text) = (*start, std::mem::take(text));
                    html = None;
                    let line = text.trim();
                    if !line.contains('\n') {
                        if style.is_begin(line) {
                            begins.push(line_start(start));
                        } else if style.is_end(line) {
                            ends.push(line_start(start));
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::HtmlBlock) if depth == 0 => html = Some((range.start, String::new())),
            Event::Start(container_start!()) => depth += 1,
            Event::End(container_end!()) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    classify(&begins, &ends).map(|found| found.map(|(b, e)| b..line_end(e)))
}

/// 006 FR-006: a file whose content outside a well-formed managed block is empty or only
/// whitespace is plumb-owned: not a document.
pub fn plumb_owned(src: &str) -> bool {
    // Such a file starts (after whitespace) with the begin marker: a cheap test first.
    src.trim_start().starts_with("<!-- >>> plumb")
        && matches!(managed_block(src), Ok(Some(r)) if src[..r.start].trim().is_empty() && src[r.end..].trim().is_empty())
}

fn in_managed_block(line: u32, text: &str) -> Issue {
    Issue::new(
        RuleCode::MarkerInManagedBlock,
        line,
        text.trim(),
        "marker inside plumb's managed block: the block is plumb-owned and markers there are not read",
        "move it outside plumb's block, which `plumb plugin` rewrites",
    )
}

/// 009 (research R9): the frontmatter block exactly as [`parse_markdown`] finds it, without the
/// rest of the markdown pass (`plumb init` reads frontmatter only).
pub fn frontmatter_only(src: &str) -> Option<FrontmatterBlock> {
    let lines = LineIndex::new(src);
    let mut events = Parser::new_ext(src, options()).into_offset_iter();
    match events.next() {
        Some((Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)), _)) => {}
        _ => return None,
    }
    let mut block = None;
    for (event, range) in events {
        match event {
            Event::Text(text) => {
                block = Some(FrontmatterBlock {
                    text: text.into_string(),
                    first_line: lines.line(range.start),
                });
            }
            Event::End(TagEnd::MetadataBlock(_)) => break,
            _ => {}
        }
    }
    block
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

/// The fix of a misplaced reference marker (006).
pub(crate) const REF_MISPLACED_FIX: &str =
    "move the marker directly under the heading of the section it belongs to";

pub(crate) fn misplaced(line: u32, text: &str) -> Issue {
    let fix = if is_mention(text) {
        format!("write the mention marker {MENTION_FORMS}")
    } else {
        REF_MISPLACED_FIX.to_string()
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

/// Whether `src[gap]` is blank once plumb's managed block (if it lies there) is left out: the
/// text before and after the block belongs together as if the block were absent (FR-002).
fn blank_outside(src: &str, gap: Range<usize>, managed: Option<&Range<usize>>) -> bool {
    let Some(text) = src.get(gap.clone()) else {
        return false;
    };
    match managed {
        Some(m) if gap.start <= m.start && m.end <= gap.end => {
            src[gap.start..m.start].trim().is_empty() && src[m.end..gap.end].trim().is_empty()
        }
        _ => text.trim().is_empty(),
    }
}

/// The text of an HTML block's pieces, and a map from a position in it to the source offset.
fn join_pieces(pieces: &[HtmlPiece]) -> (String, impl Fn(usize) -> usize + '_) {
    let mut text = String::new();
    let mut map: Vec<(usize, usize)> = Vec::new();
    for (src_start, piece) in pieces {
        map.push((text.len(), *src_start));
        text.push_str(piece);
    }
    let src_of = move |pos: usize| {
        let (text_start, src_start) = map
            .iter()
            .rev()
            .find(|(t, _)| *t <= pos)
            .copied()
            .unwrap_or((0, 0));
        src_start + (pos - text_start)
    };
    (text, src_of)
}

pub fn parse_markdown(src: &str, lines: &LineIndex) -> ParsedMarkdown {
    parse_markdown_with(src, lines, true)
}

/// [`parse_markdown`]; `collect_plumb_markers` false leaves `plumb_markers` empty (no
/// `[corpus] generated`: nothing reads them).
pub fn parse_markdown_with(
    src: &str,
    lines: &LineIndex,
    collect_plumb_markers: bool,
) -> ParsedMarkdown {
    let mut out = ParsedMarkdown {
        frontmatter: None,
        headings: Vec::new(),
        issues: Vec::new(),
        len: src.len(),
        ignored_markers: Vec::new(),
        text_blocks: Vec::new(),
        code_spans: Vec::new(),
        link_dests: Vec::new(),
        managed: None,
        inline_refs: Vec::new(),
        plumb_markers: Vec::new(),
        collect_plumb_markers,
    };
    match managed_block(src) {
        Ok(m) => out.managed = m,
        Err((damage, at)) => {
            let line_end = src[at..].find('\n').map_or(src.len(), |i| at + i);
            out.issues.push(Issue::new(
                RuleCode::ManagedBlockDamaged,
                lines.line(at),
                src[at..line_end].trim(),
                format!("plumb's managed block is damaged: {damage}; the file is read as if it had no block"),
                "fix or remove plumb's markers, then run plumb plugin again",
            ));
        }
    }
    let managed = out.managed.clone();
    // HTML block text inside the managed block, read only for `plumb:` comments (FR-004).
    let mut managed_html: Option<Vec<HtmlPiece>> = None;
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
    // 012 FR-032: where the current table row's last emitted cell ends.
    let mut cell_end: usize = 0;

    for (event, range) in Parser::new_ext(src, options()).into_offset_iter() {
        let is_first = std::mem::replace(&mut first, false);
        // 006 FR-003, FR-004: nothing inside plumb's block is read; a `plumb:` comment there is
        // a finding.
        if managed.as_ref().is_some_and(|m| m.contains(&range.start)) {
            match (&event, managed_html.as_mut()) {
                (Event::Start(Tag::HtmlBlock), _) => managed_html = Some(Vec::new()),
                (Event::Html(t), Some(pieces)) => pieces.push((range.start, t.to_string())),
                (Event::End(TagEnd::HtmlBlock), Some(_)) => {
                    let pieces = managed_html.take().unwrap_or_default();
                    let (text, src_of) = join_pieces(&pieces);
                    for c in plumb_comments(&text) {
                        if !matches!(c.class, LineClass::NotPlumb) {
                            let line = lines.line(src_of(c.range.start));
                            out.issues
                                .push(in_managed_block(line, &text[c.range.clone()]));
                        }
                    }
                }
                (Event::InlineHtml(t), _) => {
                    for c in plumb_comments(t) {
                        if !matches!(c.class, LineClass::NotPlumb) {
                            let line = lines.line(range.start + c.range.start);
                            out.issues.push(in_managed_block(line, &t[c.range.clone()]));
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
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
                    if !blank_outside(src, zone_end..block.start, managed.as_ref()) {
                        zone = None;
                    }
                    zone_end = block.end;
                    zone = html_block_markers(&pieces, lines, zone, &mut out);
                }
                _ => {}
            }
            continue;
        }
        match &event {
            Event::Start(Tag::TableHead | Tag::TableRow) => cell_end = range.start,
            Event::End(TagEnd::TableCell) => cell_end = range.end,
            // 012 FR-032 (research R7): a plumb comment after the row's last emitted cell (the
            // excess cells pulldown-cmark drops, or text after the closing `|`) is read as if
            // written at the end of that cell: a mention marker of the row's block, a reference
            // marker an inline reference (an entry's, else `marker.misplaced`).
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                for (html, at) in excess_comments(src, cell_end.max(range.start)..range.end) {
                    let r = at..at + html.len();
                    collector.event(&Event::InlineHtml(html.as_str().into()), &r, src, lines);
                    inline_html(&html, at, lines, &mut out, true);
                }
            }
            _ => {}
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
                Event::InlineHtml(html) => inline_html(&html, range.start, lines, &mut out, false),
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
                inline_html(&html, range.start, lines, &mut out, true);
            }
            Event::Start(container_start!()) => {
                containers += 1;
                zone = None;
            }
            Event::End(container_end!()) => containers = containers.saturating_sub(1),
            Event::Start(_) | Event::Rule | Event::DisplayMath(_) => zone = None,
            _ => {}
        }
    }
    for h in &mut out.headings {
        h.text = h.text.trim().to_string();
    }
    let (blocks, mut code_spans, mut link_dests) = collector.finish(src);
    let column = |at: usize| {
        let start = src[..at].rfind('\n').map_or(0, |i| i + 1);
        src[start..at].chars().count() as u32 + 1
    };
    for s in &mut code_spans {
        (s.line, s.column) = (lines.line(s.at), column(s.at));
    }
    for d in &mut link_dests {
        (d.line, d.column) = (lines.line(d.at), column(d.at));
    }
    out.text_blocks = blocks;
    out.code_spans = code_spans;
    out.link_dests = link_dests;
    out
}

/// 012 FR-032 (research R7): the plumb comments in `range`, the source after a table row's last
/// emitted cell, as (comment HTML, source offset): the slice read as inline Markdown, so a
/// comment inside a code span there stays content. Other HTML is ignored, as in a cell.
fn excess_comments(src: &str, range: Range<usize>) -> Vec<(String, usize)> {
    let Some(text) = src.get(range.clone()) else {
        return Vec::new();
    };
    if !text.contains("<!--") {
        return Vec::new();
    }
    // Leading spaces would read the slice as an indented code block.
    let lead = text.len() - text.trim_start().len();
    let start = range.start + lead;
    Parser::new_ext(&text[lead..], options())
        .into_offset_iter()
        .filter_map(|(e, r)| match e {
            Event::InlineHtml(h) | Event::Html(h) => Some((h.into_string(), start + r.start)),
            _ => None,
        })
        .filter(|(h, _)| {
            plumb_comments(h)
                .iter()
                .any(|c| !matches!(c.class, LineClass::NotPlumb))
        })
        .collect()
}

/// Plumb comments inside a paragraph or heading text (inline HTML): never markers, except a
/// mention marker (003), which the text collector records, and (006 US6, `entry_place`: not in
/// a heading) a reference marker, kept as an [`InlineRef`] for document assembly. `start` is
/// the source offset of the inline HTML event.
fn inline_html(
    html: &str,
    start: usize,
    lines: &LineIndex,
    out: &mut ParsedMarkdown,
    entry_place: bool,
) {
    for c in plumb_comments(html) {
        let line = lines.line(start + c.range.start);
        let raw = &html[c.range.clone()];
        if out.collect_plumb_markers && !matches!(c.class, LineClass::NotPlumb) {
            out.plumb_markers.push((line, raw.to_string()));
        }
        match c.class {
            // 003: an inline mention marker is valid (recorded with its text block).
            LineClass::Marker(MarkerKind::Mention(_)) => {}
            LineClass::Marker(MarkerKind::Ref { ref_type, target }) if entry_place => {
                out.inline_refs.push(InlineRef {
                    ref_type,
                    target,
                    line,
                    at: start + c.range.start,
                    raw: raw.to_string(),
                });
            }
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
        if out.collect_plumb_markers && !matches!(c.class, LineClass::NotPlumb) {
            out.plumb_markers.push((line, raw.to_string()));
        }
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

    /// (form, source text of the range, block text) of every block.
    fn forms(src: &str) -> Vec<(BlockForm, &str, String)> {
        parse(src)
            .text_blocks
            .into_iter()
            .map(|b| (b.form, &src[b.range.clone()], b.text))
            .collect()
    }

    #[test]
    fn block_forms_and_ranges() {
        use BlockForm::*;
        let src = "# Title\n\nIntro text.\n\n| Key | Text |\n|-----|------|\n| ADR-1 | One |\n| ADR-2 | Two |\n";
        assert_eq!(
            forms(src),
            [
                (Heading { level: 1 }, "# Title\n", "Title".to_string()),
                (Paragraph, "Intro text.\n", "Intro text.".to_string()),
                (
                    TableRow { header: true },
                    "| Key | Text |\n",
                    "Key\0Text\0".to_string()
                ),
                (
                    TableRow { header: false },
                    "| ADR-1 | One |\n",
                    "ADR-1\0One\0".to_string()
                ),
                (
                    TableRow { header: false },
                    "| ADR-2 | Two |\n",
                    "ADR-2\0Two\0".to_string()
                ),
            ]
        );
    }

    #[test]
    fn tight_and_loose_list_items() {
        use BlockForm::*;
        let top = ListItem { top_level: true };
        // Tight: each item's text is its block; the range runs to the next sibling.
        let src = "- B1 first\n- B2 second\n\nAfter.\n";
        assert_eq!(
            forms(src),
            [
                (top, "- B1 first\n", "B1 first".to_string()),
                (top, "- B2 second\n", "B2 second".to_string()),
                (Paragraph, "After.\n", "After.".to_string()),
            ]
        );
        // Loose: the first paragraph is the item's block, later paragraphs are paragraphs.
        let src = "1. K1 one\n\n   more\n\n2. K2 two\n";
        assert_eq!(
            forms(src),
            [
                (top, "1. K1 one\n\n   more\n", "K1 one".to_string()),
                (Paragraph, "more\n", "more".to_string()),
                (top, "2. K2 two\n", "K2 two".to_string()),
            ]
        );
    }

    #[test]
    fn nested_lists_and_containers() {
        use BlockForm::*;
        let src = "- K1 outer\n  - K2 inner\n  - K3 inner\n- K4 outer\n\n> - K5 quoted\n";
        assert_eq!(
            forms(src),
            [
                (
                    ListItem { top_level: true },
                    "- K1 outer\n  - K2 inner\n  - K3 inner\n",
                    "K1 outer".to_string()
                ),
                (
                    ListItem { top_level: false },
                    "- K2 inner\n",
                    "K2 inner".to_string()
                ),
                (
                    ListItem { top_level: false },
                    "- K3 inner\n",
                    "K3 inner".to_string()
                ),
                (
                    ListItem { top_level: true },
                    "- K4 outer\n",
                    "K4 outer".to_string()
                ),
                (
                    ListItem { top_level: false },
                    "- K5 quoted\n",
                    "K5 quoted".to_string()
                ),
            ]
        );
        // A paragraph inside a blockquote inside an item is not the item's text.
        let src = "- > quoted\n";
        assert_eq!(forms(src), [(Paragraph, "quoted\n", "quoted".to_string())]);
    }

    #[test]
    fn code_spans_and_link_destinations() {
        let src = "## A\n\n- `docs/x.md`\n- See [the register](../docs/r.md#adr-log \"t\") and ![i](img.png).\n\n[ref]: refs/y.md#frag\n\nUse [ref] and <https://example.com/a.md>.\n\n```\n`fenced.md`\n```\n\n    `indented.md`\n";
        let p = parse(src);
        // The code-span-only item keeps its block.
        assert_eq!(p.text_blocks[1].text, "\0");
        let spans: Vec<(&str, usize, u32, u32)> = p
            .code_spans
            .iter()
            .map(|s| (s.text.as_str(), s.block, s.line, s.column))
            .collect();
        assert_eq!(spans, [("docs/x.md", 1, 3, 4)]);
        assert_eq!(
            &src[p.code_spans[0].at..p.code_spans[0].at + 9],
            "docs/x.md"
        );
        let dests: Vec<(&str, Option<&str>, usize, u32, u32)> = p
            .link_dests
            .iter()
            .map(|d| {
                (
                    d.dest.as_str(),
                    d.fragment.as_deref(),
                    d.block,
                    d.line,
                    d.column,
                )
            })
            .collect();
        assert_eq!(
            dests,
            [
                ("../docs/r.md", Some("adr-log"), 2, 4, 22),
                ("img.png", None, 2, 4, 57),
                // A reference-style link: the definition's destination, at the link.
                ("refs/y.md", Some("frag"), 3, 8, 5),
            ]
        );
        // Spaces around a code span's content are removed.
        let p = parse("Run ` CLAUDE.md ` now.\n");
        assert_eq!(p.code_spans[0].text, "CLAUDE.md");
        assert_eq!(p.code_spans[0].column, 7);
    }

    const B: &str =
        "<!-- >>> plumb (generated by plumb plugin; edit plumb.toml, not this block) >>> -->";
    const E: &str = "<!-- <<< plumb <<< -->";

    #[test]
    fn managed_block_is_not_read() {
        let src = format!(
            "## A\n<!-- plumb:anchor a -->\n\nText `x.md`.\n\n{B}\nRead `docs/y.md` and [z](z.md).\n\n## Inside\n<!-- plumb:anchor inside -->\n<!-- plumb:requires rule-x -->\n{E}\n\nAfter.\n"
        );
        let p = parse(&src);
        let m = p.managed.clone().unwrap();
        assert!(src[m.clone()].starts_with(B) && src[m.clone()].ends_with(&format!("{E}\n")));
        let texts: Vec<&str> = p.text_blocks.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, ["A", "Text \0.", "After."]);
        assert_eq!(p.headings.len(), 1);
        assert_eq!(p.code_spans.len(), 1);
        assert!(p.link_dests.is_empty());
        assert_eq!(
            issues(&p),
            [
                ("marker.in-managed-block", 10),
                ("marker.in-managed-block", 11)
            ]
        );
        assert!(!plumb_owned(&src));
        assert!(plumb_owned(&format!("\n{B}\nx\n{E}\n\n")));
        assert!(!plumb_owned(&format!("{B}\nx\n")));
    }

    #[test]
    fn marker_lines_in_containers_or_code_are_content() {
        for src in [
            format!("```\n{B}\nx\n{E}\n```\n"),
            format!("    {B}\n    x\n    {E}\n"),
            format!("> {B}\n> x\n> {E}\n"),
            format!("- {B}\n  x\n  {E}\n"),
            format!("```\n{B}\n```\n"),
        ] {
            let p = parse(&src);
            assert_eq!(p.managed, None, "{src:?}");
            assert!(p.issues.is_empty(), "{src:?}: {:?}", p.issues);
            assert_eq!(managed_block(&src), Ok(None));
        }
        // A fence holding marker lines and a real block after it: the real block only.
        let src = format!("```\n{B}\n{E}\n```\n\n{B}\nx\n{E}\n");
        let m = parse(&src).managed.unwrap();
        assert_eq!(m.start, src.rfind(B).unwrap());
    }

    #[test]
    fn damaged_markers_are_findings() {
        for (src, line) in [
            (format!("Text.\n\n{B}\nx\n"), 3),
            (format!("Text.\n\n{E}\n"), 3),
            (format!("{B}\n{B}\n{E}\n"), 2),
            (format!("{E}\n\n{B}\n"), 1),
            (format!("{B}\n{E}\n\n{E}\n"), 4),
        ] {
            let p = parse(&src);
            assert_eq!(p.managed, None, "{src:?}");
            assert_eq!(issues(&p), [("managed-block.damaged", line)], "{src:?}");
            // Read as if there were no block: the text after a begin is content.
            assert!(!plumb_owned(&src));
        }
        let p = parse(&format!("Text.\n\n{B}\nx\n"));
        assert!(p.text_blocks.iter().any(|b| b.text == "x"));
    }

    #[test]
    fn no_frontmatter_when_not_first() {
        let p = parse("# T\n\n---\nid: a\n---\n");
        assert!(p.frontmatter.is_none());
    }

    /// 012 research R7 (T030): the source ranges pulldown-cmark reports for a table row with
    /// text after its last cell. The row's range runs to the end of its line (the comment after
    /// the closing `|` included), the last emitted cell ends before that `|`, and cells beyond
    /// the header's count are not emitted: what follows the last emitted cell is the excess.
    #[test]
    fn table_row_ranges_with_text_after_the_last_cell() {
        let src = "| a | b |\n|---|---|\n| x | y | <!-- plumb:see-also n -->\n| p | q | z | w\n";
        let mut rows: Vec<Range<usize>> = Vec::new();
        let mut cells: Vec<Vec<Range<usize>>> = Vec::new();
        for (e, r) in Parser::new_ext(src, options()).into_offset_iter() {
            match e {
                Event::Start(Tag::TableHead | Tag::TableRow) => cells.push(Vec::new()),
                Event::End(TagEnd::TableHead | TagEnd::TableRow) => rows.push(r),
                Event::End(TagEnd::TableCell) => cells.last_mut().unwrap().push(r),
                _ => {}
            }
        }
        assert_eq!(rows.len(), 3);
        // The second row: `| x | y | <!-- … -->`, its line break included.
        assert_eq!(
            &src[rows[1].clone()],
            "| x | y | <!-- plumb:see-also n -->\n"
        );
        let last = cells[1].last().unwrap();
        assert_eq!(cells[1].len(), 2);
        assert_eq!(&src[last.end..rows[1].end], "| <!-- plumb:see-also n -->\n");
        // The third row: two cells beyond the header's count are not emitted.
        assert_eq!(cells[2].len(), 2);
        let last = cells[2].last().unwrap();
        assert_eq!(&src[last.end..rows[2].end], "| z | w\n");
    }

    /// 012 FR-032: a plumb comment after a table row's last cell belongs to the row as if
    /// written at the end of its last cell: a mention marker is an inline marker of the row's
    /// block, a reference marker an inline reference at its offset (an entry's reference or
    /// `marker.misplaced` in document assembly); a comment in a code span there is content.
    #[test]
    fn plumb_comments_after_a_table_row() {
        let src = "| a | b |\n|---|---|\n| x | y | <!-- plumb:mention n -->\n| p | q | <!-- plumb:see-also m -->\n| r | s | `<!-- plumb:mention k -->`\n";
        let p = parse(src);
        let rows: Vec<&TextBlock> = p
            .text_blocks
            .iter()
            .filter(|b| b.form == BlockForm::TableRow { header: false })
            .collect();
        assert_eq!(rows.len(), 3);
        let targets: Vec<Vec<&str>> = rows
            .iter()
            .map(|b| b.inline_markers.iter().map(|m| m.target.as_str()).collect())
            .collect();
        assert_eq!(targets, [vec!["n"], vec![], vec![]]);
        assert_eq!(rows[0].inline_markers[0].line, 3);
        let refs: Vec<(&str, &str, u32)> = p
            .inline_refs
            .iter()
            .map(|r| (r.ref_type.as_str(), r.target.as_str(), r.line))
            .collect();
        assert_eq!(refs, [("see-also", "m", 4)]);
        assert_eq!(issues(&p), []);
    }
}
