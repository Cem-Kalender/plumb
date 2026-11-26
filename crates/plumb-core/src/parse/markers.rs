//! Marker grammar (contracts/markers.md):
//!
//! ```text
//! marker  = "<!--" ws "plumb:" keyword ws1 argument ws "-->"
//! keyword = "anchor" | ref-type-name        ; [a-z0-9]+ ( "-" [a-z0-9]+ )*
//! ```
//!
//! A line is classified as a valid marker, a malformed `plumb:` comment, or not plumb at all.
//! The argument is kept raw: anchor format and reference-target grammar are checked by
//! validation (`anchor.format`, `ref.malformed`), not here.

use crate::model::is_slug;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Anchor(String),
    Ref { ref_type: String, target: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineClass {
    /// Not a plumb comment (ordinary content).
    NotPlumb,
    /// A complete, single-line marker.
    Marker(MarkerKind),
    /// Contains a `plumb:` comment that is not exactly one well-formed marker on its own line.
    Malformed(String),
}

/// True if `text` contains an HTML comment whose content, after leading whitespace, starts
/// with `plumb:`.
pub fn contains_plumb_comment(text: &str) -> bool {
    text.match_indices("<!--")
        .any(|(i, _)| text[i + 4..].trim_start().starts_with("plumb:"))
}

/// Classify one source line (it is trimmed first).
pub fn classify_line(line: &str) -> LineClass {
    let t = line.trim();
    if !contains_plumb_comment(t) {
        return LineClass::NotPlumb;
    }
    if !t.starts_with("<!--") {
        return LineClass::Malformed("a marker must be the only content on its line".into());
    }
    let Some(inner) = t.strip_prefix("<!--").and_then(|s| s.strip_suffix("-->")) else {
        return LineClass::Malformed(
            "a marker must start with `<!--` and end with `-->` on the same line".into(),
        );
    };
    if inner.contains("-->") || inner.contains("<!--") {
        return LineClass::Malformed("a marker must be the only content on its line".into());
    }
    let Some(rest) = inner.trim().strip_prefix("plumb:") else {
        // A plumb comment exists but not as this comment's content: something else on the line.
        return LineClass::Malformed("a marker must be the only content on its line".into());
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
        ] {
            assert!(
                matches!(classify_line(line), LineClass::Malformed(_)),
                "{line}"
            );
        }
    }

    #[test]
    fn non_plumb_comments() {
        assert_eq!(
            classify_line("<!-- a normal comment -->"),
            LineClass::NotPlumb
        );
        assert_eq!(classify_line("<!-- plumbing: x -->"), LineClass::NotPlumb);
        assert_eq!(classify_line("plain text"), LineClass::NotPlumb);
    }
}
