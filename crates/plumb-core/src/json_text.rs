//! Textual edits of a JSON document (002 FR-045c; research R10): plumb's keys are inserted or
//! replaced in place and every other byte of the file is kept — the user's formatting, key
//! order, number spelling and non-ASCII text. Used by `plugin::edit_json`; the caller checks the
//! result against the value-level edit and falls back to pretty-printing when they differ.

use serde_json::Value;

/// A JSON value with the byte ranges of its parts in the source text.
#[derive(Debug)]
pub(crate) enum Node {
    Object {
        start: usize,
        end: usize,
        members: Vec<Member>,
    },
    Array {
        start: usize,
        end: usize,
        items: Vec<Item>,
    },
    Scalar {
        start: usize,
        end: usize,
    },
}

/// An object member: `lead` is where the whitespace before the key starts (after `{` or `,`).
#[derive(Debug)]
pub(crate) struct Member {
    lead: usize,
    key_start: usize,
    key: String,
    value: Node,
}

/// An array element: `lead` is where the whitespace before it starts (after `[` or `,`).
#[derive(Debug)]
pub(crate) struct Item {
    lead: usize,
    value: Node,
}

impl Node {
    pub(crate) fn start(&self) -> usize {
        match self {
            Node::Object { start, .. } | Node::Array { start, .. } | Node::Scalar { start, .. } => {
                *start
            }
        }
    }
    pub(crate) fn end(&self) -> usize {
        match self {
            Node::Object { end, .. } | Node::Array { end, .. } | Node::Scalar { end, .. } => *end,
        }
    }
}

struct Parser<'t> {
    s: &'t [u8],
    text: &'t str,
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.s.get(self.i) == Some(&c)).then(|| self.i += 1)
    }
    fn string(&mut self) -> Option<String> {
        let start = self.i;
        self.eat(b'"')?;
        loop {
            match *self.s.get(self.i)? {
                b'\\' => self.i += 2,
                b'"' => {
                    self.i += 1;
                    break;
                }
                _ => self.i += 1,
            }
        }
        serde_json::from_str(&self.text[start..self.i]).ok()
    }
    fn value(&mut self) -> Option<Node> {
        self.ws();
        let start = self.i;
        match *self.s.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut members = Vec::new();
                let mut lead = self.i;
                self.ws();
                if self.eat(b'}').is_none() {
                    loop {
                        self.ws();
                        let key_start = self.i;
                        let key = self.string()?;
                        self.ws();
                        self.eat(b':')?;
                        let value = self.value()?;
                        members.push(Member {
                            lead,
                            key_start,
                            key,
                            value,
                        });
                        self.ws();
                        if self.eat(b',').is_some() {
                            lead = self.i;
                            continue;
                        }
                        self.eat(b'}')?;
                        break;
                    }
                }
                Some(Node::Object {
                    start,
                    end: self.i,
                    members,
                })
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                let mut lead = self.i;
                self.ws();
                if self.eat(b']').is_none() {
                    loop {
                        let value = self.value()?;
                        items.push(Item { lead, value });
                        self.ws();
                        if self.eat(b',').is_some() {
                            lead = self.i;
                            continue;
                        }
                        self.eat(b']')?;
                        break;
                    }
                }
                Some(Node::Array {
                    start,
                    end: self.i,
                    items,
                })
            }
            b'"' => {
                self.string()?;
                Some(Node::Scalar { start, end: self.i })
            }
            _ => {
                while self.i < self.s.len()
                    && !matches!(
                        self.s[self.i],
                        b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r'
                    )
                {
                    self.i += 1;
                }
                (self.i > start).then_some(Node::Scalar { start, end: self.i })
            }
        }
    }
}

/// The span tree of `text` (assumed to be valid JSON; `None` otherwise).
pub(crate) fn parse(text: &str) -> Option<Node> {
    let mut p = Parser {
        s: text.as_bytes(),
        text,
        i: 0,
    };
    let n = p.value()?;
    p.ws();
    (p.i == text.len()).then_some(n)
}

/// The formatting conventions of the file: indentation unit and line break.
pub(crate) struct Style {
    unit: String,
    nl: &'static str,
}

impl Style {
    pub(crate) fn of(text: &str) -> Style {
        let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let mut tabs = false;
        let mut counts = Vec::new();
        for line in text.lines() {
            if line.starts_with('\t') {
                tabs = true;
            }
            let n = line.len() - line.trim_start_matches(' ').len();
            if n > 0 && n < line.len() {
                counts.push(n);
            }
        }
        let unit = if tabs {
            "\t".to_string()
        } else if !counts.is_empty() && counts.iter().all(|n| n % 4 == 0) {
            "    ".to_string()
        } else {
            "  ".to_string()
        };
        Style { unit, nl }
    }

    /// `v` printed on several lines (nested lines start with `base` plus units), or on one line
    /// with `base` `None`.
    pub(crate) fn print(&self, v: &Value, base: Option<&str>) -> String {
        let key = |k: &str| serde_json::to_string(k).expect("strings serialize");
        match (v, base) {
            (Value::Object(o), _) if o.is_empty() => "{}".into(),
            (Value::Array(a), _) if a.is_empty() => "[]".into(),
            (Value::Object(o), None) => {
                let parts: Vec<String> = o
                    .iter()
                    .map(|(k, v)| format!("{}: {}", key(k), self.print(v, None)))
                    .collect();
                format!("{{{}}}", parts.join(", "))
            }
            (Value::Array(a), None) => {
                let parts: Vec<String> = a.iter().map(|v| self.print(v, None)).collect();
                format!("[{}]", parts.join(", "))
            }
            (Value::Object(o), Some(base)) => {
                let inner = format!("{base}{}", self.unit);
                let parts: Vec<String> = o
                    .iter()
                    .map(|(k, v)| format!("{inner}{}: {}", key(k), self.print(v, Some(&inner))))
                    .collect();
                format!(
                    "{{{nl}{}{nl}{base}}}",
                    parts.join(&format!(",{}", self.nl)),
                    nl = self.nl
                )
            }
            (Value::Array(a), Some(base)) => {
                let inner = format!("{base}{}", self.unit);
                let parts: Vec<String> = a
                    .iter()
                    .map(|v| format!("{inner}{}", self.print(v, Some(&inner))))
                    .collect();
                format!(
                    "[{nl}{}{nl}{base}]",
                    parts.join(&format!(",{}", self.nl)),
                    nl = self.nl
                )
            }
            (v, _) => serde_json::to_string(v).expect("JSON values serialize"),
        }
    }
}

/// The leading whitespace of the line holding byte `pos`.
fn line_indent(text: &str, pos: usize) -> &str {
    let start = text[..pos].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// A replacement of `text[start..end]`.
pub(crate) struct Splice {
    pub start: usize,
    pub end: usize,
    pub with: String,
}

impl Splice {
    pub(crate) fn apply(self, text: &str) -> String {
        format!("{}{}{}", &text[..self.start], self.with, &text[self.end..])
    }
}

/// The whitespace before an entry: several lines (`Some(indent)`) or one line (`None`).
fn layout(text: &str, lead: usize, at: usize) -> Option<&str> {
    let ws = &text[lead..at];
    ws.contains('\n').then(|| line_indent(text, at))
}

/// Replace the value `node` of the entry whose leading whitespace is `lead..at` (`at`: the key
/// of an object member, the value of an array element).
pub(crate) fn replace(
    text: &str,
    style: &Style,
    (lead, at): (usize, usize),
    node: &Node,
    v: &Value,
) -> Splice {
    let base = layout(text, lead, at);
    Splice {
        start: node.start(),
        end: node.end(),
        with: style.print(v, base),
    }
}

/// Append an entry (`"key": v` in an object, `v` in an array) to the container `node`.
pub(crate) fn append(
    text: &str,
    style: &Style,
    node: &Node,
    key: Option<&str>,
    v: &Value,
) -> Splice {
    let entry = |base: Option<&str>| match key {
        Some(k) => format!(
            "{}: {}",
            serde_json::to_string(k).expect("strings serialize"),
            style.print(v, base)
        ),
        None => style.print(v, base),
    };
    let last = match node {
        Node::Object { members, .. } => {
            members.last().map(|m| (m.lead, m.key_start, m.value.end()))
        }
        Node::Array { items, .. } => items
            .last()
            .map(|i| (i.lead, i.value.start(), i.value.end())),
        Node::Scalar { .. } => unreachable!("only containers get entries"),
    };
    match last {
        Some((lead, at, end)) => {
            let ws = &text[lead..at];
            let with = match layout(text, lead, at) {
                Some(indent) => format!(",{ws}{}", entry(Some(indent))),
                None => format!(", {}", entry(None)),
            };
            Splice {
                start: end,
                end,
                with,
            }
        }
        None => {
            let base = line_indent(text, node.start());
            let inner = format!("{base}{}", style.unit);
            Splice {
                start: node.start() + 1,
                end: node.end() - 1,
                with: format!(
                    "{nl}{inner}{}{nl}{base}",
                    entry(Some(&inner)),
                    nl = style.nl
                ),
            }
        }
    }
}

/// Remove element `index` of the array `node` together with one separating comma.
pub(crate) fn remove(node: &Node, index: usize) -> Splice {
    let Node::Array {
        start, end, items, ..
    } = node
    else {
        unreachable!("only arrays lose elements")
    };
    if items.len() == 1 {
        Splice {
            start: start + 1,
            end: end - 1,
            with: String::new(),
        }
    } else if index == 0 {
        Splice {
            start: items[0].value.start(),
            end: items[1].value.start(),
            with: String::new(),
        }
    } else {
        Splice {
            start: items[index - 1].value.end(),
            end: items[index].value.end(),
            with: String::new(),
        }
    }
}

/// The member `key` of the object `node` (the last one if the key repeats, as serde_json
/// reads it).
pub(crate) fn member<'n>(node: &'n Node, key: &str) -> Option<&'n Member> {
    match node {
        Node::Object { members, .. } => members.iter().rev().find(|m| m.key == key),
        _ => None,
    }
}

impl Member {
    pub(crate) fn lead(&self) -> usize {
        self.lead
    }
    pub(crate) fn key_start(&self) -> usize {
        self.key_start
    }
    pub(crate) fn value(&self) -> &Node {
        &self.value
    }
}

impl Item {
    pub(crate) fn lead(&self) -> usize {
        self.lead
    }
    pub(crate) fn value(&self) -> &Node {
        &self.value
    }
}

/// The elements of an array node.
pub(crate) fn items(node: &Node) -> &[Item] {
    match node {
        Node::Array { items, .. } => items,
        _ => &[],
    }
}

/// The source text of a node.
pub(crate) fn source<'t>(text: &'t str, node: &Node) -> &'t str {
    &text[node.start()..node.end()]
}

pub(crate) fn is_object(node: &Node) -> bool {
    matches!(node, Node::Object { .. })
}

pub(crate) fn is_array(node: &Node) -> bool {
    matches!(node, Node::Array { .. })
}
