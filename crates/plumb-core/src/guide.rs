//! Agent guidance (US8, FR-037/FR-038): a Claude Code skill generated from the schema only.
//!
//! Every document type, field, reference type (class and cycle policy), constraint and the
//! terms field come from `plumb.toml`, with their descriptions. The rest is fixed by the
//! contracts, not by the schema: the frontmatter and marker syntax (contracts/markers.md) and
//! the commands to run (contracts/cli.md). No document type, field or reference type is named
//! unless the schema declares it (Principle II). Output is byte-identical for equal schemas:
//! doc types, fields and reference types in byte order of their names (`BTreeMap`), constraints
//! in their written order.

use std::fmt::Write;
use std::path::Path;

use serde::Serialize;

use crate::schema::{
    Constraint, ConstraintKind, DocType, FieldKind, RefClass, RefType, Schema, Selector,
};

/// Where `plumb guide` writes by default, relative to the corpus root (contracts/cli.md).
pub const DEFAULT_PATH: &str = ".claude/skills/plumb/SKILL.md";

/// `--check` outcome (contracts/output-json.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Match,
    Mismatch,
}

/// The `result` object of `guide` (contracts/output-json.md).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct GuideResult {
    /// The guide file, relative to the corpus root (`..` segments when an explicit `--out`
    /// lies outside it).
    pub path: String,
    /// `null` when the guide was written.
    pub check: Option<CheckStatus>,
}

/// Compare existing guidance with what `schema` generates for `root`. Absent guidance is a
/// mismatch; line endings and a byte-order mark are ignored (a CRLF checkout is not out of
/// date).
pub fn check(schema: &Schema, root: &CorpusRoot, existing: Option<&str>) -> CheckStatus {
    match existing {
        Some(text) if crate::normalize(text) == generate(schema, root) => CheckStatus::Match,
        _ => CheckStatus::Mismatch,
    }
}

/// What the corpus root in the guide is relative to (FR-031).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootBase {
    /// The project directory: the directory that contains the guide's `.claude` directory.
    ProjectDir,
    /// The guide file's own directory (a guide written outside any `.claude` directory).
    GuideDir,
}

/// The corpus root as the guide names it (002 FR-031): a `/`-separated relative path (`.` when
/// it is the base itself) and what it is relative to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusRoot {
    pub path: String,
    pub base: RootBase,
}

impl CorpusRoot {
    /// The guide at the default path below the corpus root: the root is the project directory.
    pub fn default_location() -> CorpusRoot {
        CorpusRoot {
            path: ".".to_string(),
            base: RootBase::ProjectDir,
        }
    }

    /// The corpus root `root` as seen from the guide file `guide` (both absolute, with symbolic
    /// links resolved; lexical, no filesystem access). The base is the parent of the nearest
    /// `.claude` directory above the guide file, or else the guide file's directory.
    pub fn locate(guide: &Path, root: &Path) -> CorpusRoot {
        let dir = guide.parent().unwrap_or(guide);
        let claude = dir
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == ".claude"));
        match claude.and_then(Path::parent) {
            Some(project) => CorpusRoot {
                path: relative_path(root, project),
                base: RootBase::ProjectDir,
            },
            None => CorpusRoot {
                path: relative_path(root, dir),
                base: RootBase::GuideDir,
            },
        }
    }
}

/// `path` relative to `base` (both absolute, normalized), `/`-separated, with `..` when outside
/// it, `.` when equal.
pub fn relative_path(path: &Path, base: &Path) -> String {
    let (p, b): (Vec<_>, Vec<_>) = (path.components().collect(), base.components().collect());
    let common = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let ups = std::iter::repeat_n("..".to_string(), b.len() - common);
    let downs = p[common..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    let parts: Vec<String> = ups.chain(downs).collect();
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// The corpus-root paragraph (FR-031): where the root is and from which directories plumb
/// commands work.
fn root_paragraph(s: &mut String, root: &CorpusRoot) {
    let (base, from) = match root.base {
        RootBase::ProjectDir => (
            "the project directory (the directory that contains `.claude/`)",
            "the project directory",
        ),
        RootBase::GuideDir => (
            "the directory that contains this file",
            "this file's directory",
        ),
    };
    let _ = write!(
        s,
        "The corpus root is {}, relative to {base}. Run plumb commands from the corpus root or a \
         directory below it: plumb finds the corpus root by searching the working directory and \
         its parents for `plumb.toml`. From any other directory, pass the corpus root with \
         `--root` (relative to the working directory, or absolute)",
        code(&root.path),
    );
    if root.path == "." {
        s.push_str(".\n\n");
    } else {
        let _ = write!(
            s,
            "; from {from}, that is {}.\n\n",
            code(&format!(
                "plumb --root {} <command>",
                shell_word(&root.path)
            ))
        );
    }
}

const FRONTMATTER: &str = "\
---
name: plumb
description: Rules for the markdown knowledge base checked by plumb in this repository - \
document types, frontmatter fields, typed references, section markers, and the plumb commands to \
run after editing. Use whenever you create, edit, move, rename or delete knowledge base files.
---

# plumb knowledge base

Generated by `plumb guide` from `plumb.toml`. Do not edit this file: change `plumb.toml` and run \
`plumb guide` again.

The knowledge base (corpus) is every file below the directory containing `plumb.toml` (the \
corpus root) whose path relative to that directory matches an include pattern and no exclude \
pattern. In patterns, `*` does not cross `/` and `**` does.

";

const COMMANDS: &str = "\
## After editing

Run these from the corpus root or a directory below it, in this order, until they pass:

1. `plumb validate`: fix every finding. Each finding names the file, line, rule and a fix.
2. `plumb stale`: review every unresolved stale dependent against the change it depends on. \
Update it, or, if it is still correct, acknowledge it with \
`plumb ack <dependent> --on <dependency> --reason \"<why it still holds>\"`.
3. `plumb lock`: record the reviewed state in `plumb.lock`.

Before changing a document or section, run `plumb impact <id or address>` to see what depends \
on it.

Prefer these commands over editing by hand:

- `plumb new <type> --title \"<title>\"` creates a file of a document type in its directory, \
with an ID generated from the title.
- `plumb link <source> <reference type> <target>` adds a reference.
- `plumb rename-id <old> <new>` renames an ID or section address everywhere.

## Frontmatter

Every file starts with YAML frontmatter between `---` lines, beginning at the first byte:

```yaml
---
id: <id>
type: <document type>
<field>: <value>
refs:
  <reference type>:
    - <target id>
    - <target id>#<anchor>
---
```

";

const MARKERS: &str = "\
The YAML is restricted: a single document, no anchors, aliases or tags, no duplicate keys, no \
complex keys.

## Sections and markers

A heading of level 2 to 6 becomes a section, addressed as `<id>#<anchor>`, when an anchor \
marker follows it. References from a section are markers in the same block:

```markdown
## <heading>
<!-- plumb:anchor <anchor> -->
<!-- plumb:<reference type> <target id> -->
<!-- plumb:<reference type> <target id>#<anchor> -->

<text>
```

- The marker block starts on the first non-blank line after the heading and contains only \
marker lines and blank lines. Each marker is alone on its line.
";

const REF_TYPES_INTRO: &str = "\
## Reference types

A hard reference means the source depends on the target: when the target changes, the source \
may have to change, and `plumb stale` and `plumb impact` report it. A soft reference is \
informational: `plumb stale` ignores it and `plumb impact` shows it only with `--soft`.

";

/// The skill file for `schema`, naming the corpus root `root` (FR-031).
pub fn generate(schema: &Schema, root: &CorpusRoot) -> String {
    let mut s = String::from(FRONTMATTER);
    let globs = |patterns: &[String]| -> String {
        if patterns.is_empty() {
            "none".to_string()
        } else {
            patterns
                .iter()
                .map(|p| code(p))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    let _ = writeln!(s, "- Include: {}", globs(&schema.corpus.include));
    let _ = writeln!(s, "- Exclude: {}\n", globs(&schema.corpus.exclude));
    root_paragraph(&mut s, root);
    s.push_str(COMMANDS);
    let _ = writeln!(
        s,
        "- `id` (required): `<id prefix>-<slug>`, with the ID prefix of the document type. The \
         slug is lowercase letters and digits in groups joined by single hyphens \
         (`[a-z0-9]+(-[a-z0-9]+)*`), at most {} bytes. Every ID is unique.",
        schema.id.slug_max_len
    );
    s.push_str("- `type` (required): one of the document types below.\n");
    s.push_str(
        "- `refs` (optional): references from the whole file, a map from reference type to a \
         list of targets: `<id>` for a file, `<id>#<anchor>` for a section.\n",
    );
    if let Some(terms) = &schema.terms {
        let _ = writeln!(
            s,
            "- {} (optional, list of strings): {} A term (compared ignoring case and \
             whitespace) may be defined in one file only.",
            code(&terms.field),
            item_text(&terms.description, 2),
        );
    }
    s.push_str("- Any other key must be a field of the document type.\n\n");
    s.push_str(MARKERS);
    let _ = writeln!(
        s,
        "- A heading has at most one anchor marker, and needs one if it has reference markers. \
         An anchor follows the slug rule, has at most {} bytes and is unique within its file.",
        schema.anchor.max_len
    );
    s.push_str(
        "- Only top-level headings form sections; a heading inside a blockquote, list or other \
         container does not. A marker anywhere else, or under a level-1 heading, is an error: \
         put references from the whole file in the frontmatter `refs`.\n\
         - Every HTML comment that starts with `plumb:` must be a valid marker. Comments in code \
         spans and code blocks are not markers.\n\n## Document types\n",
    );
    for t in schema.doc_types.values() {
        doc_type(&mut s, t);
    }
    s.push('\n');
    s.push_str(REF_TYPES_INTRO);
    let mut first = true;
    for r in schema.ref_types.values() {
        if !first {
            s.push('\n');
        }
        first = false;
        ref_type(&mut s, r);
    }
    if !schema.constraints.is_empty() {
        s.push_str(
            "\n## Constraints\n\nReferences are counted across the frontmatter and all section \
             markers of a document.\n\n",
        );
        for c in &schema.constraints {
            constraint(&mut s, c);
        }
    }
    s
}

fn doc_type(s: &mut String, t: &DocType) {
    let _ = write!(
        s,
        "\n### {}\n\n{}\n\n- ID: {}\n- Directory: {} ({})\n",
        code(&t.name),
        paragraph(&t.description),
        code(&format!("{}-<slug>", t.id_prefix)),
        code(&t.dir),
        code(&format!(
            "plumb new {} --title \"<title>\"",
            shell_word(&t.name)
        )),
    );
    if t.fields.is_empty() {
        s.push_str("- Fields: none\n");
        return;
    }
    s.push_str("- Fields:\n");
    for f in t.fields.values() {
        let kind = match &f.kind {
            FieldKind::String => "string".to_string(),
            FieldKind::StringList => "list of strings".to_string(),
            FieldKind::Date => "date `YYYY-MM-DD`".to_string(),
            FieldKind::Enum(values) => format!(
                "one of {}",
                values
                    .iter()
                    .map(|v| code(v))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let _ = writeln!(
            s,
            "  - {} ({}, {kind}): {}",
            code(&f.name),
            if f.required { "required" } else { "optional" },
            item_text(&f.description, 4),
        );
    }
}

fn ref_type(s: &mut String, r: &RefType) {
    let _ = write!(
        s,
        "### {} ({})\n\n{}\n\n",
        code(&r.name),
        r.class.as_str(),
        paragraph(&r.description)
    );
    match (r.class, r.allow_cycles) {
        (RefClass::Soft, _) => {
            s.push_str("- Cycles: not checked (soft references are informational).\n");
        }
        (RefClass::Hard, false) => {
            let _ = writeln!(
                s,
                "- Cycles: not allowed. A cycle of dependencies (hard references, and sections \
                 within their files) that includes a {} reference is an error.",
                code(&r.name)
            );
        }
        (RefClass::Hard, true) => s.push_str(
            "- Cycles: allowed for this type. A cycle that also includes a reference of a type \
             that does not allow cycles is still an error.\n",
        ),
    }
}

fn constraint(s: &mut String, c: &Constraint) {
    let (from, to) = (code(&c.from), code(&c.to));
    let refs = |n: u32| {
        let noun = if n == 1 { "reference" } else { "references" };
        match &c.selector {
            Selector::RefType(name) => format!("{} {noun}", code(name)),
            Selector::Class(class) => format!("{} {noun}", class.as_str()),
        }
    };
    let rule = match c.kind {
        ConstraintKind::Min(n) => {
            format!(
                "{from} documents need at least {n} {} to {to} documents.",
                refs(n)
            )
        }
        ConstraintKind::Max(n) => {
            format!(
                "{from} documents may have at most {n} {} to {to} documents.",
                refs(n)
            )
        }
        ConstraintKind::Forbid => {
            format!(
                "{from} documents must not have {} to {to} documents.",
                refs(2)
            )
        }
    };
    let _ = writeln!(s, "- {}\n  - {rule}", item_text(&c.description, 2));
}

/// A description as a paragraph: trimmed, without trailing whitespace on any line.
fn paragraph(text: &str) -> String {
    text.trim()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A description inside a list item: continuation lines indented by `indent` spaces so they
/// stay in the item.
fn item_text(text: &str, indent: usize) -> String {
    let pad = " ".repeat(indent);
    paragraph(text)
        .lines()
        .enumerate()
        .map(|(i, l)| {
            if i == 0 || l.is_empty() {
                l.to_string()
            } else {
                format!("{pad}{}", l.trim_start())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A markdown code span for any text: the fence is one backtick longer than the longest run of
/// backticks inside; padded with spaces when the text starts or ends with a backtick.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

/// `word` as one POSIX shell word: unquoted when it is plain, single-quoted otherwise.
pub fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b));
    if plain {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        let r = |p: &str, b: &str| relative_path(Path::new(p), Path::new(b));
        assert_eq!(r("/a/b/c.md", "/a"), "b/c.md");
        assert_eq!(r("/a/.claude/x.md", "/a/kb"), "../.claude/x.md");
        assert_eq!(r("/x/y.md", "/a/b"), "../../x/y.md");
        assert_eq!(r("/a", "/a"), ".");
    }

    #[test]
    fn code_spans_hold_any_text() {
        assert_eq!(code("rule"), "`rule`");
        assert_eq!(code("odd`name"), "``odd`name``");
        assert_eq!(code("a``b"), "```a``b```");
        assert_eq!(code("`x"), "`` `x ``");
    }

    #[test]
    fn shell_words_are_quoted_when_needed() {
        assert_eq!(shell_word("procedure"), "procedure");
        assert_eq!(shell_word("odd`name"), "'odd`name'");
        assert_eq!(shell_word("it's"), r"'it'\''s'");
        assert_eq!(shell_word("two words"), "'two words'");
        assert_eq!(shell_word(""), "''");
    }

    #[test]
    fn list_item_descriptions_keep_continuation_lines_in_the_item() {
        assert_eq!(
            item_text("  first \n second\n\nthird ", 4),
            "first\n    second\n\n    third"
        );
    }

    #[cfg(feature = "json-schema")]
    #[test]
    fn guide_result_has_a_json_schema() {
        let schema =
            serde_json::to_string(&schemars::schema_for!(crate::output::Envelope<GuideResult>))
                .unwrap();
        for needle in ["GuideResult", "CheckStatus", "mismatch"] {
            assert!(schema.contains(needle), "guide schema lacks {needle}");
        }
    }
}
