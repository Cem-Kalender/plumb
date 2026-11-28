//! Marker grammar (contracts/markers.md):
//!
//! ```text
//! marker  = "<!--" ws "plumb:" keyword ws1 argument ws "-->"
//! keyword = "anchor" | "mention" | ref-type-name   ; [a-z0-9]+ ( "-" [a-z0-9]+ )*
//! ```
//!
//! `mention` (003, contracts/syntax.md) is reserved like `anchor`: its argument must be an
//! address (`doc-id ["#" anchor-id]`), else the comment is malformed.
//!
//! Detection works on HTML comments, not lines: every comment whose content (after trimming
//! whitespace, including newlines) starts with `plumb:` is a *plumb comment*. A plumb comment
//! is a valid marker only if it is closed, on a single line, alone on that line (apart from
//! whitespace) and grammatical; otherwise it is `marker.malformed` (FR-007e). The argument is
//! kept raw: anchor format and reference-target grammar are checked by validation.

use std::ops::Range;

use crate::model::is_slug;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Anchor(String),
    Ref {
        ref_type: String,
        target: String,
    },
    /// 003 mention marker: the address as written (grammatical; whether it resolves is a
    /// question for the mention rules, never a finding).
    Mention(String),
}

/// The verdict on one plumb comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineClass {
    /// Not a plumb comment (ordinary content).
    NotPlumb,
    /// A complete, single-line marker alone on its line.
    Marker(MarkerKind),
    /// A plumb comment that is not exactly one well-formed marker on its own line.
    Malformed(String),
}

/// A plumb comment found in a piece of HTML: its byte range within that text and verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlumbComment {
    pub range: Range<usize>,
    pub class: LineClass,
}

/// All HTML comments in `text` as (range, inner content, closed). CommonMark's empty forms
/// `<!-->` and `<!--->` are comments too.
fn comments(text: &str) -> Vec<(Range<usize>, &str, bool)> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = text[pos..].find("<!--").map(|i| pos + i) {
        let rest = &text[i..];
        if rest.starts_with("<!-->") {
            out.push((i..i + 5, "", true));
            pos = i + 5;
        } else if rest.starts_with("<!--->") {
            out.push((i..i + 6, "", true));
            pos = i + 6;
        } else if let Some(j) = text[i + 4..].find("-->").map(|j| i + 4 + j) {
            out.push((i..j + 3, &text[i + 4..j], true));
            pos = j + 3;
        } else {
            out.push((i..text.len(), &text[i + 4..], false));
            break;
        }
    }
    out
}

/// The comment content with container prefixes removed from continuation lines: inside a
/// blockquote or list item the raw source of a multi-line comment keeps `> ` markers and
/// indentation on its continuation lines (inline HTML events are raw source slices).
fn strip_container_prefixes(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    for (i, line) in inner.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
            out.push_str(line.trim_start_matches(|c: char| c == '>' || c.is_whitespace()));
        } else {
            out.push_str(line);
        }
    }
    out
}

/// Every plumb comment in `text` (an HTML block's text or an inline HTML event), with its
/// verdict. Comments that do not start with `plumb:` — after trimming whitespace and container
/// prefixes — are ignored (ordinary content).
pub fn plumb_comments(text: &str) -> Vec<PlumbComment> {
    comments(text)
        .into_iter()
        .filter(|(_, inner, _)| {
            strip_container_prefixes(inner)
                .trim_start()
                .starts_with("plumb:")
        })
        .map(|(range, inner, closed)| {
            let class = if !closed {
                LineClass::Malformed("the comment is never closed with `-->`".into())
            } else if inner.contains('\n') {
                LineClass::Malformed("a marker must be on a single line".into())
            } else {
                let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                let line_end = text[range.end..]
                    .find('\n')
                    .map_or(text.len(), |i| range.end + i);
                if !text[line_start..range.start].trim().is_empty()
                    || !text[range.end..line_end].trim().is_empty()
                {
                    LineClass::Malformed("a marker must be the only content on its line".into())
                } else {
                    parse_inner(inner)
                }
            };
            PlumbComment { range, class }
        })
        .collect()
}

/// What a closed plumb comment that is malformed only by its placement or layout (several on
/// a line, other content on its line, spread over lines) would declare on its own: its anchor or
/// reference, else `None` (002 FR-038: such a declaration is missing from the graph).
pub fn intended_marker(raw: &str) -> Option<MarkerKind> {
    let inner = raw.strip_prefix("<!--")?.strip_suffix("-->")?;
    match parse_inner(&strip_container_prefixes(inner)) {
        LineClass::Marker(kind) => Some(kind),
        _ => None,
    }
}

/// Parse the content between `<!--` and `-->` of a single-line plumb comment.
fn parse_inner(inner: &str) -> LineClass {
    let Some(rest) = inner.trim().strip_prefix("plumb:") else {
        return LineClass::NotPlumb;
    };
    if rest.starts_with(char::is_whitespace) || rest.is_empty() {
        return LineClass::Malformed("`plumb:` must be followed directly by a keyword".into());
    }
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    match tokens.as_slice() {
        [keyword, argument] => {
            if !is_slug(keyword) {
                return LineClass::Malformed(format!(
                    "keyword `{keyword}` must match [a-z0-9]+(-[a-z0-9]+)*"
                ));
            }
            if *keyword == "anchor" {
                LineClass::Marker(MarkerKind::Anchor((*argument).to_string()))
            } else if *keyword == "mention" {
                if crate::model::Address::parse(argument).is_some() {
                    LineClass::Marker(MarkerKind::Mention((*argument).to_string()))
                } else {
                    LineClass::Malformed(format!(
                        "a mention marker names `<doc-id>` or `<doc-id>#<anchor-id>`, not `{argument}`"
                    ))
                }
            } else {
                LineClass::Marker(MarkerKind::Ref {
                    ref_type: (*keyword).to_string(),
                    target: (*argument).to_string(),
                })
            }
        }
        [_] => LineClass::Malformed("a marker needs a keyword and one argument".into()),
        _ => LineClass::Malformed("a marker takes exactly one argument".into()),
    }
}

/// Classify one line: the verdict of its single plumb comment, `NotPlumb` if it has none, or
/// `Malformed` if it has several. Convenience for tests and callers that hold one line.
pub fn classify_line(line: &str) -> LineClass {
    let found = plumb_comments(line);
    match found.as_slice() {
        [] => LineClass::NotPlumb,
        [one] => one.class.clone(),
        _ => LineClass::Malformed("a marker must be the only content on its line".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(a: &str) -> LineClass {
        LineClass::Marker(MarkerKind::Anchor(a.into()))
    }

    #[test]
    fn whitespace_insensitive() {
        assert_eq!(
            classify_line("<!-- plumb:anchor grace-period -->"),
            anchor("grace-period")
        );
        assert_eq!(classify_line("  <!--plumb:anchor  x-->  "), anchor("x"));
        assert_eq!(
            classify_line("<!-- plumb:requires rule-a#b -->"),
            LineClass::Marker(MarkerKind::Ref {
                ref_type: "requires".into(),
                target: "rule-a#b".into()
            })
        );
    }

    #[test]
    fn mention_keyword() {
        assert_eq!(
            classify_line("<!-- plumb:mention rule-a#b -->"),
            LineClass::Marker(MarkerKind::Mention("rule-a#b".into()))
        );
        for bad in [
            "<!-- plumb:mention -->",
            "<!-- plumb:mention Rule-a -->",
            "<!-- plumb:mention rule-a#b#c -->",
            "<!-- plumb:mention rule-a rule-b -->",
        ] {
            assert!(
                matches!(classify_line(bad), LineClass::Malformed(_)),
                "{bad}"
            );
        }
    }

    #[test]
    fn unknown_but_grammatical_keyword_is_a_marker() {
        assert!(matches!(
            classify_line("<!-- plumb:needz rule-a -->"),
            LineClass::Marker(_)
        ));
    }

    #[test]
    fn malformed_cases() {
        for line in [
            "<!-- plumb:requires -->",
            "<!-- plumb:requires a b -->",
            "<!-- plumb: anchor x -->",
            "<!-- plumb:Anchor x -->",
            "<!-- plumb:anchor x --> trailing text",
            "text <!-- plumb:anchor x -->",
            "<!-- plumb:anchor x",
            "<!-- x --> <!-- plumb:anchor y -->",
            "<!-- plumb:anchor a --><!-- plumb:anchor b -->",
        ] {
            assert!(
                matches!(classify_line(line), LineClass::Malformed(_)),
                "{line}"
            );
        }
    }

    #[test]
    fn multi_line_plumb_comments_are_malformed() {
        for text in [
            "<!--\nplumb:requires rule-b\n-->\n",
            "<!--\n  plumb:anchor c -->\n",
            "<!-- plumb:anchor x\n-->\n",
            "<div>\n<!--\n  plumb:anchor c -->\n</div>\n",
        ] {
            let found = plumb_comments(text);
            assert_eq!(found.len(), 1, "{text:?}");
            assert!(
                matches!(found[0].class, LineClass::Malformed(_)),
                "{text:?}"
            );
        }
    }

    #[test]
    fn container_prefixes_on_continuation_lines() {
        for text in [
            "<!--\n> plumb:anchor x1 -->",
            "<!--\n>   plumb:anchor x4 -->",
            "<!--\n> > plumb:anchor x5\n> > -->",
            "<!--\n    plumb:anchor x6 -->",
        ] {
            let found = plumb_comments(text);
            assert_eq!(found.len(), 1, "{text:?}");
            assert!(
                matches!(found[0].class, LineClass::Malformed(_)),
                "{text:?}"
            );
        }
        assert!(plumb_comments("<!--\n> just a note -->").is_empty());
    }

    #[test]
    fn several_comments_in_one_block() {
        let text = "<!-- plumb:anchor a -->\n<!-- note -->\n<!-- plumb:requires rule-x -->\n";
        let found = plumb_comments(text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].class, anchor("a"));
        assert_eq!(
            &text[found[1].range.clone()],
            "<!-- plumb:requires rule-x -->"
        );
    }

    #[test]
    fn non_plumb_comments() {
        assert_eq!(
            classify_line("<!-- a normal comment -->"),
            LineClass::NotPlumb
        );
        assert_eq!(classify_line("<!-- plumbing: x -->"), LineClass::NotPlumb);
        assert_eq!(classify_line("<!---->"), LineClass::NotPlumb);
        assert_eq!(classify_line("plain text"), LineClass::NotPlumb);
    }
}
