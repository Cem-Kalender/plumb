//! `plumb init`'s draft schema (009 spec FR-002–FR-006, FR-009, FR-010; research R2;
//! contracts/draft-toml.md): IO-free. The CLI walks the root, reads the frontmatter of every
//! markdown file ([`read_facts`]) and decides what git ignores; [`build`] groups the files, names
//! the types, infers the field kinds and renders the TOML text.
//!
//! Nothing here is inferred into the corpus graph (Principle V): the draft declares types from
//! folders and fields from frontmatter keys in use, each with a `draft` entry the agent must
//! decide, and no references, constraints, terms, mentions or numberings.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use serde::Serialize;

use crate::parse::frontmatter::{YamlNode, parse_frontmatter};
use crate::schema::{RESERVED_FIELDS, toml_key, toml_string};
use crate::validate::finding::RuleCode;

/// The instruction file names (006), in the order of FR-009.
pub const INSTRUCTION_FILES: [&str; 3] = ["CLAUDE.md", "AGENTS.md", "GEMINI.md"];

/// The reserved type names (FR-003).
const RESERVED_TYPES: [&str; 2] = ["doc", "instructions"];

/// The two dot-path exclusions every draft starts with (FR-006).
/// The most paths one `[corpus]` draft sentence lists before counting the rest.
const LIST_MAX: usize = 10;

pub const DOT_EXCLUDES: [&str; 2] = ["**/.*/**", "**/.*"];

/// The next steps of every `init` result (FR-009).
pub const NEXT_STEPS: [&str; 3] = ["plumb validate", "plumb status", "plumb skill onboard"];

/// The header comment of the draft (contracts/draft-toml.md).
pub const HEADER: &str = "# Draft written by `plumb init`. Decide every `draft` entry, edit the table, then delete the\n# `draft` line. `plumb validate` lists the open ones; `plumb skill onboard` has the steps.\n";

const CORPUS_Q: &str = "Confirm the scope: exclude vendored and throw-away files; list files another tool generates in [corpus] generated (read, never written by plumb); keep the knowledge to keep consistent.";
const TYPE_Q: &str = "Say what these documents are and when to use this type; rename, merge with another type, or exclude the folder.";
const FALLBACK_Q: &str = "No markdown documents yet: say which kinds of documents this repository will hold, and add one type per kind.";
const INSTRUCTIONS_Q: &str =
    "Confirm: instruction files point agents to the documents they must read.";
const FIELD_Q: &str = "Say what this field records.";
/// The description of every drafted `title` field (contracts/draft-toml.md, from US2).
pub const TITLE_DESCRIPTION: &str = "Title; `plumb adopt` takes it from the first heading.";

/// data-model.md `ValueKind`: the kind of one frontmatter value (FR-004).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueKind {
    /// A scalar that is a valid `YYYY-MM-DD` date.
    Date,
    /// A list whose items are all scalars (also the empty list).
    StringList,
    /// Any other scalar.
    Scalar,
    /// `null`, `~` or an empty value.
    Null,
    /// A mapping, or a list with an item that is not a scalar.
    Other,
}

impl ValueKind {
    fn of(v: &YamlNode) -> ValueKind {
        match v {
            YamlNode::Null { .. } => ValueKind::Null,
            YamlNode::Scalar { value, .. } if crate::validate::fields::is_date(value) => {
                ValueKind::Date
            }
            YamlNode::Scalar { .. } => ValueKind::Scalar,
            YamlNode::Seq { items, .. }
                if items.iter().all(|i| matches!(i, YamlNode::Scalar { .. })) =>
            {
                ValueKind::StringList
            }
            _ => ValueKind::Other,
        }
    }
}

/// data-model.md `FileFacts`: what `init` needs of one markdown file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFacts {
    /// Root-relative, `/`-separated.
    pub path: String,
    /// Every frontmatter key with the kind of its value in this file.
    pub keys: BTreeMap<String, ValueKind>,
    /// The `type` value, when it is a scalar.
    pub type_value: Option<String>,
    /// The file name is one of [`INSTRUCTION_FILES`].
    pub instruction_file: bool,
    /// The frontmatter has a non-empty `id`.
    pub has_id: bool,
}

/// data-model.md `Ignored`: an ignored or skipped path (a directory when `dir`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ignored {
    pub path: String,
    pub dir: bool,
}

/// data-model.md `Input`: everything [`build`] reads. The lists need not be sorted.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub files: Vec<FileFacts>,
    /// Topmost git-ignored directories (`dir`) and git-ignored markdown files outside them.
    pub ignored: Vec<Ignored>,
    /// Symbolic links (not followed); `dir` for a link to a directory.
    pub skipped: Vec<Ignored>,
    /// Files whose frontmatter cannot be parsed: counted in their group, keys unknown.
    pub unparsed: Vec<String>,
    /// `--depth` (at least 1).
    pub depth: usize,
}

/// data-model.md `Group`: the files that become one document type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Group {
    pub type_name: String,
    /// The group directory (`.` for the root and for `instructions`).
    pub dir: String,
    pub files: usize,
    /// The directory has exactly `--depth` segments (its files below it belong to it).
    pub cut: bool,
    /// The `plumb adopt` command for the group (FR-009); `null` for a group with 0 files.
    pub adopt: Option<String>,
}

/// `InitResult.refused` (exit 1, nothing written).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct InitRefusal {
    /// `init-exists`.
    pub kind: String,
    /// The existing file, relative to the working directory.
    pub path: String,
    pub message: String,
}

/// data-model.md `InitResult`: the `result` of `plumb init` (`schemas/init.schema.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct InitResult {
    /// The file written, relative to the working directory; `-` for stdout.
    pub path: String,
    /// `instructions` first, then by type name in byte order.
    pub groups: Vec<Group>,
    /// The `[corpus] exclude` entries, as written in the draft.
    pub excluded: Vec<String>,
    /// The number of `draft` entries.
    pub drafts: usize,
    /// Symbolic links that were not followed, in byte order.
    pub skipped: Vec<String>,
    /// Files whose frontmatter cannot be parsed, in byte order.
    pub unparsed: Vec<String>,
    /// The commands to run next.
    pub next: Vec<String>,
    /// The draft, only with `--out -`.
    pub text: Option<String>,
    /// The `init-exists` refusal.
    pub refused: Option<InitRefusal>,
}

/// The frontmatter facts of the markdown file `path` (root-relative) with content `text`, read
/// as `validate` reads it (the frontmatter block only): `Err(())` when the frontmatter cannot be
/// parsed (malformed or unsupported YAML, a block that is never closed or empty).
#[allow(clippy::result_unit_err)]
pub fn read_facts(path: &str, text: &str) -> Result<FileFacts, ()> {
    let text = crate::normalize(text);
    let name = path.rsplit('/').next().unwrap_or(path);
    let mut facts = FileFacts {
        path: path.to_string(),
        keys: BTreeMap::new(),
        type_value: None,
        instruction_file: INSTRUCTION_FILES.contains(&name),
        has_id: false,
    };
    let Some(block) = crate::parse::markdown::frontmatter_only(&text) else {
        return match crate::parse::unrecognized_frontmatter(&text) {
            Some(_) => Err(()),
            None => Ok(facts),
        };
    };
    let (root, issues) = parse_frontmatter(&block.text, block.first_line);
    if issues.iter().any(|i| {
        matches!(
            i.rule,
            RuleCode::FrontmatterMalformed | RuleCode::FrontmatterUnsupported
        )
    }) {
        return Err(());
    }
    if let Some(YamlNode::Map { entries, .. }) = &root {
        for e in entries {
            facts.keys.insert(e.key.clone(), ValueKind::of(&e.value));
            match e.key.as_str() {
                "id" => facts.has_id = e.value.as_str().is_some_and(|s| !s.trim().is_empty()),
                "type" => facts.type_value = e.value.as_str().map(str::to_string),
                _ => {}
            }
        }
    }
    Ok(facts)
}

impl FileFacts {
    /// The facts of a file whose frontmatter cannot be parsed: counted in its group, with no
    /// keys.
    pub fn unparsed(path: &str) -> FileFacts {
        FileFacts {
            path: path.to_string(),
            keys: BTreeMap::new(),
            type_value: None,
            instruction_file: INSTRUCTION_FILES.contains(&path.rsplit('/').next().unwrap_or(path)),
            has_id: false,
        }
    }
}

/// Glob escaping (FR-009): each glob metacharacter written as a one-character class.
pub fn glob_escape(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            '*' | '?' | '[' | ']' | '{' | '}' => {
                out.push('[');
                out.push(c);
                out.push(']');
            }
            '\\' => out.push_str("[\\\\]"),
            c => out.push(c),
        }
    }
    out
}

/// A group before naming.
struct Raw {
    dir: String,
    files: Vec<usize>,
}

/// One inferred field.
struct Field {
    found: usize,
    kinds: BTreeSet<ValueKind>,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn slug_or_group(text: &str) -> String {
    let s = crate::hints::slugify(text);
    if s.is_empty() { "group".to_string() } else { s }
}

/// The draft text and the result (`path`, `next` and `text` are the CLI's to fill in).
pub fn build(input: &Input) -> (String, InitResult) {
    let depth = input.depth.max(1);
    let mut files: Vec<&FileFacts> = input.files.iter().collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    let unparsed: BTreeSet<&str> = input.unparsed.iter().map(String::as_str).collect();

    // Group directories (FR-002) and directories `dir` cannot hold (FR-003).
    let mut instructions: Vec<usize> = Vec::new();
    let mut raws: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut bad_dirs: BTreeSet<String> = BTreeSet::new();
    for (i, f) in files.iter().enumerate() {
        if f.instruction_file {
            instructions.push(i);
            continue;
        }
        let segments: Vec<&str> = f.path.split('/').collect();
        let parent = &segments[..segments.len() - 1];
        let dir = if parent.is_empty() {
            ".".to_string()
        } else {
            parent[..parent.len().min(depth)].join("/")
        };
        if dir.contains(':') || dir.contains('\\') {
            bad_dirs.insert(dir);
            continue;
        }
        raws.entry(dir).or_default().push(i);
    }
    let raws: Vec<Raw> = raws
        .into_iter()
        .map(|(dir, files)| Raw { dir, files })
        .collect();

    // Names (FR-003): last segment, reserved names and collisions by whole path, then `-2`,
    // `-3` in path order against every name already given.
    let mut base: Vec<String> = raws
        .iter()
        .map(|r| {
            if r.dir == "." {
                return "doc".to_string();
            }
            let last = slug_or_group(r.dir.rsplit('/').next().unwrap_or(&r.dir));
            if RESERVED_TYPES.contains(&last.as_str()) {
                slug_or_group(&r.dir)
            } else {
                last
            }
        })
        .collect();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for (r, b) in raws.iter().zip(&base) {
        if r.dir != "." {
            *count.entry(b.clone()).or_default() += 1;
        }
    }
    for (r, b) in raws.iter().zip(base.iter_mut()) {
        if r.dir != "." && count[b.as_str()] > 1 {
            *b = slug_or_group(&r.dir);
        }
    }
    let mut taken: BTreeSet<String> = BTreeSet::from(["instructions".to_string()]);
    let mut names: Vec<String> = Vec::new();
    for (r, b) in raws.iter().zip(&base) {
        // A folder group never gets a reserved name, whether or not a root group exists.
        let reserved = r.dir != "." && RESERVED_TYPES.contains(&b.as_str());
        let mut name = b.clone();
        let mut k = 2;
        while (reserved && RESERVED_TYPES.contains(&name.as_str())) || taken.contains(&name) {
            name = format!("{b}-{k}");
            k += 1;
        }
        taken.insert(name.clone());
        names.push(name);
    }
    let fallback = raws.is_empty();

    // Exclusions (FR-006).
    let bad_under = |p: &str| bad_dirs.iter().any(|d| p.starts_with(&format!("{d}/")));
    let mut excludes: BTreeSet<String> = BTreeSet::new();
    for i in &input.ignored {
        if i.dir {
            excludes.insert(format!("{}/**", glob_escape(&i.path)));
        } else if !bad_under(&i.path) {
            excludes.insert(glob_escape(&i.path));
        }
    }
    for d in &bad_dirs {
        excludes.insert(format!("{}/**", glob_escape(d)));
    }
    let mut skipped: Vec<String> = Vec::new();
    for s in &input.skipped {
        skipped.push(s.path.clone());
        if s.dir {
            excludes.insert(format!("{}/**", glob_escape(&s.path)));
        } else {
            excludes.insert(glob_escape(&s.path));
        }
    }
    skipped.sort();
    skipped.dedup();
    let mut excluded: Vec<String> = DOT_EXCLUDES.iter().map(|s| s.to_string()).collect();
    excluded.extend(excludes);

    // The `[corpus]` question (contracts/draft-toml.md).
    let group_of: BTreeMap<usize, &str> = raws
        .iter()
        .zip(&names)
        .flat_map(|(r, n)| r.files.iter().map(move |i| (*i, n.as_str())))
        .chain(instructions.iter().map(|i| (*i, "instructions")))
        .collect();
    // At most LIST_MAX paths per sentence, so a large repository does not get a draft line of
    // thousands of paths; the rest are counted (contracts/draft-toml.md).
    let list = |paths: Vec<&str>| {
        if paths.len() <= LIST_MAX {
            paths.join(", ")
        } else {
            format!(
                "{}, and {} more",
                paths[..LIST_MAX].join(", "),
                paths.len() - LIST_MAX
            )
        }
    };
    let differs: Vec<&str> = files
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            f.type_value
                .as_deref()
                .is_some_and(|t| group_of.get(i).is_some_and(|g| *g != t))
        })
        .map(|(_, f)| f.path.as_str())
        .collect();
    let refs: Vec<&str> = files
        .iter()
        .filter(|f| f.keys.contains_key("refs"))
        .map(|f| f.path.as_str())
        .collect();
    let ids: Vec<&str> = files
        .iter()
        .filter(|f| f.has_id)
        .map(|f| f.path.as_str())
        .collect();
    let mut corpus_q = CORPUS_Q.to_string();
    if !differs.is_empty() {
        let _ = write!(
            corpus_q,
            " Files whose frontmatter type differs from their group: {}.",
            list(differs)
        );
    }
    if !refs.is_empty() {
        let _ = write!(
            corpus_q,
            " Files that use refs, which plumb reads as references: {}.",
            list(refs)
        );
    }
    if !bad_dirs.is_empty() {
        let _ = write!(
            corpus_q,
            " Folders that cannot be a type directory (they contain : or \\) and are excluded: {}.",
            list(bad_dirs.iter().map(String::as_str).collect())
        );
    }
    if !ids.is_empty() {
        let _ = write!(
            corpus_q,
            " Files that already have an id from another tool (adopt skips them; an id without the type's prefix is an id.format finding): {}.",
            list(ids)
        );
    }

    // Types: (name, description, draft, dir, files, fields).
    struct Type {
        name: String,
        description: String,
        draft: &'static str,
        dir: String,
        fields: BTreeMap<String, Field>,
        total: usize,
    }
    let fields_of = |members: &[usize]| -> BTreeMap<String, Field> {
        let mut out: BTreeMap<String, Field> = BTreeMap::new();
        for i in members {
            let f = files[*i];
            if unparsed.contains(f.path.as_str()) {
                continue;
            }
            for (k, kind) in &f.keys {
                if RESERVED_FIELDS.contains(&k.as_str()) || k == "title" {
                    continue;
                }
                let e = out.entry(k.clone()).or_insert(Field {
                    found: 0,
                    kinds: BTreeSet::new(),
                });
                e.found += 1;
                if *kind != ValueKind::Null {
                    e.kinds.insert(*kind);
                }
            }
        }
        out
    };
    let mut types: Vec<Type> = Vec::new();
    for (r, name) in raws.iter().zip(&names) {
        let n = r.files.len();
        let cut = r.dir != "." && r.dir.split('/').count() == depth;
        let description = if r.dir == "." {
            format!(
                "Markdown files in the repository root ({}).",
                plural(n, "file", "files")
            )
        } else if cut {
            format!(
                "Markdown files in `{}` and below ({}).",
                r.dir,
                plural(n, "file", "files")
            )
        } else {
            format!(
                "Markdown files in `{}` ({}).",
                r.dir,
                plural(n, "file", "files")
            )
        };
        types.push(Type {
            name: name.clone(),
            description,
            draft: TYPE_Q,
            dir: r.dir.clone(),
            fields: fields_of(&r.files),
            total: n,
        });
    }
    if fallback {
        types.push(Type {
            name: "doc".to_string(),
            description: "Documents of this repository; plumb new creates them in `docs`.".into(),
            draft: FALLBACK_Q,
            dir: "docs".to_string(),
            fields: BTreeMap::new(),
            total: 0,
        });
    }
    types.push(Type {
        name: "instructions".to_string(),
        description: format!(
            "Agent instruction files (CLAUDE.md, AGENTS.md, GEMINI.md) in any folder ({}).",
            plural(instructions.len(), "file", "files")
        ),
        draft: INSTRUCTIONS_Q,
        dir: ".".to_string(),
        fields: fields_of(&instructions),
        total: instructions.len(),
    });
    types.sort_by(|a, b| a.name.cmp(&b.name));

    // Render (FR-010, contracts/draft-toml.md).
    let mut drafts = 1;
    let mut t = String::from(HEADER);
    t.push_str("schema_version = 1\n\n[corpus]\ninclude = [\"**/*.md\"]\n");
    let _ = writeln!(
        t,
        "exclude = [{}]",
        excluded
            .iter()
            .map(|e| toml_string(e))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(t, "draft = {}", toml_string(&corpus_q));
    for ty in &types {
        let key = format!("doc_types.{}", toml_key(&ty.name));
        let _ = write!(
            t,
            "\n[{key}]\ndescription = {}\ndraft = {}\nid_prefix = {}\ndir = {}\n",
            toml_string(&ty.description),
            toml_string(ty.draft),
            toml_string(&ty.name),
            toml_string(&ty.dir)
        );
        drafts += 1;
        let mut all: BTreeMap<&str, Option<&Field>> = ty
            .fields
            .iter()
            .map(|(k, f)| (k.as_str(), Some(f)))
            .collect();
        all.insert("title", None);
        for (name, field) in all {
            let _ = writeln!(t, "[{key}.fields.{}]", toml_key(name));
            match field {
                None => {
                    let _ = write!(
                        t,
                        "description = {}\nrequired = true\nkind = \"string\"\n",
                        toml_string(TITLE_DESCRIPTION)
                    );
                }
                Some(f) => {
                    let (kind, mixed) = infer(&f.kinds);
                    let mut q = FIELD_Q.to_string();
                    if mixed {
                        let names: Vec<&str> = f
                            .kinds
                            .iter()
                            .map(|k| match k {
                                ValueKind::Date => "date",
                                ValueKind::StringList => "string-list",
                                ValueKind::Scalar => "scalar",
                                ValueKind::Null | ValueKind::Other => "other",
                            })
                            .collect();
                        let _ = write!(q, " Kinds found: {}.", names.join(", "));
                    }
                    let _ = write!(
                        t,
                        "description = {}\ndraft = {}\nrequired = false\nkind = \"{kind}\"\n",
                        toml_string(&format!(
                            "Frontmatter key found in {} of {}.",
                            f.found,
                            plural(ty.total, "file", "files")
                        )),
                        toml_string(&q)
                    );
                    drafts += 1;
                }
            }
        }
    }
    t.push_str(
        "\n[ref_types.requires]\ndescription = \"The source depends on the target.\"\ndraft = \"Keep, rename or replace; hard means a change in the target may require changing the source.\"\nclass = \"hard\"\n\n[ref_types.see-also]\ndescription = \"Related reading.\"\ndraft = \"Keep, rename or replace; soft references never make anything stale.\"\nclass = \"soft\"\n",
    );
    drafts += 2;

    // The result (FR-009): `instructions` first, then by type name.
    let mut groups: Vec<Group> = raws
        .iter()
        .zip(&names)
        .map(|(r, name)| {
            let cut = r.dir != "." && r.dir.split('/').count() == depth;
            let pattern = if r.dir == "." {
                "*.md".to_string()
            } else if cut {
                format!("{}/**/*.md", glob_escape(&r.dir))
            } else {
                format!("{}/*.md", glob_escape(&r.dir))
            };
            Group {
                type_name: name.clone(),
                dir: r.dir.clone(),
                files: r.files.len(),
                cut,
                adopt: adopt_command(name, &[pattern]),
            }
        })
        .collect();
    if fallback {
        groups.push(Group {
            type_name: "doc".into(),
            dir: "docs".into(),
            files: 0,
            cut: false,
            adopt: None,
        });
    }
    groups.sort_by(|a, b| a.type_name.cmp(&b.type_name));
    // The instruction file names found, in the order of FR-009.
    let found: Vec<String> = INSTRUCTION_FILES
        .iter()
        .filter(|n| {
            instructions
                .iter()
                .any(|i| files[*i].path.rsplit('/').next() == Some(**n))
        })
        .map(|n| format!("**/{n}"))
        .collect();
    groups.insert(
        0,
        Group {
            type_name: "instructions".into(),
            dir: ".".into(),
            files: instructions.len(),
            cut: false,
            adopt: if instructions.is_empty() {
                None
            } else {
                adopt_command("instructions", &found)
            },
        },
    );
    let mut unparsed: Vec<String> = unparsed.iter().map(|s| s.to_string()).collect();
    unparsed.sort();
    (
        t,
        InitResult {
            path: String::new(),
            groups,
            excluded,
            drafts,
            skipped,
            unparsed,
            next: Vec::new(),
            text: None,
            refused: None,
        },
    )
}

/// The adopt command of a group (FR-009): POSIX shell quoting, a `'` written `'\''`.
fn adopt_command(type_name: &str, patterns: &[String]) -> Option<String> {
    let quoted: Vec<String> = patterns
        .iter()
        .map(|p| format!("'{}'", p.replace('\'', "'\\''")))
        .collect();
    Some(format!("plumb adopt {type_name} {}", quoted.join(" ")))
}

/// The kind of an inferred field (FR-004) and whether the kinds were mixed.
fn infer(kinds: &BTreeSet<ValueKind>) -> (&'static str, bool) {
    let only = |allowed: &[ValueKind]| kinds.iter().all(|k| allowed.contains(k));
    if kinds.is_empty() {
        ("string", false)
    } else if only(&[ValueKind::Date]) {
        ("date", false)
    } else if only(&[ValueKind::StringList]) {
        ("string-list", false)
    } else if only(&[ValueKind::Date, ValueKind::Scalar]) {
        ("string", false)
    } else {
        ("string", true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_schema;

    fn facts(path: &str, text: &str) -> FileFacts {
        read_facts(path, text).unwrap()
    }

    #[test]
    fn reads_frontmatter_kinds() {
        let f = facts(
            "docs/a.md",
            "---\nid: x\ntype: adr\nd: 2026-01-31\nbad: 2026-02-30\nl: [a, b]\nn: ~\nm:\n  k: v\n---\n# A\n",
        );
        assert!(f.has_id);
        assert_eq!(f.type_value.as_deref(), Some("adr"));
        assert_eq!(f.keys["d"], ValueKind::Date);
        assert_eq!(f.keys["bad"], ValueKind::Scalar);
        assert_eq!(f.keys["l"], ValueKind::StringList);
        assert_eq!(f.keys["n"], ValueKind::Null);
        assert_eq!(f.keys["m"], ValueKind::Other);
        assert!(facts("CLAUDE.md", "# x\n").instruction_file);
        assert!(!facts("claude.md", "# x\n").instruction_file);
        assert!(read_facts("a.md", "---\nk: [unclosed\n---\n").is_err());
        assert!(read_facts("a.md", "---\nk: v\n").is_err());
        assert!(!facts("a.md", "---\nid: \"\"\n---\n").has_id);
    }

    #[test]
    fn glob_escaping() {
        assert_eq!(glob_escape("a*b?c[d]{e}"), "a[*]b[?]c[[]d[]][{]e[}]");
        assert_eq!(glob_escape("back\\slash"), "back[\\\\]slash");
        assert_eq!(glob_escape("it's/x:y"), "it's/x:y");
    }

    /// Every rendered draft parses with `parse_schema` (research R2), including odd names and
    /// keys.
    #[test]
    fn every_draft_parses() {
        let inputs = [
            Input {
                depth: 2,
                ..Input::default()
            },
            Input {
                files: vec![
                    facts("README.md", "# R\n"),
                    facts("CLAUDE.md", "---\nowner: a\n---\n"),
                    facts(
                        "doc/a.md",
                        "---\nLast Updated: 2026-01-01\n\"q\\\"k\": 1\n---\n",
                    ),
                    facts("instructions/b.md", "---\ntags: [a]\n---\n"),
                    facts("[a]/{b}/c/d.md", "---\nx: [1, {a: b}]\n---\n"),
                    facts("it's/e.md", "---\ny: ~\n---\n"),
                    facts("x:y/f.md", "# F\n"),
                    facts("é/g.md", "# G\n"),
                ],
                ignored: vec![
                    Ignored {
                        path: "[gen]".into(),
                        dir: true,
                    },
                    Ignored {
                        path: "a\"b.md".into(),
                        dir: false,
                    },
                ],
                skipped: vec![Ignored {
                    path: "link".into(),
                    dir: true,
                }],
                unparsed: vec![],
                depth: 2,
            },
        ];
        for input in &inputs {
            let (text, result) = build(input);
            let schema = parse_schema(&text).unwrap_or_else(|e| panic!("{e:?}\n{text}"));
            assert_eq!(schema.drafts.len(), result.drafts, "{text}");
        }
    }

    /// A `[corpus]` draft sentence lists at most `LIST_MAX` paths and counts the rest, so a
    /// large repository whose files carry ids from another tool keeps a short draft line.
    #[test]
    fn long_path_lists_are_counted() {
        let files: Vec<FileFacts> = (0..25)
            .map(|i| facts(&format!("notes/n{i:02}.md"), "---\nid: KB-1\n---\n# N\n"))
            .collect();
        let input = Input {
            files,
            depth: 2,
            ..Input::default()
        };
        let (text, _) = build(&input);
        let listed: Vec<String> = (0..LIST_MAX).map(|i| format!("notes/n{i:02}.md")).collect();
        let expected = format!(
            " Files that already have an id from another tool (adopt skips them; an id without the type's prefix is an id.format finding): {}, and 15 more.",
            listed.join(", ")
        );
        assert!(text.contains(&expected), "{text}");
        assert!(!text.contains("notes/n10.md"), "{text}");
        parse_schema(&text).unwrap();
        // Up to LIST_MAX paths are all listed, without a count.
        let input = Input {
            files: (0..LIST_MAX)
                .map(|i| facts(&format!("notes/n{i:02}.md"), "---\nid: KB-1\n---\n# N\n"))
                .collect(),
            depth: 2,
            ..Input::default()
        };
        let (text, _) = build(&input);
        assert!(text.contains("notes/n09.md."), "{text}");
        assert!(!text.contains("more."), "{text}");
    }

    /// FR-010: the draft does not depend on the order of the input lists.
    #[test]
    fn order_of_the_input_does_not_matter() {
        let mut input = Input {
            files: vec![
                facts("b/x.md", "---\nk: 1\n---\n"),
                facts("a/y.md", "# Y\n"),
                facts("AGENTS.md", "# A\n"),
            ],
            ignored: vec![
                Ignored {
                    path: "z".into(),
                    dir: true,
                },
                Ignored {
                    path: "c/w.md".into(),
                    dir: false,
                },
            ],
            depth: 2,
            ..Input::default()
        };
        let one = build(&input);
        input.files.reverse();
        input.ignored.reverse();
        assert_eq!(build(&input), one);
    }
}
