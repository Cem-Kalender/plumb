//! `plumb adopt <doc-type> <pattern>...` (009 spec FR-011–FR-014; research R4; data-model.md
//! `Adopted`, `AdoptResult`, `Refusal`): frontmatter (`id`, `type`, `title`) for existing corpus
//! files, planned as an [`EditPlan`] so the CLI's all-or-nothing writer applies it.
//!
//! - Selection (FR-011): the corpus files that match any pattern (the `[corpus]` glob syntax,
//!   corpus-relative). A file that holds only plumb's managed block is not a document and is
//!   skipped (`plumb-owned`, 006 FR-006); a file with a non-empty `id` is skipped (`has-id`); then an instruction
//!   file (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`) is skipped unless a pattern whose last segment
//!   is its literal name matched it (`instruction-file`).
//! - IDs (FR-012): `<id_prefix>-<slug of the stem>`, cut by `plumb new`'s rule before any
//!   collision check; an empty stem slug, or an ID that collides with an existing ID or another
//!   selected file's ID, uses the slug of the path without extension, cut the same way.
//! - Writing (FR-013): the missing keys among `id`, `type` and `title` (`title` only when the
//!   type declares it) are inserted as the first frontmatter lines, a null or empty one gets its
//!   value on its own line, a new block is created when there is none. The plan works on the
//!   normalized text; the writer restores the file's line endings and byte-order mark.
//! - Refusals (FR-014): any refusal writes nothing.

use std::collections::{BTreeMap, BTreeSet};

use globset::{GlobBuilder, GlobMatcher};
use serde::Serialize;

use super::{ByteEdit, EditPlan, FileEdit, line_starts, line_text, lines_range, yaml_scalar};
use crate::draft::INSTRUCTION_FILES;
use crate::model::RelPath;
use crate::parse::frontmatter::YamlNode;
use crate::parse::lines::LineIndex;
use crate::parse::markdown::parse_markdown;
use crate::parse::{Document, RawScalar};
use crate::{Corpus, InputError};

/// data-model.md `Adopted`: one file given frontmatter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Adopted {
    pub path: RelPath,
    pub id: String,
    /// The keys written, in the order `id`, `type`, `title`.
    pub wrote: Vec<String>,
    /// The title written (`null` when `title` was not written).
    pub title: Option<String>,
}

/// data-model.md `AdoptResult.skipped`: a matched file adopt leaves alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Skipped {
    pub path: RelPath,
    /// `generated` (012: a `[corpus] generated` file, never written), `plumb-owned` (only
    /// plumb's managed block, not a document), `has-id` or `instruction-file`.
    pub reason: &'static str,
    /// The file's `id` (`has-id` only; `null` for an `id` that is not a single value).
    pub id: Option<String>,
}

/// data-model.md `Refusal` (adopt's own shape): why nothing was written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Refusal {
    /// The file; the pattern for `adopt.no-match`; the document type for `type.unknown`.
    pub path: String,
    /// `adopt.no-match`, `adopt.collision`, `adopt.slug-empty`, `adopt.type-conflict`,
    /// `adopt.frontmatter` or `type.unknown`.
    pub kind: &'static str,
    pub message: String,
    /// `type.unknown` only: the closest declared type.
    pub suggestion: Option<String>,
}

/// data-model.md `AdoptResult`: the `result` of `plumb adopt` (`schemas/adopt.schema.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct AdoptResult {
    pub doc_type: String,
    /// In path order; empty when anything is refused.
    pub adopted: Vec<Adopted>,
    /// In path order.
    pub skipped: Vec<Skipped>,
    /// In path order (the pattern for `adopt.no-match`).
    pub refused: Vec<Refusal>,
}

/// An adopt run: the result, the plan (empty when refused or nothing to write), and input
/// errors (exit 5; nothing is planned then).
#[derive(Clone, Debug, Default)]
pub struct AdoptRun {
    pub result: AdoptResult,
    pub plan: EditPlan,
    pub complete: bool,
    pub errors: Vec<InputError>,
}

const RETRY: &str = "rename the file, or write its `id` by hand and run `plumb adopt` again (it skips files that have an id)";

/// A selected file on its way to an ID.
struct Candidate<'a> {
    path: &'a RelPath,
    text: &'a str,
    doc: Option<&'a Document>,
    stem: String,
    path_slug: String,
    id: Option<String>,
}

/// The value of `key` as written: absent, null or empty (missing, FR-011), or present.
fn present(raw: &RawScalar) -> bool {
    match raw {
        RawScalar::Absent | RawScalar::Null => false,
        RawScalar::Scalar(s) => !s.trim().is_empty(),
        RawScalar::NotScalar(_) => true,
    }
}

fn raw_of(doc: Option<&Document>, key: &str) -> (RawScalar, Option<u32>) {
    let Some(YamlNode::Map { entries, .. }) = doc.and_then(|d| d.frontmatter.as_ref()) else {
        return (RawScalar::Absent, None);
    };
    match entries.iter().find(|e| e.key == key) {
        None => (RawScalar::Absent, None),
        Some(e) => {
            let raw = match &e.value {
                YamlNode::Null { .. } => RawScalar::Null,
                YamlNode::Scalar { value, .. } => RawScalar::Scalar(value.clone()),
                YamlNode::Seq { .. } => RawScalar::NotScalar("a list"),
                YamlNode::Map { .. } => RawScalar::NotScalar("a mapping"),
            };
            (raw, Some(e.key_line))
        }
    }
}

/// FR-013: a double-quoted YAML string; `\`, `"` and control characters escaped.
pub(crate) fn yaml_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The plain text of the first heading of any level (ATX or setext), else `None`.
fn first_heading(text: &str) -> Option<String> {
    let md = parse_markdown(text, &LineIndex::new(text));
    md.headings
        .into_iter()
        .map(|h| h.text)
        .find(|t| !t.trim().is_empty())
}

/// The file name without its last extension, and the path without it.
fn stem_and_base(path: &str) -> (String, String) {
    let (dir, name) = match path.rsplit_once('/') {
        Some((d, n)) => (Some(d), n),
        None => (None, path),
    };
    let stem = match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    };
    let base = match dir {
        Some(d) => format!("{d}/{stem}"),
        None => stem.to_string(),
    };
    (stem.to_string(), base)
}

/// `plumb adopt <doc_type> <patterns>...` on `corpus`. The patterns are valid globs (the CLI
/// checks them).
pub fn adopt(corpus: &Corpus, doc_type: &str, patterns: &[String]) -> AdoptRun {
    if !corpus.input_errors.is_empty() {
        return AdoptRun {
            result: AdoptResult {
                doc_type: doc_type.to_string(),
                ..AdoptResult::default()
            },
            complete: false,
            errors: corpus.input_errors.clone(),
            ..AdoptRun::default()
        };
    }
    let schema = &corpus.schema;
    let mut result = AdoptResult {
        doc_type: doc_type.to_string(),
        ..AdoptResult::default()
    };
    let refused = |result: AdoptResult| AdoptRun {
        result,
        complete: true,
        ..AdoptRun::default()
    };
    let Some(dt) = schema.doc_types.get(doc_type) else {
        result.refused.push(Refusal {
            path: doc_type.to_string(),
            kind: "type.unknown",
            message: format!("unknown document type `{doc_type}`"),
            suggestion: crate::hints::closest(
                doc_type,
                schema.doc_types.keys().map(String::as_str),
            ),
        });
        return refused(result);
    };

    let globs: Vec<(String, GlobMatcher)> = patterns
        .iter()
        .filter_map(|p| {
            GlobBuilder::new(p)
                .literal_separator(true)
                .build()
                .ok()
                .map(|g| (p.clone(), g.compile_matcher()))
        })
        .collect();
    let parsed = corpus.parse();
    let docs: BTreeMap<&RelPath, &Document> =
        parsed.documents.iter().map(|d| (&d.path, d)).collect();
    // Existing IDs (non-empty scalars) → their files.
    let mut existing: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for d in &parsed.documents {
        if let RawScalar::Scalar(s) = &d.raw_id
            && !s.trim().is_empty()
        {
            existing
                .entry(s.clone())
                .or_default()
                .insert(d.path.as_str());
        }
    }

    let mut matched_any: BTreeSet<&str> = BTreeSet::new();
    let mut candidates: Vec<Candidate> = Vec::new();
    for (path, text) in corpus.files() {
        let hits: Vec<&String> = globs
            .iter()
            .filter(|(_, g)| g.is_match(path.as_str()))
            .map(|(p, _)| p)
            .collect();
        if hits.is_empty() {
            continue;
        }
        matched_any.extend(hits.iter().map(|p| p.as_str()));
        // 012 FR-042: a generated file is never written; before every other reason.
        if corpus.is_generated(path) {
            result.skipped.push(Skipped {
                path: path.clone(),
                reason: "generated",
                id: None,
            });
            continue;
        }
        // 006 FR-006: a file that holds only plumb's managed block is not a document.
        if crate::parse::markdown::plumb_owned(text) {
            result.skipped.push(Skipped {
                path: path.clone(),
                reason: "plumb-owned",
                id: None,
            });
            continue;
        }
        let doc = docs.get(path).copied();
        let (raw_id, _) = raw_of(doc, "id");
        if present(&raw_id) {
            result.skipped.push(Skipped {
                path: path.clone(),
                reason: "has-id",
                id: raw_id.as_str().map(str::to_string),
            });
            continue;
        }
        let name = path.as_str().rsplit('/').next().unwrap_or(path.as_str());
        if INSTRUCTION_FILES.contains(&name)
            && !hits.iter().any(|p| p.rsplit('/').next() == Some(name))
        {
            result.skipped.push(Skipped {
                path: path.clone(),
                reason: "instruction-file",
                id: None,
            });
            continue;
        }
        if let Some(d) = doc
            && d.frontmatter_block
            && !matches!(d.frontmatter, Some(YamlNode::Map { .. }))
            && !empty_block(text)
        {
            result.refused.push(Refusal {
                path: path.to_string(),
                kind: "adopt.frontmatter",
                message: "the frontmatter cannot be parsed; fix it as `plumb validate` says, then run `plumb adopt` again".into(),
                suggestion: None,
            });
            continue;
        }
        let (raw_type, _) = raw_of(doc, "type");
        if present(&raw_type) && raw_type.as_str() != Some(doc_type) {
            let shown = match &raw_type {
                RawScalar::Scalar(s) => s.clone(),
                RawScalar::NotScalar(k) => (*k).to_string(),
                _ => String::new(),
            };
            result.refused.push(Refusal {
                path: path.to_string(),
                kind: "adopt.type-conflict",
                message: format!(
                    "its frontmatter has `type: {shown}`, not `{doc_type}`; change or remove that key (another tool may have written it), or adopt the file with its own type"
                ),
                suggestion: None,
            });
            continue;
        }
        let (stem, base) = stem_and_base(path.as_str());
        let max = schema.id.slug_max_len;
        candidates.push(Candidate {
            path,
            text,
            doc,
            stem: super::new::slug(&stem, max),
            path_slug: super::new::slug(&base, max),
            id: None,
        });
    }
    for p in patterns {
        if !matched_any.contains(p.as_str()) {
            result.refused.push(Refusal {
                path: p.clone(),
                kind: "adopt.no-match",
                message: "the pattern matches no file of the corpus (patterns are relative to the corpus root and use the `[corpus]` glob syntax: `*` does not cross `/`)".into(),
                suggestion: None,
            });
        }
    }

    // IDs (FR-012): stem slugs first; every file involved in a collision (or with an empty stem
    // slug) uses its path slug.
    let prefix = &dt.id_prefix;
    let stem_id = |c: &Candidate| (!c.stem.is_empty()).then(|| format!("{prefix}-{}", c.stem));
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for c in &candidates {
        if let Some(id) = stem_id(c) {
            *count.entry(id).or_default() += 1;
        }
    }
    for c in &mut candidates {
        c.id = match stem_id(c) {
            Some(id) if count[&id] == 1 && !existing.contains_key(&id) => Some(id),
            _ => (!c.path_slug.is_empty()).then(|| format!("{prefix}-{}", c.path_slug)),
        };
    }
    let mut finals: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for c in &candidates {
        if let Some(id) = &c.id {
            finals.entry(id.as_str()).or_default().push(c.path.as_str());
        }
    }
    for c in &candidates {
        let Some(id) = &c.id else {
            result.refused.push(Refusal {
                path: c.path.to_string(),
                kind: "adopt.slug-empty",
                message: format!(
                    "neither the file name nor its path has an ASCII letter or digit to build an ID from; {RETRY}"
                ),
                suggestion: None,
            });
            continue;
        };
        let mut others: BTreeSet<&str> = finals[id.as_str()]
            .iter()
            .copied()
            .filter(|p| *p != c.path.as_str())
            .collect();
        if let Some(e) = existing.get(id) {
            others.extend(e.iter().copied());
        }
        if !others.is_empty() {
            let list: Vec<String> = others.iter().map(|p| format!("`{p}`")).collect();
            result.refused.push(Refusal {
                path: c.path.to_string(),
                kind: "adopt.collision",
                message: format!("the ID `{id}` collides with {}; {RETRY}", list.join(", ")),
                suggestion: None,
            });
        }
    }
    result.skipped.sort_by(|a, b| a.path.cmp(&b.path));
    result.refused.sort_by(|a, b| a.path.cmp(&b.path));
    if !result.refused.is_empty() {
        return refused(result);
    }

    // Writing (FR-013).
    let with_title = dt.fields.contains_key("title");
    let mut plan = EditPlan::default();
    for c in &candidates {
        let id = c.id.clone().expect("refused above");
        let (file, adopted) = write_one(c, &id, doc_type, with_title);
        plan.files.push(file);
        result.adopted.push(adopted);
    }
    AdoptRun {
        result,
        plan,
        complete: true,
        errors: Vec::new(),
    }
}

/// The text between the opening `---` and the closing delimiter is blank (an empty block).
fn empty_block(text: &str) -> bool {
    let mut lines = text.split('\n');
    if lines.next().map(str::trim_end) != Some("---") {
        return false;
    }
    for l in lines {
        match l.trim_end() {
            "---" | "..." => return true,
            l if l.trim().is_empty() => {}
            _ => return false,
        }
    }
    false
}

/// Where the trailing comment of an empty or null value starts in `rest` (the text after the
/// key's colon): the whitespace before the first `#` that follows whitespace.
fn comment_start(rest: &str) -> Option<usize> {
    let b = rest.as_bytes();
    let hash =
        (0..b.len()).find(|&i| b[i] == b'#' && i > 0 && (b[i - 1] == b' ' || b[i - 1] == b'\t'))?;
    Some(rest[..hash].trim_end_matches([' ', '\t']).len())
}

fn write_one(c: &Candidate, id: &str, doc_type: &str, with_title: bool) -> (FileEdit, Adopted) {
    let text = c.text;
    let starts = line_starts(text);
    let has_block = c.doc.is_some_and(|d| d.frontmatter_block) || empty_block(text);
    let title = with_title.then(|| {
        first_heading(text).unwrap_or_else(|| {
            let (stem, _) = stem_and_base(c.path.as_str());
            stem
        })
    });
    let mut keys: Vec<(&str, String)> = vec![("id", yaml_scalar(id))];
    keys.push(("type", yaml_scalar(doc_type)));
    if let Some(t) = &title {
        keys.push(("title", yaml_quoted(t)));
    }
    let mut inserted = String::new();
    let mut edits: Vec<ByteEdit> = Vec::new();
    let mut wrote: Vec<String> = Vec::new();
    for (key, value) in &keys {
        let (raw, line) = if has_block {
            raw_of(c.doc, key)
        } else {
            (RawScalar::Absent, None)
        };
        if present(&raw) {
            continue; // a matching `type`, or a `title` already given
        }
        wrote.push(key.to_string());
        match line {
            Some(n) if !matches!(raw, RawScalar::Absent) => {
                // Null or empty: the value on the key's own line.
                // A trailing comment stays, with the spaces before it.
                let l = line_text(text, &starts, n);
                let colon = l.find(':').map_or(l.len(), |i| i + 1);
                let comment = comment_start(&l[colon..]).map_or("", |i| &l[colon + i..]);
                let (a, _) = lines_range(&starts, n, n);
                edits.push(ByteEdit {
                    start: a,
                    end: a + l.len(),
                    text: format!("{} {value}{comment}", &l[..colon]),
                });
            }
            _ => inserted.push_str(&format!("{key}: {value}\n")),
        }
    }
    if has_block {
        if !inserted.is_empty() {
            let at = starts.get(1).copied().unwrap_or(text.len());
            let prefix = if at == text.len() && !text.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            edits.push(ByteEdit {
                start: at,
                end: at,
                text: format!("{prefix}{inserted}"),
            });
        }
    } else {
        edits.push(ByteEdit {
            start: 0,
            end: 0,
            text: format!("---\n{inserted}---\n"),
        });
    }
    edits.sort_by_key(|e| (e.start, e.end));
    let title_written = title.filter(|_| wrote.iter().any(|k| k == "title"));
    (
        FileEdit {
            path: c.path.clone(),
            kind: "modify",
            before: text.to_string(),
            edits,
            raw: false,
        },
        Adopted {
            path: c.path.clone(),
            id: id.to_string(),
            wrote,
            title: title_written,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_and_bases() {
        assert_eq!(
            stem_and_base("docs/a/intro.md"),
            ("intro".into(), "docs/a/intro".into())
        );
        assert_eq!(
            stem_and_base("published.draft.md"),
            ("published.draft".into(), "published.draft".into())
        );
        assert_eq!(stem_and_base("a.b/c"), ("c".into(), "a.b/c".into()));
        assert_eq!(stem_and_base(".md"), (".md".into(), ".md".into()));
    }

    #[test]
    fn quoting() {
        assert_eq!(
            yaml_quoted("a \"b\" \\ c\u{7}"),
            "\"a \\\"b\\\" \\\\ c\\u0007\""
        );
        assert_eq!(yaml_quoted("Zoë"), "\"Zoë\"");
    }

    #[test]
    fn comments() {
        assert_eq!(comment_start("  # fill me"), Some(0));
        assert_eq!(comment_start(" ~ # x"), Some(2));
        assert_eq!(comment_start(" \"\""), None);
        assert_eq!(comment_start("#x"), None);
    }

    #[test]
    fn empty_blocks() {
        assert!(empty_block("---\n---\n# A\n"));
        assert!(empty_block("---\n\n...\n"));
        assert!(!empty_block("---\nk: v\n---\n"));
        assert!(!empty_block("# A\n"));
    }
}
