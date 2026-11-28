//! The body of a document as a block tree (004 research R6; data-model.md `Block`, `Inline`).
//!
//! One pulldown-cmark pass with the project's options. The page turns the tree into DOM nodes
//! from a fixed tag set with text nodes for content, so no HTML string is ever produced here or
//! in the page:
//! - headings of levels 1–6 become levels 2–4 (`clamp`); the first level-1 heading (the title)
//!   is omitted;
//! - paragraphs, nested lists (an ordered list keeps its start number), emphasis, strong, inline code; fenced and indented code as `Pre`
//!   (without its final line end);
//! - links and autolinks are their text, images their alt text: no destination or source is kept;
//! - footnotes are literal text: a reference is `[^label]`, a definition a paragraph that starts
//!   with `[^label]: `;
//! - HTML comments (all plumb markers) are removed; any other inline or block HTML is literal
//!   text; a table is one paragraph per row with the cells joined by ` | `; a block quote's
//!   content stays in place; a rule is its source text;
//! - soft breaks are spaces, hard breaks [`Inline::Break`]; adjacent text runs are merged;
//!   paragraphs and headings are trimmed, and a paragraph left empty is dropped.

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use super::{Block, Inline};

/// The block tree of one document's Markdown source (frontmatter excluded). Linear in the
/// number of parser events.
pub fn blocks(src: &str) -> Vec<Block> {
    let mut b = Builder {
        stack: vec![Frame::Blocks(Vec::new())],
        title_seen: false,
        in_comment: false,
        skip: 0,
        footnote: None,
    };
    // Footnotes are parsed here only, so that a definition is never taken for a link reference
    // definition (which would drop it): both are kept as literal text (R6).
    let options = crate::parse::markdown::options() | pulldown_cmark::Options::ENABLE_FOOTNOTES;
    for (event, range) in Parser::new_ext(src, options).into_offset_iter() {
        crate::work::step(1);
        b.event(event, &src[range]);
    }
    match b.stack.into_iter().next() {
        Some(Frame::Blocks(v)) => v,
        _ => Vec::new(),
    }
}

/// An open container of the pass.
enum Frame {
    /// The document (block quotes add no frame: their content stays in place).
    Blocks(Vec<Block>),
    /// A list item: its blocks and the inline content written directly in it (tight items).
    Item(Vec<Block>, Vec<Inline>),
    /// A list and its start number (`None`: unordered).
    List(Option<u64>, Vec<Vec<Block>>),
    Para(Vec<Inline>),
    /// A heading: its level, or `None` for the omitted title.
    Heading(Option<u8>, Vec<Inline>),
    Em(Vec<Inline>),
    Strong(Vec<Inline>),
    /// A table row (or the head row) and the number of cells started.
    Row(Vec<Inline>, usize),
    Pre(String),
    Html(String),
}

struct Builder {
    stack: Vec<Frame>,
    title_seen: bool,
    /// Inside an HTML comment that started in an earlier inline HTML event.
    in_comment: bool,
    /// Depth of content that is not body (the frontmatter block).
    skip: usize,
    /// The literal `[^label]: ` of a footnote definition, until its first paragraph takes it.
    footnote: Option<String>,
}

impl Builder {
    fn event(&mut self, event: Event<'_>, source: &str) {
        if self.skip > 0 {
            match event {
                Event::Start(_) => self.skip += 1,
                Event::End(_) => self.skip -= 1,
                _ => {}
            }
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => {
                if let Some(Frame::Pre(s) | Frame::Html(s)) = self.stack.last_mut() {
                    s.push_str(&t);
                } else {
                    self.inline(Inline::Text(t.into_string()));
                }
            }
            Event::Code(t) => self.inline(Inline::Code(t.into_string())),
            Event::Html(t) => {
                if let Some(Frame::Html(s)) = self.stack.last_mut() {
                    s.push_str(&t);
                }
            }
            Event::InlineHtml(t) => {
                let kept = strip_comments(&t, &mut self.in_comment);
                if !kept.is_empty() {
                    self.inline(Inline::Text(kept));
                }
            }
            Event::SoftBreak => self.inline(Inline::Text(" ".to_string())),
            Event::HardBreak => self.inline(Inline::Break),
            Event::Rule => self.block(Block::Para {
                inlines: vec![Inline::Text(source.trim().to_string())],
            }),
            // A footnote reference as written.
            Event::FootnoteReference(t) => self.inline(Inline::Text(format!("[^{t}]"))),
            // Not enabled by the project's options; kept as their text if they ever appear.
            Event::InlineMath(t) | Event::DisplayMath(t) => {
                self.inline(Inline::Text(t.into_string()))
            }
            Event::TaskListMarker(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        let frame = match tag {
            Tag::MetadataBlock(_) => {
                self.skip = 1;
                return;
            }
            Tag::Paragraph => Frame::Para(
                self.footnote
                    .take()
                    .map(|l| vec![Inline::Text(l)])
                    .unwrap_or_default(),
            ),
            Tag::FootnoteDefinition(label) => {
                self.footnote = Some(format!("[^{label}]: "));
                return;
            }
            Tag::Heading { level, .. } => {
                let level = level as u8;
                if level == 1 && !self.title_seen {
                    self.title_seen = true;
                    Frame::Heading(None, Vec::new())
                } else {
                    Frame::Heading(Some(level.clamp(2, 4)), Vec::new())
                }
            }
            Tag::List(start) => Frame::List(start, Vec::new()),
            Tag::Item => Frame::Item(Vec::new(), Vec::new()),
            Tag::Emphasis => Frame::Em(Vec::new()),
            Tag::Strong => Frame::Strong(Vec::new()),
            Tag::TableHead | Tag::TableRow => Frame::Row(Vec::new(), 0),
            Tag::TableCell => {
                if let Some(Frame::Row(inlines, cells)) = self.stack.last_mut() {
                    if *cells > 0 {
                        push_inline(inlines, Inline::Text(" | ".to_string()));
                    }
                    *cells += 1;
                }
                return;
            }
            Tag::CodeBlock(_) => Frame::Pre(String::new()),
            Tag::HtmlBlock => {
                self.in_comment = false;
                Frame::Html(String::new())
            }
            // Containers whose content stays in place: block quotes, tables, links, images
            // (their text is the alt text) and the rest of the tags the options do not enable.
            _ => return,
        };
        self.stack.push(frame);
    }

    fn end(&mut self, tag: TagEnd) {
        if tag == TagEnd::FootnoteDefinition
            && let Some(label) = self.footnote.take()
        {
            // a definition without a paragraph: its label alone
            self.para(vec![Inline::Text(label)]);
        }
        let closes = matches!(
            tag,
            TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::List(_)
                | TagEnd::Item
                | TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::TableHead
                | TagEnd::TableRow
                | TagEnd::CodeBlock
                | TagEnd::HtmlBlock
        );
        if !closes || self.stack.len() < 2 {
            return;
        }
        let Some(frame) = self.stack.pop() else {
            return;
        };
        match frame {
            Frame::Para(inlines) | Frame::Row(inlines, _) => {
                self.para(inlines);
            }
            Frame::Heading(level, inlines) => {
                let inlines = trimmed(inlines);
                if let Some(level) = level
                    && !inlines.is_empty()
                {
                    self.block(Block::Heading { level, inlines });
                }
            }
            Frame::List(start, items) => self.block(Block::List {
                ordered: start.is_some(),
                start,
                items,
            }),
            Frame::Item(mut blocks, inlines) => {
                let inlines = trimmed(inlines);
                if !inlines.is_empty() {
                    blocks.push(Block::Para { inlines });
                }
                if let Some(Frame::List(_, items)) = self.stack.last_mut() {
                    items.push(blocks);
                }
            }
            Frame::Em(inlines) => self.inline(Inline::Em(inlines)),
            Frame::Strong(inlines) => self.inline(Inline::Strong(inlines)),
            Frame::Pre(mut text) => {
                if text.ends_with('\n') {
                    text.pop();
                }
                self.block(Block::Pre { text });
            }
            Frame::Html(text) => {
                let mut in_comment = false;
                let kept = strip_comments(&text, &mut in_comment);
                self.para(vec![Inline::Text(kept)]);
            }
            Frame::Blocks(_) => {}
        }
    }

    /// A paragraph from inline content: trimmed, dropped when empty.
    fn para(&mut self, inlines: Vec<Inline>) {
        let inlines = trimmed(inlines);
        if !inlines.is_empty() {
            self.block(Block::Para { inlines });
        }
    }

    fn inline(&mut self, i: Inline) {
        match self.stack.last_mut() {
            Some(
                Frame::Para(v)
                | Frame::Heading(_, v)
                | Frame::Em(v)
                | Frame::Strong(v)
                | Frame::Row(v, _)
                | Frame::Item(_, v),
            ) => push_inline(v, i),
            Some(Frame::Pre(s) | Frame::Html(s)) => {
                if let Inline::Text(t) | Inline::Code(t) = i {
                    s.push_str(&t);
                }
            }
            // Inline content directly in a container of blocks: its own paragraph.
            Some(Frame::Blocks(_) | Frame::List(..)) | None => {
                self.stack.push(Frame::Para(vec![i]));
            }
        }
    }

    fn block(&mut self, b: Block) {
        match self.stack.last_mut() {
            Some(Frame::Blocks(v)) => v.push(b),
            Some(Frame::Item(blocks, inlines)) => {
                let pending = trimmed(std::mem::take(inlines));
                if !pending.is_empty() {
                    blocks.push(Block::Para { inlines: pending });
                }
                blocks.push(b);
            }
            Some(Frame::List(_, items)) => items.push(vec![b]),
            _ => {
                // A block inside inline content cannot come from the parser; close the inline
                // frames into the nearest block container to keep the content.
                while self.stack.len() > 1
                    && !matches!(
                        self.stack.last(),
                        Some(Frame::Blocks(_) | Frame::Item(..) | Frame::List(..))
                    )
                {
                    if let Some(f) = self.stack.pop() {
                        let inlines = match f {
                            Frame::Para(v)
                            | Frame::Heading(_, v)
                            | Frame::Em(v)
                            | Frame::Strong(v)
                            | Frame::Row(v, _) => v,
                            Frame::Pre(s) | Frame::Html(s) => vec![Inline::Text(s)],
                            _ => Vec::new(),
                        };
                        for i in inlines {
                            self.inline(i);
                        }
                    }
                }
                self.block(b);
            }
        }
    }
}

/// Append `i`, merging adjacent text runs.
fn push_inline(v: &mut Vec<Inline>, i: Inline) {
    if let (Some(Inline::Text(last)), Inline::Text(t)) = (v.last_mut(), &i) {
        last.push_str(t);
        return;
    }
    v.push(i);
}

/// Leading white space of the first text run and trailing white space of the last removed;
/// empty runs dropped.
fn trimmed(mut v: Vec<Inline>) -> Vec<Inline> {
    if let Some(Inline::Text(t)) = v.first_mut() {
        let s = t.trim_start().to_string();
        *t = s;
    }
    if let Some(Inline::Text(t)) = v.last_mut() {
        let s = t.trim_end().to_string();
        *t = s;
    }
    v.retain(|i| !matches!(i, Inline::Text(t) if t.is_empty()));
    v
}

/// `text` without its HTML comments (`<!--` to the next `-->`, or to the end when unclosed).
/// `in_comment` carries an open comment from one piece of text to the next.
fn strip_comments(text: &str, in_comment: &mut bool) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        if *in_comment {
            match rest.find("-->") {
                Some(i) => {
                    rest = &rest[i + 3..];
                    *in_comment = false;
                }
                None => return out,
            }
        } else {
            match rest.find("<!--") {
                Some(i) => {
                    out.push_str(&rest[..i]);
                    rest = &rest[i + 4..];
                    *in_comment = true;
                }
                None => {
                    out.push_str(rest);
                    return out;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_comments_handles_open_and_split_comments() {
        let mut c = false;
        assert_eq!(strip_comments("a<!--x-->b<!--y", &mut c), "ab");
        assert!(c);
        assert_eq!(strip_comments("z-->c", &mut c), "c");
        assert!(!c);
    }

    /// Work (Principle VI): one step per parser event, so doubling the source doubles the work.
    #[test]
    fn body_work_is_linear() {
        let unit = "## H\n\nSome *text* with `code`.\n\n- a\n- b\n\n";
        crate::work::take();
        let _ = blocks(&unit.repeat(200));
        let small = crate::work::take();
        let _ = blocks(&unit.repeat(400));
        let large = crate::work::take();
        assert!(small > 0);
        assert!(large <= small * 2 + 2, "{small} then {large}");
        assert!(large >= small * 2 - 2, "{small} then {large}");
    }
}
