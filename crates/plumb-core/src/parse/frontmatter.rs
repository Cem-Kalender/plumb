//! Restricted-YAML frontmatter parsing on saphyr-parser events (research R2,
//! contracts/markers.md). Accepted subset: one document, a mapping at the root, no anchors,
//! aliases, tags or complex keys, no duplicate keys. Everything keeps its file line number.

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError, Span};

use crate::validate::finding::{Issue, RuleCode};

/// A YAML value with the file line where it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum YamlNode {
    /// A scalar. `plain` is false for quoted and block scalars.
    Scalar {
        value: String,
        plain: bool,
        line: u32,
    },
    /// A plain `null`, `~` or empty scalar.
    Null {
        line: u32,
    },
    Seq {
        items: Vec<YamlNode>,
        line: u32,
    },
    Map {
        entries: Vec<YamlEntry>,
        line: u32,
        /// Later entries whose key was already present (`frontmatter.duplicate-key`): not part
        /// of the mapping, kept only so that declarations they held can be counted as dropped
        /// (002 FR-038).
        dropped: Vec<YamlEntry>,
    },
}

/// One key/value pair of a mapping, in document order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YamlEntry {
    pub key: String,
    pub key_line: u32,
    pub value: YamlNode,
}

impl YamlNode {
    pub fn line(&self) -> u32 {
        match self {
            YamlNode::Scalar { line, .. }
            | YamlNode::Null { line }
            | YamlNode::Seq { line, .. }
            | YamlNode::Map { line, .. } => *line,
        }
    }

    /// The scalar text, if this is a (non-null) scalar.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            YamlNode::Scalar { value, .. } => Some(value),
            _ => None,
        }
    }

    /// Look up a key in a mapping (first occurrence).
    pub fn get(&self, key: &str) -> Option<&YamlEntry> {
        match self {
            YamlNode::Map { entries, .. } => entries.iter().find(|e| e.key == key),
            _ => None,
        }
    }

    /// A short name of the node kind, for messages.
    pub fn kind_name(&self) -> &'static str {
        match self {
            YamlNode::Scalar { .. } => "a scalar",
            YamlNode::Null { .. } => "null",
            YamlNode::Seq { .. } => "a list",
            YamlNode::Map { .. } => "a mapping",
        }
    }
}

/// Parse frontmatter text. `first_line` is the file line of the first YAML line. Returns the
/// root mapping (or `None` when the block could not be parsed into the subset) plus issues.
pub fn parse_frontmatter(text: &str, first_line: u32) -> (Option<YamlNode>, Vec<Issue>) {
    let mut p = Reader {
        events: Parser::new_from_str(text),
        source: text.lines().map(str::to_string).collect(),
        first_line,
        issues: Vec::new(),
        fatal: false,
        last_line: first_line,
    };
    let root = p.document();
    (root, p.issues)
}

struct Reader<I> {
    events: I,
    /// The YAML source lines, for reporting the offending line as the finding's value.
    source: Vec<String>,
    first_line: u32,
    issues: Vec<Issue>,
    /// Set after a scan error: parsing stops and the result is `None`.
    fatal: bool,
    last_line: u32,
}

impl<'a, I> Reader<I>
where
    I: Iterator<Item = Result<(Event<'a>, Span), ScanError>>,
{
    fn file_line(&self, yaml_line: usize) -> u32 {
        self.first_line + yaml_line.saturating_sub(1) as u32
    }

    fn next(&mut self) -> Option<(Event<'a>, u32)> {
        if self.fatal {
            return None;
        }
        match self.events.next()? {
            Ok((event, span)) => {
                let line = self.file_line(span.start.line());
                self.last_line = line;
                Some((event, line))
            }
            Err(e) => {
                let line = self.file_line(e.marker().line());
                let text = self
                    .source
                    .get(e.marker().line().saturating_sub(1))
                    .map_or("", |l| l.trim());
                self.issues.push(Issue::new(
                    RuleCode::FrontmatterMalformed,
                    line,
                    text,
                    format!("frontmatter is not valid YAML: {}", e.info()),
                    "fix the YAML syntax on this line",
                ));
                self.fatal = true;
                None
            }
        }
    }

    fn unsupported(&mut self, line: u32, what: &str) {
        let plural = match what {
            "alias" => "aliases".to_string(),
            "multiple document" => "multiple documents".to_string(),
            other => format!("{other}s"),
        };
        self.issues.push(Issue::new(
            RuleCode::FrontmatterUnsupported,
            line,
            what,
            format!("YAML {plural} are not supported in frontmatter"),
            format!("remove the {what} and write the value out in full"),
        ));
    }

    fn document(&mut self) -> Option<YamlNode> {
        let mut root: Option<YamlNode> = None;
        let mut docs = 0;
        let mut subset_ok = true;
        while let Some((event, line)) = self.next() {
            match event {
                Event::StreamStart | Event::DocumentEnd | Event::Nothing => {}
                Event::StreamEnd => break,
                Event::DocumentStart(_) => {
                    docs += 1;
                    if docs > 1 {
                        self.unsupported(line, "multiple document");
                        subset_ok = false;
                    }
                }
                other => {
                    let before = self.issues.len();
                    let node = self.node(other, line);
                    if self
                        .issues
                        .iter()
                        .skip(before)
                        .any(|i| i.rule == RuleCode::FrontmatterUnsupported)
                    {
                        subset_ok = false;
                    }
                    if docs <= 1 {
                        root = node;
                    }
                }
            }
        }
        if self.fatal || !subset_ok {
            return None;
        }
        match root {
            Some(node @ YamlNode::Map { .. }) => Some(node),
            Some(node) => {
                self.issues.push(Issue::new(
                    RuleCode::FrontmatterMalformed,
                    node.line(),
                    node.kind_name(),
                    format!(
                        "frontmatter must be a mapping of keys to values, found {}",
                        node.kind_name()
                    ),
                    "write the frontmatter as `key: value` lines",
                ));
                None
            }
            None => {
                self.issues.push(Issue::new(
                    RuleCode::FrontmatterMalformed,
                    self.first_line,
                    "",
                    "frontmatter is empty",
                    "add at least the `id` and `type` keys",
                ));
                None
            }
        }
    }

    /// Read one node whose first event has already been consumed.
    fn node(&mut self, event: Event<'a>, line: u32) -> Option<YamlNode> {
        match event {
            Event::Alias(_) => {
                self.unsupported(line, "alias");
                None
            }
            Event::Scalar(value, style, anchor, tag) => {
                if anchor != 0 {
                    self.unsupported(line, "anchor");
                }
                if tag.is_some() {
                    self.unsupported(line, "tag");
                }
                let plain = style == ScalarStyle::Plain;
                if plain && matches!(value.as_ref(), "" | "~" | "null" | "Null" | "NULL") {
                    Some(YamlNode::Null { line })
                } else {
                    Some(YamlNode::Scalar {
                        value: value.into_owned(),
                        plain,
                        line,
                    })
                }
            }
            Event::SequenceStart(anchor, tag) => {
                if anchor != 0 {
                    self.unsupported(line, "anchor");
                }
                if tag.is_some() {
                    self.unsupported(line, "tag");
                }
                let mut items = Vec::new();
                loop {
                    let (ev, l) = self.next()?;
                    if matches!(ev, Event::SequenceEnd) {
                        break;
                    }
                    if let Some(n) = self.node(ev, l) {
                        items.push(n);
                    }
                }
                Some(YamlNode::Seq { items, line })
            }
            Event::MappingStart(anchor, tag) => {
                if anchor != 0 {
                    self.unsupported(line, "anchor");
                }
                if tag.is_some() {
                    self.unsupported(line, "tag");
                }
                let mut entries: Vec<YamlEntry> = Vec::new();
                let mut dropped: Vec<YamlEntry> = Vec::new();
                loop {
                    let (ev, key_line) = self.next()?;
                    if matches!(ev, Event::MappingEnd) {
                        break;
                    }
                    // Keys keep their literal text: a plain `null` or `~` key is the key
                    // "null" / "~", not an empty key. Every scalar key (including an empty one)
                    // is a `Scalar` here, so a key is never `YamlNode::Null`.
                    let key_node = match ev {
                        Event::Scalar(value, _, anchor, tag) => {
                            if anchor != 0 {
                                self.unsupported(key_line, "anchor");
                            }
                            if tag.is_some() {
                                self.unsupported(key_line, "tag");
                            }
                            Some(YamlNode::Scalar {
                                value: value.into_owned(),
                                plain: true,
                                line: key_line,
                            })
                        }
                        other => self.node(other, key_line),
                    };
                    let (value_event, value_line) = self.next()?;
                    let value = self.node(value_event, value_line);
                    let key = match key_node {
                        Some(YamlNode::Scalar { value, .. }) => value,
                        Some(_) => {
                            self.unsupported(key_line, "complex key");
                            continue;
                        }
                        None => continue,
                    };
                    let Some(value) = value else { continue };
                    if entries.iter().any(|e| e.key == key) {
                        self.issues.push(Issue::new(
                            RuleCode::FrontmatterDuplicateKey,
                            key_line,
                            key.clone(),
                            format!("key `{key}` appears more than once"),
                            format!("keep one `{key}` entry and delete the other"),
                        ));
                        dropped.push(YamlEntry {
                            key,
                            key_line,
                            value,
                        });
                        continue;
                    }
                    entries.push(YamlEntry {
                        key,
                        key_line,
                        value,
                    });
                }
                Some(YamlNode::Map {
                    entries,
                    line,
                    dropped,
                })
            }
            Event::SequenceEnd | Event::MappingEnd => None,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(issues: &[Issue]) -> Vec<(&'static str, u32, String)> {
        issues
            .iter()
            .map(|i| (i.rule.as_str(), i.line, i.value.clone()))
            .collect()
    }

    #[test]
    fn parses_mapping_with_lines() {
        let (root, issues) = parse_frontmatter(
            "id: rule-a\ntype: rule\nrefs:\n  requires:\n    - reg-x#a\n",
            2,
        );
        assert!(issues.is_empty(), "{issues:?}");
        let root = root.unwrap();
        assert_eq!(root.get("id").unwrap().key_line, 2);
        assert_eq!(root.get("type").unwrap().value.as_str(), Some("rule"));
        let refs = &root.get("refs").unwrap().value;
        let req = &refs.get("requires").unwrap().value;
        let YamlNode::Seq { items, .. } = req else {
            panic!()
        };
        assert_eq!(items[0].as_str(), Some("reg-x#a"));
        assert_eq!(items[0].line(), 6);
    }

    #[test]
    fn rejects_subset_violations_with_lines() {
        let (root, issues) = parse_frontmatter("id: a\nx: &anc 1\ny: *anc\nz: !!str q\n", 2);
        assert!(root.is_none());
        assert_eq!(
            rules(&issues),
            [
                ("frontmatter.unsupported", 3, "anchor".to_string()),
                ("frontmatter.unsupported", 4, "alias".to_string()),
                ("frontmatter.unsupported", 5, "tag".to_string()),
            ]
        );
    }

    #[test]
    fn unsupported_messages_are_plural() {
        let (_, issues) = parse_frontmatter("x: &a 1\ny: *a\nz: !!str q\n", 2);
        let msgs: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
        assert_eq!(
            msgs,
            [
                "YAML anchors are not supported in frontmatter",
                "YAML aliases are not supported in frontmatter",
                "YAML tags are not supported in frontmatter",
            ]
        );
    }

    #[test]
    fn null_like_keys_keep_their_text() {
        let (root, issues) = parse_frontmatter("null: 1\n~: 2\nNULL: 3\n", 2);
        assert!(issues.is_empty(), "{issues:?}");
        let root = root.unwrap();
        for k in ["null", "~", "NULL"] {
            assert!(root.get(k).is_some(), "{k}");
        }
        assert!(root.get("").is_none());
    }

    #[test]
    fn duplicate_key_keeps_first() {
        let (root, issues) = parse_frontmatter("title: a\ntitle: b\n", 2);
        assert_eq!(
            rules(&issues),
            [("frontmatter.duplicate-key", 3, "title".to_string())]
        );
        assert_eq!(
            root.unwrap().get("title").unwrap().value.as_str(),
            Some("a")
        );
    }

    #[test]
    fn complex_key_and_multi_doc() {
        let (root, issues) = parse_frontmatter("? [a, b]\n: 1\n", 2);
        assert!(root.is_none());
        assert_eq!(issues[0].rule, RuleCode::FrontmatterUnsupported);
        assert_eq!(issues[0].value, "complex key");

        let (root, issues) = parse_frontmatter("a: 1\n---\nb: 2\n", 2);
        assert!(root.is_none());
        assert_eq!(
            rules(&issues),
            [(
                "frontmatter.unsupported",
                3,
                "multiple document".to_string()
            )]
        );
    }

    #[test]
    fn scan_error_is_malformed() {
        let (root, issues) = parse_frontmatter("id: a\ntitle: \"open\n", 2);
        assert!(root.is_none());
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].rule, RuleCode::FrontmatterMalformed);
    }

    #[test]
    fn non_mapping_root_is_malformed() {
        let (root, issues) = parse_frontmatter("- a\n- b\n", 2);
        assert!(root.is_none());
        assert_eq!(
            rules(&issues),
            [("frontmatter.malformed", 2, "a list".to_string())]
        );
    }

    #[test]
    fn nulls_and_quoted() {
        let (root, issues) = parse_frontmatter("a:\nb: ~\nc: 'null'\n", 2);
        assert!(issues.is_empty());
        let root = root.unwrap();
        assert!(matches!(
            root.get("a").unwrap().value,
            YamlNode::Null { .. }
        ));
        assert!(matches!(
            root.get("b").unwrap().value,
            YamlNode::Null { .. }
        ));
        assert_eq!(root.get("c").unwrap().value.as_str(), Some("null"));
    }
}
