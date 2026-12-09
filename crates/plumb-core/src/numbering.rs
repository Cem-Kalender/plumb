//! 006 numberings (US5; spec FR-030–FR-031, contracts/schema-toml.md "Pattern subset" and
//! "Definitions", research R6): the key-pattern subset parser, its compilation to an anchored
//! `regex` with ASCII-only classes, leftmost-longest matching at token starts, and the key
//! definitions of register documents ([`KeyIndex`]).
//!
//! The parser is plumb's own, so every construct outside the subset is reported with its exact
//! 1-based character position, and the set of characters a key can contain and its maximum
//! length are computed from the AST. Patterns never use `(?i)`: with `case = "ignore"` every
//! ASCII letter becomes its two-case class, so Unicode look-alikes (U+212A KELVIN SIGN, U+017F
//! LONG S) never match.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::ops::Range;

use regex::Regex;

use crate::model::Address;
use crate::parse::Document;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::{BlockForm, TextBlock};
use crate::schema::{CaseRule, DefiningForm, Numbering, Schema};
use crate::scope::CompiledScope;

/// Keys are at most this many characters long (contracts/schema-toml.md).
pub const MAX_KEY_LEN: usize = 64;

/// A set of printable ASCII characters as a bitmask over code points 0–127.
type Set = u128;

/// Printable ASCII except space: `!` (0x21) to `~` (0x7E).
const PRINTABLE: Set = ((1u128 << 0x7F) - 1) & !((1u128 << 0x21) - 1);
const DIGITS: Set = ((1u128 << (b'9' + 1)) - 1) & !((1u128 << b'0') - 1);
const UPPER: Set = ((1u128 << (b'Z' + 1)) - 1) & !((1u128 << b'A') - 1);
const LOWER: Set = ((1u128 << (b'z' + 1)) - 1) & !((1u128 << b'a') - 1);

/// Characters a key in `<doc-id>@<key>` may contain (`[A-Za-z0-9._-]`, US6).
pub const ENTRY_KEY_ALPHABET: Set =
    DIGITS | UPPER | LOWER | (1 << b'.') | (1 << b'_') | (1 << b'-');

fn bit(c: u8) -> Set {
    1u128 << c
}

/// The set plus the other case of every ASCII letter in it.
fn both_cases(s: Set) -> Set {
    s | ((s & UPPER) << 32) | ((s & LOWER) >> 32)
}

/// Literal characters that must be escaped outside a class (`\` + one of these is a literal).
const META: &str = ".[](){}|?*+\\^$";
/// `\` + one of these is a literal outside a class.
const ESCAPABLE: &str = ".[](){}|?*+\\-^$";
/// `\` + one of these is a literal inside a class.
const CLASS_ESCAPABLE: &str = "]\\-^[";

/// Why a pattern is not accepted (schema error codes `invalid-pattern`,
/// `pattern-matches-empty`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// `invalid-pattern`: `position` is the 1-based character position of the offending
    /// construct (one past the last character for an unexpected end).
    Invalid { position: usize, message: String },
    /// `pattern-matches-empty`.
    MatchesEmpty,
}

impl PatternError {
    /// The schema error code.
    pub fn code(&self) -> &'static str {
        match self {
            PatternError::Invalid { .. } => "invalid-pattern",
            PatternError::MatchesEmpty => "pattern-matches-empty",
        }
    }
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatternError::Invalid { position, message } => {
                write!(f, "invalid pattern at character {position}: {message}")
            }
            PatternError::MatchesEmpty => write!(
                f,
                "the pattern matches the empty string; a key must have at least one character"
            ),
        }
    }
}

/// One atom of the subset: a character set (literal, `.`, `\d`, class) or a group.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Atom {
    /// `members` as written (ranges expanded); a negated class is complemented within printable
    /// ASCII only after case expansion (contracts/schema-toml.md).
    Set {
        members: Set,
        negated: bool,
    },
    Group(Vec<Vec<Piece>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Piece {
    atom: Atom,
    min: u32,
    /// `None`: unbounded (`*`, `+`).
    max: Option<u32>,
}

/// A parsed key pattern (contracts/schema-toml.md grammar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    branches: Vec<Vec<Piece>>,
}

impl Atom {
    fn set(&self, case: CaseRule) -> Set {
        match self {
            Atom::Set { members, negated } => {
                let m = match case {
                    CaseRule::Exact => *members,
                    CaseRule::Ignore => both_cases(*members),
                };
                if *negated { PRINTABLE & !m } else { m }
            }
            Atom::Group(_) => 0,
        }
    }
}

fn alt_nullable(branches: &[Vec<Piece>]) -> bool {
    branches
        .iter()
        .any(|b| b.iter().all(|p| p.min == 0 || atom_nullable(&p.atom)))
}

fn atom_nullable(a: &Atom) -> bool {
    match a {
        Atom::Set { .. } => false,
        Atom::Group(g) => alt_nullable(g),
    }
}

fn alt_max(branches: &[Vec<Piece>]) -> usize {
    branches
        .iter()
        .map(|b| {
            b.iter()
                .map(|p| {
                    let one = match &p.atom {
                        Atom::Set { .. } => 1,
                        Atom::Group(g) => alt_max(g),
                    };
                    let times = p.max.map_or(MAX_KEY_LEN, |m| m as usize);
                    one.saturating_mul(times).min(MAX_KEY_LEN)
                })
                .fold(0usize, |a, b| a.saturating_add(b).min(MAX_KEY_LEN))
        })
        .max()
        .unwrap_or(0)
}

fn alt_alphabet(branches: &[Vec<Piece>], case: CaseRule) -> Set {
    let mut s = 0;
    for p in branches.iter().flatten() {
        if p.max == Some(0) {
            continue;
        }
        s |= match &p.atom {
            Atom::Group(g) => alt_alphabet(g, case),
            a => a.set(case),
        };
    }
    s
}

fn print_set(s: Set, out: &mut String) {
    if s.count_ones() == 1 {
        let c = s.trailing_zeros() as u8 as char;
        out.push_str(&regex::escape(&c.to_string()));
        return;
    }
    if s == 0 {
        // A class with no member never matches.
        out.push_str(r"[^\x00-\x{10FFFF}]");
        return;
    }
    out.push('[');
    let mut c = 0u32;
    while c < 128 {
        if s & (1 << c) == 0 {
            c += 1;
            continue;
        }
        let lo = c;
        while c + 1 < 128 && s & (1 << (c + 1)) != 0 {
            c += 1;
        }
        if lo == c {
            let _ = write!(out, r"\x{lo:02X}");
        } else {
            let _ = write!(out, r"\x{lo:02X}-\x{c:02X}");
        }
        c += 1;
    }
    out.push(']');
}

fn print_alt(branches: &[Vec<Piece>], case: CaseRule, out: &mut String) {
    for (i, b) in branches.iter().enumerate() {
        if i > 0 {
            out.push('|');
        }
        for p in b {
            match &p.atom {
                Atom::Group(g) => {
                    out.push_str("(?:");
                    print_alt(g, case, out);
                    out.push(')');
                }
                a => print_set(a.set(case), out),
            }
            match (p.min, p.max) {
                (1, Some(1)) => {}
                (0, Some(1)) => out.push('?'),
                (0, None) => out.push('*'),
                (1, None) => out.push('+'),
                (m, None) => {
                    let _ = write!(out, "{{{m},}}");
                }
                (m, Some(n)) if m == n => {
                    let _ = write!(out, "{{{m}}}");
                }
                (m, Some(n)) => {
                    let _ = write!(out, "{{{m},{n}}}");
                }
            }
        }
    }
}

impl Pattern {
    /// Parse `src` in the subset of contracts/schema-toml.md.
    pub fn parse(src: &str) -> Result<Pattern, PatternError> {
        if src.is_empty() {
            return Err(PatternError::MatchesEmpty);
        }
        let chars: Vec<char> = src.chars().collect();
        let mut p = Parser {
            chars: &chars,
            pos: 0,
        };
        let branches = p.alt()?;
        if let Some(c) = p.peek() {
            // Only an unmatched `)` stops the top-level alternation early.
            debug_assert_eq!(c, ')');
            return Err(p.error(p.pos, "unmatched `)`"));
        }
        if alt_nullable(&branches) {
            return Err(PatternError::MatchesEmpty);
        }
        Ok(Pattern { branches })
    }

    /// The characters a key can contain, as a bitmask over ASCII code points.
    pub fn alphabet(&self, case: CaseRule) -> u128 {
        alt_alphabet(&self.branches, case)
    }

    /// Whether every character a key can contain is in `[A-Za-z0-9._-]`
    /// (`entries-key-alphabet`, US6).
    pub fn fits_entry_key_alphabet(&self, case: CaseRule) -> bool {
        self.alphabet(case) & !ENTRY_KEY_ALPHABET == 0
    }

    /// The maximum key length, unbounded repetition capped at [`MAX_KEY_LEN`].
    pub fn max_len(&self) -> usize {
        alt_max(&self.branches)
    }

    /// The pattern as a `regex` pattern with explicit ASCII classes only (never `(?i)`),
    /// unanchored.
    pub fn to_regex(&self, case: CaseRule) -> String {
        let mut out = String::new();
        print_alt(&self.branches, case, &mut out);
        out
    }
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.chars.get(self.pos + k).copied()
    }

    /// An `invalid-pattern` error at 0-based character index `at`.
    fn error(&self, at: usize, message: impl Into<String>) -> PatternError {
        PatternError::Invalid {
            position: at + 1,
            message: message.into(),
        }
    }

    fn alt(&mut self) -> Result<Vec<Vec<Piece>>, PatternError> {
        let mut branches = vec![self.branch()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.branch()?);
        }
        Ok(branches)
    }

    fn branch(&mut self) -> Result<Vec<Piece>, PatternError> {
        let mut pieces = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            pieces.push(self.piece()?);
        }
        if pieces.is_empty() {
            let what = match self.peek() {
                None => "the pattern ends where an alternative is expected",
                Some('|') => "empty alternative before `|`",
                Some(_) => "empty alternative before `)`",
            };
            return Err(self.error(self.pos, what));
        }
        Ok(pieces)
    }

    fn piece(&mut self) -> Result<Piece, PatternError> {
        let atom = self.atom()?;
        let (min, max) = match self.peek() {
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('{') => self.repetition()?,
            _ => {
                return Ok(Piece {
                    atom,
                    min: 1,
                    max: Some(1),
                });
            }
        };
        match self.peek() {
            Some('?') => Err(self.error(
                self.pos,
                "lazy quantifiers are not supported (matching is greedy; remove this `?`)",
            )),
            Some('*' | '+' | '{') => Err(self.error(
                self.pos,
                "a quantifier cannot follow a quantifier; wrap the piece in `( )` first",
            )),
            _ => Ok(Piece { atom, min, max }),
        }
    }

    /// `{m}` or `{m,n}` with `m <= n <= 64`; the cursor is on `{`.
    fn repetition(&mut self) -> Result<(u32, Option<u32>), PatternError> {
        let open = self.pos;
        self.pos += 1;
        let number = |p: &mut Parser| -> Option<u32> {
            let start = p.pos;
            while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                p.pos += 1;
            }
            if p.pos == start || p.pos - start > 3 {
                return None;
            }
            p.chars[start..p.pos]
                .iter()
                .collect::<String>()
                .parse()
                .ok()
        };
        let malformed = "malformed repetition; write `{m}` or `{m,n}` with m <= n <= 64";
        let Some(m) = number(self) else {
            return Err(self.error(open, malformed));
        };
        let n = match self.peek() {
            Some('}') => m,
            Some(',') => {
                self.pos += 1;
                if self.peek() == Some('}') {
                    return Err(self.error(
                        open,
                        format!("open-ended `{{{m},}}` is not supported; write `{{{m},64}}`"),
                    ));
                }
                match number(self) {
                    Some(n) if self.peek() == Some('}') => n,
                    _ => return Err(self.error(open, malformed)),
                }
            }
            _ => return Err(self.error(open, malformed)),
        };
        self.pos += 1; // `}`
        if m > n || n as usize > MAX_KEY_LEN {
            return Err(self.error(open, malformed));
        }
        Ok((m, Some(n)))
    }

    fn atom(&mut self) -> Result<Atom, PatternError> {
        let at = self.pos;
        let c = self.peek().expect("atom at a character");
        match c {
            '(' => {
                if self.peek_at(1) == Some('?') {
                    return Err(self.error(
                        at,
                        "`(?` constructs (flags, lookaround, non-capturing or named groups) are not supported; use a plain `( )` group",
                    ));
                }
                self.pos += 1;
                let branches = self.alt()?;
                if self.peek() != Some(')') {
                    return Err(self.error(at, "unclosed group `(`"));
                }
                self.pos += 1;
                Ok(Atom::Group(branches))
            }
            '[' => self.class(),
            '.' => {
                self.pos += 1;
                Ok(Atom::Set {
                    members: PRINTABLE,
                    negated: false,
                })
            }
            '\\' => {
                self.pos += 1;
                match self.peek() {
                    Some('d') => {
                        self.pos += 1;
                        Ok(Atom::Set {
                            members: DIGITS,
                            negated: false,
                        })
                    }
                    Some(e) if ESCAPABLE.contains(e) => {
                        self.pos += 1;
                        Ok(Atom::Set {
                            members: bit(e as u8),
                            negated: false,
                        })
                    }
                    None => Err(self.error(at, "the pattern ends with `\\`")),
                    Some(e) => Err(self.error(at, escape_message(e))),
                }
            }
            '^' | '$' => Err(self.error(
                at,
                format!("anchor `{c}` is not supported (keys are always matched as whole tokens)"),
            )),
            '?' | '*' | '+' | '{' => {
                Err(self.error(at, format!("quantifier `{c}` has nothing to repeat")))
            }
            ']' | '}' => Err(self.error(at, format!("`{c}` must be escaped as `\\{c}`"))),
            c => {
                literal_char(c).map_err(|m| self.error(at, m))?;
                debug_assert!(!META.contains(c));
                self.pos += 1;
                Ok(Atom::Set {
                    members: bit(c as u8),
                    negated: false,
                })
            }
        }
    }

    /// A class; the cursor is on `[`.
    fn class(&mut self) -> Result<Atom, PatternError> {
        let open = self.pos;
        self.pos += 1;
        let negated = self.peek() == Some('^');
        if negated {
            self.pos += 1;
        }
        let mut members: Set = 0;
        let mut items = 0;
        loop {
            let at = self.pos;
            match self.peek() {
                None => return Err(self.error(open, "unclosed class `[`")),
                Some(']') => {
                    if items == 0 {
                        return Err(self.error(at, "empty class"));
                    }
                    self.pos += 1;
                    break;
                }
                Some('\\') if self.peek_at(1) == Some('d') => {
                    self.pos += 2;
                    if self.peek() == Some('-') && self.peek_at(1) != Some(']') {
                        return Err(self.error(self.pos, "`\\d` cannot start a range"));
                    }
                    members |= DIGITS;
                }
                Some(_) => {
                    let lo = self.class_char()?;
                    if self.peek() == Some('-') && self.peek_at(1) != Some(']') {
                        self.pos += 1;
                        let hi_at = self.pos;
                        if self.peek() == Some('\\') && self.peek_at(1) == Some('d') {
                            return Err(self.error(hi_at, "`\\d` cannot end a range"));
                        }
                        let hi = self.class_char()?;
                        if lo > hi {
                            return Err(self.error(
                                at,
                                format!("range `{}-{}` is out of order", lo as char, hi as char),
                            ));
                        }
                        for c in lo..=hi {
                            members |= bit(c);
                        }
                    } else {
                        members |= bit(lo);
                    }
                }
            }
            items += 1;
        }
        Ok(Atom::Set { members, negated })
    }

    /// One class character (possibly escaped); the cursor is on it.
    fn class_char(&mut self) -> Result<u8, PatternError> {
        let at = self.pos;
        let c = self.peek().expect("class character");
        match c {
            '\\' => match self.peek_at(1) {
                Some(e) if CLASS_ESCAPABLE.contains(e) => {
                    self.pos += 2;
                    Ok(e as u8)
                }
                None => Err(self.error(at, "the pattern ends with `\\`")),
                Some(e) => Err(self.error(at, escape_message(e))),
            },
            '-' => Err(self.error(
                at,
                "`-` in a class must be escaped as `\\-` or form a range",
            )),
            c => {
                literal_char(c).map_err(|m| self.error(at, m))?;
                self.pos += 1;
                Ok(c as u8)
            }
        }
    }
}

/// Whether `c` may be written as itself: printable ASCII, not a space.
fn literal_char(c: char) -> Result<(), String> {
    if c == ' ' {
        Err("a space is not allowed in a key pattern".to_string())
    } else if !c.is_ascii() || c.is_ascii_control() {
        Err(format!(
            "`{}` is not allowed: patterns contain printable ASCII characters only",
            c.escape_default()
        ))
    } else {
        Ok(())
    }
}

fn escape_message(e: char) -> String {
    match e {
        'w' => "`\\w` is not supported; write the class, e.g. `[A-Za-z0-9_]`".to_string(),
        's' | 'S' => format!("`\\{e}` is not supported (keys contain no whitespace)"),
        'b' | 'B' => {
            format!("`\\{e}` is not supported (keys are always matched as whole tokens)")
        }
        'D' | 'W' => format!("`\\{e}` is not supported; write a negated class, e.g. `[^0-9]`"),
        '1'..='9' => format!("backreference `\\{e}` is not supported"),
        e => format!("escape `\\{}` is not supported", e.escape_default()),
    }
}

/// 003/FR-001 token characters: a key's neighbours must not be one of these.
fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// A compiled key pattern: the anchored test and the unanchored prefilter (research R6, R13).
#[derive(Clone, Debug)]
pub struct Matcher {
    anchored: Regex,
    /// The same pattern unanchored: finds the next position where a key may start; the
    /// anchored test at candidate ends decides (docs/benchmarks.md "Onboarding (006)").
    search: Regex,
    max_len: usize,
}

impl Matcher {
    /// Compile a parsed pattern under `case`.
    pub fn new(pattern: &Pattern, case: CaseRule) -> Matcher {
        let body = pattern.to_regex(case);
        Matcher {
            anchored: Regex::new(&format!("^(?:{body})$")).expect("printed subset is valid"),
            search: Regex::new(&body).expect("printed subset is valid"),
            max_len: pattern.max_len(),
        }
    }

    /// Parse and compile `src`.
    pub fn compile(src: &str, case: CaseRule) -> Result<Matcher, PatternError> {
        Ok(Matcher::new(&Pattern::parse(src)?, case))
    }

    /// The key starting at byte `i` of `text`, as its end: the longest candidate end that is a
    /// token boundary within the maximum key length and gives a full match. `i` must be a token
    /// start (the caller checks the left neighbour).
    pub fn match_at(&self, text: &str, i: usize) -> Option<usize> {
        let b = text.as_bytes();
        // Keys are printable ASCII: no candidate end lies past the first other byte.
        let ascii_end = b[i..]
            .iter()
            .position(|c| !c.is_ascii_graphic())
            .map_or(b.len(), |k| i + k);
        let limit = (i + self.max_len).min(ascii_end);
        (i + 1..=limit)
            .rev()
            .filter(|&j| j == b.len() || !is_token_byte(b[j]))
            .find(|&j| self.anchored.is_match(&text[i..j]))
    }

    /// Every key in `text`, leftmost-longest at each token start, non-overlapping: (start,
    /// end) byte ranges in order.
    pub fn keys_in(&self, text: &str) -> Vec<Range<usize>> {
        let b = text.as_bytes();
        let mut out = Vec::new();
        let mut from = 0;
        while from <= b.len() {
            // Only where the unanchored pattern matches can a key start.
            let Some(m) = self.search.find_at(text, from) else {
                break;
            };
            let i = m.start();
            if i > 0 && is_token_byte(b[i - 1]) {
                from = next_char(text, i);
                continue;
            }
            match self.match_at(text, i) {
                Some(j) => {
                    out.push(i..j);
                    from = j;
                }
                None => from = next_char(text, i),
            }
        }
        out
    }

    /// 006 FR-032 (the mention scan's fourth candidate source): every token start in `text`
    /// where a key begins, with the key's end (leftmost-longest at that start), in order. Unlike
    /// [`Self::keys_in`] a start may lie inside another start's key: the scan decides which
    /// candidate consumes the text. The unanchored prefilter finds each start.
    pub fn key_starts(&self, text: &str) -> Vec<Range<usize>> {
        let b = text.as_bytes();
        let mut out = Vec::new();
        let mut from = 0;
        while from <= b.len() {
            let Some(m) = self.search.find_at(text, from) else {
                break;
            };
            let i = m.start();
            if (i == 0 || !is_token_byte(b[i - 1]))
                && let Some(j) = self.match_at(text, i)
            {
                out.push(i..j);
            }
            from = next_char(text, i);
        }
        out
    }

    /// Whether `text` may contain a key: the unanchored prefilter matches somewhere (the
    /// inbound scan's document test; never false when [`Self::key_starts`] finds a key).
    pub fn may_contain(&self, text: &str) -> bool {
        self.search.is_match(text)
    }
}

fn next_char(text: &str, i: usize) -> usize {
    i + text[i..].chars().next().map_or(1, char::len_utf8)
}

/// The key as compared under `case`: ASCII-lowercased with `ignore`, as written otherwise.
pub fn fold_key(key: &str, case: CaseRule) -> String {
    match case {
        CaseRule::Exact => key.to_string(),
        CaseRule::Ignore => key.to_ascii_lowercase(),
    }
}

/// A numbering of the schema with its compiled pattern and scope.
#[derive(Clone, Debug)]
pub struct CompiledNumbering<'s> {
    pub numbering: &'s Numbering,
    pub matcher: Matcher,
    pub scope: CompiledScope,
    /// 007 data-model.md `CompiledNumbering.forms`: `Numbering.forms` as a bit set (bit
    /// `1 << form as u8`).
    pub forms: u8,
    /// 007 data-model.md `CompiledNumbering.sections`: register document ID → the anchors of
    /// its definition sections (`Numbering.sections`). Empty: no register is restricted.
    pub sections: BTreeMap<String, BTreeSet<String>>,
}

impl CompiledNumbering<'_> {
    /// 007 FR-001: whether blocks of `form` can define this numbering's keys.
    pub fn has_form(&self, form: DefiningForm) -> bool {
        self.forms & form_bit(form) != 0
    }

    /// 007 FR-002 (research R2): the source ranges of `doc` in which blocks can define keys:
    /// `None` when `doc` is not named by `sections` (unrestricted), else the ranges of its named
    /// sections whose anchor the document declares exactly once (an anchor declared twice names
    /// no section), subsections included.
    pub fn definition_ranges(&self, doc: &Document) -> Option<Vec<Range<usize>>> {
        if self.sections.is_empty() {
            return None;
        }
        let anchors = self.sections.get(doc.id.as_ref()?.as_str())?;
        Some(
            doc.sections
                .iter()
                .filter(|s| {
                    anchors.contains(s.anchor.as_str())
                        && doc.sections.iter().filter(|o| o.anchor == s.anchor).count() == 1
                })
                .map(|s| s.range.clone())
                .collect(),
        )
    }

    /// Whether `doc` is one of this numbering's registers (by ID or document type).
    pub fn is_register(&self, doc: &Document) -> bool {
        doc.id
            .as_ref()
            .is_some_and(|id| self.numbering.registers.contains(id.as_str()))
            || doc
                .doc_type
                .as_ref()
                .is_some_and(|t| self.numbering.register_types.contains(t))
    }
}

/// Compile every numbering of `schema`, in name order. The schema is validated, so patterns
/// and scopes compile.
pub fn compile(schema: &Schema) -> Vec<CompiledNumbering<'_>> {
    schema
        .numberings
        .values()
        .map(|n| {
            let mut sections: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for a in &n.sections {
                if let Some(anchor) = a.anchor() {
                    sections
                        .entry(a.doc_id().to_string())
                        .or_default()
                        .insert(anchor.to_string());
                }
            }
            CompiledNumbering {
                numbering: n,
                matcher: Matcher::compile(&n.pattern, n.case).expect("validated pattern"),
                scope: CompiledScope::compile(&n.scope).expect("validated scope"),
                forms: n.forms.iter().fold(0, |b, f| b | form_bit(*f)),
                sections,
            }
        })
        .collect()
}

/// data-model.md `Definition`: where a register defines a key (FR-031).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub numbering: String,
    /// The key as written.
    pub key: String,
    /// The key under the numbering's case rule ([`fold_key`]).
    pub folded_key: String,
    /// Index into `Parsed.documents`.
    pub doc: usize,
    /// The text block that defines the key.
    pub block: usize,
    /// Table row, top-level list item, or heading of level 2–6.
    pub form: BlockForm,
    /// 007: the defining form the block counts as (a form of the numbering's `forms`).
    pub defining_form: DefiningForm,
    /// Source range of the row, item or heading ([`TextBlock::range`]).
    pub range: Range<usize>,
    /// Source byte offset of the key.
    pub at: usize,
    pub line: u32,
    /// The innermost section containing the definition (`Document.sections` index), `None` for
    /// the file. Entry nodes (US6) come later; a heading definition's owner is used only for
    /// citation resolution.
    pub owner: Option<usize>,
}

fn form_bit(form: DefiningForm) -> u8 {
    1 << form as u8
}

/// The defining form of a block, before the numbering's `forms` and `sections` apply
/// (006/FR-031): a top-level (not in a blockquote, list item or footnote) non-header table row,
/// list item, or heading of level 2–6; 007 FR-010: a top-level paragraph whose first inline
/// element is emphasis (`TextBlock.lead_emphasis`) is an emphasis line.
fn block_form(block: &TextBlock) -> Option<DefiningForm> {
    if !block.top_level {
        return None;
    }
    match block.form {
        BlockForm::TableRow { header } => (!header).then_some(DefiningForm::TableRow),
        BlockForm::ListItem { top_level } => top_level.then_some(DefiningForm::ListItem),
        BlockForm::Heading { level } => (level >= 2).then_some(DefiningForm::Heading),
        BlockForm::Paragraph => block
            .lead_emphasis
            .is_some()
            .then_some(DefiningForm::EmphasisLine),
    }
}

/// 007 FR-001, FR-002 (research R1, R2): the form by which `block` can define a key of `n`:
/// its form is one of `n`'s `forms` and, when `ranges` restricts the document
/// ([`CompiledNumbering::definition_ranges`]), its start lies in one of them.
fn defining_form(
    n: &CompiledNumbering<'_>,
    ranges: Option<&[Range<usize>]>,
    block: &TextBlock,
) -> Option<DefiningForm> {
    let form = block_form(block)?;
    if !n.has_form(form) {
        return None;
    }
    match ranges {
        Some(r) if !r.iter().any(|r| r.contains(&block.range.start)) => None,
        _ => Some(form),
    }
}

/// The key a block defines, if any: its rendered text, trimmed, starts with a match followed
/// by a token boundary. Returns (key, source offset of the key). 007 FR-010 (c): for an
/// emphasis line (`form`), the key must end inside the leading emphasis; 0.1.4 (FR-010 (b)
/// rule 2): failing that, inside the second line's leading emphasis after a title
/// (`TextBlock.title_emphasis`).
fn defined_key(
    m: &Matcher,
    doc: &Document,
    bi: usize,
    block: &TextBlock,
    form: DefiningForm,
) -> Option<(String, usize)> {
    match (form, &block.lead_emphasis) {
        (DefiningForm::EmphasisLine, Some(r)) => key_at(m, doc, bi, block, 0, r.end as usize)
            .or_else(|| {
                let r = block.title_emphasis.as_ref()?;
                // The key must start on the second physical line.
                key_at(m, doc, bi, block, r.start as usize, r.end as usize)
                    .filter(|(_, at)| *at < block.title_line_end)
            }),
        _ => key_at(m, doc, bi, block, 0, usize::MAX),
    }
}

/// [`defined_key`] for the block text from block-text offset `from`: the key must end at or
/// before `limit`.
fn key_at(
    m: &Matcher,
    doc: &Document,
    bi: usize,
    block: &TextBlock,
    from: usize,
    limit: usize,
) -> Option<(String, usize)> {
    let text = &block.text[from..];
    let p = from + text.len() - text.trim_start().len();
    let t = &block.text[p..];
    if let Some(rest) = t.strip_prefix('\u{0}') {
        // A code span renders as its content (`ADR-12` in backticks).
        // The boundary must be that code span (not another excluded element followed by a
        // code span later in the block).
        let next = if rest.is_empty() {
            usize::MAX
        } else {
            block.source_offset(p + 1)
        };
        let here = block.source_offset(p);
        let cs = doc
            .code_spans
            .iter()
            .find(|c| c.block == bi && c.at >= here && c.at < next)?;
        let rendered = format!("{}{rest}", cs.text);
        let end = m.match_at(&rendered, 0)?;
        return (end <= cs.text.len() && p < limit).then(|| (rendered[..end].to_string(), cs.at));
    }
    let end = m.match_at(t, 0)?;
    (p + end <= limit).then(|| (t[..end].to_string(), block.source_offset(p)))
}

/// The definitions of numbering `n` in document `di` (`content` is its normalized text), in
/// source order; empty unless the document is one of its registers.
pub fn definitions_in(
    n: &CompiledNumbering<'_>,
    di: usize,
    doc: &Document,
    content: &str,
) -> Vec<Definition> {
    if !n.is_register(doc) {
        return Vec::new();
    }
    let mut lines: Option<LineIndex> = None;
    let mut out = Vec::new();
    let ranges = n.definition_ranges(doc);
    for (bi, block) in doc.text_blocks.iter().enumerate() {
        let Some(form) = defining_form(n, ranges.as_deref(), block) else {
            continue;
        };
        let Some((key, at)) = defined_key(&n.matcher, doc, bi, block, form) else {
            continue;
        };
        let line = lines
            .get_or_insert_with(|| LineIndex::new(content))
            .line(at);
        out.push(Definition {
            numbering: n.numbering.name.clone(),
            folded_key: fold_key(&key, n.numbering.case),
            key,
            doc: di,
            block: bi,
            form: block.form,
            defining_form: form,
            range: block.range.clone(),
            at,
            line,
            owner: block.owner,
        });
    }
    out
}

/// 012 data-model.md `LocalLabel` (spec FR-020, research R5): a key that a document which is a
/// register of no numbering writes in a defining shape, its own label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalLabel {
    /// The key as written at its first defining block.
    pub key: String,
    /// The key under the numbering's case rule ([`fold_key`]).
    pub folded_key: String,
    /// The line of that block's key.
    pub line: u32,
}

/// 012 FR-020 (research R5): the local labels of numbering `n` in document `doc` (`content` is
/// its normalized text), one per key under `n`'s case rule, at its first defining block, in
/// source order. A defining shape is 006's default form of a block ([`block_form`]: a top-level
/// non-header table row, a top-level list item, a heading of level 2–6; never an emphasis line),
/// whatever `n`'s `forms` and `sections` (they restrict registers), whose rendered text starts
/// with a key of `n` by 006's definition rule ([`defined_key`]). The caller decides where labels
/// apply: only in a document that is a register of no numbering (spec FR-020). `bound(key, at)`
/// says whether the defining key `key` at source offset `at` lies in a region a matching
/// numbering binds: such a block is a citation there (FR-022) and defines no label (FR-020).
pub fn local_labels(
    n: &CompiledNumbering<'_>,
    doc: &Document,
    content: &str,
    bound: impl Fn(&str, usize) -> bool,
) -> Vec<LocalLabel> {
    let mut lines: Option<LineIndex> = None;
    let mut out: Vec<LocalLabel> = Vec::new();
    for (bi, block) in doc.text_blocks.iter().enumerate() {
        let Some(form) = block_form(block).filter(|f| *f != DefiningForm::EmphasisLine) else {
            continue;
        };
        let Some((key, at)) = defined_key(&n.matcher, doc, bi, block, form) else {
            continue;
        };
        if bound(&key, at) {
            continue;
        }
        let folded_key = fold_key(&key, n.numbering.case);
        if out.iter().any(|l| l.folded_key == folded_key) {
            continue;
        }
        let line = lines
            .get_or_insert_with(|| LineIndex::new(content))
            .line(at);
        out.push(LocalLabel {
            key,
            folded_key,
            line,
        });
    }
    out
}

/// 006 US6 (FR-054): the address that contains the definition of `key` in document `doc` (by
/// any numbering it is a register of): the innermost anchored section containing the defining
/// heading, row or item, or the file. `None` when `doc` defines no such key or has no ID. Used
/// for the suggestion of an entry address that names no entry node (a heading-defined key).
pub fn containing_address(schema: &Schema, doc: &Document, key: &str) -> Option<Address> {
    let id = doc.id.as_ref()?;
    for n in compile(schema) {
        if !n.is_register(doc) {
            continue;
        }
        let folded = fold_key(key, n.numbering.case);
        let ranges = n.definition_ranges(doc);
        for (bi, block) in doc.text_blocks.iter().enumerate() {
            let Some(form) = defining_form(&n, ranges.as_deref(), block) else {
                continue;
            };
            let Some((k, _)) = defined_key(&n.matcher, doc, bi, block, form) else {
                continue;
            };
            if fold_key(&k, n.numbering.case) == folded {
                return Some(match block.owner {
                    Some(i) => Address::section(id, &doc.sections[i].anchor),
                    None => Address::file(id),
                });
            }
        }
    }
    None
}

/// 006 US6 (FR-054): why an entry address `<id>@<key>` of an existing document names no entry
/// node: the message, the fix and the suggestion (the address that contains the key's
/// definition, for example the anchored section of a heading-defined key). `None` when `addr`
/// is not an entry address or no document has its ID (the caller's "unknown ID" case).
pub fn unknown_entry(
    schema: &Schema,
    docs: &[Document],
    addr: &Address,
) -> Option<(String, String, Option<Address>)> {
    let key = addr.entry_key()?;
    let id = addr.doc_id();
    let doc = docs
        .iter()
        .find(|d| d.id.as_ref().is_some_and(|i| i.as_str() == id))?;
    let container = containing_address(schema, doc, key);
    // 007 FR-006: when an entries numbering of this register declares `forms` or `sections`,
    // the fix says that only the definitions they let count are entries (0.1.2's text
    // otherwise).
    let entry_numberings = || {
        schema.numberings.values().filter(|n| {
            n.entries
                && (n.registers.contains(id)
                    || doc
                        .doc_type
                        .as_ref()
                        .is_some_and(|t| n.register_types.contains(t)))
        })
    };
    let restricted = entry_numberings()
        .any(|n| n.forms != DefiningForm::default_set() || !n.sections.is_empty());
    let counting = if restricted {
        ", and only where its `forms` and `sections` in plumb.toml let a block define a key"
    } else {
        ""
    };
    // 007 research R5: name emphasis-line entries only where they can exist.
    let forms = if entry_numberings().any(|n| n.forms.contains(&DefiningForm::EmphasisLine)) {
        "table-row, list-item and emphasized-line"
    } else {
        "table-row and list-item"
    };
    let fix = match &container {
        Some(c) => format!(
            "`{key}` is not an entry of `{id}` (only {forms} definitions of a numbering with `entries = true` are{counting}); use `{c}`, the address that contains it"
        ),
        None => format!(
            "use an existing entry key, or `{id}`; only {forms} definitions of a numbering with `entries = true` are entries{counting}"
        ),
    };
    Some((
        format!("`{id}` has no entry with the key `{key}`"),
        fix,
        container,
    ))
}

/// 006 US6 (FR-054): the note a refusal of `ack` or `escalate` adds for the entry addresses
/// among `addrs` that name no entry node: why, and the address that contains the key.
pub fn unknown_entry_note(schema: &Schema, parsed: &crate::Parsed, addrs: &[&Address]) -> String {
    let mut out = String::new();
    for a in addrs {
        if parsed.graph.node(a).is_some() {
            continue;
        }
        if let Some((message, fix, _)) = unknown_entry(schema, &parsed.documents, a) {
            let _ = write!(out, "; {message}: {fix}");
        }
    }
    out
}

/// data-model.md `KeyIndex`: (numbering, folded key) → its definitions, in document then
/// source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyIndex {
    pub defs: BTreeMap<(String, String), Vec<Definition>>,
}

impl KeyIndex {
    /// The definitions of every numbering in `docs`; `content(di)` is document `di`'s
    /// normalized text.
    pub fn build<'c>(
        numberings: &[CompiledNumbering<'_>],
        docs: &[Document],
        content: impl Fn(usize) -> Option<&'c str>,
    ) -> KeyIndex {
        let mut defs: BTreeMap<(String, String), Vec<Definition>> = BTreeMap::new();
        for n in numberings {
            for (di, d) in docs.iter().enumerate() {
                if !n.is_register(d) {
                    continue;
                }
                let Some(text) = content(di) else { continue };
                for def in definitions_in(n, di, d, text) {
                    defs.entry((def.numbering.clone(), def.folded_key.clone()))
                        .or_default()
                        .push(def);
                }
            }
        }
        KeyIndex { defs }
    }

    /// The definitions of `folded_key` in `numbering`.
    pub fn get(&self, numbering: &str, folded_key: &str) -> &[Definition] {
        self.defs
            .get(&(numbering.to_string(), folded_key.to_string()))
            .map_or(&[], Vec::as_slice)
    }

    /// `numbering.duplicate`: groups of two or more definitions of one key in one register
    /// document, in (numbering, key, document) order.
    pub fn duplicates(&self) -> Vec<Vec<&Definition>> {
        let mut out = Vec::new();
        for defs in self.defs.values() {
            let mut by_doc: BTreeMap<usize, Vec<&Definition>> = BTreeMap::new();
            for d in defs {
                by_doc.entry(d.doc).or_default().push(d);
            }
            out.extend(by_doc.into_values().filter(|g| g.len() > 1));
        }
        out
    }
}

/// `numbering.unknown-register`: (numbering, register ID) pairs whose ID names no document, in
/// order.
pub fn unknown_registers<'s>(schema: &'s Schema, docs: &[Document]) -> Vec<(&'s str, &'s str)> {
    let ids: std::collections::BTreeSet<&str> = docs
        .iter()
        .filter_map(|d| d.id.as_ref().map(|i| i.as_str()))
        .collect();
    schema
        .numberings
        .values()
        .flat_map(|n| {
            n.registers
                .iter()
                .filter(|r| !ids.contains(r.as_str()))
                .map(move |r| (n.name.as_str(), r.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(p: &str, case: CaseRule, text: &str) -> Vec<String> {
        let m = Matcher::compile(p, case).unwrap();
        m.keys_in(text)
            .into_iter()
            .map(|r| text[r].to_string())
            .collect()
    }

    fn exact(p: &str, text: &str) -> Vec<String> {
        keys(p, CaseRule::Exact, text)
    }

    fn invalid(p: &str) -> (usize, String) {
        match Pattern::parse(p) {
            Err(PatternError::Invalid { position, message }) => (position, message),
            other => panic!("{p}: {other:?}"),
        }
    }

    #[test]
    fn leftmost_longest_at_each_position() {
        assert_eq!(exact("ADR-1|ADR-12", "see ADR-12."), ["ADR-12"]);
        assert_eq!(
            exact("ADR-1|ADR-12", "see ADR-1, ADR-12"),
            ["ADR-1", "ADR-12"]
        );
        assert_eq!(
            exact("ADR-[0-9]+", "ADR-12 and ADR-123"),
            ["ADR-12", "ADR-123"]
        );
    }

    /// `key_starts` lists every start, also one inside another start's key, and agrees with
    /// `keys_in` on the non-overlapping ones.
    #[test]
    fn key_starts_lists_every_start() {
        let m = Matcher::compile("K[0-9](\\.K[0-9])?", CaseRule::Exact).unwrap();
        let text = "K1.K2 xK3 K4";
        let got: Vec<&str> = m.key_starts(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(got, ["K1.K2", "K2", "K4"]);
        let kept: Vec<&str> = m.keys_in(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(kept, ["K1.K2", "K4"]);
        assert!(m.may_contain(text));
        assert!(!m.may_contain("no keys here"));
    }

    #[test]
    fn whole_tokens_only() {
        assert!(exact("ADR-[0-9]+", "ADR-7a").is_empty());
        assert!(exact("ADR-[0-9]+", "xADR-7").is_empty());
        assert!(exact("ADR-[0-9]+", "ADR-7_").is_empty());
        assert!(exact("ADR-[0-9]+", "ADR-7-1").is_empty());
        assert_eq!(exact("ADR-[0-9]+", "(ADR-7)."), ["ADR-7"]);
        assert_eq!(exact("ADR-[0-9]+", "\u{0}ADR-7\u{0}"), ["ADR-7"]);
        assert_eq!(exact("B[1-9][0-9]*", "B1 B12, B0 xB3 B4b"), ["B1", "B12"]);
        // A non-ASCII neighbour is not a token character (003/FR-001).
        assert_eq!(exact("ADR-[0-9]+", "éADR-7é"), ["ADR-7"]);
    }

    #[test]
    fn a_failed_long_match_falls_back_to_a_shorter_boundary() {
        // `D-2024-03` matches `D-[0-9]{4}` only at `D-2024`, but `-` continues the token:
        // no key. `D-2024 x` is one.
        assert!(exact("D-[0-9]{4}", "D-2024-03").is_empty());
        assert_eq!(
            exact("D-[0-9]{4}(-[0-9]{2})?", "D-2024-03 D-2024"),
            ["D-2024-03", "D-2024"]
        );
        // Punctuation inside a key (`.`) with a boundary after a shorter prefix.
        assert_eq!(
            exact("K[0-9](\\.[0-9])?", "K1.2 K1. K3"),
            ["K1.2", "K1", "K3"]
        );
    }

    #[test]
    fn case_ignore_is_ascii_only() {
        assert_eq!(
            keys("ADR-[0-9]+", CaseRule::Ignore, "adr-12 Adr-3"),
            ["adr-12", "Adr-3"]
        );
        assert!(exact("ADR-[0-9]+", "adr-12").is_empty());
        // U+212A KELVIN SIGN is no `k`/`K`; U+017F LONG S is no `s`.
        assert!(keys("KPI-[0-9]+", CaseRule::Ignore, "\u{212A}PI-4").is_empty());
        assert!(keys("kpi-[0-9]+", CaseRule::Ignore, "\u{212A}PI-4").is_empty());
        assert!(keys("s-[0-9]+", CaseRule::Ignore, "\u{17F}-4").is_empty());
        assert_eq!(keys("KPI-[0-9]+", CaseRule::Ignore, "kpi-4"), ["kpi-4"]);
        let printed = Pattern::parse("k").unwrap().to_regex(CaseRule::Ignore);
        assert!(!printed.contains("(?i"), "{printed}");
    }

    #[test]
    fn class_case_expansion_before_complement() {
        let k = |p: &str, t: &str| keys(p, CaseRule::Ignore, t);
        assert!(k("[^a-c]", "B").is_empty());
        assert!(k("[^a-c]", "b").is_empty());
        assert_eq!(k("[^a-c]", "D"), ["D"]);
        assert_eq!(k("[^a-z]", "7"), ["7"]);
        assert!(k("[^a-z]", "B").is_empty());
        for ok in ["z", "Z", "A", "a", "["] {
            assert_eq!(k("[Z-a]", ok), [ok], "{ok}");
        }
        assert!(k("[Z-a]", "b").is_empty());
        assert!(k("[Z-a]", "B").is_empty());
        // Exact: `[Z-a]` is `Z`, the six characters between and `a`.
        assert!(exact("[Z-a]", "z").is_empty());
        assert!(exact("[Z-a]", "A").is_empty());
    }

    #[test]
    fn dot_digit_and_negated_classes_are_printable_ascii() {
        assert_eq!(exact("X.", "X~"), ["X~"]);
        assert!(exact("X.", "Xé").is_empty());
        assert!(exact("X[^0-9]", "Xé").is_empty());
        assert_eq!(exact("X[^0-9]", "X!"), ["X!"]);
        assert!(exact("\\d+", "\u{663}").is_empty()); // ARABIC-INDIC DIGIT THREE
        assert_eq!(exact("\\d+", "42"), ["42"]);
    }

    #[test]
    fn escapes_and_class_members() {
        assert_eq!(exact("A\\.B", "A.B"), ["A.B"]);
        assert_eq!(exact("A[\\]\\-\\\\]", "A]"), ["A]"]);
        assert_eq!(exact("A[\\-]", "A- x"), ["A-"]); // a key may end in `-`
        assert_eq!(exact("A[x^]", "A^"), ["A^"]);
        assert_eq!(exact("A[[]", "A["), ["A["]);
        assert_eq!(exact("[\\d.]+", "1.2"), ["1.2"]);
    }

    #[test]
    fn invalid_positions() {
        assert_eq!(invalid("ADR-(?=1)").0, 5);
        assert_eq!(invalid("(A)\\1").0, 4);
        assert!(invalid("(A)\\1").1.contains("backreference"));
        assert_eq!(invalid("^ADR").0, 1);
        assert_eq!(invalid("ADR$").0, 4);
        assert_eq!(invalid("A\\w").0, 2);
        assert_eq!(invalid("A\\s").0, 2);
        assert_eq!(invalid("A\\b").0, 2);
        assert_eq!(invalid("A\\D").0, 2);
        assert_eq!(invalid("A\\p{L}").0, 2);
        assert_eq!(invalid("A+?").0, 3);
        assert_eq!(invalid("A*?").0, 3);
        assert_eq!(invalid("A{2}?").0, 5);
        assert_eq!(invalid("AB{2,}").0, 3);
        assert_eq!(invalid("A{3,2}").0, 2);
        assert_eq!(invalid("A{1,65}").0, 2);
        assert_eq!(invalid("A{x}").0, 2);
        assert_eq!(invalid("ADR\u{2013}1").0, 4);
        assert_eq!(invalid("A B").0, 2);
        assert_eq!(invalid("A**").0, 3);
        assert_eq!(invalid("*A").0, 1);
        assert_eq!(invalid("A)").0, 2);
        assert_eq!(invalid("(A").0, 1);
        assert_eq!(invalid("A|").0, 3);
        assert_eq!(invalid("|A").0, 1);
        assert_eq!(invalid("(|A)").0, 2);
        assert_eq!(invalid("[A").0, 1);
        assert_eq!(invalid("A[]").0, 3);
        assert_eq!(invalid("A[-a]").0, 3);
        assert_eq!(invalid("A[a-]").0, 4);
        assert_eq!(invalid("A[z-a]").0, 3);
        assert_eq!(invalid("A[\\w]").0, 3);
        assert_eq!(invalid("A[é]").0, 3);
        assert_eq!(invalid("A]").0, 2);
        assert_eq!(invalid("A}").0, 2);
        assert_eq!(invalid("A\\").0, 2);
        // Positions count characters, not bytes.
        assert_eq!(invalid("é").0, 1);
        assert_eq!(invalid("Aé$").0, 2);
    }

    #[test]
    fn matches_empty() {
        for p in ["", "A?", "A*", "(A|B?)", "A{0}", "(A?)(B*)", "A?|B"] {
            assert_eq!(Pattern::parse(p), Err(PatternError::MatchesEmpty), "{p}");
        }
        assert!(Pattern::parse("A?B").is_ok());
    }

    #[test]
    fn alphabet_and_max_len() {
        let p = Pattern::parse("ADR-[1-9][0-9]*").unwrap();
        assert!(p.fits_entry_key_alphabet(CaseRule::Exact));
        assert_eq!(p.max_len(), MAX_KEY_LEN);
        assert_eq!(Pattern::parse("B[0-9]{1,3}").unwrap().max_len(), 4);
        assert_eq!(Pattern::parse("(AB|C){2}").unwrap().max_len(), 4);
        assert!(
            !Pattern::parse("A.")
                .unwrap()
                .fits_entry_key_alphabet(CaseRule::Exact)
        );
        assert!(
            !Pattern::parse("A[^a]")
                .unwrap()
                .fits_entry_key_alphabet(CaseRule::Exact)
        );
        assert!(
            !Pattern::parse("A/1")
                .unwrap()
                .fits_entry_key_alphabet(CaseRule::Exact)
        );
        assert!(
            Pattern::parse("A\\.1")
                .unwrap()
                .fits_entry_key_alphabet(CaseRule::Exact)
        );
        // `{0}` contributes nothing.
        assert!(
            Pattern::parse("A/{0}B")
                .unwrap()
                .fits_entry_key_alphabet(CaseRule::Exact)
        );
    }

    #[test]
    fn printed_regex_is_explicit_ascii() {
        let p = Pattern::parse("A.\\d[^a]").unwrap();
        assert_eq!(
            p.to_regex(CaseRule::Exact),
            r"A[\x21-\x7E][\x30-\x39][\x21-\x60\x62-\x7E]"
        );
        assert_eq!(
            Pattern::parse("a(b|c)?")
                .unwrap()
                .to_regex(CaseRule::Ignore),
            r"[\x41\x61](?:[\x42\x62]|[\x43\x63])?"
        );
        assert_eq!(
            Pattern::parse("x{2,3}").unwrap().to_regex(CaseRule::Exact),
            "x{2,3}"
        );
    }

    /// 012 T026 (spec rows K4–K8, K17): the local labels of numbering `dec` of
    /// `tests/fixtures/ab012-keys` in a document with `body`, as (key, line).
    fn labels(body: &str) -> Vec<(String, u32)> {
        let schema = crate::schema::parse_schema(include_str!(
            "../../../tests/fixtures/ab012-keys/plumb.toml"
        ))
        .unwrap();
        let mut c = crate::Corpus::new(schema);
        let text = format!("---\nid: note-x\ntype: note\ntitle: X\n---\n# X\n\n{body}");
        c.insert_file(crate::model::RelPath::new("notes/x.md").unwrap(), &text);
        let parsed = c.parse();
        let numberings = compile(&c.schema);
        let dec = numberings
            .iter()
            .find(|n| n.numbering.name == "dec")
            .unwrap();
        local_labels(dec, &parsed.documents[0], &text, |_, _| false)
            .into_iter()
            .map(|l| (l.key, l.line))
            .collect()
    }

    fn one(key: &str, line: u32) -> Vec<(String, u32)> {
        vec![(key.to_string(), line)]
    }

    #[test]
    fn k04_table_row_defines_a_label_the_header_does_not() {
        assert_eq!(
            labels("| Option | Summary |\n|---|---|\n| B3 | option C |\n"),
            one("B3", 10)
        );
    }

    #[test]
    fn k05_header_row_is_no_defining_shape() {
        assert_eq!(labels("| B1 | B2 |\n|----|----|\n"), []);
    }

    #[test]
    fn k06_nested_list_item_is_no_defining_shape() {
        assert_eq!(labels("- Steps\n  - B1. sub-step\n"), []);
    }

    #[test]
    fn k07_emphasis_around_the_key_is_fine() {
        assert_eq!(labels("- **B1.** Gather\n"), one("B1", 8));
        assert_eq!(labels("- `B2` Keep\n"), one("B2", 8));
        assert_eq!(labels("## B3 — Session\n"), one("B3", 8));
    }

    #[test]
    fn k08_paragraph_and_emphasis_line_are_no_defining_shape() {
        assert_eq!(labels("B1 is done.\n"), []);
        assert_eq!(labels("*B1 · accepted*\n"), []);
        assert_eq!(labels("> - B1. quoted\n"), []);
    }

    #[test]
    fn k17_whole_tokens_and_first_block_per_key() {
        assert_eq!(labels("- B12. Gather\n"), one("B12", 8));
        assert_eq!(labels("- B1x. Gather\n"), []);
        assert_eq!(
            labels("- B1. One\n- B1. Again\n- B2. Two\n"),
            vec![("B1".to_string(), 8), ("B2".to_string(), 10)]
        );
    }
}
