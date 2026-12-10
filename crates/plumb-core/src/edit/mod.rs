//! Edit plans for `new`, `link`, `rename-id` and (009) `adopt` (US6; data-model.md "Edit plan"; research R15).
//!
//! The core never writes: it returns an [`EditPlan`] — per file, byte-range edits against the
//! file's normalized content (or the full content of a new file), plus the full new contents of
//! `plumb.lock` and `plumb.acks` when they change. The CLI applies the plan (temp files, then
//! renames). [`EditPlan::apply`] applies it in memory, for tests and for `link`'s refusal check.
//!
//! Frontmatter `refs` lists are kept as written, except a list plumb writes into: that list is
//! written sorted (contracts/markers.md). plumb edits `refs` only where it can do so without
//! losing anything: block lists of one-line items (or a one-line flow list) with no comments;
//! otherwise the command is refused and nothing is written.

pub mod acks;
pub mod adopt;
// 010 US1: `plumb anchor`.
pub mod anchor;
pub mod escalate;
pub(crate) mod link;
mod new;
mod rename;

use std::collections::BTreeMap;

use serde::Serialize;

pub use link::link;
pub use new::new_doc;
pub use rename::rename_id;

use crate::model::{Address, Location, RelPath};
use crate::parse::Document;
use crate::parse::frontmatter::{YamlEntry, YamlNode};
use crate::validate::finding::{Finding, RuleCode};
use crate::{Corpus, InputError};

/// Replace `start..end` (bytes of the normalized content) with `text`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByteEdit {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// The edits of one file. `before` is the normalized content the edits apply to (empty for a
/// new file); the CLI checks that the file on disk still has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEdit {
    pub path: RelPath,
    /// `create` or `modify`.
    pub kind: &'static str,
    pub before: String,
    pub edits: Vec<ByteEdit>,
    /// 006 research R3 (data-model.md `FileEdit`, raw-content kind): `before` is the file's raw
    /// text on disk (no byte-order mark or line-ending normalization) and the content is written
    /// unchanged; a `create` requires the file to be still absent. `plumb plugin`'s corpus
    /// batch writes managed-block files this way, so every byte outside the block is kept.
    pub raw: bool,
}

impl FileEdit {
    /// A raw-content file: `before` is `None` when the file must still be absent (it is
    /// created), else the exact text on disk; `content` is written as it is.
    pub fn raw_content(path: RelPath, before: Option<String>, content: String) -> FileEdit {
        let kind = if before.is_some() { "modify" } else { "create" };
        let before = before.unwrap_or_default();
        FileEdit {
            path,
            kind,
            edits: vec![ByteEdit {
                start: 0,
                end: before.len(),
                text: content,
            }],
            before,
            raw: true,
        }
    }

    /// The content after the edits.
    pub fn after(&self) -> String {
        apply_edits(&self.before, &self.edits)
    }
}

/// Everything one command writes: files sorted by path, and the new lock and acks contents.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditPlan {
    pub files: Vec<FileEdit>,
    pub lock: Option<String>,
    pub acks: Option<String>,
    /// 002: the new `plumb.escalations` content (escalate, ack, rename-id).
    pub escalations: Option<String>,
    /// 002 (FR-055): the re-keyed `plumb.snapshot` (`rename-id` only).
    pub snapshot: Option<String>,
    /// 006 (FR-020): the new `plumb.notlinks` content (`notlink`, `rename-id`).
    pub notlinks: Option<String>,
}

impl EditPlan {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
            && self.lock.is_none()
            && self.acks.is_none()
            && self.escalations.is_none()
            && self.snapshot.is_none()
            && self.notlinks.is_none()
    }

    /// The paths written, sorted, with their kind (`plumb.lock` and `plumb.acks` included).
    pub fn entries(&self) -> Vec<EditEntry> {
        let mut out: Vec<EditEntry> = self
            .files
            .iter()
            .map(|f| EditEntry {
                path: f.path.clone(),
                kind: f.kind,
            })
            .collect();
        for (present, name) in [
            (self.lock.is_some(), crate::LOCK_FILE),
            (self.acks.is_some(), crate::ACKS_FILE),
            (self.escalations.is_some(), crate::ESCALATIONS_FILE),
            (self.snapshot.is_some(), crate::SNAPSHOT_FILE),
            (self.notlinks.is_some(), crate::notlinks::NOTLINKS_FILE),
        ] {
            if present {
                out.push(EditEntry {
                    path: RelPath::new(name).expect("valid"),
                    kind: "modify",
                });
            }
        }
        out.sort();
        out
    }

    /// The corpus after the plan, in memory (lock and acks replaced when the plan has them).
    pub fn apply(&self, corpus: &Corpus) -> Corpus {
        let mut out = corpus.clone();
        for f in &self.files {
            out.insert_file(f.path.clone(), &f.after());
        }
        if let Some(text) = &self.lock {
            out.lock = Some(crate::lockfile::read_lock(text).0);
        }
        if let Some(text) = &self.acks {
            out.acks = Some(text.clone());
        }
        if let Some(text) = &self.escalations {
            out.set_escalations(text);
        }
        if let Some(text) = &self.snapshot {
            out.snapshot = Some(text.clone());
        }
        if let Some(text) = &self.notlinks {
            out.notlinks = Some(text.clone());
        }
        out
    }
}

/// One written path in the output (contracts/output-json.md).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct EditEntry {
    pub path: RelPath,
    /// `create` or `modify`.
    pub kind: &'static str,
}

/// Why a command was refused: a finding's fields. `path` and `line` are `null` when the problem
/// is in a command argument rather than at a place in a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Refusal {
    pub rule: RuleCode,
    pub path: Option<RelPath>,
    pub line: Option<u32>,
    pub value: String,
    pub message: String,
    pub fix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    pub related: Vec<Location>,
}

impl Refusal {
    pub(crate) fn arg(rule: RuleCode, value: &str, message: String, fix: &str) -> Refusal {
        Refusal {
            rule,
            path: None,
            line: None,
            value: value.to_string(),
            message,
            fix: fix.to_string(),
            suggestion: None,
            related: Vec::new(),
        }
    }

    pub(crate) fn at(
        rule: RuleCode,
        path: &RelPath,
        line: u32,
        value: &str,
        message: String,
        fix: &str,
    ) -> Refusal {
        Refusal {
            path: Some(path.clone()),
            line: Some(line),
            ..Refusal::arg(rule, value, message, fix)
        }
    }

    pub(crate) fn suggest(mut self, s: Option<String>) -> Refusal {
        self.suggestion = s;
        self
    }
}

/// 012 FR-042 (contracts/cli.md "Refusal `generated.file`"): the message of every refusal of a
/// write into the generated file `path`.
pub fn generated_message(path: &RelPath) -> String {
    format!(
        "{path} is a generated file ([corpus] generated): plumb never writes into it, and a regeneration would drop the change"
    )
}

/// 012 FR-042: the fix of a refused `link` (and `mentions --apply` line) into a generated file.
pub(crate) const GENERATED_LINK_FIX: &str = "declare the reference in the source the file is generated from, or record the mention as not a link (plumb notlink)";

/// 012 FR-042: `generated.file` for a write into the generated file `path` (a file-level
/// refusal: `line` is `null`), with `fix`.
pub fn generated_file(path: &RelPath, fix: &str) -> Refusal {
    Refusal {
        path: Some(path.clone()),
        ..Refusal::arg(
            RuleCode::GeneratedFile,
            path.as_str(),
            generated_message(path),
            fix,
        )
    }
}

/// 012 FR-042 (research R8): the one guard over an edit plan's files: `generated.file` when any
/// file the plan writes is a generated file (the first by path); with `list`, `related` names every such
/// file at the line of its first edit (`rename-id`).
pub(crate) fn generated_refusal(
    corpus: &Corpus,
    files: &[FileEdit],
    fix: &str,
    list: bool,
) -> Option<Refusal> {
    let files: Vec<&FileEdit> = files
        .iter()
        .filter(|f| corpus.is_generated(&f.path))
        .collect();
    let first = files.first()?;
    let mut r = generated_file(&first.path, fix);
    if list {
        r.related = files
            .iter()
            .map(|f| Location {
                path: f.path.clone(),
                line: f.edits.first().map_or(1, |e| {
                    1 + f.before[..e.start.min(f.before.len())]
                        .bytes()
                        .filter(|b| *b == b'\n')
                        .count() as u32
                }),
            })
            .collect();
    }
    Some(r)
}

impl From<&Finding> for Refusal {
    fn from(f: &Finding) -> Refusal {
        Refusal {
            rule: f.rule,
            path: Some(f.path.clone()),
            line: Some(f.line),
            value: f.value.clone(),
            message: f.message.clone(),
            fix: f.fix.clone(),
            suggestion: f.suggestion.clone(),
            related: f.related.clone(),
        }
    }
}

/// The `result` of `new`, `link` and `rename-id` (contracts/output-json.md).
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct EditResult {
    pub edits: Vec<EditEntry>,
    pub refused: Option<Refusal>,
}

/// What `new` adds to its result (additive): the ID, the required fields left for the user to
/// fill in, and the descriptions of `min` constraints the new document does not meet yet.
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct NewInfo {
    pub id: Option<String>,
    pub fill_in: Vec<String>,
    pub constraints: Vec<String>,
}

/// The JSON `result` of `new`, `link` and `rename-id`: `edits` and `refused`, plus, for `new`
/// only, `id`, `fill_in` and `constraints` (additive).
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct EditOutput {
    pub edits: Vec<EditEntry>,
    pub refused: Option<Refusal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_in: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<String>>,
    /// 006 FR-025 (c), `rename-id` only: the malformed `plumb.notlinks` lines kept byte for
    /// byte (absent when there are none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
}

/// A command run: the result, the plan (empty when refused or when nothing changes), whether
/// all input was processed, and input errors (exit 5; nothing is planned then).
#[derive(Clone, Debug, Default)]
pub struct Edit {
    pub result: EditResult,
    pub new: Option<NewInfo>,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
    /// 006 FR-025 (c): `rename-id`'s kept malformed `plumb.notlinks` lines.
    pub notlinks_problems: Vec<crate::notlinks::NotlinksProblem>,
}

impl Edit {
    /// The JSON `result` (contracts/output-json.md).
    pub fn output(&self) -> EditOutput {
        EditOutput {
            edits: self.result.edits.clone(),
            refused: self.result.refused.clone(),
            id: self.new.as_ref().and_then(|n| n.id.clone()),
            fill_in: self.new.as_ref().map(|n| n.fill_in.clone()),
            constraints: self.new.as_ref().map(|n| n.constraints.clone()),
            notlinks_problems: self.notlinks_problems.clone(),
        }
    }

    fn planned(plan: EditPlan) -> Edit {
        Edit {
            result: EditResult {
                edits: plan.entries(),
                refused: None,
            },
            plan,
            complete: true,
            ..Edit::default()
        }
    }

    fn refused(r: Refusal) -> Edit {
        Edit {
            result: EditResult {
                edits: Vec::new(),
                refused: Some(r),
            },
            complete: true,
            ..Edit::default()
        }
    }

    /// Input errors make every edit unsafe (a reference could be missed): nothing is planned.
    fn input_errors(corpus: &Corpus) -> Option<Edit> {
        (!corpus.input_errors.is_empty()).then(|| Edit {
            complete: false,
            errors: corpus.input_errors.clone(),
            ..Edit::default()
        })
    }
}

/// Refusal for an address argument that is not a graph node (and not ambiguous): an unknown ID
/// or an unknown anchor, with the closest ID or anchor as suggestion (research R14).
pub(crate) fn unknown_address(
    parsed: &crate::Parsed,
    schema: &crate::schema::Schema,
    a: &Address,
    value: &str,
) -> Refusal {
    let g = &parsed.graph;
    // 006 US6 (FR-054): an entry address of an existing document without that entry.
    if let Some((message, fix, container)) =
        crate::numbering::unknown_entry(schema, &parsed.documents, a)
    {
        return Refusal::arg(RuleCode::RefUnknownTarget, value, message, &fix)
            .suggest(container.map(|c| c.to_string()));
    }
    let ids: Vec<&str> = g
        .addresses()
        .filter(|x| x.is_file())
        .map(Address::doc_id)
        .collect();
    if !ids.contains(&a.doc_id()) {
        let best = crate::hints::closest(a.doc_id(), ids.iter().copied());
        let suggestion = best.map(|id| match a.anchor() {
            Some(x)
                if Address::parse(&format!("{id}#{x}")).is_some_and(|s| g.node(&s).is_some()) =>
            {
                format!("{id}#{x}")
            }
            _ => id,
        });
        return Refusal::arg(
            RuleCode::RefUnknownTarget,
            value,
            format!("no document has the ID `{}`", a.doc_id()),
            "use an existing ID",
        )
        .suggest(suggestion);
    }
    let anchor = a.anchor().unwrap_or_default();
    let prefix = format!("{}#", a.doc_id());
    let anchors: Vec<&str> = g
        .addresses()
        .filter_map(|x| x.as_str().strip_prefix(prefix.as_str()))
        .collect();
    Refusal::arg(
        RuleCode::RefUnknownAnchor,
        value,
        format!("`{}` has no section with the anchor `{anchor}`", a.doc_id()),
        "use an existing anchor",
    )
    .suggest(crate::hints::closest(anchor, anchors.iter().copied()).map(|x| format!("{prefix}{x}")))
}

/// Replace line `n` of `text` with `new_line` (keeping whether it ended with a line break).
pub(crate) fn set_line(le: &mut LineEdits, text: &str, starts: &[usize], n: u32, new_line: &str) {
    let (a, b) = lines_range(starts, n, n);
    let eol = if text[a..b].ends_with('\n') { "\n" } else { "" };
    le.set(n, n, format!("{new_line}{eol}"));
}

/// Apply byte edits (sorted, non-overlapping) to `text`.
pub fn apply_edits(text: &str, edits: &[ByteEdit]) -> String {
    let mut sorted: Vec<&ByteEdit> = edits.iter().collect();
    sorted.sort_by_key(|e| (e.start, e.end));
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for e in sorted {
        assert!(e.start >= pos && e.end >= e.start, "overlapping edits");
        out.push_str(&text[pos..e.start]);
        out.push_str(&e.text);
        pos = e.end;
    }
    out.push_str(&text[pos..]);
    out
}

/// Byte offset of the start of each line (1-based line `n` starts at `starts[n - 1]`), plus the
/// end of the text.
pub(crate) fn line_starts(text: &str) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    if *v.last().expect("non-empty") != text.len() {
        v.push(text.len());
    }
    v
}

/// The byte range of lines `first..=last` (1-based), including their line breaks.
pub(crate) fn lines_range(starts: &[usize], first: u32, last: u32) -> (usize, usize) {
    let end = starts
        .get(last as usize)
        .copied()
        .unwrap_or(*starts.last().expect("non-empty"));
    (starts[first as usize - 1], end)
}

/// The text of line `n` (1-based) without its line break.
pub(crate) fn line_text(text: &str, starts: &[usize], n: u32) -> String {
    let (a, b) = lines_range(starts, n, n);
    text[a..b].trim_end_matches('\n').to_string()
}

fn is_slug_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
}

/// The byte span of a marker's argument in `line` (`<!-- plumb:<keyword> <argument> -->`), as
/// the parser splits it: the text between `<!--` and `-->`, the keyword after `plumb:`, then the
/// argument up to whitespace or the end of the comment.
pub(crate) fn marker_arg_span(line: &str) -> Option<(usize, usize)> {
    let open = line.find("<!--")? + 4;
    let close = open + line[open..].find("-->")?;
    let inner = &line[open..close];
    let kw = open + inner.find("plumb:")? + "plumb:".len();
    let kw_end = kw + line[kw..close].find(char::is_whitespace)?;
    let arg = kw_end + (line[kw_end..close].len() - line[kw_end..close].trim_start().len());
    let arg_end = line[arg..close]
        .find(char::is_whitespace)
        .map_or(close, |i| arg + i);
    (arg < arg_end).then_some((arg, arg_end))
}

/// `line` with the marker argument `old` replaced by `new`; only the argument is touched
/// (never the keyword or anything else that happens to read the same). `None` when the line has
/// no marker argument `old`: the caller must refuse rather than leave it unchanged.
pub(crate) fn replace_marker_arg(line: &str, old: &str, new: &str) -> Option<String> {
    match marker_arg_span(line) {
        Some((a, b)) if &line[a..b] == old => Some(format!("{}{new}{}", &line[..a], &line[b..])),
        _ => None,
    }
}

/// `line` (`id: <value>`, the value plain or quoted) with the value `old` replaced by `new`;
/// only the value is touched. `None` when the value is not written on this line in one of those
/// forms (e.g. a block scalar): the caller must refuse rather than leave it unchanged.
pub(crate) fn replace_id_value(line: &str, old: &str, new: &str) -> Option<String> {
    let colon = line.find(':')?;
    let rest = &line[colon + 1..];
    let mut start = colon + 1 + (rest.len() - rest.trim_start().len());
    if line[start..].starts_with(['"', '\'']) {
        start += 1;
    }
    if line[start..].starts_with(old)
        && line[start + old.len()..]
            .chars()
            .next()
            .is_none_or(|c| !is_slug_char(c) && c != '#')
    {
        Some(format!(
            "{}{new}{}",
            &line[..start],
            &line[start + old.len()..]
        ))
    } else {
        None
    }
}

/// A YAML scalar for a value plumb writes: plain when it is unambiguous, otherwise a
/// double-quoted string (JSON escaping, valid YAML).
pub(crate) fn yaml_scalar(s: &str) -> String {
    const RESERVED: [&str; 9] = ["true", "false", "yes", "no", "on", "off", "null", "y", "n"];
    let plain = s.chars().next().is_some_and(char::is_alphabetic)
        && !s.ends_with(' ')
        && s.chars()
            .all(|c| c.is_alphanumeric() || " -.,()'/&".contains(c))
        && !s.contains("  ");
    if (plain || Address::parse(s).is_some()) && !RESERVED.contains(&s.to_lowercase().as_str()) {
        s.to_string()
    } else {
        serde_json::to_string(s).expect("strings serialize")
    }
}

/// The 1-based line of the frontmatter's closing delimiter (`---` or `...`), if any.
pub(crate) fn frontmatter_end(text: &str) -> Option<u32> {
    let mut lines = text.split('\n');
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    lines
        .position(|l| matches!(l.trim_end(), "---" | "..."))
        .map(|i| i as u32 + 2)
}

fn leading_ws(s: &str) -> String {
    s.chars().take_while(|c| *c == ' ').collect()
}

fn max_line(n: &YamlNode) -> u32 {
    match n {
        YamlNode::Seq { items, line } => items.iter().map(max_line).fold(*line, u32::max),
        YamlNode::Map { entries, line, .. } => entries
            .iter()
            .map(|e| e.key_line.max(max_line(&e.value)))
            .fold(*line, u32::max),
        other => other.line(),
    }
}

fn refs_entry(d: &Document) -> Option<&YamlEntry> {
    match &d.frontmatter {
        Some(YamlNode::Map { entries, .. }) => entries.iter().find(|e| e.key == "refs"),
        _ => None,
    }
}

/// Why `refs` cannot be edited safely.
pub(crate) fn refs_unsupported(d: &Document, line: u32) -> Refusal {
    Refusal::at(
        RuleCode::FrontmatterUnsupported,
        &d.path,
        line,
        "refs",
        "plumb cannot rewrite this `refs` value without losing something (a flow map, a multi-line flow list, comments or blank lines between items)".to_string(),
        "write `refs:` as a block map of block lists without comments, then run the command again",
    )
}

/// Edits of one file under construction: whole lines replaced or text inserted before a line.
#[derive(Default)]
pub(crate) struct LineEdits {
    /// First line → (last line, replacement text including line breaks).
    pub replace: BTreeMap<u32, (u32, String)>,
}

impl LineEdits {
    pub(crate) fn set(&mut self, first: u32, last: u32, text: String) {
        self.replace.insert(first, (last, text));
    }

    /// Insert `text` (whole lines) before line `before` (or at the end when past the last line).
    pub(crate) fn insert(&mut self, before: u32, text: String) {
        // An empty range (last = before - 1) marks an insertion.
        self.replace.insert(before, (before - 1, text));
    }

    pub(crate) fn into_file_edit(self, d_path: &RelPath, text: &str) -> Option<FileEdit> {
        if self.replace.is_empty() {
            return None;
        }
        let starts = line_starts(text);
        let edits = self
            .replace
            .into_iter()
            .map(|(first, (last, new))| {
                let (start, end) = if last < first {
                    let p = starts
                        .get(first as usize - 1)
                        .copied()
                        .unwrap_or(text.len());
                    (p, p)
                } else {
                    lines_range(&starts, first, last)
                };
                // Inserting after a last line without a line break: add one first.
                let new = if last < first
                    && start == text.len()
                    && !text.is_empty()
                    && !text.ends_with('\n')
                {
                    format!("\n{new}")
                } else {
                    new
                };
                ByteEdit {
                    start,
                    end,
                    text: new,
                }
            })
            .collect();
        Some(FileEdit {
            path: d_path.clone(),
            kind: "modify",
            before: text.to_string(),
            edits,
            raw: false,
        })
    }
}

/// Write the list of reference type `ref_type` in `d`'s frontmatter `refs` as `items` (sorted
/// here). Creates `refs` and the type key when absent; a refusal when `refs` cannot be edited
/// safely.
pub(crate) fn write_refs_list(
    d: &Document,
    text: &str,
    ref_type: &str,
    mut items: Vec<String>,
    out: &mut LineEdits,
) -> Result<(), Box<Refusal>> {
    items.sort();
    let starts = line_starts(text);
    let line_of = |n: u32| line_text(text, &starts, n);
    let render = |indent: &str| -> String {
        items
            .iter()
            .map(|i| format!("{indent}- {}\n", yaml_scalar(i)))
            .collect()
    };
    let end = frontmatter_end(text).ok_or_else(|| Box::new(refs_unsupported(d, 1)))?;
    let Some(refs) = refs_entry(d) else {
        out.insert(end, format!("refs:\n  {ref_type}:\n{}", render("    ")));
        return Ok(());
    };
    let YamlNode::Map { entries, line, .. } = &refs.value else {
        // `refs:` with nothing under it.
        if matches!(refs.value, YamlNode::Null { .. }) {
            out.insert(
                refs.key_line + 1,
                format!("  {ref_type}:\n{}", render("    ")),
            );
            return Ok(());
        }
        return Err(Box::new(refs_unsupported(d, refs.key_line)));
    };
    if *line == refs.key_line || entries.is_empty() {
        return Err(Box::new(refs_unsupported(d, refs.key_line))); // a flow map
    }
    let child_indent = leading_ws(&line_of(entries[0].key_line));
    // No comment lines anywhere in the refs block.
    let block_end = max_line(&refs.value);
    for n in refs.key_line..=block_end {
        let l = line_of(n);
        if l.trim_start().starts_with('#') || l.contains(" #") || l.trim().is_empty() {
            return Err(Box::new(refs_unsupported(d, n)));
        }
    }
    let Some(entry) = entries.iter().find(|e| e.key == ref_type) else {
        out.insert(
            block_end + 1,
            format!(
                "{child_indent}{ref_type}:\n{}",
                render(&format!("{child_indent}  "))
            ),
        );
        return Ok(());
    };
    match &entry.value {
        YamlNode::Null { .. } => {
            let indent = format!("{}  ", leading_ws(&line_of(entry.key_line)));
            out.insert(entry.key_line + 1, render(&indent));
            Ok(())
        }
        YamlNode::Seq { items: old, line } if *line == entry.key_line => {
            // A flow list: one line only.
            let l = line_of(entry.key_line);
            if old.iter().any(|i| i.line() != entry.key_line) || !l.trim_end().ends_with(']') {
                return Err(Box::new(refs_unsupported(d, entry.key_line)));
            }
            let indent = leading_ws(&l);
            let rendered: Vec<String> = items.iter().map(|i| yaml_scalar(i)).collect();
            out.set(
                entry.key_line,
                entry.key_line,
                format!("{indent}{ref_type}: [{}]\n", rendered.join(", ")),
            );
            Ok(())
        }
        YamlNode::Seq { items: old, .. } => {
            let lines: Vec<u32> = old.iter().map(YamlNode::line).collect();
            let (first, last) = (lines[0], *lines.last().expect("non-empty"));
            let contiguous = lines
                .iter()
                .enumerate()
                .all(|(k, l)| *l == first + k as u32)
                && old.iter().all(|i| matches!(i, YamlNode::Scalar { .. }))
                && (first..=last).all(|n| line_of(n).trim_start().starts_with('-'));
            if !contiguous {
                return Err(Box::new(refs_unsupported(d, entry.key_line)));
            }
            let indent = leading_ws(&line_of(first));
            out.set(first, last, render(&indent));
            Ok(())
        }
        _ => Err(Box::new(refs_unsupported(d, entry.key_line))),
    }
}

/// The items of `ref_type` in `d`'s frontmatter `refs` (scalars only), as written.
pub(crate) fn refs_items(d: &Document, ref_type: &str) -> Option<Vec<String>> {
    let refs = refs_entry(d)?;
    let YamlNode::Map { entries, .. } = &refs.value else {
        return None;
    };
    let entry = entries.iter().find(|e| e.key == ref_type)?;
    match &entry.value {
        YamlNode::Seq { items, .. } => Some(
            items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect(),
        ),
        YamlNode::Null { .. } => Some(Vec::new()),
        _ => None,
    }
}

/// Every reference type key of `d`'s frontmatter `refs` with its scalar items, as written.
pub(crate) fn refs_lists(d: &Document) -> Vec<(String, Vec<String>)> {
    let Some(refs) = refs_entry(d) else {
        return Vec::new();
    };
    let YamlNode::Map { entries, .. } = &refs.value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|e| refs_items(d, &e.key).map(|items| (e.key.clone(), items)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The edit result has a JSON Schema; run with `--features json-schema`.
    #[cfg(feature = "json-schema")]
    #[test]
    fn edit_output_has_a_json_schema() {
        let schema = schemars::schema_for!(crate::output::Envelope<EditOutput>);
        let json = serde_json::to_string(&schema).unwrap();
        for needle in [
            "\"edits\"",
            "\"refused\"",
            "\"fill_in\"",
            "\"constraints\"",
            "Refusal",
            "EditEntry",
        ] {
            assert!(json.contains(needle), "{needle}");
        }
    }

    #[test]
    fn marker_arguments() {
        let l = "<!-- plumb:anchor anchor -->";
        assert_eq!(
            replace_marker_arg(l, "anchor", "scope2").as_deref(),
            Some("<!-- plumb:anchor scope2 -->")
        );
        let l = "<!-- plumb:anchor plumb-->";
        assert_eq!(
            replace_marker_arg(l, "plumb", "x").as_deref(),
            Some("<!-- plumb:anchor x-->")
        );
        let l = "<!-- plumb:rule-a rule-a -->";
        assert_eq!(
            replace_marker_arg(l, "rule-a", "rule-b").as_deref(),
            Some("<!-- plumb:rule-a rule-b -->")
        );
        assert_eq!(replace_marker_arg(l, "rule-x", "rule-b"), None);
        assert_eq!(
            replace_id_value("id: rule-a", "rule-a", "rule-b").as_deref(),
            Some("id: rule-b")
        );
        assert_eq!(
            replace_id_value("id: \"rule-a\"", "rule-a", "rule-b").as_deref(),
            Some("id: \"rule-b\"")
        );
        assert_eq!(replace_id_value("id: rule-ab", "rule-a", "rule-b"), None);
        assert_eq!(replace_id_value("id: >-", "rule-a", "rule-b"), None);
    }

    #[test]
    fn helpers() {
        assert_eq!(yaml_scalar("Late fees"), "Late fees");
        assert_eq!(yaml_scalar("€"), "\"€\"");
        assert_eq!(yaml_scalar("a: b"), "\"a: b\"");
        assert_eq!(yaml_scalar("yes"), "\"yes\"");
        assert_eq!(yaml_scalar("2024 plan"), "\"2024 plan\"");
        assert_eq!(frontmatter_end("---\nid: a\n---\n# A\n"), Some(3));
        let t = "a\nbc\n";
        let e = [ByteEdit {
            start: 2,
            end: 4,
            text: "XY".into(),
        }];
        assert_eq!(apply_edits(t, &e), "a\nXY\n");
    }
}
