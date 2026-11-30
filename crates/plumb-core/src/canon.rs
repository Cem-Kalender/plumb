//! Canonical token stream and fingerprints (FR-019, FR-020a–d, research R3). Documented for
//! users in docs/canonicalization.md, one fixture pair per rule in `tests/fixtures/canon/`.
//!
//! The body is turned into a token stream from pulldown-cmark events (rules 1–7). A section's
//! fingerprint hashes the tokens inside its byte range (subsections included); the file's
//! fingerprint hashes the canonical frontmatter followed by every body token (rule 9). Tokens
//! are written length-prefixed (rule 8) into BLAKE3, truncated to 128 bits (32 hex chars).

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};

use crate::parse::frontmatter::YamlNode;
use crate::parse::markdown::options;
use crate::parse::markers::{LineClass, plumb_comments};

/// 128-bit truncated BLAKE3 as 32 lowercase hex chars.
fn hex(hash: blake3::Hash) -> String {
    hash.as_bytes()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The source hash of a file (FR-024): BLAKE3 over the normalized content (`\r\n` → `\n`,
/// leading BOM removed — the content the parser sees), markers and frontmatter included.
pub fn source_hash(normalized: &str) -> String {
    hex(blake3::hash(normalized.as_bytes()))
}

/// Token kinds; the byte is hashed in front of each token's length and payload.
const START: u8 = b'S';
const END: u8 = b'E';
const TEXT: u8 = b'T';
const CODE: u8 = b'C';
const HTML: u8 = b'H';
const HARD_BREAK: u8 = b'B';
const RULE: u8 = b'R';
const OTHER: u8 = b'X';

struct Token {
    /// Source offset of the event that produced the token (section membership).
    offset: usize,
    kind: u8,
    payload: String,
}

fn put(h: &mut blake3::Hasher, kind: u8, payload: &[u8]) {
    h.update(&[kind]);
    h.update(&(payload.len() as u64).to_le_bytes());
    h.update(payload);
}

/// Markdown whitespace (rule 2). Other Unicode spaces (e.g. NBSP) are content.
fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Collapse every whitespace run to one space (rule 2); leading/trailing single spaces stay
/// until a block boundary trims them.
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if is_ws(c) {
            ws = true;
        } else {
            if ws {
                out.push(' ');
                ws = false;
            }
            out.push(c);
        }
    }
    if ws {
        out.push(' ');
    }
    out
}

/// HTML without plumb markers (rule 1, FR-020d), each line trimmed and blank lines dropped.
/// Malformed plumb comments stay: they are not markers, and validation reports them.
fn strip_markers(html: &str) -> String {
    let mut kept = String::with_capacity(html.len());
    let mut pos = 0;
    for c in plumb_comments(html) {
        if let LineClass::Marker(_) = c.class {
            kept.push_str(&html[pos..c.range.start]);
            pos = c.range.end;
        }
    }
    kept.push_str(&html[pos..]);
    kept.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// What an open tag means for the stream.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Item,
    /// A paragraph directly inside a list item: no token (rule 3), but a block boundary.
    DroppedParagraph,
    Block,
    Inline,
}

struct Stream {
    tokens: Vec<Token>,
    text: String,
    text_offset: usize,
    /// Trim the start of the next text: it follows a block start (rule 2).
    trim_start: bool,
    open: Vec<Open>,
    in_code_block: bool,
    html: Option<(usize, String)>,
}

impl Stream {
    fn push(&mut self, offset: usize, kind: u8, payload: String) {
        crate::work::step(1);
        self.tokens.push(Token {
            offset,
            kind,
            payload,
        });
    }

    fn flush(&mut self) {
        if self.text.is_empty() {
            return;
        }
        let raw = std::mem::take(&mut self.text);
        let mut t = collapse(&raw);
        if self.trim_start {
            t = t.trim_start_matches(' ').to_string();
        }
        if !t.is_empty() {
            self.trim_start = false;
            self.push(self.text_offset, TEXT, t);
        }
    }

    fn add_text(&mut self, offset: usize, t: &str) {
        if self.text.is_empty() {
            self.text_offset = offset;
        }
        self.text.push_str(t);
    }

    /// A block boundary: flush and trim the trailing space of the last text token.
    fn block_boundary(&mut self) {
        self.flush();
        if let Some(last) = self.tokens.last_mut()
            && last.kind == TEXT
        {
            let trimmed = last.payload.trim_end_matches(' ').len();
            last.payload.truncate(trimmed);
            if last.payload.is_empty() {
                self.tokens.pop();
            }
        }
        self.trim_start = true;
    }
}

/// Semantic name of a tag (rule 4: only semantic attributes), and whether it is a block.
fn start_name(tag: &Tag<'_>) -> (String, bool) {
    match tag {
        Tag::Paragraph => ("p".into(), true),
        Tag::Heading { level, .. } => (format!("h{}", *level as u8), true),
        Tag::BlockQuote(kind) => (format!("quote:{kind:?}"), true),
        Tag::CodeBlock(CodeBlockKind::Fenced(info)) => (format!("code:{info}"), true),
        Tag::CodeBlock(CodeBlockKind::Indented) => ("code:".into(), true),
        Tag::HtmlBlock => ("html".into(), true),
        Tag::List(Some(start)) => (format!("ol:{start}"), true),
        Tag::List(None) => ("ul".into(), true),
        Tag::Item => ("li".into(), true),
        Tag::Table(aligns) => (format!("table:{aligns:?}"), true),
        Tag::TableHead => ("thead".into(), true),
        Tag::TableRow => ("tr".into(), true),
        Tag::TableCell => ("td".into(), true),
        Tag::Emphasis => ("em".into(), false),
        Tag::Strong => ("strong".into(), false),
        Tag::Strikethrough => ("del".into(), false),
        Tag::Superscript => ("sup".into(), false),
        Tag::Subscript => ("sub".into(), false),
        Tag::Link {
            dest_url, title, ..
        } => (format!("a:{dest_url}\u{0}{title}"), false),
        Tag::Image {
            dest_url, title, ..
        } => (format!("img:{dest_url}\u{0}{title}"), false),
        // Anything else is content (FR-020c): its full description is kept.
        other => (format!("{other:?}"), true),
    }
}

fn end_name(tag: &TagEnd) -> String {
    match tag {
        TagEnd::Paragraph => "p".into(),
        TagEnd::Heading(level) => format!("h{}", *level as u8),
        TagEnd::BlockQuote(kind) => format!("quote:{kind:?}"),
        TagEnd::CodeBlock => "code".into(),
        TagEnd::HtmlBlock => "html".into(),
        TagEnd::List(ordered) => (if *ordered { "ol" } else { "ul" }).into(),
        TagEnd::Item => "li".into(),
        TagEnd::Table => "table".into(),
        TagEnd::TableHead => "thead".into(),
        TagEnd::TableRow => "tr".into(),
        TagEnd::TableCell => "td".into(),
        TagEnd::Emphasis => "em".into(),
        TagEnd::Strong => "strong".into(),
        TagEnd::Strikethrough => "del".into(),
        TagEnd::Superscript => "sup".into(),
        TagEnd::Subscript => "sub".into(),
        TagEnd::Link => "a".into(),
        TagEnd::Image => "img".into(),
        other => format!("{other:?}"),
    }
}

/// The canonical token stream of the markdown body (rules 1–7). The frontmatter block is
/// skipped here; it enters the file fingerprint through [`frontmatter_tokens`].
fn body_tokens(content: &str) -> Vec<Token> {
    let mut s = Stream {
        tokens: Vec::new(),
        text: String::new(),
        text_offset: 0,
        trim_start: true,
        open: Vec::new(),
        in_code_block: false,
        html: None,
    };
    let mut in_metadata = false;
    for (event, range) in Parser::new_ext(content, options()).into_offset_iter() {
        if in_metadata {
            if let Event::End(TagEnd::MetadataBlock(_)) = event {
                in_metadata = false;
            }
            continue;
        }
        if let Some((offset, html)) = s.html.as_mut() {
            match event {
                Event::Html(t) | Event::Text(t) => html.push_str(&t),
                Event::End(TagEnd::HtmlBlock) => {
                    let (offset, html) = (*offset, std::mem::take(html));
                    s.html = None;
                    let kept = strip_markers(&html);
                    if !kept.is_empty() {
                        s.push(offset, HTML, kept);
                    }
                    s.trim_start = true;
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::MetadataBlock(_)) => in_metadata = true,
            Event::Start(Tag::HtmlBlock) => {
                s.block_boundary();
                s.html = Some((range.start, String::new()));
            }
            Event::Start(Tag::Paragraph) if s.open.last() == Some(&Open::Item) => {
                s.block_boundary();
                s.open.push(Open::DroppedParagraph);
            }
            Event::Start(tag) => {
                let (name, block) = start_name(&tag);
                if block {
                    s.block_boundary();
                } else {
                    s.flush();
                }
                if let Tag::CodeBlock(_) = tag {
                    s.in_code_block = true;
                }
                s.push(range.start, START, name);
                s.open.push(match tag {
                    Tag::Item => Open::Item,
                    _ if block => Open::Block,
                    _ => Open::Inline,
                });
                if block {
                    s.trim_start = true;
                }
            }
            Event::End(tag) => {
                let open = s.open.pop();
                if open == Some(Open::DroppedParagraph) {
                    s.block_boundary();
                    continue;
                }
                if s.in_code_block {
                    // Code block text is byte-exact (rule 5).
                    let code = std::mem::take(&mut s.text);
                    if !code.is_empty() {
                        s.push(s.text_offset, CODE, code);
                    }
                    s.in_code_block = false;
                } else if open == Some(Open::Inline) {
                    s.flush();
                } else {
                    s.block_boundary();
                }
                s.push(range.start, END, end_name(&tag));
            }
            Event::Text(t) => s.add_text(range.start, &t),
            Event::SoftBreak => s.add_text(range.start, " "),
            Event::Code(t) => {
                s.flush();
                s.push(range.start, CODE, t.into_string());
            }
            Event::InlineHtml(t) | Event::Html(t) => {
                let kept = strip_markers(&t);
                if !kept.is_empty() {
                    s.flush();
                    s.push(range.start, HTML, kept);
                }
            }
            Event::HardBreak => {
                s.flush();
                s.push(range.start, HARD_BREAK, String::new());
            }
            Event::Rule => {
                s.block_boundary();
                s.push(range.start, RULE, String::new());
            }
            other => {
                s.flush();
                s.push(range.start, OTHER, format!("{other:?}"));
            }
        }
    }
    s.block_boundary();
    s.tokens
}

/// Canonical frontmatter (rule 9): keys sorted, `id` and `refs` removed at the top level
/// (FR-020d), values as parsed (quoting style is formatting, FR-020c).
fn frontmatter_tokens(h: &mut blake3::Hasher, node: &YamlNode, top: bool) {
    match node {
        YamlNode::Scalar { value, .. } => put(h, b'v', value.as_bytes()),
        YamlNode::Null { .. } => put(h, b'n', b""),
        YamlNode::Seq { items, .. } => {
            put(h, b'l', &(items.len() as u64).to_le_bytes());
            for i in items {
                frontmatter_tokens(h, i, false);
            }
        }
        YamlNode::Map { entries, .. } => {
            let mut kept: Vec<_> = entries
                .iter()
                .filter(|e| !(top && (e.key == "id" || e.key == "refs")))
                .collect();
            kept.sort_by(|a, b| a.key.cmp(&b.key));
            put(h, b'm', &(kept.len() as u64).to_le_bytes());
            for e in kept {
                put(h, b'k', e.key.as_bytes());
                frontmatter_tokens(h, &e.value, false);
            }
        }
    }
}

/// The frontmatter as the file fingerprint sees it.
pub enum FrontmatterInput<'a> {
    /// No frontmatter block.
    None,
    /// A block that parsed.
    Parsed(&'a YamlNode),
    /// A block that did not parse: its raw text is content (when in doubt, content; FR-020c).
    Raw(&'a str),
}

/// The stream index where a range starting (or ending) at source offset `x` is cut: the first
/// token that is not an end token and whose offset is `x` or more (the stream length if none).
///
/// A range's tokens are the contiguous run between its two cuts. Every token but an end token
/// is pushed in source order, so their offsets never decrease; an end token carries its
/// element's start, which lies before the row, item or paragraph tokens it follows, so the
/// offsets of the whole stream are not monotone inside a table or list (an entry range starts
/// or ends there). The search therefore orders each token by the offset of the last non-end
/// token at or before it, which is monotone: a binary search whose probe steps back over a run
/// of end tokens (at most the nesting depth). Where the whole stream is ordered at `x`, as at
/// every section boundary (a top-level heading), the cut is the first token with offset `x` or
/// more, as before 007, so section fingerprints are unchanged.
fn boundary(tokens: &[Token], x: usize) -> usize {
    let key = |mut i: usize| loop {
        if tokens[i].kind != END {
            return tokens[i].offset;
        }
        if i == 0 {
            return 0;
        }
        i -= 1;
    };
    let (mut lo, mut hi) = (0, tokens.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if key(mid) < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// File and section fingerprints of one document. `sections` are the sections' byte ranges;
/// the result has one fingerprint per range, in the same order. Work is linear in the token
/// count times the section nesting depth.
pub fn fingerprints(
    content: &str,
    frontmatter: FrontmatterInput<'_>,
    sections: &[Range<usize>],
    managed: Option<&Range<usize>>,
) -> (String, Vec<String>) {
    let mut tokens = body_tokens(content);
    // 006 research R1 (FR-002): plumb's managed block is not content; its tokens are dropped by
    // offset, so the offsets of the others (and the section split) are unchanged.
    if let Some(m) = managed {
        tokens.retain(|t| !m.contains(&t.offset));
    }
    let hash = |slice: &[Token], h: &mut blake3::Hasher| {
        for t in slice {
            crate::work::step(1);
            put(h, t.kind, t.payload.as_bytes());
        }
    };
    let mut file = blake3::Hasher::new();
    match frontmatter {
        FrontmatterInput::None => put(&mut file, b'Z', b""),
        FrontmatterInput::Parsed(node) => {
            put(&mut file, b'F', b"");
            frontmatter_tokens(&mut file, node, true);
        }
        FrontmatterInput::Raw(text) => put(&mut file, b'R', text.as_bytes()),
    }
    put(&mut file, b'|', b"");
    hash(&tokens, &mut file);
    let section_fps = sections
        .iter()
        .map(|r| {
            let lo = boundary(&tokens, r.start);
            let hi = boundary(&tokens, r.end).max(lo);
            let mut h = blake3::Hasher::new();
            hash(&tokens[lo..hi], &mut h);
            hex(h.finalize())
        })
        .collect();
    (hex(file.finalize()), section_fps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(s: &str) -> Vec<(char, String)> {
        body_tokens(s)
            .into_iter()
            .map(|t| (t.kind as char, t.payload))
            .collect()
    }

    #[test]
    fn whitespace_and_reflow() {
        assert_eq!(
            stream("a  b\nc \n"),
            [
                ('S', "p".to_string()),
                ('T', "a b c".to_string()),
                ('E', "p".to_string())
            ]
        );
        // Inline boundaries keep their single spaces: `a *b*` differs from `a*b*`.
        assert_ne!(stream("a *b*\n"), stream("a*b*\n"));
    }

    #[test]
    fn tight_and_loose_lists() {
        assert_eq!(stream("- a\n- b\n"), stream("- a\n\n- b\n"));
        // Two paragraphs in one item stay two text tokens.
        assert_ne!(stream("- a\n\n  b\n"), stream("- a b\n"));
    }

    #[test]
    fn markers_are_dropped() {
        assert_eq!(
            stream("## A\n<!-- plumb:anchor a -->\n\nx\n"),
            stream("## A\n\nx\n")
        );
        assert_eq!(stream("x <!-- plumb:anchor a --> y\n"), stream("x y\n"));
        assert_ne!(stream("<!-- other -->\n"), stream(""));
    }

    #[test]
    fn source_hash_is_32_hex() {
        let h = source_hash("abc");
        assert_eq!(h.len(), 32);
        assert!(
            h.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_ne!(h, source_hash("abd"));
    }

    /// Fingerprinting work is linear: 4× the sections costs at most 6× the tokens hashed.
    #[test]
    fn fingerprint_work_is_linear() {
        let doc = |n: usize| {
            let mut s = String::new();
            let mut ranges = Vec::new();
            for i in 0..n {
                let start = s.len();
                s.push_str(&format!(
                    "## S{i}\n<!-- plumb:anchor s{i} -->\n\nText {i}.\n\n### T{i}\n\nMore.\n\n"
                ));
                ranges.push(start..s.len());
            }
            (s, ranges)
        };
        let measure = |n| {
            let (s, r) = doc(n);
            crate::work::take();
            fingerprints(&s, FrontmatterInput::None, &r, None);
            crate::work::take()
        };
        let (small, large) = (measure(500), measure(2000));
        assert!(small > 0 && large <= small * 6, "{small} → {large}");
    }
}
