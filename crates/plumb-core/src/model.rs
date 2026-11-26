//! Core identity types: corpus-relative paths, addresses and source locations.
//!
//! Ordering is plain byte order of the string forms everywhere (data-model.md `Address`,
//! `Corpus.files`), so output order never depends on locale or hashing.

use std::fmt;

use serde::Serialize;

/// A corpus-relative path: `/`-separated, valid UTF-8, no empty, `.` or `..` segments, never
/// absolute (data-model.md `Corpus.files`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct RelPath(String);

impl RelPath {
    /// Validate and wrap a corpus-relative path.
    pub fn new(path: &str) -> Result<RelPath, String> {
        if path.is_empty() {
            return Err("empty path".to_string());
        }
        if path.starts_with('/') {
            return Err(format!("path `{path}` is absolute"));
        }
        if path.contains('\\') {
            return Err(format!(
                "path `{path}` contains a backslash; use `/` separators"
            ));
        }
        for segment in path.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(format!("path `{path}` has an empty, `.` or `..` segment"));
            }
        }
        Ok(RelPath(path.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `<doc-id>` or `<doc-id>#<anchor-id>`. Total order: byte order of the string, so a file sorts
/// directly before its own sections (data-model.md `Address`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Address(String);

impl Address {
    /// The address of a whole file.
    pub fn file(doc_id: &str) -> Address {
        Address(doc_id.to_string())
    }

    /// The address of an anchored section.
    pub fn section(doc_id: &str, anchor: &str) -> Address {
        Address(format!("{doc_id}#{anchor}"))
    }

    /// Parse `<id>[#<anchor>]` where both parts follow the slug grammar
    /// `[a-z0-9]+(-[a-z0-9]+)*`. Returns `None` for anything else (`ref.malformed`).
    pub fn parse(text: &str) -> Option<Address> {
        let mut parts = text.split('#');
        let id = parts.next()?;
        let anchor = parts.next();
        if parts.next().is_some() || !is_slug(id) {
            return None;
        }
        match anchor {
            None => Some(Address::file(id)),
            Some(a) if is_slug(a) => Some(Address::section(id, a)),
            Some(_) => None,
        }
    }

    /// The document ID part.
    pub fn doc_id(&self) -> &str {
        self.0.split('#').next().unwrap_or("")
    }

    /// The anchor part, if this is a section address.
    pub fn anchor(&self) -> Option<&str> {
        self.0.split_once('#').map(|(_, a)| a)
    }

    pub fn is_file(&self) -> bool {
        !self.0.contains('#')
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A position in the corpus: corpus-relative path and 1-based line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Location {
    pub path: RelPath,
    pub line: u32,
}

/// `[a-z0-9]+(-[a-z0-9]+)*` — the grammar of slugs, anchors, reference-type names and
/// doc-type names (research R6).
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--")
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_orders_file_before_its_sections_and_by_bytes() {
        let mut v = [
            Address::section("rule-a", "z"),
            Address::file("rule-b"),
            Address::file("rule-a"),
            Address::section("rule-a", "b"),
            Address::file("rule-a-x"),
        ];
        v.sort();
        let got: Vec<&str> = v.iter().map(Address::as_str).collect();
        // '#' (0x23) sorts before '-' (0x2d): sections of rule-a come before rule-a-x.
        assert_eq!(
            got,
            ["rule-a", "rule-a#b", "rule-a#z", "rule-a-x", "rule-b"]
        );
    }

    #[test]
    fn address_parse_grammar() {
        assert_eq!(Address::parse("rule-a").unwrap().as_str(), "rule-a");
        let s = Address::parse("rule-a#grace-period").unwrap();
        assert_eq!(s.doc_id(), "rule-a");
        assert_eq!(s.anchor(), Some("grace-period"));
        for bad in [
            "", "Rule-a", "rule_a", "rule-a#", "#x", "a#b#c", "a--b", "-a", "a-", "a#B",
        ] {
            assert!(Address::parse(bad).is_none(), "{bad} should be malformed");
        }
    }

    #[test]
    fn relpath_rules() {
        assert!(RelPath::new("rules/a.md").is_ok());
        for bad in [
            "",
            "/abs.md",
            "a\\b.md",
            "a//b.md",
            "./a.md",
            "a/../b.md",
            "a/",
        ] {
            assert!(RelPath::new(bad).is_err(), "{bad} should be rejected");
        }
        let mut v = [RelPath::new("b.md").unwrap(), RelPath::new("B.md").unwrap()];
        v.sort();
        assert_eq!(v[0].as_str(), "B.md");
    }
}
