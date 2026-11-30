//! 003 T007: text blocks (data-model.md `TextBlock`, research R1). Every expected block text,
//! owner, line and column is written by hand from the inputs below.

use plumb_core::model::RelPath;
use plumb_core::parse::{Document, parse_document};
use plumb_core::schema::parse_schema;

fn doc(text: &str) -> Document {
    let schema = parse_schema(include_str!("../../../examples/schema/plumb.toml")).unwrap();
    parse_document(
        &RelPath::new("rules/blocks.md").unwrap(),
        &plumb_core::normalize(text),
        &schema,
    )
}

fn texts(d: &Document) -> Vec<&str> {
    d.text_blocks.iter().map(|b| b.text.as_str()).collect()
}

/// 1-based line and column (Unicode scalar values) of a source byte offset.
fn line_col(src: &str, at: usize) -> (u32, u32) {
    let before = &src[..at];
    let line = before.matches('\n').count() as u32 + 1;
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, src[start..at].chars().count() as u32 + 1)
}

/// The line and column where `needle` (searched in the block text) starts in the source.
fn locate(d: &Document, src: &str, block: usize, needle: &str) -> (u32, u32) {
    let b = &d.text_blocks[block];
    let pos = b
        .text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} in {:?}", b.text));
    let at = b.source_offset(pos);
    assert!(
        src[at..].starts_with(needle),
        "{needle}: maps to {:?}",
        &src[at..]
    );
    line_col(src, at)
}

const EXCLUSIONS: &str = "---
id: rule-a
type: rule
title: T
---

# Head `code` text

Para with `span` and <span>html</span> and <!-- note --> and [link text](https://x.example/dest) and ![alt text](img.png) and <https://auto.example> end.

```text
fenced rule-x
```

    indented rule-y

<div>
raw html block
</div>

<!-- plumb:anchor stray -->

- item one
- item *two*

| A | B |
|---|---|
| c | d |
";

/// Code spans, fenced and indented code, HTML comments, raw HTML, link and image destinations,
/// autolinks and frontmatter produce no text; link text, headings, list items and table cells
/// do. Each excluded inline element is one boundary character; each table cell ends with one.
#[test]
fn excluded_positions_produce_no_text() {
    let d = doc(EXCLUSIONS);
    assert_eq!(
        texts(&d),
        [
            "Head \u{0} text",
            "Para with \u{0} and \u{0}html\u{0} and \u{0} and link text and \u{0} and \u{0} end.",
            "item one",
            "item two",
            "A\u{0}B\u{0}",
            "c\u{0}d\u{0}",
        ]
    );
    for b in &d.text_blocks {
        for gone in [
            "rule-x",
            "rule-y",
            "raw html",
            "id:",
            "alt text",
            "auto.example",
            "dest",
            "stray",
            "note",
        ] {
            assert!(!b.text.contains(gone), "{gone} in {:?}", b.text);
        }
    }
}

#[test]
fn link_destinations_and_nesting() {
    let src = "---
id: rule-l
type: rule
title: T
---

[x](rule-dest) and [y][ref] and [rule-z](<rule-w>)

[ref]: rule-ref

> quoted rule-q

- a
  - b
- c
";
    let d = doc(src);
    assert_eq!(
        texts(&d),
        ["x and y and rule-z", "quoted rule-q", "a", "b", "c"]
    );
}

const BREAKS: &str = "---
id: rule-b
type: rule
title: T
---

First line
second **grace** period ends
here &amp; rule-x now.

Ünïcödé → rule-y.
";

/// Soft and hard breaks become one space, text split by emphasis is joined, and every offset
/// maps back to its exact line and 1-based column in Unicode scalar values.
#[test]
fn breaks_emphasis_and_offsets() {
    let d = doc(BREAKS);
    let src = plumb_core::normalize(BREAKS);
    assert_eq!(
        texts(&d),
        [
            "First line second grace period ends here & rule-x now.",
            "Ünïcödé → rule-y."
        ]
    );
    assert_eq!(locate(&d, &src, 0, "First"), (7, 1));
    assert_eq!(locate(&d, &src, 0, "second"), (8, 1));
    assert_eq!(locate(&d, &src, 0, "grace"), (8, 10));
    assert_eq!(locate(&d, &src, 0, "period"), (8, 18));
    assert_eq!(locate(&d, &src, 0, "here"), (9, 1));
    assert_eq!(locate(&d, &src, 0, "rule-x"), (9, 12));
    assert_eq!(locate(&d, &src, 1, "rule-y"), (11, 11));
    // The decoded entity maps to where the entity starts.
    let b = &d.text_blocks[0];
    let amp = b.text.find('&').unwrap();
    assert_eq!(line_col(&src, b.source_offset(amp)), (9, 6));
}

const OWNERS: &str = "---
id: rule-c
type: rule
title: T
---

# Title

Intro.

## One
<!-- plumb:anchor one -->

In one.

### Sub without anchor

In sub.

### Inner
<!-- plumb:anchor inner -->

In inner.

## Two

In two.
";

/// The owner is the innermost anchored section containing the block, else the file; a section
/// without an anchor belongs to the enclosing anchored section.
#[test]
fn owner_is_the_innermost_anchored_section_or_the_file() {
    let d = doc(OWNERS);
    let got: Vec<(&str, Option<&str>)> = d
        .text_blocks
        .iter()
        .map(|b| {
            (
                b.text.as_str(),
                b.owner.map(|i| d.sections[i].anchor.as_str()),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("Title", None),
            ("Intro.", None),
            ("One", Some("one")),
            ("In one.", Some("one")),
            ("Sub without anchor", Some("one")),
            ("In sub.", Some("one")),
            ("Inner", Some("inner")),
            ("In inner.", Some("inner")),
            ("Two", None),
            ("In two.", None),
        ]
    );
}

const EMPHASIS: &str = "---
id: rule-e
type: rule
title: T
---

## Emphasis lines

*RFC-12 · accepted*

_RFC-12 · accepted_

**RFC-12** · accepted

***RFC-12 · accepted***

*`RFC-12` · accepted*

*[RFC-12](#rfc-12) · accepted*

*RFC-12 · accepted*
Decision text.

See *RFC-12*

[*RFC-12*](#x)

*Status: RFC-12*

*RFC-12a*

*RFC*-12

*a* then *b*

   *RFC-3 · indented*

> *RFC-12 · quoted*

- *RFC-12 · listed*

| *RFC-12* | row |
|----------|-----|
| *RFC-13* | row |
";

/// 007 T016 (data-model.md `TextBlock.lead_emphasis`, contracts/syntax.md "Emphasis-line
/// definitions"): the block-text range of a paragraph's leading (outermost) emphasis or strong
/// emphasis; `None` when anything else comes first, and for headings, rows and list items.
#[test]
fn lead_emphasis_of_paragraphs() {
    let d = doc(EMPHASIS);
    let got: Vec<(&str, Option<&str>, bool)> = d
        .text_blocks
        .iter()
        .map(|b| {
            (
                b.text.as_str(),
                b.lead_emphasis
                    .as_ref()
                    .map(|r| &b.text[r.start as usize..r.end as usize]),
                b.top_level,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("Emphasis lines", None, true),
            ("RFC-12 · accepted", Some("RFC-12 · accepted"), true),
            ("RFC-12 · accepted", Some("RFC-12 · accepted"), true),
            ("RFC-12 · accepted", Some("RFC-12"), true),
            ("RFC-12 · accepted", Some("RFC-12 · accepted"), true),
            ("\0 · accepted", Some("\0 · accepted"), true),
            ("RFC-12 · accepted", Some("RFC-12 · accepted"), true),
            (
                "RFC-12 · accepted Decision text.",
                Some("RFC-12 · accepted"),
                true
            ),
            ("See RFC-12", None, true),
            ("RFC-12", None, true),
            ("Status: RFC-12", Some("Status: RFC-12"), true),
            ("RFC-12a", Some("RFC-12a"), true),
            ("RFC-12", Some("RFC"), true),
            ("a then b", Some("a"), true),
            ("RFC-3 · indented", Some("RFC-3 · indented"), true),
            // A blockquote paragraph records its emphasis; the recognizer ignores it (not
            // top-level).
            ("RFC-12 · quoted", Some("RFC-12 · quoted"), false),
            ("RFC-12 · listed", None, true),
            ("RFC-12\0row\0", None, true),
            ("RFC-13\0row\0", None, true),
        ]
    );
    // Offsets are unchanged by the emphasis: the key maps to its source position.
    let src = plumb_core::normalize(EMPHASIS);
    assert_eq!(locate(&d, &src, 1, "RFC-12"), (9, 2));
    assert_eq!(locate(&d, &src, 4, "RFC-12"), (15, 4));
}

const TITLES: &str = "---
id: rule-t
type: rule
title: T
---

## Title lines

**Records are kept for seven years.**
*RFC-12 · accepted*

**Retention rules** (who may delete what)
*RFC-13 · accepted*

***Bold italic title***
**RFC-14**

__Underscored title__  
_RFC-15 · hard break_

**Title with `code`**
*`RFC-16` · accepted*

**Three lines**
Plain second line.
*RFC-17 · third line*

Plain first line.
*RFC-18 · second line*

*Italic title*
*RFC-19 · second line*

**Title**
See *RFC-20*

**Broken
title**
*RFC-21*

**Title** [link
text](#x)
*RFC-22*

**Title**
[*RFC-23*](#x)

> **Quoted title**
> *RFC-24*

**Title** `code
span`
*RFC-25*

**Title** <span
class=\"x\">y</span>
*RFC-26*

**Title** <!-- a
b -->
*RFC-27*

**Title `code
span`**
*RFC-28*

**Title** `one-line code` <!-- one-line comment -->
*RFC-29*

**Title** [x](
/u)
*RFC-30*

**Title** [x](/u \"a
b\")
*RFC-31*

**Title [x](
/u)**
*RFC-32*

**Title** ![x](
/u.png)
*RFC-33*

**Title** [x][
r]
*RFC-34*

[r]: /u

  **Indented title** [x](/u)
*RFC-35*
";

/// 0.1.4 (007 FR-010 (b) rule 2, contracts/syntax.md "Emphasis-line definitions"): the
/// block-text range of the second line's leading emphasis when the first line starts with
/// strong emphasis (a title); `None` for every other block.
#[test]
fn title_emphasis_of_paragraphs() {
    let d = doc(TITLES);
    let got: Vec<(&str, Option<&str>)> = d
        .text_blocks
        .iter()
        .map(|b| {
            (
                b.text.as_str(),
                b.title_emphasis
                    .as_ref()
                    .map(|r| &b.text[r.start as usize..r.end as usize]),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("Title lines", None),
            (
                "Records are kept for seven years. RFC-12 · accepted",
                Some("RFC-12 · accepted")
            ),
            (
                "Retention rules (who may delete what) RFC-13 · accepted",
                Some("RFC-13 · accepted")
            ),
            ("Bold italic title RFC-14", Some("RFC-14")),
            (
                "Underscored title RFC-15 · hard break",
                Some("RFC-15 · hard break")
            ),
            ("Title with \0 \0 · accepted", Some("\0 · accepted")),
            ("Three lines Plain second line. RFC-17 · third line", None),
            ("Plain first line. RFC-18 · second line", None),
            ("Italic title RFC-19 · second line", None),
            ("Title See RFC-20", None),
            ("Broken title RFC-21", None),
            ("Title link text RFC-22", None),
            ("Title RFC-23", None),
            ("Quoted title RFC-24", Some("RFC-24")),
            // 0.1.4 review: a line ending inside one inline event (a multi-line code span,
            // inline HTML, a comment) on the first line or in the title: the key is on line 3.
            ("Title \0 RFC-25", None),
            ("Title \0y\0 RFC-26", None),
            ("Title \0 RFC-27", None),
            ("Title \0 RFC-28", None),
            ("Title \0 \0 RFC-29", Some("RFC-29")),
            // Round 2: a link or image whose destination, title or label spans a line ending.
            ("Title x RFC-30", None),
            ("Title x RFC-31", None),
            ("Title x RFC-32", None),
            ("Title \0 RFC-33", None),
            ("Title x RFC-34", None),
            // An indented paragraph with a one-line link: leading spaces are no line ending.
            ("Indented title x RFC-35", Some("RFC-35")),
        ]
    );
    // The key maps to its source position on the second line.
    let src = plumb_core::normalize(TITLES);
    assert_eq!(locate(&d, &src, 1, "RFC-12"), (10, 2));
    assert_eq!(locate(&d, &src, 2, "RFC-13"), (13, 2));
    // `title_line_end`: the end of the second physical line (round 3).
    let b = &d.text_blocks[1];
    assert!(src[..b.title_line_end].ends_with("\n*RFC-12 · accepted*"));
    assert_eq!(&src[b.title_line_end..b.title_line_end + 1], "\n");
}

/// 0.1.4 review round 2: with CRLF line endings, a link destination spanning a line on the first
/// line still cancels the title-line rule, and a plain title line still defines.
#[test]
fn title_emphasis_with_crlf() {
    let src = "---\r\nid: rule-t\r\ntype: rule\r\ntitle: T\r\n---\r\n\r\n**Title** [x](\r\n/u)\r\n*RFC-30*\r\n\r\n**Title**\r\n*RFC-31*\r\n";
    let d = doc(src);
    let got: Vec<Option<&str>> = d
        .text_blocks
        .iter()
        .map(|b| {
            b.title_emphasis
                .as_ref()
                .map(|r| &b.text[r.start as usize..r.end as usize])
        })
        .collect();
    assert_eq!(got, [None, Some("RFC-31")]);
}
