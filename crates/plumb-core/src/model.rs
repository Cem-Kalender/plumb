//! Core identity types: corpus-relative paths, addresses and source locations.
//!
//! Ordering is plain byte order of the string forms everywhere (data-model.md `Address`,
//! `Corpus.files`), so output order never depends on locale or hashing.

use std::fmt;

use serde::Serialize;

/// A corpus-relative path: `/`-separated, valid UTF-8, no empty, `.` or `..` segments, never
/// absolute (data-model.md `Corpus.files`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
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

/// A document ID that is safe to use in addresses: it matches the slug grammar
/// `[a-z0-9]+(-[a-z0-9]+)*` (research R6). Whether it also has the right `<id_prefix>-` for its
/// doc type is a validation question (`id.format`). Byte-ordered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct DocId(String);

impl DocId {
    /// `None` unless `text` matches the slug grammar.
    pub fn new(text: &str) -> Option<DocId> {
        is_slug(text).then(|| DocId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DocId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A section anchor that is safe to use in addresses: it matches the slug grammar. The length
/// limit (`AnchorFormat.max_len`) is a validation question (`anchor.format`). Byte-ordered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct AnchorId(String);

impl AnchorId {
    /// `None` unless `text` matches the slug grammar.
    pub fn new(text: &str) -> Option<AnchorId> {
        is_slug(text).then(|| AnchorId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AnchorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `<doc-id>`, `<doc-id>#<anchor-id>` or (006 US6) the entry form `<doc-id>@<key>`. Total order:
/// byte order of the string, so a file sorts directly before its own sections (data-model.md
/// `Address`). Entries are not contiguous with them: `@` (0x40) is above `-` (0x2d), so
/// `rule-a@K` sorts after `rule-a-x`; nothing relies on an ID's addresses being adjacent.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Address(String);

impl Address {
    /// The address of a whole file. Built only from validated parts, so every address
    /// round-trips through [`Address::parse`].
    pub fn file(doc_id: &DocId) -> Address {
        Address(doc_id.0.clone())
    }

    /// The address of an anchored section.
    pub fn section(doc_id: &DocId, anchor: &AnchorId) -> Address {
        Address(format!("{}#{}", doc_id.0, anchor.0))
    }

    /// 006 US6: the address of an entry. `key` must be in the entry key alphabet
    /// ([`is_entry_key`]); the schema guarantees it for every defined key (`entries-key-alphabet`).
    pub fn entry(doc_id: &DocId, key: &str) -> Address {
        debug_assert!(is_entry_key(key), "{key}");
        Address(format!("{}@{key}", doc_id.0))
    }

    /// Parse `<id>[#<anchor>]` where both parts follow the slug grammar
    /// `[a-z0-9]+(-[a-z0-9]+)*`, or (006 US6) `<id>@<key>` with a key of the entry key alphabet
    /// `[A-Za-z0-9._-]+`. Returns `None` for anything else (`ref.malformed`).
    pub fn parse(text: &str) -> Option<Address> {
        let ok = match text.bytes().position(|b| b == b'#' || b == b'@') {
            None => is_slug(text),
            Some(i) => {
                let (id, rest) = (&text[..i], &text[i + 1..]);
                is_slug(id)
                    && if text.as_bytes()[i] == b'@' {
                        is_entry_key(rest)
                    } else {
                        is_slug(rest)
                    }
            }
        };
        ok.then(|| Address(text.to_string()))
    }

    /// The document ID part.
    pub fn doc_id(&self) -> &str {
        let end = self
            .0
            .bytes()
            .position(|b| b == b'#' || b == b'@')
            .unwrap_or(self.0.len());
        &self.0[..end]
    }

    /// The anchor part, if this is a section address.
    pub fn anchor(&self) -> Option<&str> {
        self.0.split_once('#').map(|(_, a)| a)
    }

    /// A whole file (neither a section nor an entry).
    pub fn is_file(&self) -> bool {
        !self.0.bytes().any(|b| b == b'#' || b == b'@')
    }

    /// 006 US6: an entry address `<id>@<key>`.
    pub fn is_entry(&self) -> bool {
        self.0.contains('@')
    }

    /// 006 US6: the key part of an entry address.
    pub fn entry_key(&self) -> Option<&str> {
        self.0.split_once('@').map(|(_, k)| k)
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

/// 006 US6 (contracts/syntax.md): the entry key alphabet `[A-Za-z0-9._-]+`.
pub fn is_entry_key(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A position in the corpus: corpus-relative path and 1-based line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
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
        let id = |s: &str| DocId::new(s).unwrap();
        let an = |s: &str| AnchorId::new(s).unwrap();
        let mut v = [
            Address::section(&id("rule-a"), &an("z")),
            Address::file(&id("rule-b")),
            Address::file(&id("rule-a")),
            Address::section(&id("rule-a"), &an("b")),
            Address::file(&id("rule-a-x")),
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
    fn entry_address_form() {
        let e = Address::parse("decisions@ADR-12").unwrap();
        assert!(e.is_entry() && !e.is_file());
        assert_eq!(e.doc_id(), "decisions");
        assert_eq!(e.entry_key(), Some("ADR-12"));
        assert_eq!(e.anchor(), None);
        assert_eq!(
            Address::entry(&DocId::new("decisions").unwrap(), "ADR-12"),
            e
        );
        assert_eq!(
            Address::parse("a@x.y_Z-1").unwrap().entry_key(),
            Some("x.y_Z-1")
        );
        for bad in [
            "a@", "@K", "A@K", "a@K@L", "a#b@K", "a@K#b", "a@K L", "a@K/1",
        ] {
            assert!(Address::parse(bad).is_none(), "{bad} should be malformed");
        }
        assert!(Address::parse("a#b").is_some_and(|a| !a.is_entry()));
    }

    #[test]
    fn ids_and_anchors_are_validated_and_byte_ordered() {
        for bad in ["", "a#b", "a b", "A", "a_b", "a--b"] {
            assert!(DocId::new(bad).is_none(), "{bad}");
            assert!(AnchorId::new(bad).is_none(), "{bad}");
        }
        let mut v = [
            DocId::new("rule-b").unwrap(),
            DocId::new("rule-a-x").unwrap(),
            DocId::new("rule-a").unwrap(),
        ];
        v.sort();
        assert_eq!(v.map(|d| d.to_string()), ["rule-a", "rule-a-x", "rule-b"]);
        // Every address built from validated parts parses back to itself.
        let a = Address::section(&DocId::new("x-1").unwrap(), &AnchorId::new("y-2").unwrap());
        assert_eq!(Address::parse(a.as_str()), Some(a));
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
