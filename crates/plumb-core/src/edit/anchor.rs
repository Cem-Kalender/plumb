//! 010 US1 `plumb anchor <scope> <heading> [--line <n>] [--anchor <name>]` (spec FR-001–FR-008,
//! research R8; data-model.md `AnchorResult`).
//!
//! The rule: the heading named in the scope gets an anchor marker as the first line of its
//! marker block, its name derived from the heading text (FR-004) or the explicit `--anchor`
//! (FR-005); an existing anchor is reported, never changed (FR-003); anything that is not
//! exactly one anchorable heading is refused (FR-002) and nothing is written.
//!
//! - **Candidates** (FR-001): the top-level headings of level 2–6 (001's section rule) that start
//!   inside the scope's range (the file, or the section's range) and whose heading text (008's
//!   rendered text: text and code span contents, breaks as spaces; whitespace runs collapsed,
//!   trimmed) equals `<heading>` byte for byte; `--line` keeps the one starting on that line.
//! - **No candidate** (FR-002): the same text on a heading inside a container (blockquote, list,
//!   footnote) is `anchor.not-a-section`, else on a level-1 heading `marker.level1`, else
//!   `anchor.no-heading` with the closest heading text of the scope (`hints::closest`).
//! - **Name** (FR-004): ASCII-lowercased, every run of characters other than `a-z0-9` one `-`,
//!   no leading or trailing `-`, cut at the last `-` boundary to at most 48 bytes, or to the
//!   schema's `[anchor] max_len` when that is smaller (a longer name would be `anchor.format`);
//!   a name already an anchor of the file (valid or rejected) takes the first free `-2`,
//!   `-3`, … suffix (the base cut by the same rule so that the whole name fits).
//! - **Write** (FR-006): one marker line directly after the heading (after a setext underline),
//!   before any existing marker line, through [`EditPlan`] (the CLI keeps the file's line
//!   ending). The result is validated in memory as `link` is: a finding the new anchor would
//!   introduce is the refusal, and the anchor must be read back as the heading's anchor.

use std::collections::BTreeSet;
use std::ops::Range;

use pulldown_cmark::{Event, MetadataBlockKind, Parser, Tag, TagEnd};
use serde::Serialize;

use super::link::introduced;
use super::{EditPlan, LineEdits};
use crate::heading_names::title;
use crate::model::{Address, RelPath, is_slug};
use crate::parse::Document;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::{container_end, container_start};
use crate::validate::validate_parsed;
use crate::{Corpus, InputError, Parsed};

/// What `plumb anchor` is asked to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct AnchorRequest<'a> {
    /// A corpus file path, a document ID or a section address (FR-001).
    pub scope: &'a str,
    /// The heading text, byte for byte (008/FR-030's rendered, collapsed, trimmed text).
    pub heading: &'a str,
    /// `--line`: the line the heading starts on.
    pub line: Option<u32>,
    /// `--anchor`: the anchor to use as given (FR-005).
    pub anchor: Option<&'a str>,
    /// 012 FR-005 `--dry-run`: plan, validate and report exactly as the write would; the plan
    /// is returned but the result says nothing was written (`created: false`, `dry_run: true`).
    pub dry_run: bool,
}

/// data-model.md `AnchorResult` (contracts/json.md `anchor`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorResult {
    /// `<id>#<anchor>`; `null` on refusal; always present.
    #[cfg_attr(feature = "json-schema", schemars(required, extend("type" = ["string", "null"])))]
    pub address: Option<String>,
    /// The file of the heading (absent on refusal).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<RelPath>,
    /// The anchor marker's line (absent on refusal).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// `false` when the heading was already anchored (nothing written), on refusal, or with
    /// `--dry-run` (012 FR-005).
    pub created: bool,
    /// 012 FR-006 (review 012-us1-1): `true` when the heading already had its anchor (FR-003:
    /// reported, nothing written), dry run or not; `false` for a new anchor (written or, with
    /// `--dry-run`, planned) and on refusal. Always present.
    pub already_anchored: bool,
    /// 012 FR-005: `true` with `--dry-run`; omitted when false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dry_run: bool,
    /// Why nothing was written (absent on success).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<AnchorRefusal>,
    /// 012 FR-004: the mention changes of the write (empty lists for an existing anchor);
    /// absent on refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention_changes: Option<crate::mention_changes::MentionChanges>,
    /// 012 FR-013: with `{ headings = true }`, on a created or dry-run new anchor: the title's
    /// name status; omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_name: Option<TitleName>,
    /// 012 FR-007: the problems of `plumb.notlinks` (a malformed line makes the run incomplete;
    /// the exit code and the write are unchanged); omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
}

/// data-model.md `TitleName` (012 FR-013): the anchored heading's title as a name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct TitleName {
    /// The title (008 FR-030: the heading text, a counting `heading`-form key removed).
    pub title: String,
    /// FR-010: no other heading has the title, so it names the new section.
    pub carries_name: bool,
    /// The number of headings with that title, this one included.
    pub headings: usize,
    /// With `carries_name`: D, the documents holding an open name mention of the new section
    /// after the write; omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documents: Option<usize>,
    /// With `carries_name`: N, the scanned documents; omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scanned: Option<usize>,
    /// With `carries_name`: D² > N (FR-011); omitted otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common: Option<bool>,
    /// With `common`: the `quiet_names` setting that would quiet the title, as the text prints
    /// it: the entries in force (as written, in their order), then the title unless listed
    /// (review 012-us2-1, Principle IV); omitted otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiet_names: Vec<String>,
}

/// data-model.md `AnchorResult.refused`: the rule, the location (`null` for an argument that
/// names no place in a file), the value, what to do, and for `anchor.ambiguous-heading` the
/// command per candidate.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorRefusal {
    /// `anchor.no-document`, `anchor.no-heading`, `anchor.ambiguous-heading`,
    /// `anchor.not-a-section`, `anchor.name-required`, `anchor.exists` (010 FR-061, not
    /// validation rules), `anchor.format`, `anchor.duplicate`, `marker.level1` (001 meaning),
    /// or the rule of a finding the new anchor would introduce.
    pub rule: &'static str,
    pub path: Option<RelPath>,
    pub line: Option<u32>,
    pub value: String,
    pub hint: String,
    /// `anchor.ambiguous-heading`: every candidate heading, by line; empty otherwise.
    pub candidates: Vec<AnchorCandidate>,
}

/// One heading of an `anchor.ambiguous-heading` refusal and the command that anchors it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AnchorCandidate {
    pub line: u32,
    pub command: String,
}

/// A run of `plumb anchor`: the result, the plan (one marker line, or empty), whether all input
/// was processed, and input errors (exit 5; nothing is planned then).
#[derive(Clone, Debug, Default)]
pub struct AnchorRun {
    pub result: AnchorResult,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
    /// 012 FR-009 (research R12): |A|, the number of documents the mention report measured
    /// (its budget class); `None` when no anchor is planned. Not part of the JSON result.
    pub affected: Option<usize>,
}

/// FR-004: the most bytes a derived name has before the schema's own limit.
pub const NAME_MAX: usize = 48;

const NO_DOCUMENT: &str = "anchor.no-document";
const NO_HEADING: &str = "anchor.no-heading";
const DUPLICATE: &str = "anchor.duplicate";
const AMBIGUOUS: &str = "anchor.ambiguous-heading";
const NOT_A_SECTION: &str = "anchor.not-a-section";
const NAME_REQUIRED: &str = "anchor.name-required";
const EXISTS: &str = "anchor.exists";

/// Plan `plumb anchor` (FR-001–FR-006).
pub fn anchor(corpus: &Corpus, req: &AnchorRequest<'_>) -> AnchorRun {
    if !corpus.input_errors.is_empty() {
        return AnchorRun {
            complete: false,
            errors: corpus.input_errors.clone(),
            ..AnchorRun::default()
        };
    }
    let parsed = corpus.parse();
    match plan(corpus, &parsed, req) {
        Ok((mut result, plan, affected)) => {
            // 012 FR-007: `plumb.notlinks` is read as an advisory reader.
            let (problems, ok) = crate::notlinks::advisory_state(corpus);
            result.notlinks_problems = problems;
            AnchorRun {
                result,
                plan,
                complete: ok,
                errors: Vec::new(),
                affected,
            }
        }
        Err(r) => AnchorRun {
            result: AnchorResult {
                refused: Some(*r),
                ..AnchorResult::default()
            },
            complete: true,
            ..AnchorRun::default()
        },
    }
}

/// One heading of the file, top-level or inside a container.
#[derive(Clone, Debug)]
pub struct Head {
    pub level: u8,
    /// Source offset of the heading's start.
    pub start: usize,
    /// First and last line (a setext heading ends on its underline).
    pub line: u32,
    pub end_line: u32,
    /// 008/FR-030's heading text (`None` when nothing is left).
    pub text: Option<String>,
    pub nested: bool,
}

/// Every heading of the normalized file `text`, in source order, as the parser reads them
/// (frontmatter and plumb's managed block left out; a heading inside a blockquote, list item,
/// footnote or definition list is `nested`). Public for 010 US3/US4 (`plumb-related`): a
/// segment's heading text and its `anchor_command` are this text, so the printed command
/// names exactly the heading `plumb anchor` finds.
pub fn headings(text: &str, managed: Option<&Range<usize>>) -> Vec<Head> {
    let lines = LineIndex::new(text);
    let mut out = Vec::new();
    let mut containers: usize = 0;
    let mut in_metadata = false;
    let mut open: Option<(Head, String)> = None;
    for (event, range) in
        Parser::new_ext(text, crate::parse::markdown::options()).into_offset_iter()
    {
        if managed.is_some_and(|m| m.contains(&range.start)) {
            continue;
        }
        if in_metadata {
            in_metadata = !matches!(event, Event::End(TagEnd::MetadataBlock(_)));
            continue;
        }
        if let Some((_, t)) = open.as_mut() {
            match event {
                Event::End(TagEnd::Heading(_)) => {
                    let (mut h, t) = open.take().expect("open heading");
                    h.text = title(t.trim(), None);
                    // The last line holding a byte of the heading (not its line break).
                    let end = text[..range.end].trim_end_matches(['\n', '\r']).len();
                    h.end_line = lines.line(end.saturating_sub(1).max(h.start));
                    out.push(h);
                }
                Event::Text(x) | Event::Code(x) => t.push_str(&x),
                Event::SoftBreak | Event::HardBreak => t.push(' '),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => in_metadata = true,
            Event::Start(Tag::Heading { level, .. }) => {
                let line = lines.line(range.start);
                open = Some((
                    Head {
                        level: level as u8,
                        start: range.start,
                        line,
                        end_line: line,
                        text: None,
                        nested: containers > 0,
                    },
                    String::new(),
                ));
            }
            Event::Start(container_start!()) => containers += 1,
            Event::End(container_end!()) => containers = containers.saturating_sub(1),
            _ => {}
        }
    }
    out
}

/// A word of a shell command line: plain only when its first byte is an ASCII letter or digit,
/// `.` or `/` and every other byte is in `[A-Za-z0-9#/._:=@+-]`; single-quoted otherwise (`'`
/// as `'\''`). No plain word can then start an option, a comment or any shell expansion (`~`,
/// zsh's `=`, `!` history), in sh, bash or zsh with their default options. Under zsh's
/// non-default `extendedglob` option a `#` inside a plain word (a section address) is a glob
/// operator, as in every address plumb printed before 010; quote such a word there.
fn shell_word(s: &str) -> String {
    let plain = s
        .bytes()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'/')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"#/._:=@+-".contains(&c));
    if plain {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Every `plumb anchor` command plumb prints (candidates, hints, `plumb related`): the options
/// first, then `--`, then the scope and the heading, each a [`shell_word`], so any heading text
/// (one starting with `-` or `#` included) runs as printed:
/// `plumb anchor [--line <n>] [--anchor <name>] -- <scope> <heading>`.
pub fn anchor_command(
    scope: &str,
    heading: &str,
    line: Option<u32>,
    anchor: Option<&str>,
) -> String {
    let mut c = String::from("plumb anchor");
    if let Some(n) = line {
        c.push_str(&format!(" --line {n}"));
    }
    if let Some(a) = anchor {
        c.push_str(&format!(" --anchor {}", shell_word(a)));
    }
    c.push_str(&format!(
        " -- {} {}",
        shell_word(scope),
        shell_word(heading)
    ));
    c
}

/// The candidate command of an ambiguous heading: the request with `--line <n>`.
fn command(req: &AnchorRequest<'_>, line: u32) -> String {
    anchor_command(req.scope, req.heading, Some(line), req.anchor)
}

fn refusal(
    rule: &'static str,
    path: Option<&RelPath>,
    line: Option<u32>,
    value: &str,
    hint: String,
) -> Box<AnchorRefusal> {
    Box::new(AnchorRefusal {
        rule,
        path: path.cloned(),
        line,
        value: value.to_string(),
        hint,
        candidates: Vec::new(),
    })
}

/// FR-001: the scope's document (a usable, unambiguous ID) and source range.
fn scope<'p>(
    corpus: &Corpus,
    parsed: &'p Parsed,
    scope: &str,
) -> Result<(&'p Document, Range<usize>), Box<AnchorRefusal>> {
    let g = &parsed.graph;
    let usable = |a: &Address| g.node(a).is_some() && !g.is_ambiguous(a);
    let no = |hint: String| refusal(NO_DOCUMENT, None, None, scope, hint);
    let by_path = RelPath::new(scope)
        .ok()
        .and_then(|p| parsed.documents.iter().find(|d| d.path == p));
    if let Some(d) = by_path {
        return match d.file_address() {
            Some(a) if usable(&a) => Ok((d, 0..corpus.files()[&d.path].len())),
            Some(a) => Err(no(format!(
                "the ID `{a}` of {scope} is declared more than once; make it unique first (see plumb validate)"
            ))),
            None => Err(no(format!(
                "{scope} has no usable ID, so its sections cannot have addresses; give it an `id` first (see plumb validate)"
            ))),
        };
    }
    let addr = match Address::parse(scope) {
        Some(a) if !a.is_entry() => a,
        _ => {
            return Err(no(
                "pass a corpus file path, a document ID or a section address `<id>#<anchor>`"
                    .to_string(),
            ));
        }
    };
    if g.is_ambiguous(&addr) {
        return Err(no(format!(
            "`{scope}` is declared more than once; make it unique first (see plumb validate)"
        )));
    }
    if g.node(&addr).is_none() {
        let ids = parsed
            .documents
            .iter()
            .filter_map(|d| d.file_address().filter(|a| usable(a)));
        let ids: Vec<String> = ids.map(|a| a.to_string()).collect();
        let hint = match addr.anchor() {
            Some(a) if ids.iter().any(|i| i == addr.doc_id()) => {
                format!(
                    "`{}` has no section with the anchor `{a}`; pass the document ID or an existing section address",
                    addr.doc_id()
                )
            }
            _ => match crate::hints::closest(addr.doc_id(), ids.iter().map(String::as_str)) {
                Some(c) => format!(
                    "no document has the ID `{}`; did you mean `{c}`?",
                    addr.doc_id()
                ),
                None => format!(
                    "no document has the ID `{}`; pass a corpus file path, a document ID or a section address",
                    addr.doc_id()
                ),
            },
        };
        return Err(no(hint));
    }
    let d = parsed
        .documents
        .iter()
        .find(|d| d.id.as_ref().is_some_and(|i| i.as_str() == addr.doc_id()))
        .expect("a node has a document");
    match addr.anchor() {
        None => Ok((d, 0..corpus.files()[&d.path].len())),
        Some(a) => {
            let s = d
                .sections
                .iter()
                .find(|s| s.anchor.as_str() == a)
                .expect("a section node has a section");
            Ok((d, s.range.clone()))
        }
    }
}

/// FR-004: `name` cut to at most `max` bytes at its last `-` boundary (at `max` when there is
/// none).
fn cut(name: &str, max: usize) -> &str {
    if name.len() <= max {
        return name;
    }
    if name.as_bytes()[max] == b'-' {
        return &name[..max];
    }
    match name[..max].rfind('-') {
        Some(i) if i > 0 => &name[..i],
        _ => &name[..max],
    }
}

/// FR-004: the name derived from heading text `text`, cut to `max` bytes; `None` when the text
/// has a non-ASCII letter or digit (D1) or the name is empty.
pub fn derived_name(text: &str, max: usize) -> Option<String> {
    if text.chars().any(|c| !c.is_ascii() && c.is_alphanumeric()) {
        return None;
    }
    let mut name = String::with_capacity(text.len());
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            name.push(c);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_end_matches('-');
    let name = cut(name, max);
    (!name.is_empty()).then(|| name.to_string())
}

/// FR-004: `base` if free, else the first free of `<base>-2`, `<base>-3`, …, each cut so that
/// the whole name has at most `max` bytes.
pub fn free_name(base: &str, taken: &BTreeSet<String>, max: usize) -> String {
    if !taken.contains(base) {
        return base.to_string();
    }
    (2u32..)
        .map(|n| {
            let suffix = format!("-{n}");
            let room = max.saturating_sub(suffix.len()).max(1);
            format!("{}{suffix}", cut(base, room))
        })
        .find(|c| !taken.contains(c))
        .expect("a free suffix exists")
}

/// The whole command: the scope, the heading, the name, the edit and its check.
fn plan(
    corpus: &Corpus,
    parsed: &Parsed,
    req: &AnchorRequest<'_>,
) -> Result<(AnchorResult, EditPlan, Option<usize>), Box<AnchorRefusal>> {
    let (d, range) = scope(corpus, parsed, req.scope)?;
    let path = &d.path;
    // 012 FR-042: no heading of a generated file is anchored (also not with `--dry-run`).
    if corpus.is_generated(path) {
        return Err(refusal(
            crate::validate::finding::RuleCode::GeneratedFile.as_str(),
            Some(path),
            None,
            path.as_str(),
            format!(
                "{}; anchor the heading in the source the file is generated from",
                super::generated_message(path)
            ),
        ));
    }
    let text = &corpus.files()[path];
    let id = d.id.as_ref().expect("a usable document has an ID");
    let all = headings(text, d.managed.as_ref());
    let in_scope = |h: &&Head| range.contains(&h.start) && req.line.is_none_or(|n| n == h.line);
    let named = |h: &&Head| h.text.as_deref() == Some(req.heading);
    let cands: Vec<&Head> = all
        .iter()
        .filter(in_scope)
        .filter(named)
        .filter(|h| !h.nested && (2..=6).contains(&h.level))
        .collect();
    let h = match cands.as_slice() {
        [h] => *h,
        [] => return Err(no_candidate(req, path, &all, &range)),
        several => {
            let mut r = refusal(
                AMBIGUOUS,
                Some(path),
                Some(several[0].line),
                req.heading,
                format!(
                    "{} headings in the scope have this text; rerun with `--line` naming the one to anchor (the commands below)",
                    several.len()
                ),
            );
            r.candidates = several
                .iter()
                .map(|h| AnchorCandidate {
                    line: h.line,
                    command: command(req, h.line),
                })
                .collect();
            return Err(r);
        }
    };
    // FR-003: an anchored heading is reported, never changed.
    if let Some(s) = d.sections.iter().find(|s| s.heading_line == h.line) {
        let address = Address::section(id, &s.anchor).to_string();
        // FR-003: an anchor another marker of the file also declares names no one section.
        let twice = d
            .sections
            .iter()
            .any(|o| o.anchor == s.anchor && o.anchor_line != s.anchor_line);
        if twice {
            return Err(refusal(
                DUPLICATE,
                Some(path),
                Some(s.anchor_line),
                s.anchor.as_str(),
                format!(
                    "another marker of {path} also declares the anchor `{}`, so `{address}` names no one section; rename one of the two markers in the file, then rerun",
                    s.anchor.as_str()
                ),
            ));
        }
        if let Some(a) = req.anchor.filter(|a| *a != s.anchor.as_str()) {
            return Err(refusal(
                EXISTS,
                Some(path),
                Some(s.anchor_line),
                a,
                format!(
                    "the heading is already anchored as `{address}`; an existing anchor is never changed (rename it with plumb rename-id)"
                ),
            ));
        }
        return Ok((
            AnchorResult {
                address: Some(address),
                path: Some(path.clone()),
                line: Some(s.anchor_line),
                created: false,
                dry_run: req.dry_run,
                already_anchored: true,
                refused: None,
                // 012 FR-004: an existing anchor changes nothing.
                mention_changes: Some(Default::default()),
                title_name: None,
                notlinks_problems: Vec::new(),
            },
            EditPlan::default(),
            None,
        ));
    }
    if let Some(x) = d.rejected_anchors.iter().find(|x| x.heading_line == h.line) {
        return Err(refusal(
            "anchor.format",
            Some(path),
            Some(x.line),
            &x.value,
            "the heading already has an anchor marker whose anchor is not valid; correct that anchor (lowercase ASCII letters, digits and single hyphens) instead".to_string(),
        ));
    }
    let max = corpus.schema.anchor.max_len;
    let taken: BTreeSet<String> = d
        .sections
        .iter()
        .map(|s| s.anchor.as_str().to_string())
        .chain(d.rejected_anchors.iter().map(|x| x.value.clone()))
        .collect();
    let name = match req.anchor {
        Some(a) => {
            if !is_slug(a) || a.len() > max {
                return Err(refusal(
                    "anchor.format",
                    Some(path),
                    Some(h.line),
                    a,
                    format!(
                        "pass an anchor of lowercase ASCII letters, digits and single hyphens, at most {max} bytes"
                    ),
                ));
            }
            if taken.contains(a) {
                let line = d
                    .sections
                    .iter()
                    .find(|s| s.anchor.as_str() == a)
                    .map(|s| s.anchor_line)
                    .or_else(|| {
                        d.rejected_anchors
                            .iter()
                            .find(|x| x.value == a)
                            .map(|x| x.line)
                    });
                return Err(refusal(
                    DUPLICATE,
                    Some(path),
                    line,
                    a,
                    format!("`{a}` is already an anchor in {path}; pass another `--anchor`"),
                ));
            }
            a.to_string()
        }
        None => {
            let text = h.text.as_deref().unwrap_or_default();
            let hint = if text.chars().any(|c| !c.is_ascii() && c.is_alphanumeric()) {
                "the heading has a letter or digit outside ASCII, so no anchor name is derived from it: rerun with `--anchor <name>` (lowercase ASCII letters, digits and hyphens)"
            } else {
                "the heading has no ASCII letter or digit, so the derived anchor name is empty: rerun with `--anchor <name>` (lowercase ASCII letters, digits and hyphens)"
            };
            match derived_name(text, NAME_MAX.min(max)) {
                Some(base) => free_name(&base, &taken, NAME_MAX.min(max)),
                None => {
                    return Err(refusal(
                        NAME_REQUIRED,
                        Some(path),
                        Some(h.line),
                        req.heading,
                        hint.to_string(),
                    ));
                }
            }
        }
    };
    // FR-006: the marker line directly after the heading.
    let marker_line = h.end_line + 1;
    let mut le = LineEdits::default();
    le.insert(marker_line, format!("<!-- plumb:anchor {name} -->\n"));
    let file = le.into_file_edit(path, text).expect("one insertion");
    let plan = EditPlan {
        files: vec![file],
        ..EditPlan::default()
    };
    // As `link`: no finding the new anchor introduces, and the anchor read back.
    let before = validate_parsed(corpus, parsed).result.findings;
    let applied = plan.apply(corpus);
    let applied_parsed = applied.parse();
    let after = validate_parsed(&applied, &applied_parsed).result.findings;
    if let Some(f) = introduced(&before, &after).first() {
        // Located on disk: a line of the edited file after the marker is one line earlier
        // there; a finding on the marker itself names the heading it would anchor.
        let line = match f.line {
            n if f.path != *path || n < marker_line => n,
            n if n == marker_line => h.line,
            n => n - 1,
        };
        return Err(refusal(
            f.rule.as_str(),
            Some(&f.path),
            Some(line),
            &f.value,
            format!(
                "the anchor would make validation report: {} (fix: {}); nothing was changed",
                f.message, f.fix
            ),
        ));
    }
    // Internal check, unreachable from any input: the marker is a whole line directly after
    // the heading's last line (its underline for setext), and that heading is never nested
    // (FR-002), so the line starts an HTML comment block at the top level that the parser reads
    // as the heading's anchor. Kept so that a future parser change refuses rather than writes a
    // marker that anchors nothing (unit test `read_back_*`).
    if !read_back(&applied_parsed, path, &name, h.line, marker_line) {
        return Err(refusal(
            "marker.misplaced",
            Some(path),
            Some(h.line),
            req.heading,
            "plumb cannot write an anchor marker under this heading that it would read back; nothing was changed. Add the marker by hand, then run plumb validate".to_string(),
        ));
    }
    let address = format!("{id}#{name}");
    // 012 FR-004: the mention changes of the write.
    let report = crate::mention_changes::anchor_changes(
        (corpus, parsed),
        (&applied, &applied_parsed),
        path,
        marker_line,
        &Address::parse(&address).expect("a valid anchor makes an address"),
        h.text.as_deref(),
    );
    Ok((
        AnchorResult {
            address: Some(address),
            path: Some(path.clone()),
            line: Some(marker_line),
            created: !req.dry_run,
            dry_run: req.dry_run,
            already_anchored: false,
            refused: None,
            mention_changes: Some(report.changes),
            title_name: report.title_name,
            notlinks_problems: Vec::new(),
        },
        plan,
        Some(report.affected),
    ))
}

/// The anchor `name` reads back from `parsed` as the section of the heading on `heading_line`
/// in `path`, its marker on `marker_line`.
fn read_back(
    parsed: &Parsed,
    path: &RelPath,
    name: &str,
    heading_line: u32,
    marker_line: u32,
) -> bool {
    parsed
        .documents
        .iter()
        .filter(|x| x.path == *path)
        .flat_map(|x| x.sections.iter())
        .any(|s| {
            s.anchor.as_str() == name
                && s.heading_line == heading_line
                && s.anchor_line == marker_line
        })
}

/// FR-002 without a candidate: a heading with the text inside a container, else at level 1,
/// else none (with the closest heading text of the scope).
fn no_candidate(
    req: &AnchorRequest<'_>,
    path: &RelPath,
    all: &[Head],
    range: &Range<usize>,
) -> Box<AnchorRefusal> {
    let in_scope = |h: &&Head| range.contains(&h.start) && req.line.is_none_or(|n| n == h.line);
    let named = |h: &&Head| h.text.as_deref() == Some(req.heading);
    if let Some(h) = all.iter().filter(in_scope).filter(named).find(|h| h.nested) {
        return refusal(
            NOT_A_SECTION,
            Some(path),
            Some(h.line),
            req.heading,
            "the heading is inside a blockquote, list or footnote, so it is not a section and cannot have an anchor; move it out of the container first".to_string(),
        );
    }
    if let Some(h) = all
        .iter()
        .filter(in_scope)
        .filter(named)
        .find(|h| h.level == 1)
    {
        return refusal(
            "marker.level1",
            Some(path),
            Some(h.line),
            req.heading,
            "a level-1 (`#`) heading cannot have an anchor; the document's own ID addresses it"
                .to_string(),
        );
    }
    let texts: BTreeSet<&str> = all
        .iter()
        .filter(|h| range.contains(&h.start) && !h.nested && (2..=6).contains(&h.level))
        .filter_map(|h| h.text.as_deref())
        .collect();
    let at = req
        .line
        .map(|n| format!(" starting on line {n}"))
        .unwrap_or_default();
    let hint = match crate::hints::closest(req.heading, texts.iter().copied()) {
        Some(c) => format!(
            "no level-2 to level-6 heading{at} has this text; the closest heading is \"{c}\": {}",
            command_plain(req, &c)
        ),
        None if req.line.is_some() && texts.contains(req.heading) => format!(
            "no heading with this text starts on line {}; rerun without `--line` to list the lines",
            req.line.unwrap_or_default()
        ),
        None => format!(
            "no level-2 to level-6 heading{at} has this text (byte for byte, outside code blocks); name a heading of the scope by its text"
        ),
    };
    refusal(NO_HEADING, Some(path), req.line, req.heading, hint)
}

/// `plumb anchor -- <scope> <heading>` for another heading text.
fn command_plain(req: &AnchorRequest<'_>, heading: &str) -> String {
    anchor_command(req.scope, heading, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-004's name rule, by example.
    #[test]
    fn derived_names() {
        assert_eq!(
            derived_name("Retention periods", 48).as_deref(),
            Some("retention-periods")
        );
        assert_eq!(
            derived_name("  The `ttl` field!", 48).as_deref(),
            Some("the-ttl-field")
        );
        assert_eq!(derived_name("A — B", 48).as_deref(), Some("a-b"));
        assert_eq!(derived_name("!!!", 48), None);
        assert_eq!(derived_name("Überprüfung", 48), None);
        assert_eq!(
            derived_name("Step 2: run", 48).as_deref(),
            Some("step-2-run")
        );
        // Cut at the last `-` boundary, or at the limit when there is none.
        assert_eq!(
            derived_name("alpha beta gamma", 12).as_deref(),
            Some("alpha-beta")
        );
        assert_eq!(
            derived_name("alpha beta gamma", 10).as_deref(),
            Some("alpha-beta")
        );
        assert_eq!(derived_name("abcdefghijkl", 5).as_deref(), Some("abcde"));
    }

    /// FR-004's suffix rule, also when the base must shrink to fit the limit.
    #[test]
    fn free_names() {
        let taken: BTreeSet<String> = ["x", "x-2", "alpha-beta"].map(String::from).into();
        assert_eq!(free_name("y", &taken, 48), "y");
        assert_eq!(free_name("x", &taken, 48), "x-3");
        assert_eq!(free_name("alpha-beta", &taken, 10), "alpha-2");
    }

    /// The headings pass: levels, lines (a setext heading ends on its underline), text, and
    /// nesting.
    #[test]
    fn heading_lines_and_nesting() {
        let text = "---\nid: a\n---\n# T\n\nSet\next\n---\n\n> ## Q\n\n- ## L\n\n## `c` d\n";
        let h = headings(text, None);
        let got: Vec<(u8, u32, u32, Option<&str>, bool)> = h
            .iter()
            .map(|h| (h.level, h.line, h.end_line, h.text.as_deref(), h.nested))
            .collect();
        assert_eq!(
            got,
            vec![
                (1, 4, 4, Some("T"), false),
                (2, 6, 8, Some("Set ext"), false),
                (2, 10, 10, Some("Q"), true),
                (2, 12, 12, Some("L"), true),
                (2, 14, 14, Some("c d"), false),
            ]
        );
    }

    /// The internal read-back check of the write (no input reaches its refusal): it accepts
    /// only the written name, under the heading, on the written line.
    #[test]
    fn read_back_accepts_only_the_written_anchor() {
        let schema = crate::schema::parse_schema(
            "schema_version = 1\n[doc_types.note]\ndescription = \"N.\"\nid_prefix = \"note\"\n\
             dir = \".\"\n[ref_types.see-also]\ndescription = \"R.\"\nclass = \"soft\"\n",
        )
        .unwrap();
        let mut c = Corpus::new(schema);
        let p = RelPath::new("a.md").unwrap();
        let q = RelPath::new("b.md").unwrap();
        c.insert_file(
            p.clone(),
            "---\nid: note-a\ntype: note\n---\n# A\n\n## S\n<!-- plumb:anchor s -->\n",
        );
        c.insert_file(
            q.clone(),
            "---\nid: note-b\ntype: note\n---\n# B\n\n## S\n\n<!-- plumb:anchor s -->\n",
        );
        let parsed = c.parse();
        assert!(read_back(&parsed, &p, "s", 7, 8));
        assert!(!read_back(&parsed, &p, "s", 7, 9), "another line");
        assert!(!read_back(&parsed, &p, "t", 7, 8), "another name");
        // The parser reads a marker after a blank line as the heading's too; it is still not
        // the marker written on the line after the heading.
        assert!(read_back(&parsed, &q, "s", 7, 9));
        assert!(
            !read_back(&parsed, &q, "s", 7, 8),
            "not on the written line"
        );
        assert!(!read_back(&parsed, &q, "s", 5, 9), "another heading");
    }
}
